//! `kyoshid ctl ...`: drives a running daemon over its socket. Mainly a dev and debugging tool.

use crate::config::Config;
use kyoshi_core::{
    AuthAccount, LogLevel, LogQuery, Secret, SecretKind, SettingKind, SettingValue, CommandAction, CommandPatch, CustomCommandSpec, Client, ClientError, Command, MascotAction, MessageKind, ObsAction, ModerationAction, NoticeId, NoticeMode, PomodoroAction, Role,
    ServerMessage, StateSnapshot, TaskId,
};

const USAGE: &str = "usage: kyoshid ctl <command>
  status                          print the current state as JSON
  watch                           stream events as JSON lines
  say <name> <role> <text...>     inject a chat message (role: everyone|member|moderator|owner)
  superchat <name> <usd> <tier 1-7> [text...]
  member <name> [level]           new member announcement
  milestone <name> <months> [text...]
  gift <name> <count>             membership gift announcement
  notice add <scroll|static> <secs|0> <text...>   0 seconds means no expiry
  notice rm <id>
  notice clear
  pomo <start|pause|skip|reset>
  health check                    run the readiness checks (results: `status`, health)
  session                         the open session
  session start | end             go live now, or end the live stream
  session title|topic <text...>   name the open session or say what it is about
  session carry                   copy the last session's unfinished tasks and lasting notices
  session rm <id>                 delete an ended session and everything in it
  logs sessions|transcript [words...]|summaries|commands|daemon [level]   what kyoshid has recorded, as JSON
  settings                        every setting, its value and whether it needs a restart
  set <key> <value...>            change a setting (keys as shown by `settings`)
  reset <key>                     back to the default
  secret set <google|obs>         store a secret; reads the value from stdin so it stays out of shell history
  secret clear <google|obs>
  signin <streamer|bot>           opens the browser to sign in to Google
  signout <streamer|bot>
  auth                            who is signed in
  connect | disconnect            start or stop reading YouTube chat
  restart                         restart kyoshid
  stop                            shut kyoshid down
  cmd list
  cmd set <name> [on|off] [perm=<role>] [user=<secs>] [global=<secs>] [aliases=a,b]
  cmd add <name> <role> <reply text...>   a custom command that replies in chat
  cmd rm <name>                           deletes a custom command
  obs scene <name>
  obs source <scene> <source> [on|off]   no on/off toggles
  obs filter <source> <filter> [on|off]
  mascot <jump|wave|dance|spin|sleep|on|off>   play an action, or flip the kill switch
  todo list
  todo add <text...>
  todo done [id]                  completes the active task when no id is given
  todo rm <id>
  todo active <id|none>
  chat <hide|unhide|highlight|unhighlight|pin|unpin> <message-id>
  filter [words...]               replaces the word filter (no words clears it)";

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(2);
}

fn on_off(s: Option<&str>) -> Option<bool> {
    return match s {
        None => None,
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(_) => fail("expected on or off"),
    };
}

fn parse_id(s: Option<&String>) -> TaskId {
    return match s.and_then(|s| s.parse::<u64>().ok()) {
        Some(id) => TaskId(id),
        None => fail("expected a numeric task id"),
    };
}

fn parse_role(s: &str) -> Role {
    return match s {
        "everyone" => Role::Everyone,
        "member" => Role::Member,
        "moderator" => Role::Moderator,
        "owner" => Role::Owner,
        _ => fail("role must be everyone, member, moderator or owner"),
    };
}

fn snapshot(client: &mut Client) -> Result<StateSnapshot, ClientError> {
    loop {
        if let ServerMessage::Snapshot { snapshot } = client.next_message()? {
            return Ok(snapshot);
        }
    }
}

fn run(config: &Config, args: &[String]) -> Result<(), ClientError> {
    let mut client = Client::connect(&config.socket_path)?;
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["logs", what, rest @ ..] => {
            let query = match *what {
                "sessions" => LogQuery::Sessions,
                "transcript" => LogQuery::Transcript { session: None, search: (!rest.is_empty()).then(|| rest.join(" ")), limit: 200, before: None },
                "summaries" => LogQuery::Summaries { session: None },
                "commands" => LogQuery::CommandHistory { session: None, limit: 200 },
                "daemon" => {
                    let min_level = match rest.first().copied() {
                        Some("error") => LogLevel::Error,
                        Some("warn") => LogLevel::Warn,
                        Some("debug") => LogLevel::Debug,
                        _ => LogLevel::Info,
                    };
                    LogQuery::DaemonLog { from_ms: None, to_ms: None, min_level, limit: 200 }
                }
                _ => fail(USAGE),
            };
            println!("{}", serde_json::to_string_pretty(&client.ask(query)?)?);
        }
        ["session"] => println!("{}", serde_json::to_string_pretty(&snapshot(&mut client)?.session.info)?),
        ["session", "start"] => client.call(Command::StartSession)?,
        ["session", "end"] => client.call(Command::EndSession)?,
        ["session", "carry"] => client.call(Command::CarryOver)?,
        ["session", "title", text @ ..] => client.call(Command::UpdateSession { title: Some(text.join(" ")), topic: None })?,
        ["session", "topic", text @ ..] => client.call(Command::UpdateSession { title: None, topic: Some(text.join(" ")) })?,
        ["session", "rm", id] => {
            let id = id.trim_start_matches('#').parse().unwrap_or_else(|_| fail("session id must be a number"));
            client.call(Command::DeleteSession { id: kyoshi_core::SessionId(id) })?;
        }
        ["status"] => println!("{}", serde_json::to_string_pretty(&snapshot(&mut client)?)?),
        ["watch"] => loop {
            let msg = client.next_message()?;
            println!("{}", serde_json::to_string(&msg)?);
        },
        ["say", name, role, text @ ..] if !text.is_empty() => {
            let (name, role, text) = ((*name).into(), parse_role(role), text.join(" "));
            client.call(Command::SimulateChat { name, role, text, kind: MessageKind::Text })?;
        }
        ["superchat", name, usd, tier, text @ ..] => {
            let amount: f64 = usd.parse().unwrap_or_else(|_| fail("usd must be a number"));
            let kind = MessageKind::SuperChat {
                amount_micros: (amount * 1_000_000.0) as u64,
                currency: "USD".into(),
                amount_display: format!("${amount:.2}"),
                tier: tier.parse().unwrap_or_else(|_| fail("tier must be 1-7")),
            };
            client.call(Command::SimulateChat { name: (*name).into(), role: Role::Everyone, text: text.join(" "), kind })?;
        }
        ["member", name, level @ ..] => {
            let kind = MessageKind::NewMember { level: level.first().map(|l| l.to_string()) };
            client.call(Command::SimulateChat { name: (*name).into(), role: Role::Member, text: String::new(), kind })?;
        }
        ["milestone", name, months, text @ ..] => {
            let kind = MessageKind::MemberMilestone {
                level: None,
                months: months.parse().unwrap_or_else(|_| fail("months must be a number")),
            };
            client.call(Command::SimulateChat { name: (*name).into(), role: Role::Member, text: text.join(" "), kind })?;
        }
        ["gift", name, count] => {
            let kind = MessageKind::MembershipGift { count: count.parse().unwrap_or_else(|_| fail("count must be a number")) };
            client.call(Command::SimulateChat { name: (*name).into(), role: Role::Everyone, text: String::new(), kind })?;
        }
        ["notice", "add", mode, secs, text @ ..] if !text.is_empty() => {
            let mode = match *mode {
                "scroll" => NoticeMode::Scroll,
                "static" => NoticeMode::Static,
                _ => fail("mode must be scroll or static"),
            };
            let secs: u64 = secs.parse().unwrap_or_else(|_| fail("secs must be a number"));
            client.call(Command::AddNotice { text: text.join(" "), mode, duration_secs: (secs > 0).then_some(secs) })?;
        }
        ["notice", "rm", id] => {
            let id: u64 = id.parse().unwrap_or_else(|_| fail("expected a numeric notice id"));
            client.call(Command::RemoveNotice { id: NoticeId(id) })?;
        }
        ["notice", "clear"] => client.call(Command::ClearNotices)?,
        ["mascot", what] => {
            let command = match *what {
                "on" => Command::SetMascotEnabled { enabled: true },
                "off" => Command::SetMascotEnabled { enabled: false },
                "jump" => Command::PlayMascot { action: MascotAction::Jump },
                "wave" => Command::PlayMascot { action: MascotAction::Wave },
                "dance" => Command::PlayMascot { action: MascotAction::Dance },
                "spin" => Command::PlayMascot { action: MascotAction::Spin },
                "sleep" => Command::PlayMascot { action: MascotAction::Sleep },
                _ => fail(USAGE),
            };
            client.call(command)?;
        }
        ["obs", "scene", name @ ..] if !name.is_empty() => {
            client.call(Command::Obs { action: ObsAction::SwitchScene { scene: name.join(" ") } })?;
        }
        ["obs", "source", scene, source, rest @ ..] => {
            let visible = on_off(rest.first().copied());
            client.call(Command::Obs { action: ObsAction::SetSourceVisible { scene: (*scene).into(), source: (*source).into(), visible } })?;
        }
        ["obs", "filter", source, filter, rest @ ..] => {
            let enabled = on_off(rest.first().copied());
            client.call(Command::Obs { action: ObsAction::SetFilterEnabled { source: (*source).into(), filter: (*filter).into(), enabled } })?;
        }
        ["settings"] => {
            for i in snapshot(&mut client)?.settings {
                let restart = if i.apply == kyoshi_core::SettingApply::Restart { "  [needs restart]" } else { "" };
                let changed = if i.customised { "*" } else { " " };
                let editable = if i.editable { "" } else { "  [read-only]" };
                println!("{changed} {:<32} {}{restart}{editable}", i.key, i.value.display());
            }
        }
        ["set", key, rest @ ..] if !rest.is_empty() => {
            let text = rest.join(" ");
            let info = snapshot(&mut client)?.settings.into_iter().find(|i| i.key == *key).unwrap_or_else(|| fail("no such setting; see `settings`"));
            let value = match &info.kind {
                SettingKind::Bool => SettingValue::Bool(match text.as_str() {
                    "true" | "on" | "yes" => true,
                    "false" | "off" | "no" => false,
                    _ => fail("use true or false"),
                }),
                SettingKind::Int { .. } => SettingValue::Int(text.parse().unwrap_or_else(|_| fail("expected a whole number"))),
                SettingKind::Float { .. } => SettingValue::Float(text.parse().unwrap_or_else(|_| fail("expected a number"))),
                SettingKind::Text | SettingKind::Choice { .. } => SettingValue::Text(text),
            };
            client.call(Command::SetSetting { key: (*key).into(), value })?;
        }
        ["reset", key] => client.call(Command::ResetSetting { key: (*key).into() })?,
        ["secret", verb @ ("set" | "clear"), which] => {
            let kind = match *which {
                "google" => SecretKind::GoogleClientSecret,
                "obs" => SecretKind::ObsPassword,
                "deepseek" => SecretKind::DeepseekKey,
                _ => fail(USAGE),
            };
            if *verb == "clear" {
                client.call(Command::ClearSecret { kind })?;
            } else {
                let mut value = String::new();
                std::io::stdin().read_line(&mut value).unwrap_or_else(|_| fail("could not read stdin"));
                client.call(Command::SetSecret { kind, value: Secret::new(value.trim()) })?;
            }
        }
        [verb @ ("signin" | "signout"), who] => {
            let account = match *who {
                "streamer" => AuthAccount::Streamer,
                "bot" => AuthAccount::Bot,
                _ => fail(USAGE),
            };
            client.call(if *verb == "signin" { Command::SignIn { account } } else { Command::SignOut { account } })?;
        }
        ["auth"] => {
            let s = snapshot(&mut client)?;
            println!("streamer: {:?} {}", s.auth.streamer.status, s.auth.streamer.channel.unwrap_or_default());
            println!("bot:      {:?} {}", s.auth.bot.status, s.auth.bot.channel.unwrap_or_default());
            println!("google client secret stored: {}", s.secrets.google_client_secret);
            println!("obs password stored:         {}", s.secrets.obs_password);
            println!("deepseek key stored:         {}", s.secrets.deepseek_key);
            println!("youtube: {:?} {}", s.youtube.status, s.youtube.detail.unwrap_or_default());
        }
        ["connect"] => client.call(Command::ConnectYoutube)?,
        ["disconnect"] => client.call(Command::DisconnectYoutube)?,
        ["voice", "pause"] => client.call(Command::SetVoicePaused { paused: true })?,
        ["health", "check"] => client.call(Command::CheckHealth)?,
        ["voice", "toggle"] => client.call(Command::ToggleVoicePaused)?,
        ["voice", "wipe"] => client.call(Command::WipeVoiceLog { session: None })?,
        ["voice", "resume"] => client.call(Command::SetVoicePaused { paused: false })?,
        ["stop"] => client.call(Command::StopDaemon)?,
        ["restart"] => client.call(Command::RestartDaemon)?,
        ["cmd", "list"] => {
            for c in snapshot(&mut client)?.commands {
                let mark = if c.enabled { "x" } else { " " };
                let kind = if c.builtin { "" } else { "  (custom)" };
                let aliases = if c.aliases.is_empty() { String::new() } else { format!("  aliases: {}", c.aliases.join(", ")) };
                println!("[{mark}] !{:<14} {:<10?} user {:>3}s  global {:>3}s{aliases}{kind}", c.name, c.permission, c.user_cooldown_secs, c.global_cooldown_secs);
            }
        }
        ["cmd", "set", rest @ ..] if !rest.is_empty() => {
            let is_setting = |t: &&str| matches!(*t, "on" | "off") || t.contains('=');
            let name = rest.iter().take_while(|t| !is_setting(t)).copied().collect::<Vec<_>>().join(" ");
            let mut patch = CommandPatch::default();
            for t in rest.iter().skip_while(|t| !is_setting(t)) {
                match t.split_once('=') {
                    None => patch.enabled = Some(*t == "on"),
                    Some(("perm", v)) => patch.permission = Some(parse_role(v)),
                    Some(("user", v)) => patch.user_cooldown_secs = Some(v.parse().unwrap_or_else(|_| fail("user= needs seconds"))),
                    Some(("global", v)) => patch.global_cooldown_secs = Some(v.parse().unwrap_or_else(|_| fail("global= needs seconds"))),
                    Some(("aliases", v)) => patch.aliases = Some(v.split(',').filter(|a| !a.is_empty()).map(str::to_string).collect()),
                    Some(_) => fail(USAGE),
                }
            }
            if name.is_empty() {
                fail(USAGE);
            }
            client.call(Command::UpdateCommand { name, patch })?;
        }
        ["cmd", "add", name, role, text @ ..] if !text.is_empty() => {
            let spec = CustomCommandSpec {
                name: (*name).into(),
                aliases: vec![],
                permission: parse_role(role),
                user_cooldown_secs: 0,
                global_cooldown_secs: 0,
                actions: vec![CommandAction::Reply { text: text.join(" ") }],
            };
            client.call(Command::AddCustomCommand { spec })?;
        }
        ["cmd", "rm", name] => client.call(Command::DeleteCustomCommand { name: (*name).into() })?,
        ["pomo", action] => {
            let action = match *action {
                "start" => PomodoroAction::Start,
                "pause" => PomodoroAction::Pause,
                "skip" => PomodoroAction::Skip,
                "reset" => PomodoroAction::Reset,
                _ => fail(USAGE),
            };
            client.call(Command::Pomodoro { action })?;
        }
        ["todo", "list"] => {
            let todo = snapshot(&mut client)?.session.todo;
            for t in &todo.tasks {
                let mark = if t.done { "x" } else if todo.active == Some(t.id) { ">" } else { " " };
                println!("[{mark}] {:>3}  {}", t.id.0, t.title);
            }
        }
        ["todo", "add", text @ ..] if !text.is_empty() => client.call(Command::AddTask { title: text.join(" ") })?,
        ["todo", "done"] => {
            let Some(id) = snapshot(&mut client)?.session.todo.active else { fail("no active task") };
            client.call(Command::CompleteTask { id })?;
        }
        ["todo", "done", id] => client.call(Command::CompleteTask { id: parse_id(Some(&id.to_string())) })?,
        ["todo", "rm", id] => client.call(Command::RemoveTask { id: parse_id(Some(&id.to_string())) })?,
        ["todo", "active", "none"] => client.call(Command::SetActiveTask { id: None })?,
        ["todo", "active", id] => client.call(Command::SetActiveTask { id: Some(parse_id(Some(&id.to_string()))) })?,
        ["chat", action, id] => {
            let action = match *action {
                "hide" => ModerationAction::Hide,
                "unhide" => ModerationAction::Unhide,
                "highlight" => ModerationAction::Highlight,
                "unhighlight" => ModerationAction::Unhighlight,
                "pin" => ModerationAction::Pin,
                "unpin" => ModerationAction::Unpin,
                _ => fail(USAGE),
            };
            client.call(Command::Moderate { message_id: (*id).into(), action })?;
        }
        ["filter", words @ ..] => {
            client.call(Command::SetWordFilter { words: words.iter().map(|w| w.to_string()).collect() })?;
        }
        _ => fail(USAGE),
    }
    return Ok(());
}

pub fn main(config: &Config, args: &[String]) {
    if let Err(e) = run(config, args) {
        match e {
            ClientError::Io(ref io) if io.kind() == std::io::ErrorKind::NotFound || io.kind() == std::io::ErrorKind::ConnectionRefused => {
                eprintln!("kyoshid is not running (socket {})", config.socket_path.display());
            }
            other => eprintln!("error: {other}"),
        }
        std::process::exit(1);
    }
}
