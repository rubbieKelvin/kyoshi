use crate::config::{CommandOverride, Config};
use crate::router::{CommandDef, Outcome, Router, RouterError, Run};
use crate::runtime::Runtime;
use crate::storage::Storage;
use kyoshi_core::{Event, Role};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;

const TICK: Duration = Duration::from_millis(250);
const TODO_EXPAND_SECONDS: u32 = 10;

/// What a chat command does. Mascot, notice and OBS actions join this in later milestones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Help,
    Task,
    Todo,
    Pomo,
}

/// Outputs of running a command. Replies are handed to the bot sender (not built yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Event(Event),
    Reply(String),
}

fn def(name: &str, aliases: &[&str], user: u64, global: u64, action: Builtin) -> CommandDef<Builtin> {
    return CommandDef {
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        permission: Role::Everyone,
        user_cooldown: Duration::from_secs(user),
        global_cooldown: Duration::from_secs(global),
        queue_cap: 0,
        action,
    };
}

fn defaults() -> Vec<CommandDef<Builtin>> {
    return vec![
        def("help", &["commands"], 300, 300, Builtin::Help),
        def("task", &[], 30, 10, Builtin::Task),
        def("todo", &[], 30, 15, Builtin::Todo),
        def("pomo", &[], 30, 10, Builtin::Pomo),
    ];
}

fn apply(mut def: CommandDef<Builtin>, o: &CommandOverride) -> CommandDef<Builtin> {
    if let Some(a) = &o.aliases {
        def.aliases = a.clone();
    }
    if let Some(p) = o.permission {
        def.permission = p;
    }
    if let Some(s) = o.user_cooldown_secs {
        def.user_cooldown = Duration::from_secs(s);
    }
    if let Some(s) = o.global_cooldown_secs {
        def.global_cooldown = Duration::from_secs(s);
    }
    if let Some(c) = o.queue_cap {
        def.queue_cap = c;
    }
    return def;
}

pub fn build_router(overrides: &HashMap<String, CommandOverride>) -> Result<Router<Builtin>, RouterError> {
    let known: Vec<String> = defaults().into_iter().map(|d| d.name).collect();
    for name in overrides.keys().filter(|n| !known.contains(&n.to_lowercase())) {
        tracing::warn!(command = %name, "config overrides an unknown command; ignored");
    }
    let defs = defaults()
        .into_iter()
        .filter_map(|d| {
            let o = overrides.get(&d.name).cloned().unwrap_or_default();
            if o.enabled == Some(false) {
                return None;
            }
            return Some(apply(d, &o));
        })
        .collect();
    return Router::new(defs);
}

/// Lists what everyone can use, e.g. "Commands: !task, !todo, !pomo".
pub fn help_text(router: &Router<Builtin>) -> String {
    let names: Vec<String> =
        router.defs().filter(|d| d.permission == Role::Everyone).map(|d| format!("!{}", d.name)).collect();
    return format!("Commands: {}", names.join(", "));
}

pub async fn effects(storage: &Storage, help: &str, run: &Run<Builtin>) -> Vec<Effect> {
    match run.action {
        Builtin::Help => return vec![Effect::Reply(help.to_string())],
        Builtin::Task => {
            return match storage.active_task().await {
                Ok(Some(id)) => vec![Effect::Event(Event::TaskHighlighted { id })],
                Ok(None) => vec![],
                Err(e) => {
                    tracing::error!("!task: {e}");
                    vec![]
                }
            };
        }
        Builtin::Todo => return vec![Effect::Event(Event::TodoExpanded { seconds: TODO_EXPAND_SECONDS })],
        Builtin::Pomo => {
            tracing::debug!("!pomo requested; the timer arrives in milestone 2.2");
            return vec![];
        }
    }
}

async fn run_all(rt: &Runtime, help: &str, runs: Vec<Run<Builtin>>) {
    for run in runs {
        for effect in effects(&rt.storage, help, &run).await {
            match effect {
                Effect::Event(e) => rt.bus.publish(e),
                Effect::Reply(text) => tracing::info!(%text, "bot reply (sender not built yet)"),
            }
        }
    }
}

/// Listens for chat commands on the bus and runs them through the router.
pub fn spawn(rt: &Runtime, config: &Config) -> Result<(), RouterError> {
    let mut router = build_router(&config.commands)?;
    let help = help_text(&router);
    let mut events = rt.bus.subscribe();
    let rt = rt.clone();
    tracing::info!(%help, "command router ready");
    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => {
                    let ready = router.poll(Instant::now());
                    run_all(&rt, &help, ready).await;
                }
                ev = events.recv() => match ev {
                    Ok(Event::ChatMessage { message }) if message.is_command() => {
                        let role = message.author.badges.role();
                        let outcome = router.submit(&message.text, &message.author.id, role, Instant::now());
                        match outcome {
                            Outcome::Run(run) => run_all(&rt, &help, vec![run]).await,
                            Outcome::Queued { position } => tracing::debug!(position, "command queued"),
                            other => tracing::debug!(?other, text = %message.text, "command not run"),
                        }
                    }
                    Ok(_) => {}
                    Err(RecvError::Lagged(n)) => tracing::warn!(skipped = n, "command router lagged"),
                    Err(RecvError::Closed) => return,
                },
            }
        }
    });
    return Ok(());
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{Author, Badges, ChatMessage, MessageKind, Platform};

    fn chat(id: &str, user: &str, text: &str, badges: Badges) -> Event {
        return Event::ChatMessage {
            message: ChatMessage {
                id: id.into(),
                platform: Platform::YouTube,
                author: Author { id: user.into(), name: user.into(), avatar_url: None, badges },
                text: text.into(),
                kind: MessageKind::Text,
                published_at_ms: 1,
            },
        };
    }

    #[test]
    fn defaults_match_the_prd() {
        let r = build_router(&HashMap::new()).unwrap();
        let by_name: HashMap<_, _> = r.defs().map(|d| (d.name.as_str(), d)).collect();
        assert_eq!(by_name["help"].aliases, ["commands"]);
        assert_eq!(by_name["help"].global_cooldown, Duration::from_secs(300));
        assert_eq!(by_name["task"].user_cooldown, Duration::from_secs(30));
        assert_eq!(by_name["todo"].global_cooldown, Duration::from_secs(15));
        assert_eq!(help_text(&r), "Commands: !help, !task, !todo, !pomo");
    }

    #[test]
    fn overrides_apply_and_can_disable() {
        let mut o = HashMap::new();
        o.insert("help".to_string(), CommandOverride { enabled: Some(false), ..Default::default() });
        o.insert(
            "task".to_string(),
            CommandOverride { permission: Some(Role::Member), global_cooldown_secs: Some(1), aliases: Some(vec!["t".into()]), ..Default::default() },
        );
        o.insert("bogus".to_string(), CommandOverride::default());
        let r = build_router(&o).unwrap();
        let names: Vec<_> = r.defs().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["task", "todo", "pomo"]);
        let task = r.defs().next().unwrap();
        assert_eq!((task.permission, task.global_cooldown, task.aliases.clone()), (Role::Member, Duration::from_secs(1), vec!["t".to_string()]));
    }

    #[test]
    fn alias_clash_in_config_is_an_error() {
        let mut o = HashMap::new();
        o.insert("task".to_string(), CommandOverride { aliases: Some(vec!["todo".into()]), ..Default::default() });
        assert_eq!(build_router(&o).err(), Some(RouterError::Duplicate("todo".into())));
    }

    #[tokio::test]
    async fn effects_for_each_builtin() {
        let s = Storage::open_memory().await.unwrap();
        let run = |action| Run { name: "x".into(), action, args: String::new(), user: "u".into() };

        assert_eq!(effects(&s, "Commands: !x", &run(Builtin::Help)).await, [Effect::Reply("Commands: !x".into())]);
        assert!(effects(&s, "", &run(Builtin::Task)).await.is_empty());
        let t = s.add_task("a").await.unwrap();
        s.set_active_task(Some(t.id)).await.unwrap();
        assert_eq!(effects(&s, "", &run(Builtin::Task)).await, [Effect::Event(Event::TaskHighlighted { id: t.id })]);
        assert_eq!(effects(&s, "", &run(Builtin::Todo)).await, [Effect::Event(Event::TodoExpanded { seconds: 10 })]);
        assert!(effects(&s, "", &run(Builtin::Pomo)).await.is_empty());
    }

    #[tokio::test]
    async fn service_runs_commands_from_the_bus_and_respects_cooldowns() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        rt.storage.set_active_task(Some(rt.storage.add_task("a").await.unwrap().id)).await.unwrap();
        spawn(&rt, &Config::default()).unwrap();
        let mut sub = rt.bus.subscribe();

        let none = Badges::default();
        rt.bus.publish(chat("1", "ada", "just chatting", none));
        rt.bus.publish(chat("2", "ada", "!task", none));
        rt.bus.publish(chat("3", "ada", "!task", none));
        rt.bus.publish(chat("4", "bob", "!todo", none));
        rt.bus.publish(chat("5", "bob", "!nope", none));

        let mut seen = Vec::new();
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(25)).await;
            while let Ok(e) = sub.try_recv() {
                if !matches!(e, Event::ChatMessage { .. }) {
                    seen.push(e);
                }
            }
        }
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(matches!(seen[0], Event::TaskHighlighted { .. }));
        assert_eq!(seen[1], Event::TodoExpanded { seconds: 10 });
        rt.shutdown.cancel();
    }
}
