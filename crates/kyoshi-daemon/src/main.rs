mod api;
mod auth;
mod bot;
mod bus;
mod command_store;
mod commands;
mod ctl;
mod config;
mod dispatch;
mod gateway;
mod ingest;
mod mascot;
mod obs;
mod notices;
mod pomodoro;
mod quota;
mod router;
mod runtime;
mod settings;
mod storage;
mod todo;
mod toml_util;

use auth::TokenSource;
use config::Config;
use runtime::Runtime;
use std::time::Duration;
use storage::Storage;
use tracing_subscriber::EnvFilter;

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
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}

fn client_credentials(config: &Config) -> (String, String) {
    let Some(client_id) = config.youtube.client_id.clone() else {
        eprintln!("set [youtube] client_id in {}", config::config_path().display());
        std::process::exit(1);
    };
    let secret = match std::env::var("KYOSHI_CLIENT_SECRET") {
        Ok(s) => s,
        Err(_) => match auth::client_secret() {
            Ok(Some(s)) => s,
            _ => {
                eprintln!("set KYOSHI_CLIENT_SECRET (it is stored in the Keychain after sign-in)");
                std::process::exit(1);
            }
        },
    };
    return (client_id, secret);
}

/// `kyoshid auth youtube` signs in the streamer; `kyoshid auth bot` the bot's separate account.
async fn run_auth(config: &Config) {
    if std::env::args().nth(2).as_deref() == Some("obs") {
        let Ok(password) = std::env::var("KYOSHI_OBS_PASSWORD") else {
            eprintln!("set KYOSHI_OBS_PASSWORD to the password from OBS > Tools > WebSocket Server Settings");
            std::process::exit(1);
        };
        match auth::store_obs_password(&password) {
            Ok(()) => println!("OBS password stored in the macOS Keychain. Set [obs] enabled = true in the config."),
            Err(e) => {
                eprintln!("could not store the password: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let account = match std::env::args().nth(2).as_deref() {
        Some("youtube") => auth::Account::Streamer,
        Some("bot") => auth::Account::Bot,
        _ => {
            eprintln!("usage: kyoshid auth <youtube|bot|obs>");
            std::process::exit(2);
        }
    };
    let (client_id, secret) = client_credentials(config);
    if let Err(e) = auth::login(&client_id, &secret, account).await {
        eprintln!("sign-in failed: {e}");
        std::process::exit(1);
    }
    println!("Signed in. Tokens are in the macOS Keychain.");
    if account == auth::Account::Bot {
        let described = async {
            let token = auth::KeychainTokenSource::load(&client_id, account)?.access_token().await?;
            return auth::own_channel(&token).await;
        };
        let described: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(String, String), auth::AuthError>>>> =
            Box::pin(described);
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
async fn run_bot_setup(config: &Config) {
    if std::env::args().nth(2).as_deref() != Some("moderator") {
        eprintln!("usage: kyoshid bot moderator");
        std::process::exit(2);
    }
    let (client_id, _) = client_credentials(config);
    let result = async {
        let bot = auth::KeychainTokenSource::load(&client_id, auth::Account::Bot)?;
        let streamer = auth::KeychainTokenSource::load(&client_id, auth::Account::Streamer)?;
        let (bot_channel, title) = auth::own_channel(&bot.access_token().await?).await?;
        let streamer_token = streamer.access_token().await?;
        let chat_id = ingest::youtube::active_chat_id(&streamer_token).await.map_err(|e| auth::AuthError::OAuth(e.to_string()))?;
        auth::add_chat_moderator(&streamer_token, &chat_id, &bot_channel).await?;
        // Count the call against today's quota; the daemon shares this database.
        if let Ok(storage) = Storage::open(&config.data_dir).await {
            let day = quota::pacific_day(notices::now_ms());
            let _ = storage.add_quota_usage(&day, quota::COST_MODERATOR_INSERT + quota::COST_LIST).await;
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

fn start_youtube(rt: &Runtime) {
    let Some(client_id) = rt.config.youtube.client_id.as_deref() else {
        tracing::info!("youtube not configured; chat ingest off");
        return;
    };
    match auth::KeychainTokenSource::load(client_id, auth::Account::Streamer) {
        Ok(tokens) => {
            let live_chat_id = rt.config.youtube.live_chat_id.clone().filter(|s| !s.is_empty());
            let source = ingest::youtube::YouTubeIngest::new(tokens, live_chat_id, rt.quota.clone(), rt.live_chat.clone(), rt.youtube.clone());
            ingest::spawn(rt, source);
        }
        Err(e) => tracing::error!("youtube chat ingest off: {e}"),
    }
    match auth::KeychainTokenSource::load(client_id, auth::Account::Bot) {
        Ok(tokens) => {
            bot::spawn(rt, tokens);
            rt.youtube.update(|y| y.bot_ready = true);
        }
        Err(e) => tracing::info!("bot replies are logged only: {e}"),
    }
}

#[tokio::main]
async fn main() {
    let path = config::config_path();
    let config = match Config::load(&path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("kyoshid: {e}");
            std::process::exit(1);
        }
    };
    if std::env::args().nth(1).as_deref() == Some("ctl") {
        let args: Vec<String> = std::env::args().skip(2).collect();
        ctl::main(&config, &args);
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("auth") {
        run_auth(&config).await;
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("bot") {
        run_bot_setup(&config).await;
        return;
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

    let rt = Runtime::new(config, storage);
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
    if rt.config.obs.enabled {
        let password = auth::obs_password().unwrap_or_else(|e| {
            tracing::warn!("reading the OBS password: {e}");
            None
        });
        obs::spawn(&rt, password);
    }
    notices::spawn_expiry(&rt);
    pomodoro::spawn(&rt);
    start_youtube(&rt);

    termination_signal().await;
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
    tracing::info!("bye");
}
