//! `kyoshid ctl ...`: drives a running daemon over its socket. Mainly a dev and debugging tool.

use crate::config::Config;
use clap::{Subcommand, ValueEnum};
use kyoshi_core::{
    AuthAccount, Client, ClientError, Command, CommandAction, CommandPatch, CustomCommandSpec,
    LogLevel, LogQuery, MascotAction, MessageKind, ModerationAction, NoticeId, NoticeMode,
    ObsAction, PomodoroAction, Role, Secret, SecretKind, ServerMessage, SettingKind, SettingValue,
    StateSnapshot, TaskId,
};

#[derive(Subcommand)]
pub enum CtlCommand {
    /// Print the current state as JSON.
    Status,
    /// Stream events as JSON lines.
    Watch,
    /// Inject a chat message.
    Say {
        name: String,
        #[arg(value_enum)]
        role: RoleArg,
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Inject a Super Chat event.
    Superchat {
        name: String,
        usd: f64,
        #[arg(value_parser = clap::value_parser!(u32).range(1..=7))]
        tier: u32,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Inject a new member announcement.
    Member {
        name: String,
        level: Option<String>,
    },
    /// Inject a member milestone announcement.
    Milestone {
        name: String,
        months: u32,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Inject a membership gift announcement.
    Gift { name: String, count: u32 },
    /// Manage ticker notices.
    Notice {
        #[command(subcommand)]
        command: NoticeCommand,
    },
    /// Control the Pomodoro timer.
    Pomo {
        #[arg(value_enum)]
        action: PomoArg,
    },
    /// Run readiness checks.
    Health {
        #[command(subcommand)]
        command: HealthCommand,
    },
    /// Inspect or manage the current stream session.
    Session {
        #[command(subcommand)]
        command: Option<SessionCommand>,
    },
    /// Query recorded daemon data as JSON.
    Logs {
        #[command(subcommand)]
        command: LogsCommand,
    },
    /// List every setting, its value and whether it needs a restart.
    Settings,
    /// Change a setting.
    Set {
        key: String,
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        value: Vec<String>,
    },
    /// Reset a setting to its default.
    Reset { key: String },
    /// Store or clear a secret (reads value from stdin when setting).
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
    /// Open the browser to sign in to Google.
    Signin {
        #[arg(value_enum)]
        who: AccountArg,
    },
    /// Sign out of a Google account.
    Signout {
        #[arg(value_enum)]
        who: AccountArg,
    },
    /// Show who is signed in and YouTube connection status.
    Auth,
    /// Start reading YouTube chat.
    Connect,
    /// Stop reading YouTube chat.
    Disconnect,
    /// Control the voice log.
    Voice {
        #[command(subcommand)]
        command: VoiceCommand,
    },
    /// Restart kyoshid.
    Restart,
    /// Shut kyoshid down.
    Stop,
    /// Manage chat commands.
    Cmd {
        #[command(subcommand)]
        command: CmdCommand,
    },
    /// Control OBS scenes, sources, and filters.
    Obs {
        #[command(subcommand)]
        command: ObsCommand,
    },
    /// Play a mascot action or flip the kill switch.
    Mascot {
        #[arg(value_enum)]
        action: MascotArg,
    },
    /// Manage the session to-do list.
    Todo {
        #[command(subcommand)]
        command: TodoCommand,
    },
    /// Moderate a chat message.
    Chat {
        #[arg(value_enum)]
        action: ChatActionArg,
        message_id: String,
    },
    /// Replace the word filter (no words clears it).
    Filter {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        words: Vec<String>,
    },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum RoleArg {
    Everyone,
    Member,
    Moderator,
    Owner,
}

impl From<RoleArg> for Role {
    fn from(r: RoleArg) -> Self {
        return match r {
            RoleArg::Everyone => Role::Everyone,
            RoleArg::Member => Role::Member,
            RoleArg::Moderator => Role::Moderator,
            RoleArg::Owner => Role::Owner,
        };
    }
}

#[derive(Subcommand)]
pub enum NoticeCommand {
    /// Add a notice (0 seconds means no expiry).
    Add {
        #[arg(value_enum)]
        mode: NoticeModeArg,
        secs: u64,
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Remove a notice by id.
    Rm { id: u64 },
    /// Clear all notices.
    Clear,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum NoticeModeArg {
    Scroll,
    Static,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum PomoArg {
    Start,
    Pause,
    Skip,
    Reset,
}

#[derive(Subcommand)]
pub enum HealthCommand {
    /// Run the readiness checks (results appear in `status`).
    Check,
}

#[derive(Subcommand)]
pub enum SessionCommand {
    /// Go live now.
    Start,
    /// End the live stream.
    End,
    /// Copy the last session's unfinished tasks and lasting notices.
    Carry,
    /// Name the open session.
    Title {
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Set what the open session is about.
    Topic {
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Delete an ended session and everything in it.
    Rm { id: String },
}

#[derive(Subcommand)]
pub enum LogsCommand {
    Sessions,
    Transcript {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        words: Vec<String>,
    },
    Summaries,
    Commands,
    Daemon {
        #[arg(value_enum, default_value_t = LogLevelArg::Info)]
        level: LogLevelArg,
    },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum LogLevelArg {
    Error,
    Warn,
    Info,
    Debug,
}

#[derive(Subcommand)]
pub enum SecretCommand {
    /// Read secret from stdin and store it.
    Set {
        #[arg(value_enum)]
        which: SecretArg,
    },
    /// Clear a stored secret.
    Clear {
        #[arg(value_enum)]
        which: SecretArg,
    },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum SecretArg {
    Google,
    Obs,
    Deepseek,
}

impl From<SecretArg> for SecretKind {
    fn from(s: SecretArg) -> Self {
        return match s {
            SecretArg::Google => SecretKind::GoogleClientSecret,
            SecretArg::Obs => SecretKind::ObsPassword,
            SecretArg::Deepseek => SecretKind::DeepseekKey,
        };
    }
}

#[derive(Copy, Clone, ValueEnum)]
pub enum AccountArg {
    Streamer,
    Bot,
}

impl From<AccountArg> for AuthAccount {
    fn from(a: AccountArg) -> Self {
        return match a {
            AccountArg::Streamer => AuthAccount::Streamer,
            AccountArg::Bot => AuthAccount::Bot,
        };
    }
}

#[derive(Subcommand)]
pub enum VoiceCommand {
    Pause,
    Toggle,
    Wipe,
    Resume,
}

#[derive(Subcommand)]
pub enum CmdCommand {
    List,
    /// Update command options: <name> [on|off] [perm=<role>] [user=<secs>] [global=<secs>] [aliases=a,b]
    Set {
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Add a custom command that replies in chat.
    Add {
        name: String,
        #[arg(value_enum)]
        role: RoleArg,
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Delete a custom command.
    Rm { name: String },
}

#[derive(Subcommand)]
pub enum ObsCommand {
    Scene {
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        name: Vec<String>,
    },
    Source {
        scene: String,
        source: String,
        #[arg(value_enum)]
        state: Option<OnOffArg>,
    },
    Filter {
        source: String,
        filter: String,
        #[arg(value_enum)]
        state: Option<OnOffArg>,
    },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum OnOffArg {
    On,
    Off,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum MascotArg {
    Jump,
    Wave,
    Dance,
    Spin,
    Sleep,
    On,
    Off,
}

#[derive(Subcommand)]
pub enum TodoCommand {
    List,
    Add {
        #[arg(required = true, num_args = 1.., trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Complete a task (defaults to the active task).
    Done { id: Option<u64> },
    Rm { id: u64 },
    /// Set the active task (`<id>` or `none`).
    Active { target: String },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum ChatActionArg {
    Hide,
    Unhide,
    Highlight,
    Unhighlight,
    Pin,
    Unpin,
}

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(2);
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

fn run(config: &Config, cmd: CtlCommand) -> Result<(), ClientError> {
    let mut client = Client::connect(&config.socket_path)?;
    match cmd {
        CtlCommand::Logs { command } => {
            let query = match command {
                LogsCommand::Sessions => LogQuery::Sessions,
                LogsCommand::Transcript { words } => LogQuery::Transcript {
                    session: None,
                    search: (!words.is_empty()).then(|| words.join(" ")),
                    limit: 200,
                    before: None,
                },
                LogsCommand::Summaries => LogQuery::Summaries { session: None },
                LogsCommand::Commands => LogQuery::CommandHistory {
                    session: None,
                    limit: 200,
                },
                LogsCommand::Daemon { level } => {
                    let min_level = match level {
                        LogLevelArg::Error => LogLevel::Error,
                        LogLevelArg::Warn => LogLevel::Warn,
                        LogLevelArg::Info => LogLevel::Info,
                        LogLevelArg::Debug => LogLevel::Debug,
                    };
                    LogQuery::DaemonLog {
                        from_ms: None,
                        to_ms: None,
                        min_level,
                        limit: 200,
                    }
                }
            };
            println!("{}", serde_json::to_string_pretty(&client.ask(query)?)?);
        }
        CtlCommand::Session { command: None } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&snapshot(&mut client)?.session.info)?
            );
        }
        CtlCommand::Session { command: Some(sub) } => match sub {
            SessionCommand::Start => client.call(Command::StartSession)?,
            SessionCommand::End => client.call(Command::EndSession)?,
            SessionCommand::Carry => client.call(Command::CarryOver)?,
            SessionCommand::Title { text } => client.call(Command::UpdateSession {
                title: Some(text.join(" ")),
                topic: None,
            })?,
            SessionCommand::Topic { text } => client.call(Command::UpdateSession {
                title: None,
                topic: Some(text.join(" ")),
            })?,
            SessionCommand::Rm { id } => {
                let id = id
                    .trim_start_matches('#')
                    .parse()
                    .unwrap_or_else(|_| fail("session id must be a number"));
                client.call(Command::DeleteSession {
                    id: kyoshi_core::SessionId(id),
                })?;
            }
        },
        CtlCommand::Status => {
            println!("{}", serde_json::to_string_pretty(&snapshot(&mut client)?)?);
        }
        CtlCommand::Watch => loop {
            let msg = client.next_message()?;
            println!("{}", serde_json::to_string(&msg)?);
        },
        CtlCommand::Say { name, role, text } => {
            client.call(Command::SimulateChat {
                name,
                role: role.into(),
                text: text.join(" "),
                kind: MessageKind::Text,
            })?;
        }
        CtlCommand::Superchat {
            name,
            usd,
            tier,
            text,
        } => {
            let kind = MessageKind::SuperChat {
                amount_micros: (usd * 1_000_000.0) as u64,
                currency: "USD".into(),
                amount_display: format!("${usd:.2}"),
                tier,
            };
            client.call(Command::SimulateChat {
                name,
                role: Role::Everyone,
                text: text.join(" "),
                kind,
            })?;
        }
        CtlCommand::Member { name, level } => {
            let kind = MessageKind::NewMember { level };
            client.call(Command::SimulateChat {
                name,
                role: Role::Member,
                text: String::new(),
                kind,
            })?;
        }
        CtlCommand::Milestone { name, months, text } => {
            let kind = MessageKind::MemberMilestone {
                level: None,
                months,
            };
            client.call(Command::SimulateChat {
                name,
                role: Role::Member,
                text: text.join(" "),
                kind,
            })?;
        }
        CtlCommand::Gift { name, count } => {
            let kind = MessageKind::MembershipGift { count };
            client.call(Command::SimulateChat {
                name,
                role: Role::Everyone,
                text: String::new(),
                kind,
            })?;
        }
        CtlCommand::Notice { command } => match command {
            NoticeCommand::Add { mode, secs, text } => {
                let mode = match mode {
                    NoticeModeArg::Scroll => NoticeMode::Scroll,
                    NoticeModeArg::Static => NoticeMode::Static,
                };
                client.call(Command::AddNotice {
                    text: text.join(" "),
                    mode,
                    duration_secs: (secs > 0).then_some(secs),
                })?;
            }
            NoticeCommand::Rm { id } => {
                client.call(Command::RemoveNotice { id: NoticeId(id) })?;
            }
            NoticeCommand::Clear => client.call(Command::ClearNotices)?,
        },
        CtlCommand::Mascot { action } => {
            let command = match action {
                MascotArg::On => Command::SetMascotEnabled { enabled: true },
                MascotArg::Off => Command::SetMascotEnabled { enabled: false },
                MascotArg::Jump => Command::PlayMascot {
                    action: MascotAction::Jump,
                },
                MascotArg::Wave => Command::PlayMascot {
                    action: MascotAction::Wave,
                },
                MascotArg::Dance => Command::PlayMascot {
                    action: MascotAction::Dance,
                },
                MascotArg::Spin => Command::PlayMascot {
                    action: MascotAction::Spin,
                },
                MascotArg::Sleep => Command::PlayMascot {
                    action: MascotAction::Sleep,
                },
            };
            client.call(command)?;
        }
        CtlCommand::Obs { command } => match command {
            ObsCommand::Scene { name } => {
                client.call(Command::Obs {
                    action: ObsAction::SwitchScene {
                        scene: name.join(" "),
                    },
                })?;
            }
            ObsCommand::Source {
                scene,
                source,
                state,
            } => {
                let visible = state.map(|s| matches!(s, OnOffArg::On));
                client.call(Command::Obs {
                    action: ObsAction::SetSourceVisible {
                        scene,
                        source,
                        visible,
                    },
                })?;
            }
            ObsCommand::Filter {
                source,
                filter,
                state,
            } => {
                let enabled = state.map(|s| matches!(s, OnOffArg::On));
                client.call(Command::Obs {
                    action: ObsAction::SetFilterEnabled {
                        source,
                        filter,
                        enabled,
                    },
                })?;
            }
        },
        CtlCommand::Settings => {
            for i in snapshot(&mut client)?.settings {
                let restart = if i.apply == kyoshi_core::SettingApply::Restart {
                    "  [needs restart]"
                } else {
                    ""
                };
                let changed = if i.customised { "*" } else { " " };
                let editable = if i.editable { "" } else { "  [read-only]" };
                println!(
                    "{changed} {:<32} {}{restart}{editable}",
                    i.key,
                    i.value.display()
                );
            }
        }
        CtlCommand::Set { key, value } => {
            let text = value.join(" ");
            let info = snapshot(&mut client)?
                .settings
                .into_iter()
                .find(|i| i.key == key)
                .unwrap_or_else(|| fail("no such setting; see `settings`"));
            let parsed = match &info.kind {
                SettingKind::Bool => SettingValue::Bool(match text.as_str() {
                    "true" | "on" | "yes" => true,
                    "false" | "off" | "no" => false,
                    _ => fail("use true or false"),
                }),
                SettingKind::Int { .. } => {
                    SettingValue::Int(text.parse().unwrap_or_else(|_| fail("expected a whole number")))
                }
                SettingKind::Float { .. } => {
                    SettingValue::Float(text.parse().unwrap_or_else(|_| fail("expected a number")))
                }
                SettingKind::Text | SettingKind::Choice { .. } => SettingValue::Text(text),
            };
            client.call(Command::SetSetting { key, value: parsed })?;
        }
        CtlCommand::Reset { key } => client.call(Command::ResetSetting { key })?,
        CtlCommand::Secret { command } => match command {
            SecretCommand::Clear { which } => {
                client.call(Command::ClearSecret { kind: which.into() })?;
            }
            SecretCommand::Set { which } => {
                let mut value = String::new();
                std::io::stdin()
                    .read_line(&mut value)
                    .unwrap_or_else(|_| fail("could not read stdin"));
                client.call(Command::SetSecret {
                    kind: which.into(),
                    value: Secret::new(value.trim()),
                })?;
            }
        },
        CtlCommand::Signin { who } => {
            client.call(Command::SignIn {
                account: who.into(),
            })?;
        }
        CtlCommand::Signout { who } => {
            client.call(Command::SignOut {
                account: who.into(),
            })?;
        }
        CtlCommand::Auth => {
            let s = snapshot(&mut client)?;
            println!(
                "streamer: {:?} {}",
                s.auth.streamer.status,
                s.auth.streamer.channel.unwrap_or_default()
            );
            println!(
                "bot:      {:?} {}",
                s.auth.bot.status,
                s.auth.bot.channel.unwrap_or_default()
            );
            println!(
                "google client secret stored: {}",
                s.secrets.google_client_secret
            );
            println!(
                "obs password stored:         {}",
                s.secrets.obs_password
            );
            println!(
                "deepseek key stored:         {}",
                s.secrets.deepseek_key
            );
            println!(
                "youtube: {:?} {}",
                s.youtube.status,
                s.youtube.detail.unwrap_or_default()
            );
        }
        CtlCommand::Connect => client.call(Command::ConnectYoutube)?,
        CtlCommand::Disconnect => client.call(Command::DisconnectYoutube)?,
        CtlCommand::Health { command } => match command {
            HealthCommand::Check => client.call(Command::CheckHealth)?,
        },
        CtlCommand::Voice { command } => match command {
            VoiceCommand::Pause => client.call(Command::SetVoicePaused { paused: true })?,
            VoiceCommand::Toggle => client.call(Command::ToggleVoicePaused)?,
            VoiceCommand::Wipe => client.call(Command::WipeVoiceLog { session: None })?,
            VoiceCommand::Resume => client.call(Command::SetVoicePaused { paused: false })?,
        },
        CtlCommand::Stop => client.call(Command::StopDaemon)?,
        CtlCommand::Restart => client.call(Command::RestartDaemon)?,
        CtlCommand::Cmd { command } => match command {
            CmdCommand::List => {
                for c in snapshot(&mut client)?.commands {
                    let mark = if c.enabled { "x" } else { " " };
                    let kind = if c.builtin { "" } else { "  (custom)" };
                    let aliases = if c.aliases.is_empty() {
                        String::new()
                    } else {
                        format!("  aliases: {}", c.aliases.join(", "))
                    };
                    println!(
                        "[{mark}] !{:<14} {:<10?} user {:>3}s  global {:>3}s{aliases}{kind}",
                        c.name, c.permission, c.user_cooldown_secs, c.global_cooldown_secs
                    );
                }
            }
            CmdCommand::Set { args } => {
                let is_setting = |t: &str| matches!(t, "on" | "off") || t.contains('=');
                let name = args
                    .iter()
                    .take_while(|t| !is_setting(t))
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut patch = CommandPatch::default();
                for t in args.iter().skip_while(|t| !is_setting(t)) {
                    match t.split_once('=') {
                        None => patch.enabled = Some(t == "on"),
                        Some(("perm", v)) => patch.permission = Some(parse_role(v)),
                        Some(("user", v)) => {
                            patch.user_cooldown_secs =
                                Some(v.parse().unwrap_or_else(|_| fail("user= needs seconds")));
                        }
                        Some(("global", v)) => {
                            patch.global_cooldown_secs =
                                Some(v.parse().unwrap_or_else(|_| fail("global= needs seconds")));
                        }
                        Some(("aliases", v)) => {
                            patch.aliases = Some(
                                v.split(',')
                                    .filter(|a| !a.is_empty())
                                    .map(str::to_string)
                                    .collect(),
                            );
                        }
                        Some((k, _)) => fail(&format!("unknown setting: {k}")),
                    }
                }
                if name.is_empty() {
                    fail("command name is required");
                }
                client.call(Command::UpdateCommand { name, patch })?;
            }
            CmdCommand::Add { name, role, text } => {
                let spec = CustomCommandSpec {
                    name,
                    aliases: vec![],
                    permission: role.into(),
                    user_cooldown_secs: 0,
                    global_cooldown_secs: 0,
                    actions: vec![CommandAction::Reply {
                        text: text.join(" "),
                    }],
                };
                client.call(Command::AddCustomCommand { spec })?;
            }
            CmdCommand::Rm { name } => client.call(Command::DeleteCustomCommand { name })?,
        },
        CtlCommand::Pomo { action } => {
            let action = match action {
                PomoArg::Start => PomodoroAction::Start,
                PomoArg::Pause => PomodoroAction::Pause,
                PomoArg::Skip => PomodoroAction::Skip,
                PomoArg::Reset => PomodoroAction::Reset,
            };
            client.call(Command::Pomodoro { action })?;
        }
        CtlCommand::Todo { command } => match command {
            TodoCommand::List => {
                let todo = snapshot(&mut client)?.session.todo;
                for t in &todo.tasks {
                    let mark = if t.done {
                        "x"
                    } else if todo.active == Some(t.id) {
                        ">"
                    } else {
                        " "
                    };
                    println!("[{mark}] {:>3}  {}", t.id.0, t.title);
                }
            }
            TodoCommand::Add { text } => client.call(Command::AddTask {
                title: text.join(" "),
            })?,
            TodoCommand::Done { id: None } => {
                let Some(id) = snapshot(&mut client)?.session.todo.active else {
                    fail("no active task");
                };
                client.call(Command::CompleteTask { id })?;
            }
            TodoCommand::Done { id: Some(id) } => {
                client.call(Command::CompleteTask { id: TaskId(id) })?;
            }
            TodoCommand::Rm { id } => {
                client.call(Command::RemoveTask { id: TaskId(id) })?;
            }
            TodoCommand::Active { target } => {
                let id = if target == "none" {
                    None
                } else {
                    Some(TaskId(
                        target
                            .parse()
                            .unwrap_or_else(|_| fail("expected a numeric task id or `none`")),
                    ))
                };
                client.call(Command::SetActiveTask { id })?;
            }
        },
        CtlCommand::Chat { action, message_id } => {
            let action = match action {
                ChatActionArg::Hide => ModerationAction::Hide,
                ChatActionArg::Unhide => ModerationAction::Unhide,
                ChatActionArg::Highlight => ModerationAction::Highlight,
                ChatActionArg::Unhighlight => ModerationAction::Unhighlight,
                ChatActionArg::Pin => ModerationAction::Pin,
                ChatActionArg::Unpin => ModerationAction::Unpin,
            };
            client.call(Command::Moderate { message_id, action })?;
        }
        CtlCommand::Filter { words } => {
            client.call(Command::SetWordFilter { words })?;
        }
    }
    return Ok(());
}

pub fn main(config: &Config, command: CtlCommand) {
    if let Err(e) = run(config, command) {
        match e {
            ClientError::Io(ref io)
                if io.kind() == std::io::ErrorKind::NotFound
                    || io.kind() == std::io::ErrorKind::ConnectionRefused =>
            {
                eprintln!(
                    "kyoshid is not running (socket {})",
                    config.socket_path.display()
                );
            }
            other => eprintln!("error: {other}"),
        }
        std::process::exit(1);
    }
}
