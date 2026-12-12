mod answer;
mod api;
mod auth;
mod bot;
mod bus;
mod command_store;
mod commands;
mod config;
mod ctl;
mod cursor;
mod digest;
mod dispatch;
mod gateway;
mod health;
mod ingest;
mod logbuf;
mod mascot;
mod mascot_brain;
mod moderation;
mod notices;
mod obs;
mod pomodoro;
mod queries;
mod quota;
mod router;
mod runtime;
mod screen;
mod sessions;
mod settings;
mod signin;
mod storage;
mod summary;
mod supervisor;
mod todo;
mod toml_util;
mod voice;

use auth::{SecretStore, TokenSource};
use clap::{Parser, Subcommand, ValueEnum};
use config::Config;
use runtime::Runtime;
use std::time::Duration;
use storage::Storage;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

async fn termination_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

fn init_logging(level: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .with(logbuf::BufferLayer)
        .init();
}

fn client_credentials(config: &Config) -> (String, String) {
    let Some(client_id) = config.youtube.client_id.clone() else {
        eprintln!(
            "set [youtube] client_id in {}",
            config::config_path().display()
        );
        std::process::exit(1);
    };

    let secret = match std::env::var("KYOSHI_CLIENT_SECRET") {
        Ok(s) => s,
        Err(_) => match auth::Keychain::new().get(auth::SECRET_CLIENT) {
            Ok(Some(s)) => s,
            _ => {
                eprintln!("set KYOSHI_CLIENT_SECRET (it is stored in the Keychain after sign-in)");
                std::process::exit(1);
            }
        },
    };

    return (client_id, secret);
}

#[derive(Parser)]
#[command(name = "kyoshid", version, about = "Kyoshi headless daemon and CLI")]
struct Cli {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Drive a running kyoshid instance over its local socket.
    Ctl {
        #[command(subcommand)]
        command: ctl::CtlCommand,
    },
    /// Sign in to YouTube/bot accounts or store the OBS WebSocket password.
    Auth {
        #[arg(value_enum)]
        target: AuthTarget,
    },
    /// Bot channel setup helpers.
    Bot {
        #[command(subcommand)]
        command: BotCommand,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum AuthTarget {
    Youtube,
    Bot,
    Obs,
}

#[derive(Subcommand)]
enum BotCommand {
    /// Add the bot's channel as a moderator of your live chat.
    Moderator,
}

/// `kyoshid auth youtube` signs in the streamer; `kyoshid auth bot` the bot's separate account.
async fn run_auth(config: &Config, target: AuthTarget) {
    if matches!(target, AuthTarget::Obs) {
        let Ok(password) = std::env::var("KYOSHI_OBS_PASSWORD") else {
            eprintln!(
                "set KYOSHI_OBS_PASSWORD to the password from OBS > Tools > WebSocket Server Settings"
            );
            std::process::exit(1);
        };

        match auth::Keychain::new().set(auth::SECRET_OBS, &password) {
            Ok(()) => println!(
                "OBS password stored in the macOS Keychain. Set [obs] enabled = true in the config."
            ),
            Err(e) => {
                eprintln!("could not store the password: {e}");
                std::process::exit(1);
            }
        }

        return;
    }

    let account = match target {
        AuthTarget::Youtube => auth::Account::Streamer,
        AuthTarget::Bot => auth::Account::Bot,
        AuthTarget::Obs => unreachable!(),
    };

    let (client_id, secret) = client_credentials(config);
    let keychain = auth::Keychain::new();
    if let Err(e) = auth::login(&keychain, &client_id, &secret, account).await {
        eprintln!("sign-in failed: {e}");
        std::process::exit(1);
    }

    println!("Signed in. Tokens are in the macOS Keychain.");
    if account == auth::Account::Bot {
        let described = async {
            let token = auth::KeychainTokenSource::load(&keychain, &client_id, account)?
                .access_token()
                .await?;
            return auth::own_channel(&token).await;
        };

        let described: std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<(String, String), auth::AuthError>>>,
        > = Box::pin(described);
        match described.await {
            Ok((id, title)) => println!(
                "Bot channel: {title} ({id})\nNext, make it a moderator of your channel: in YouTube Studio > Settings > Community > \
                 Moderators, or while live run `kyoshid bot moderator`."
            ),
            Err(e) => eprintln!("signed in, but could not read the bot's channel: {e}"),
        }
    }
}

/// `kyoshid bot moderator`: while a broadcast is live, adds the bot's channel as a chat moderator.
async fn run_bot_setup(config: &Config, command: BotCommand) {
    match command {
        BotCommand::Moderator => {}
    }

    let (client_id, _) = client_credentials(config);
    let result = async {
        let keychain = auth::Keychain::new();
        let bot = auth::KeychainTokenSource::load(&keychain, &client_id, auth::Account::Bot)?;
        let streamer =
            auth::KeychainTokenSource::load(&keychain, &client_id, auth::Account::Streamer)?;
        let (bot_channel, title) = auth::own_channel(&bot.access_token().await?).await?;
        let streamer_token = streamer.access_token().await?;
        let chat_id = ingest::youtube::active_chat_id(&streamer_token)
            .await
            .map_err(|e| auth::AuthError::OAuth(e.to_string()))?;
        auth::add_chat_moderator(&streamer_token, &chat_id, &bot_channel).await?;
        // Count the call against today's quota; the daemon shares this database.
        if let Ok(storage) = Storage::open(&config.data_dir).await {
            let day = quota::pacific_day(notices::now_ms());
            let _ = storage
                .add_quota_usage(&day, quota::COST_MODERATOR_INSERT + quota::COST_LIST)
                .await;
        }

        return Ok::<_, auth::AuthError>(title);
    };

    match result.await {
        Ok(title) => println!("{title} is now a moderator of your live chat."),
        Err(e) => {
            eprintln!("could not add the bot as a moderator: {e}");
            std::process::exit(1);
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let path = config::config_path();
    let config = match Config::load(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kyoshid: {e}");
            std::process::exit(1);
        }
    };

    match cli.command {
        Some(CliCommand::Ctl { command }) => {
            ctl::main(&config, command);
            return;
        }

        Some(CliCommand::Auth { target }) => {
            run_auth(&config, target).await;
            return;
        }

        Some(CliCommand::Bot { command }) => {
            run_bot_setup(&config, command).await;
            return;
        }

        None => {}
    }

    init_logging(&config.logging.level);
    tracing::info!(config = %path.display(), version = kyoshi_core::PROTOCOL_VERSION, "kyoshid starting");

    let storage = match Storage::open(&config.data_dir).await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("opening storage in {}: {e}", config.data_dir.display());
            std::process::exit(1);
        }
    };

    tracing::info!(dir = %config.data_dir.display(), "storage ready");

    let mut rt = Runtime::new(config, storage);

    // Development only: keep secrets in memory instead of the Keychain, so tests never touch real ones.
    if std::env::var("KYOSHI_SECRETS").as_deref() == Ok("memory") {
        tracing::warn!("KYOSHI_SECRETS=memory: secrets are kept in memory and lost on exit");
        rt.secrets = std::sync::Arc::new(auth::MemoryStore::default());
    } else {
        rt.secrets = std::sync::Arc::new(auth::Keychain::new());
    }

    match api::bind(&rt.config.socket_path).await {
        Ok(listener) => api::spawn(&rt, listener, rt.config.socket_path.clone()),
        Err(e) => {
            tracing::error!("binding socket {}: {e}", rt.config.socket_path.display());
            std::process::exit(1);
        }
    }

    match gateway::bind(rt.config.overlay.port).await {
        Ok(listener) => gateway::spawn(&rt, listener),
        Err(e) => {
            tracing::error!("binding overlay port {}: {e}", rt.config.overlay.port);
            std::process::exit(1);
        }
    }

    rt.commands.attach_file(config::config_path());
    rt.settings.attach_file(config::config_path());
    settings::spawn(&rt);

    if let Err(e) = commands::spawn(&rt) {
        tracing::error!("command config: {e}");
        std::process::exit(1);
    }

    if let Err(e) = rt.mascot.load(&rt.storage).await {
        tracing::warn!("loading mascot setting: {e}");
    }

    mascot::spawn(&rt);
    mascot_brain::spawn(&rt);
    cursor::spawn(&rt);
    rt.refresh_secrets();
    rt.auth.load(&*rt.secrets, &rt.storage).await;
    obs::spawn(&rt);
    notices::spawn_expiry(&rt);
    pomodoro::spawn(&rt);
    sessions::spawn_watcher(&rt);
    supervisor::spawn(&rt);
    voice::spawn(&rt);
    digest::spawn(&rt);
    answer::spawn(&rt);
    screen::spawn(&rt);
    health::spawn(&rt);

    tokio::select! {
        _ = termination_signal() => {}
        _ = rt.shutdown.cancelled() => {}
    }

    tracing::info!("shutting down");
    rt.shutdown.cancel();
    rt.tasks.close();

    if tokio::time::timeout(SHUTDOWN_GRACE, rt.tasks.wait())
        .await
        .is_err()
    {
        tracing::warn!(
            "tasks still running after {}s, exiting anyway",
            SHUTDOWN_GRACE.as_secs()
        );
    }

    rt.storage.close().await;
    if rt.restart_requested() {
        restart();
    }

    tracing::info!("bye");
}

/// Replaces this process with a fresh copy of itself, with the same arguments.
fn restart() {
    use std::os::unix::process::CommandExt;
    tracing::info!("restarting");
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("cannot restart: {e}");
            std::process::exit(1);
        }
    };

    let error = std::process::Command::new(exe)
        .args(std::env::args().skip(1))
        .exec();
    tracing::error!("restarting failed: {error}");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_daemon_default_and_top_level_commands() {
        let daemon = Cli::try_parse_from(["kyoshid"]).unwrap();
        assert!(daemon.command.is_none());

        let auth = Cli::try_parse_from(["kyoshid", "auth", "obs"]).unwrap();
        assert!(matches!(
            auth.command,
            Some(CliCommand::Auth {
                target: AuthTarget::Obs
            })
        ));

        let bot = Cli::try_parse_from(["kyoshid", "bot", "moderator"]).unwrap();
        assert!(matches!(
            bot.command,
            Some(CliCommand::Bot {
                command: BotCommand::Moderator
            })
        ));
    }

    #[test]
    fn parses_ctl_subcommands() {
        let say =
            Cli::try_parse_from(["kyoshid", "ctl", "say", "Ada", "member", "-hello", "world"])
                .unwrap();
        assert!(matches!(
            say.command,
            Some(CliCommand::Ctl {
                command: ctl::CtlCommand::Say { .. }
            })
        ));

        let session_info = Cli::try_parse_from(["kyoshid", "ctl", "session"]).unwrap();
        assert!(matches!(
            session_info.command,
            Some(CliCommand::Ctl {
                command: ctl::CtlCommand::Session { command: None }
            })
        ));

        let session_title = Cli::try_parse_from([
            "kyoshid", "ctl", "session", "title", "Late", "night", "Rust",
        ])
        .unwrap();
        assert!(matches!(
            session_title.command,
            Some(CliCommand::Ctl {
                command: ctl::CtlCommand::Session {
                    command: Some(ctl::SessionCommand::Title { .. })
                }
            })
        ));

        let cmd_set = Cli::try_parse_from([
            "kyoshid",
            "ctl",
            "cmd",
            "set",
            "lurk",
            "on",
            "perm=member",
            "user=10",
        ])
        .unwrap();
        assert!(matches!(
            cmd_set.command,
            Some(CliCommand::Ctl {
                command: ctl::CtlCommand::Cmd {
                    command: ctl::CmdCommand::Set { .. }
                }
            })
        ));

        assert!(Cli::try_parse_from(["kyoshid", "ctl", "superchat", "Ada", "5", "9"]).is_err());
    }
}
