use crate::config::{CommandOverride, CustomCommand};
use crate::router::{CommandDef, Outcome, Router, RouterError, Run};
use crate::runtime::Runtime;
use crate::{notices, todo};
use kyoshi_core::{
    AnswerKind, CommandAction, CommandInfo, Event, MascotAction, PomodoroAction, Role,
};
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
    TodoAdd,
    TodoDone,
    Notice,
    NoticeClear,
    Pomo,
    Whatsup,
    About,
    PomoStart,
    PomoPause,
    PomoSkip,
    Mascot(MascotAction),
    MascotOn,
    MascotOff,
    BrbOn,
    BrbOff,
    /// Index into `[[custom_commands]]`.
    Custom(usize),
}

/// Outputs of running a command. Replies are handed to the bot sender (not built yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Event(Event),
    Reply(String),
}

fn def(
    name: &str,
    aliases: &[&str],
    user: u64,
    global: u64,
    action: Builtin,
) -> CommandDef<Builtin> {
    return CommandDef {
        name: name.into(),
        sub: None,
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        permission: Role::Everyone,
        user_cooldown: Duration::from_secs(user),
        global_cooldown: Duration::from_secs(global),
        queue_cap: 0,
        action,
    };
}

fn staff(name: &str, sub: Option<&str>, permission: Role, action: Builtin) -> CommandDef<Builtin> {
    let mut d = def(name, &[], 0, 0, action);
    d.sub = sub.map(str::to_string);
    d.permission = permission;
    return d;
}

fn defaults() -> Vec<CommandDef<Builtin>> {
    return vec![
        def("help", &["commands"], 300, 300, Builtin::Help),
        def("task", &[], 30, 10, Builtin::Task),
        def("todo", &[], 30, 15, Builtin::Todo),
        def("pomo", &[], 30, 10, Builtin::Pomo),
        def("whatsup", &[], 60, 30, Builtin::Whatsup),
        def("about", &[], 60, 30, Builtin::About),
        staff("todo", Some("add"), Role::Owner, Builtin::TodoAdd),
        staff("todo", Some("done"), Role::Owner, Builtin::TodoDone),
        staff("notice", None, Role::Moderator, Builtin::Notice),
        staff(
            "notice",
            Some("clear"),
            Role::Moderator,
            Builtin::NoticeClear,
        ),
        staff("pomo", Some("start"), Role::Owner, Builtin::PomoStart),
        staff("pomo", Some("pause"), Role::Owner, Builtin::PomoPause),
        staff("pomo", Some("skip"), Role::Owner, Builtin::PomoSkip),
        // The shared gap and queue live in the mascot service, so no per-command global cooldown here.
        def("jump", &[], 30, 0, Builtin::Mascot(MascotAction::Jump)),
        def("wave", &[], 30, 0, Builtin::Mascot(MascotAction::Wave)),
        def("dance", &[], 30, 0, Builtin::Mascot(MascotAction::Dance)),
        def("spin", &[], 30, 0, Builtin::Mascot(MascotAction::Spin)),
        def("sleep", &[], 30, 0, Builtin::Mascot(MascotAction::Sleep)),
        staff("mascot", Some("on"), Role::Moderator, Builtin::MascotOn),
        staff("mascot", Some("off"), Role::Moderator, Builtin::MascotOff),
        staff("brb", Some("on"), Role::Moderator, Builtin::BrbOn),
        staff("brb", Some("off"), Role::Moderator, Builtin::BrbOff),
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

fn custom_def(index: usize, c: &CustomCommand) -> CommandDef<Builtin> {
    return CommandDef {
        name: c.name.trim().trim_start_matches('!').to_string(),
        sub: None,
        aliases: c
            .aliases
            .iter()
            .map(|a| a.trim().trim_start_matches('!').to_string())
            .collect(),
        permission: c.permission,
        user_cooldown: Duration::from_secs(c.user_cooldown_secs),
        global_cooldown: Duration::from_secs(c.global_cooldown_secs),
        queue_cap: 0,
        action: Builtin::Custom(index),
    };
}

/// The built-in commands with config overrides applied, and whether each one is enabled.
fn resolved(overrides: &HashMap<String, CommandOverride>) -> Vec<(CommandDef<Builtin>, bool)> {
    let known = builtin_names();
    for name in overrides
        .keys()
        .filter(|n| !known.contains(&n.to_lowercase()))
    {
        tracing::warn!(command = %name, "config overrides an unknown command; ignored");
    }

    return defaults()
        .into_iter()
        .map(|d| {
            let o = overrides.get(&d.full_name()).cloned().unwrap_or_default();
            let enabled = o.enabled != Some(false);
            return (apply(d, &o), enabled);
        })
        .collect();
}

/// Full names of the built-in commands, such as `todo add`.
pub fn builtin_names() -> Vec<String> {
    return defaults().iter().map(|d| d.full_name()).collect();
}

pub fn build_router(
    overrides: &HashMap<String, CommandOverride>,
    custom: &[CustomCommand],
) -> Result<Router<Builtin>, RouterError> {
    let defs = resolved(overrides)
        .into_iter()
        .filter_map(|(d, enabled)| enabled.then_some(d))
        .chain(custom.iter().enumerate().map(|(i, c)| custom_def(i, c)))
        .collect();
    return Router::new(defs);
}

fn describe(full_name: &str) -> &'static str {
    return match full_name {
        "help" => "Lists the commands everyone can use (replies in chat)",
        "task" => "Highlights the active task on the to-do overlay",
        "todo" => "Expands the whole to-do list on the overlay for a few seconds",
        "pomo" => "Pulses the Pomodoro timer on the overlay",
        "whatsup" => "Shows a short summary of the last few minutes on the answer overlay",
        "about" => "Shows a short summary of the whole stream on the answer overlay",
        "todo add" => "Adds a task to the end of the list",
        "todo done" => "Ticks off the active task and promotes the next",
        "notice" => "Shows a notice on the ticker",
        "notice clear" => "Clears every notice",
        "pomo start" => "Starts or resumes the Pomodoro timer",
        "pomo pause" => "Pauses the Pomodoro timer",
        "pomo skip" => "Skips to the next Pomodoro phase",
        "jump" | "wave" | "dance" | "spin" | "sleep" => "Mascot action",
        "mascot on" => "Lets viewers control the mascot again",
        "mascot off" => "Kill switch: stops viewers controlling the mascot",
        _ => "",
    };
}

/// Every command as it currently behaves, for showing and editing.
pub fn infos(
    overrides: &HashMap<String, CommandOverride>,
    custom: &[CustomCommand],
) -> Vec<CommandInfo> {
    let builtins = resolved(overrides)
        .into_iter()
        .map(|(d, enabled)| CommandInfo {
            name: d.full_name(),
            builtin: true,
            enabled,
            aliases: d.aliases.clone(),
            permission: d.permission,
            user_cooldown_secs: d.user_cooldown.as_secs(),
            global_cooldown_secs: d.global_cooldown.as_secs(),
            actions: Vec::new(),
            description: describe(&d.full_name()).to_string(),
        });

    let customs = custom.iter().map(|c| CommandInfo {
        name: c.name.trim().trim_start_matches('!').to_lowercase(),
        builtin: false,
        enabled: true,
        aliases: c
            .aliases
            .iter()
            .map(|a| a.trim().trim_start_matches('!').to_lowercase())
            .collect(),
        permission: c.permission,
        user_cooldown_secs: c.user_cooldown_secs,
        global_cooldown_secs: c.global_cooldown_secs,
        actions: c.actions.clone(),
        description: String::new(),
    });

    return builtins.chain(customs).collect();
}

/// Lists what everyone can use, e.g. "Commands: !task, !todo, !pomo".
pub fn help_text(router: &Router<Builtin>) -> String {
    let names: Vec<String> = router
        .defs()
        .filter(|d| d.permission == Role::Everyone && d.sub.is_none())
        .map(|d| format!("!{}", d.name))
        .collect();
    return format!("Commands: {}", names.join(", "));
}

pub async fn effects(rt: &Runtime, help: &str, run: &Run<Builtin>) -> Vec<Effect> {
    let storage = &rt.storage;
    let session = match rt.sessions.id().await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("reading the session: {e}");
            return vec![];
        }
    };

    let notices = rt.cfg().notices.clone();
    let cfg = &notices;
    match run.action {
        Builtin::Help => return vec![Effect::Reply(help.to_string())],
        Builtin::Task => {
            return match storage.active_task(session).await {
                Ok(Some(id)) => vec![Effect::Event(Event::TaskHighlighted { id })],
                Ok(None) => vec![],
                Err(e) => {
                    tracing::error!("!task: {e}");
                    vec![]
                }
            };
        }

        Builtin::Todo => {
            return vec![Effect::Event(Event::TodoExpanded {
                seconds: TODO_EXPAND_SECONDS,
            })];
        }
        Builtin::TodoAdd => {
            return todo_effects(todo::add(storage, session, &run.args).await, "!todo add");
        }
        Builtin::TodoDone => {
            return todo_effects(todo::complete_active(storage, session).await, "!todo done");
        }
        Builtin::Notice => {
            let secs = (cfg.default_secs > 0).then_some(cfg.default_secs);
            let result = notices::add(
                storage,
                session,
                cfg,
                &run.args,
                cfg.default_mode,
                secs,
                notices::now_ms(),
            )
            .await;
            return todo_effects(result, "!notice");
        }

        Builtin::NoticeClear => {
            return todo_effects(notices::clear(storage, session).await, "!notice clear");
        }
        Builtin::Pomo => return vec![Effect::Event(Event::PomodoroHighlighted)],
        Builtin::Whatsup => {
            crate::answer::ask(rt, AnswerKind::Whatsup);
            return vec![];
        }

        Builtin::About => {
            crate::answer::ask(rt, AnswerKind::About);
            return vec![];
        }

        Builtin::PomoStart => return pomo(rt, PomodoroAction::Start),
        Builtin::PomoPause => return pomo(rt, PomodoroAction::Pause),
        Builtin::PomoSkip => return pomo(rt, PomodoroAction::Skip),
        Builtin::Mascot(action) => {
            let mut events = rt
                .mascot
                .submit(action, crate::mascot::Source::Chat, Instant::now());
            if !events.is_empty() {
                events.push(
                    rt.mascot.record_telemetry(
                        kyoshi_core::MascotDecisionSource::ChatCommand,
                        format!("Viewer ran !{}", run.name),
                        Some(
                            format!("{}: !{} {}", run.user, run.name, run.args)
                                .trim()
                                .to_string(),
                        ),
                        Some(action),
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                    ),
                );
            }

            return events.into_iter().map(Effect::Event).collect();
        }

        Builtin::Custom(i) => return custom_effects(rt, i).await,
        Builtin::MascotOn => {
            return todo_effects(
                rt.mascot
                    .set_enabled(storage, true)
                    .await
                    .map_err(Into::into),
                "!mascot on",
            );
        }
        Builtin::MascotOff => {
            return todo_effects(
                rt.mascot
                    .set_enabled(storage, false)
                    .await
                    .map_err(Into::into),
                "!mascot off",
            );
        }
        Builtin::BrbOn => {
            return rt
                .mascot
                .set_brb_mode(true)
                .into_iter()
                .map(Effect::Event)
                .collect();
        }
        Builtin::BrbOff => {
            return rt
                .mascot
                .set_brb_mode(false)
                .into_iter()
                .map(Effect::Event)
                .collect();
        }
    }
}

/// Runs a custom command's actions in order. A failing OBS call is logged and the rest still run.
async fn custom_effects(rt: &Runtime, index: usize) -> Vec<Effect> {
    let Some(command) = rt.commands.custom(index) else {
        return vec![];
    };

    let mut out = Vec::new();
    for action in &command.actions {
        if let CommandAction::Reply { text } = action {
            out.push(Effect::Reply(text.clone()));
        } else if let Some(obs) = action.obs() {
            if let Err(e) = rt.obs.run(&obs).await {
                tracing::warn!(command = %command.name, "OBS action failed: {e}");
            }
        }
    }

    return out;
}

fn pomo(rt: &Runtime, action: PomodoroAction) -> Vec<Effect> {
    return rt
        .pomodoro
        .apply(action, notices::now_ms())
        .into_iter()
        .map(Effect::Event)
        .collect();
}

fn todo_effects(result: Result<Vec<Event>, kyoshi_core::CommandError>, what: &str) -> Vec<Effect> {
    return match result {
        Ok(events) => events.into_iter().map(Effect::Event).collect(),
        Err(e) => {
            tracing::debug!("{what}: {e}");
            vec![]
        }
    };
}

async fn run_all(rt: &Runtime, help: &str, runs: Vec<Run<Builtin>>) {
    for run in runs {
        for effect in effects(rt, help, &run).await {
            match effect {
                Effect::Event(e) => rt.bus.publish(e),
                Effect::Reply(text) => {
                    rt.bot.send(&text);
                }
            }
        }
    }
}

/// Writes the command history: what was typed and what the router did with it.
async fn record(rt: &Runtime, user: &str, text: &str, outcome: &Outcome<Builtin>) {
    let outcome = match outcome {
        Outcome::Run(_) => "ran",
        Outcome::Queued { .. } => "queued",
        Outcome::Denied => "denied",
        Outcome::UserCooldown(_) | Outcome::GlobalCooldown(_) => "cooldown",
        Outcome::QueueFull => "queue full",
        // Not one of ours: other bots' commands and ordinary "!" messages.
        Outcome::Unknown => return,
    };

    let text: String = text.chars().take(200).collect();
    let logged = match rt.sessions.id().await {
        Ok(session) => {
            rt.storage
                .add_command_log(session, notices::now_ms(), user, &text, outcome)
                .await
        }
        Err(e) => Err(e),
    };

    if let Err(e) = logged {
        tracing::error!("recording a command: {e}");
    }
}

const FILE_POLL: Duration = Duration::from_secs(2);

/// Listens for chat commands on the bus and runs them through the router. The router is rebuilt
/// whenever the command definitions change, and the config file is watched for hand edits.
pub fn spawn(rt: &Runtime) -> Result<(), RouterError> {
    let (overrides, customs) = rt.commands.definitions();
    let mut router = build_router(&overrides, &customs)?;
    let mut help = help_text(&router);
    let mut events = rt.bus.subscribe();
    let mut changed = rt.commands.subscribe();
    let rt = rt.clone();
    tracing::info!(%help, "command router ready");

    let watcher = rt.clone();
    rt.tasks.spawn(async move {
        let mut poll = tokio::time::interval(FILE_POLL);
        loop {
            tokio::select! {
                _ = watcher.shutdown.cancelled() => return,
                _ = poll.tick() => {
                    if let Some(commands) = watcher.commands.reload_if_changed() {
                        watcher.bus.publish(Event::CommandsChanged { commands });
                    }
                }
            }
        }
    });

    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = changed.changed() => {
                    let (overrides, customs) = rt.commands.definitions();
                    match build_router(&overrides, &customs) {
                        Ok(r) => {
                            help = help_text(&r);
                            router = r;
                        }

                        Err(e) => tracing::error!("rebuilding commands: {e}"),
                    }
                }

                _ = tick.tick() => {
                    let ready = router.poll(Instant::now());
                    run_all(&rt, &help, ready).await;
                }

                ev = events.recv() => match ev {
                    Ok(Event::ChatMessage { message }) if message.is_command() => {
                        let role = message.author.badges.role();
                        let outcome = router.submit(&message.text, &message.author.id, role, Instant::now());
                        record(&rt, &message.author.name, &message.text, &outcome).await;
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
    use crate::config::Config;
    use crate::storage::Storage;
    use kyoshi_core::{Author, Badges, ChatMessage, MessageKind, Platform};

    fn chat(id: &str, user: &str, text: &str, badges: Badges) -> Event {
        return Event::ChatMessage {
            message: ChatMessage {
                id: id.into(),
                platform: Platform::YouTube,
                author: Author {
                    id: user.into(),
                    name: user.into(),
                    avatar_url: None,
                    badges,
                },
                text: text.into(),
                kind: MessageKind::Text,
                published_at_ms: 1,
            },
        };
    }

    #[tokio::test]
    async fn command_attempts_are_recorded_except_unknown_ones() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let ran = Outcome::Run(Run {
            name: "todo".into(),
            action: Builtin::Todo,
            args: String::new(),
            user: "v".into(),
        });
        record(&rt, "Viewer", "!todo", &ran).await;
        record(
            &rt,
            "Viewer",
            "!todo",
            &Outcome::UserCooldown(Duration::from_secs(5)),
        )
        .await;
        record(&rt, "Other", "!nobotcommand", &Outcome::Unknown).await;
        let history = rt.storage.command_history(None, 10).await.unwrap();
        assert_eq!(
            history
                .iter()
                .map(|l| l.outcome.as_str())
                .collect::<Vec<_>>(),
            ["ran", "cooldown"]
        );
        assert_eq!(
            (history[0].user.as_str(), history[0].session),
            ("Viewer", rt.sessions.id().await.unwrap()),
            "filed under the open session"
        );
    }

    #[test]
    fn defaults_match_the_prd() {
        let r = build_router(&HashMap::new(), &[]).unwrap();
        let by_name: HashMap<_, _> = r.defs().map(|d| (d.full_name(), d)).collect();
        assert_eq!(by_name["help"].aliases, ["commands"]);
        assert_eq!(by_name["help"].global_cooldown, Duration::from_secs(300));
        assert_eq!(by_name["task"].user_cooldown, Duration::from_secs(30));
        assert_eq!(by_name["todo"].global_cooldown, Duration::from_secs(15));
        assert_eq!(
            help_text(&r),
            "Commands: !help, !task, !todo, !pomo, !whatsup, !about, !jump, !wave, !dance, !spin, !sleep"
        );
        let add = r.defs().find(|d| d.full_name() == "todo add").unwrap();
        assert_eq!(
            (add.permission, add.user_cooldown, add.global_cooldown),
            (Role::Owner, Duration::ZERO, Duration::ZERO)
        );
        assert_eq!(by_name["notice"].permission, Role::Moderator);
        assert_eq!(by_name["notice clear"].permission, Role::Moderator);
        assert_eq!(
            (
                by_name["jump"].user_cooldown,
                by_name["jump"].global_cooldown,
                by_name["jump"].queue_cap
            ),
            (Duration::from_secs(30), Duration::ZERO, 0)
        );
        assert_eq!(by_name["mascot on"].permission, Role::Moderator);
        assert_eq!(by_name["mascot off"].permission, Role::Moderator);
        for sub in ["start", "pause", "skip"] {
            assert_eq!(by_name[&format!("pomo {sub}")].permission, Role::Owner);
        }
    }

    #[test]
    fn overrides_apply_and_can_disable() {
        let mut o = HashMap::new();
        o.insert(
            "help".to_string(),
            CommandOverride {
                enabled: Some(false),
                ..Default::default()
            },
        );
        o.insert(
            "task".to_string(),
            CommandOverride {
                permission: Some(Role::Member),
                global_cooldown_secs: Some(1),
                aliases: Some(vec!["t".into()]),
                ..Default::default()
            },
        );
        o.insert("bogus".to_string(), CommandOverride::default());
        let r = build_router(&o, &[]).unwrap();
        let names: Vec<_> = r.defs().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "task", "todo", "pomo", "whatsup", "about", "todo", "todo", "notice", "notice",
                "pomo", "pomo", "pomo", "jump", "wave", "dance", "spin", "sleep", "mascot",
                "mascot", "brb", "brb"
            ]
        );
        let task = r.defs().next().unwrap();
        assert_eq!(
            (task.permission, task.global_cooldown, task.aliases.clone()),
            (Role::Member, Duration::from_secs(1), vec!["t".to_string()])
        );
    }

    #[test]
    fn alias_clash_in_config_is_an_error() {
        let mut o = HashMap::new();
        o.insert(
            "task".to_string(),
            CommandOverride {
                aliases: Some(vec!["todo".into()]),
                ..Default::default()
            },
        );
        assert_eq!(
            build_router(&o, &[]).err(),
            Some(RouterError::Duplicate("todo".into()))
        );
    }

    fn custom(name: &str, aliases: &[&str], permission: Role) -> CustomCommand {
        return CustomCommand {
            name: name.into(),
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
            permission,
            user_cooldown_secs: 0,
            global_cooldown_secs: 0,
            actions: vec![CommandAction::Reply { text: "hi".into() }],
        };
    }

    #[test]
    fn custom_commands_join_the_router_with_their_own_permissions() {
        let customs = [
            custom("!brb", &["!Away"], Role::Moderator),
            custom("socials", &[], Role::Everyone),
        ];
        let mut r = build_router(&HashMap::new(), &customs).unwrap();
        let t = Instant::now();
        let Outcome::Run(run) = r.submit("!away", "mod", Role::Moderator, t) else {
            panic!("alias should run")
        };
        assert_eq!(run.action, Builtin::Custom(0));
        assert_eq!(
            r.submit("!brb", "viewer", Role::Everyone, t),
            Outcome::Denied
        );
        let Outcome::Run(run) = r.submit("!socials", "viewer", Role::Everyone, t) else {
            panic!()
        };
        assert_eq!(run.action, Builtin::Custom(1));
        assert!(
            help_text(&r).ends_with("!socials"),
            "open custom commands are listed in !help, restricted ones are not"
        );
        assert!(!help_text(&r).contains("brb"));
    }

    #[test]
    fn a_custom_command_cannot_reuse_a_builtin_name() {
        let err = build_router(&HashMap::new(), &[custom("help", &[], Role::Everyone)]).err();
        assert_eq!(err, Some(RouterError::Duplicate("help".into())));
        let err = build_router(&HashMap::new(), &[custom("a", &["jump"], Role::Everyone)]).err();
        assert_eq!(err, Some(RouterError::Duplicate("jump".into())));
    }

    #[tokio::test]
    async fn effects_for_each_builtin() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let s = rt.storage.clone();
        let session = rt.sessions.id().await.unwrap();
        let run = |action| Run {
            name: "x".into(),
            action,
            args: String::new(),
            user: "u".into(),
        };

        assert_eq!(
            effects(&rt, "Commands: !x", &run(Builtin::Help)).await,
            [Effect::Reply("Commands: !x".into())]
        );
        assert!(effects(&rt, "", &run(Builtin::Task)).await.is_empty());
        let t = s.add_task(session, "a").await.unwrap();
        s.set_active_task(session, Some(t.id)).await.unwrap();
        assert_eq!(
            effects(&rt, "", &run(Builtin::Task)).await,
            [Effect::Event(Event::TaskHighlighted { id: t.id })]
        );
        assert_eq!(
            effects(&rt, "", &run(Builtin::Todo)).await,
            [Effect::Event(Event::TodoExpanded { seconds: 10 })]
        );
        assert_eq!(
            effects(&rt, "", &run(Builtin::Pomo)).await,
            [Effect::Event(Event::PomodoroHighlighted)]
        );
        let start = effects(&rt, "", &run(Builtin::PomoStart)).await;
        assert!(matches!(
            start.as_slice(),
            [Effect::Event(Event::PomodoroChanged { .. })]
        ));
        assert_eq!(
            rt.pomodoro.state().status,
            kyoshi_core::PomodoroStatus::Running
        );
        let skip = effects(&rt, "", &run(Builtin::PomoSkip)).await;
        assert!(matches!(
            skip.as_slice(),
            [_, Effect::Event(Event::PomodoroPhaseChanged { .. })]
        ));
        effects(&rt, "", &run(Builtin::PomoPause)).await;
        assert_eq!(
            rt.pomodoro.state().status,
            kyoshi_core::PomodoroStatus::Paused
        );

        let mut add = run(Builtin::TodoAdd);
        add.args = "  ship it ".into();
        let ev = effects(&rt, "", &add).await;
        assert!(matches!(ev[0], Effect::Event(Event::TaskAdded { .. })));
        assert_eq!(
            s.todo(session).await.unwrap().tasks.last().unwrap().title,
            "ship it"
        );
        add.args = "  ".into();
        assert!(effects(&rt, "", &add).await.is_empty());
        let ev = effects(&rt, "", &run(Builtin::TodoDone)).await;
        assert!(matches!(ev[0], Effect::Event(Event::TaskDone { .. })));

        let mut notice = run(Builtin::Notice);
        notice.args = "Back in 5".into();
        let ev = effects(&rt, "", &notice).await;
        let Effect::Event(Event::NoticeAdded { notice: n }) = &ev[0] else {
            panic!()
        };
        assert!(n.expires_at_ms.is_some() && n.mode == kyoshi_core::NoticeMode::Scroll);
        let forever = Runtime::new(
            Config {
                notices: crate::config::NoticesConfig {
                    default_secs: 0,
                    ..Default::default()
                },
                ..Config::default()
            },
            s.clone(),
        );
        let Effect::Event(Event::NoticeAdded { notice: n }) =
            &effects(&forever, "", &notice).await[0]
        else {
            panic!()
        };
        assert!(n.expires_at_ms.is_none());
        notice.args = " ".into();
        assert!(effects(&rt, "", &notice).await.is_empty());
        let ev = effects(&rt, "", &run(Builtin::NoticeClear)).await;
        assert_eq!(ev.len(), 2);
    }

    #[tokio::test]
    async fn editing_commands_rebuilds_the_running_router() {
        use crate::command_store::Edit;
        use kyoshi_core::CommandPatch;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        // No mascot gap, so a command that runs shows up as a play straight away.
        let config = Config {
            mascot: crate::config::MascotConfig {
                gap_secs: 0.0,
                ..Default::default()
            },
            ..Config::default()
        };
        let rt = Runtime::new(config, Storage::open_memory().await.unwrap());
        rt.commands.attach_file(path);
        spawn(&rt).unwrap();
        let mut sub = rt.bus.subscribe();
        let none = Badges::default();
        let plays = |sub: &mut tokio::sync::broadcast::Receiver<Event>| {
            let mut n = 0;
            while let Ok(e) = sub.try_recv() {
                if matches!(e, Event::MascotPlay { .. }) {
                    n += 1;
                }
            }

            return n;
        };

        rt.bus.publish(chat("1", "ada", "!jump", none));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(plays(&mut sub), 1, "enabled by default");

        let off = CommandPatch {
            enabled: Some(false),
            ..Default::default()
        };
        rt.commands
            .edit(Edit::Update {
                name: "jump".into(),
                patch: off,
            })
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        rt.bus.publish(chat("2", "bob", "!jump", none));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(plays(&mut sub), 0, "disabled commands no longer run");

        let on = CommandPatch {
            enabled: Some(true),
            ..Default::default()
        };
        rt.commands
            .edit(Edit::Update {
                name: "jump".into(),
                patch: on,
            })
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        rt.bus.publish(chat("3", "cy", "!jump", none));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(plays(&mut sub), 1, "and run again once re-enabled");
        rt.shutdown.cancel();
    }

    #[tokio::test]
    async fn mascot_commands_share_one_queue_and_the_kill_switch_blocks_chat() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let run = |action| Run {
            name: "x".into(),
            action,
            args: String::new(),
            user: "u".into(),
        };
        let jump = effects(&rt, "", &run(Builtin::Mascot(MascotAction::Jump))).await;
        assert!(matches!(
            jump.as_slice(),
            [
                Effect::Event(Event::MascotPlay {
                    action: MascotAction::Jump
                }),
                Effect::Event(Event::MascotTelemetry { .. })
            ]
        ));
        let wave = effects(&rt, "", &run(Builtin::Mascot(MascotAction::Wave))).await;
        assert!(wave.is_empty(), "inside the shared gap, so queued");

        let off = effects(&rt, "", &run(Builtin::MascotOff)).await;
        assert_eq!(
            off,
            [Effect::Event(Event::MascotEnabledChanged {
                enabled: false
            })]
        );
        assert!(
            effects(&rt, "", &run(Builtin::Mascot(MascotAction::Spin)))
                .await
                .is_empty()
        );
        let on = effects(&rt, "", &run(Builtin::MascotOn)).await;
        assert_eq!(
            on,
            [Effect::Event(Event::MascotEnabledChanged { enabled: true })]
        );
    }

    #[tokio::test]
    async fn service_runs_commands_from_the_bus_and_respects_cooldowns() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let session = rt.sessions.id().await.unwrap();
        rt.storage
            .set_active_task(
                session,
                Some(rt.storage.add_task(session, "a").await.unwrap().id),
            )
            .await
            .unwrap();
        spawn(&rt).unwrap();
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
