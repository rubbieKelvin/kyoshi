use kyoshi_core::Role;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDef<A> {
    pub name: String,
    /// First argument that selects this entry, e.g. `add` in `!todo add`.
    pub sub: Option<String>,
    pub aliases: Vec<String>,
    pub permission: Role,
    pub user_cooldown: Duration,
    pub global_cooldown: Duration,
    /// How many invocations may wait out the global cooldown; 0 rejects them instead.
    pub queue_cap: usize,
    pub action: A,
}

impl<A> CommandDef<A> {
    pub fn full_name(&self) -> String {
        return match &self.sub {
            Some(sub) => format!("{} {sub}", self.name),
            None => self.name.clone(),
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run<A> {
    pub name: String,
    pub action: A,
    pub args: String,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome<A> {
    Run(Run<A>),
    Queued { position: usize },
    Unknown,
    Denied,
    UserCooldown(Duration),
    GlobalCooldown(Duration),
    QueueFull,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RouterError {
    #[error("command name or alias `{0}` is used twice")]
    Duplicate(String),
}

struct Slot<A> {
    def: CommandDef<A>,
    last_global: Option<Instant>,
    last_user: HashMap<String, Instant>,
    queue: VecDeque<Run<A>>,
}

impl<A> Slot<A> {
    fn global_wait(&self, now: Instant) -> Duration {
        let Some(last) = self.last_global else {
            return Duration::ZERO;
        };

        return (last + self.def.global_cooldown).saturating_duration_since(now);
    }
}

/// Parses `!command args`, then checks permission and cooldowns. Pure: time is passed in.
pub struct Router<A> {
    slots: Vec<Slot<A>>,
    names: HashMap<(String, Option<String>), usize>,
}

/// Splits `!Name rest of line` into a lowercase name and trimmed args.
pub fn parse(text: &str) -> Option<(String, &str)> {
    let rest = text.trim().strip_prefix('!')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    if name.is_empty() {
        return None;
    }

    return Some((name.to_lowercase(), args.trim()));
}

impl<A: Clone> Router<A> {
    pub fn new(defs: Vec<CommandDef<A>>) -> Result<Self, RouterError> {
        let mut names = HashMap::new();
        let mut slots = Vec::with_capacity(defs.len());
        for (i, mut def) in defs.into_iter().enumerate() {
            def.name = def.name.to_lowercase();
            def.sub = def.sub.map(|s| s.to_lowercase());
            def.aliases = def.aliases.iter().map(|a| a.to_lowercase()).collect();
            for n in std::iter::once(&def.name).chain(def.aliases.iter()) {
                if names.insert((n.clone(), def.sub.clone()), i).is_some() {
                    let shown = if def.sub.is_some() {
                        format!("{n} {}", def.sub.clone().unwrap_or_default())
                    } else {
                        n.clone()
                    };
                    return Err(RouterError::Duplicate(shown));
                }
            }

            slots.push(Slot {
                def,
                last_global: None,
                last_user: HashMap::new(),
                queue: VecDeque::new(),
            });
        }

        return Ok(Self { slots, names });
    }

    pub fn defs(&self) -> impl Iterator<Item = &CommandDef<A>> {
        return self.slots.iter().map(|s| &s.def);
    }

    pub fn submit(&mut self, text: &str, user: &str, role: Role, now: Instant) -> Outcome<A> {
        let Some((name, args)) = parse(text) else {
            return Outcome::Unknown;
        };

        let (first, rest) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
        let (i, args) = match self.names.get(&(name.clone(), Some(first.to_lowercase()))) {
            Some(&i) if !first.is_empty() => (i, rest.trim()),
            _ => match self.names.get(&(name, None)) {
                Some(&i) => (i, args),
                None => return Outcome::Unknown,
            },
        };

        let slot = &mut self.slots[i];
        if role < slot.def.permission {
            return Outcome::Denied;
        }

        if let Some(last) = slot.last_user.get(user) {
            let wait = (*last + slot.def.user_cooldown).saturating_duration_since(now);
            if !wait.is_zero() {
                return Outcome::UserCooldown(wait);
            }
        }

        let run = Run {
            name: slot.def.full_name(),
            action: slot.def.action.clone(),
            args: args.to_string(),
            user: user.to_string(),
        };
        let wait = slot.global_wait(now);
        if wait.is_zero() && slot.queue.is_empty() {
            slot.last_global = Some(now);
            slot.last_user.insert(user.to_string(), now);
            return Outcome::Run(run);
        }

        if slot.def.queue_cap == 0 {
            return Outcome::GlobalCooldown(wait);
        }

        if slot.queue.len() >= slot.def.queue_cap {
            return Outcome::QueueFull;
        }

        slot.queue.push_back(run);
        slot.last_user.insert(user.to_string(), now);
        return Outcome::Queued {
            position: slot.queue.len(),
        };
    }

    /// Releases at most one queued invocation per command whose global cooldown has passed.
    pub fn poll(&mut self, now: Instant) -> Vec<Run<A>> {
        let mut ready = Vec::new();
        for slot in &mut self.slots {
            let cd = slot.def.user_cooldown;
            slot.last_user
                .retain(|_, t| now.saturating_duration_since(*t) < cd);
            if !slot.queue.is_empty() && slot.global_wait(now).is_zero() {
                slot.last_global = Some(now);
                ready.extend(slot.queue.pop_front());
            }
        }

        return ready;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    fn def(name: &str, perm: Role, user: u64, global: u64, cap: usize) -> CommandDef<&'static str> {
        return CommandDef {
            name: name.into(),
            sub: None,
            aliases: vec![],
            permission: perm,
            user_cooldown: S * user as u32,
            global_cooldown: S * global as u32,
            queue_cap: cap,
            action: "act",
        };
    }

    fn router(defs: Vec<CommandDef<&'static str>>) -> Router<&'static str> {
        return Router::new(defs).unwrap();
    }

    #[test]
    fn parses_name_and_args() {
        assert_eq!(
            parse("  !Todo add buy milk "),
            Some(("todo".into(), "add buy milk"))
        );
        assert_eq!(parse("!help"), Some(("help".into(), "")));
        assert_eq!(parse("hello !help"), None);
        assert_eq!(parse("!"), None);
        assert_eq!(parse("! help"), None);
    }

    #[test]
    fn unknown_names_and_aliases() {
        let mut d = def("help", Role::Everyone, 0, 0, 0);
        d.aliases = vec!["Commands".into()];
        let mut r = router(vec![d]);
        let t = Instant::now();
        assert_eq!(r.submit("!nope", "u", Role::Everyone, t), Outcome::Unknown);
        assert_eq!(r.submit("chat", "u", Role::Everyone, t), Outcome::Unknown);
        let Outcome::Run(run) = r.submit("!COMMANDS", "u", Role::Everyone, t) else {
            panic!("alias should run");
        };

        assert_eq!(run.name, "help");
    }

    #[test]
    fn duplicate_names_are_rejected() {
        let mut b = def("b", Role::Everyone, 0, 0, 0);
        b.aliases = vec!["A".into()];
        assert_eq!(
            Router::new(vec![def("a", Role::Everyone, 0, 0, 0), b]).err(),
            Some(RouterError::Duplicate("a".into()))
        );
    }

    #[test]
    fn permission_levels_are_minimums() {
        let mut r = router(vec![def("mod", Role::Moderator, 0, 0, 0)]);
        let t = Instant::now();
        assert_eq!(r.submit("!mod", "u", Role::Member, t), Outcome::Denied);
        assert!(matches!(
            r.submit("!mod", "u", Role::Moderator, t),
            Outcome::Run(_)
        ));
        assert!(matches!(
            r.submit("!mod", "u", Role::Owner, t),
            Outcome::Run(_)
        ));
    }

    #[test]
    fn denied_attempts_do_not_start_cooldowns() {
        let mut r = router(vec![def("mod", Role::Moderator, 30, 30, 0)]);
        let t = Instant::now();
        assert_eq!(r.submit("!mod", "u", Role::Everyone, t), Outcome::Denied);
        assert!(matches!(
            r.submit("!mod", "u", Role::Moderator, t),
            Outcome::Run(_)
        ));
    }

    #[test]
    fn per_user_cooldown_is_independent_per_user() {
        let mut r = router(vec![def("c", Role::Everyone, 30, 0, 0)]);
        let t = Instant::now();
        assert!(matches!(
            r.submit("!c", "a", Role::Everyone, t),
            Outcome::Run(_)
        ));
        assert_eq!(
            r.submit("!c", "a", Role::Everyone, t + 10 * S),
            Outcome::UserCooldown(20 * S)
        );
        assert!(matches!(
            r.submit("!c", "b", Role::Everyone, t + 10 * S),
            Outcome::Run(_)
        ));
        assert!(matches!(
            r.submit("!c", "a", Role::Everyone, t + 30 * S),
            Outcome::Run(_)
        ));
    }

    #[test]
    fn global_cooldown_rejects_without_a_queue() {
        let mut r = router(vec![def("c", Role::Everyone, 0, 10, 0)]);
        let t = Instant::now();
        assert!(matches!(
            r.submit("!c", "a", Role::Everyone, t),
            Outcome::Run(_)
        ));
        assert_eq!(
            r.submit("!c", "b", Role::Everyone, t + 4 * S),
            Outcome::GlobalCooldown(6 * S)
        );
        assert!(matches!(
            r.submit("!c", "b", Role::Everyone, t + 10 * S),
            Outcome::Run(_)
        ));
    }

    #[test]
    fn queue_holds_up_to_cap_then_drains_in_order() {
        let mut r = router(vec![def("jump", Role::Everyone, 0, 3, 2)]);
        let t = Instant::now();
        assert!(matches!(
            r.submit("!jump", "a", Role::Everyone, t),
            Outcome::Run(_)
        ));
        assert_eq!(
            r.submit("!jump", "b", Role::Everyone, t),
            Outcome::Queued { position: 1 }
        );
        assert_eq!(
            r.submit("!jump", "c", Role::Everyone, t),
            Outcome::Queued { position: 2 }
        );
        assert_eq!(
            r.submit("!jump", "d", Role::Everyone, t),
            Outcome::QueueFull
        );

        assert!(r.poll(t + 2 * S).is_empty());
        assert_eq!(
            r.poll(t + 3 * S)
                .iter()
                .map(|x| x.user.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        assert!(r.poll(t + 4 * S).is_empty());
        assert_eq!(
            r.poll(t + 6 * S)
                .iter()
                .map(|x| x.user.as_str())
                .collect::<Vec<_>>(),
            ["c"]
        );
        assert!(r.poll(t + 9 * S).is_empty());
    }

    #[test]
    fn new_submissions_queue_behind_waiting_ones() {
        let mut r = router(vec![def("jump", Role::Everyone, 0, 3, 3)]);
        let t = Instant::now();
        r.submit("!jump", "a", Role::Everyone, t);
        r.submit("!jump", "b", Role::Everyone, t);
        // Cooldown has passed but b is still waiting: c must not jump ahead.
        assert_eq!(
            r.submit("!jump", "c", Role::Everyone, t + 3 * S),
            Outcome::Queued { position: 2 }
        );
    }

    #[test]
    fn user_cooldown_applies_to_queued_submissions() {
        let mut r = router(vec![def("jump", Role::Everyone, 30, 3, 5)]);
        let t = Instant::now();
        r.submit("!jump", "a", Role::Everyone, t);
        assert_eq!(
            r.submit("!jump", "b", Role::Everyone, t),
            Outcome::Queued { position: 1 }
        );
        assert_eq!(
            r.submit("!jump", "b", Role::Everyone, t + S),
            Outcome::UserCooldown(29 * S)
        );
    }

    #[test]
    fn subcommands_have_their_own_permission_and_fall_back_to_the_base_command() {
        let mut add = def("todo", Role::Owner, 0, 0, 0);
        add.sub = Some("add".into());
        let mut r = router(vec![def("todo", Role::Everyone, 30, 0, 0), add]);
        let t = Instant::now();

        let Outcome::Run(run) = r.submit("!todo Add buy milk", "boss", Role::Owner, t) else {
            panic!()
        };
        assert_eq!(
            (run.name.as_str(), run.args.as_str()),
            ("todo add", "buy milk")
        );
        // Not the owner: denied, and must not fall back to the open `!todo`.
        assert_eq!(
            r.submit("!todo add x", "viewer", Role::Everyone, t),
            Outcome::Denied
        );
        let Outcome::Run(run) = r.submit("!todo", "viewer", Role::Everyone, t) else {
            panic!()
        };
        assert_eq!(run.name, "todo");
        // Unknown first word falls back to the base command with args intact.
        let Outcome::Run(run) = r.submit("!todo whatever", "other", Role::Everyone, t) else {
            panic!()
        };
        assert_eq!((run.name.as_str(), run.args.as_str()), ("todo", "whatever"));
    }

    #[test]
    fn args_are_passed_through() {
        let mut r = router(vec![def("todo", Role::Everyone, 0, 0, 0)]);
        let Outcome::Run(run) = r.submit("!todo add buy milk", "u", Role::Everyone, Instant::now())
        else {
            panic!()
        };

        assert_eq!(run.args, "add buy milk");
    }
}
