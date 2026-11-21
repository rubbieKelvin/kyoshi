mod api;
mod auth;
mod bot;
mod bus;
mod commands;
mod ctl;
mod config;
mod dispatch;
mod gateway;
mod ingest;
mod mascot;
mod notices;
mod pomodoro;
mod router;
mod runtime;
mod storage;
mod todo;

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

/// `kyoshid auth youtube`: signs in and stores tokens in the Keychain.
async fn run_auth(config: &Config) {
    if std::env::args().nth(2).as_deref() != Some("youtube") {
        eprintln!("usage: kyoshid auth youtube");
        std::process::exit(2);
    }
    let Some(client_id) = config.youtube.client_id.as_deref() else {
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
    match auth::login_youtube(client_id, &secret).await {
        Ok(()) => println!("Signed in. Tokens are in the macOS Keychain."),
        Err(e) => {
            eprintln!("sign-in failed: {e}");
            std::process::exit(1);
        }
    }
}

fn start_youtube(rt: &Runtime) {
    let Some(client_id) = rt.config.youtube.client_id.as_deref() else {
        tracing::info!("youtube not configured; chat ingest off");
        return;
    };
    match auth::KeychainTokenSource::load(client_id) {
        Ok(tokens) => {
            let live_chat_id = rt.config.youtube.live_chat_id.clone().filter(|s| !s.is_empty());
            ingest::spawn(rt, ingest::youtube::YouTubeIngest::new(tokens, live_chat_id));
        }
        Err(e) => tracing::error!("youtube chat ingest off: {e}"),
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
    if let Err(e) = commands::spawn(&rt, &rt.config) {
        tracing::error!("command config: {e}");
        std::process::exit(1);
    }
    if let Err(e) = rt.mascot.load(&rt.storage).await {
        tracing::warn!("loading mascot setting: {e}");
    }
    mascot::spawn(&rt);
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
