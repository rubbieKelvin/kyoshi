mod bus;
mod config;
mod storage;

use bus::EventBus;
use config::Config;
use std::time::Duration;
use storage::Storage;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tracing_subscriber::EnvFilter;

const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// Shared handles every component gets: bus, shutdown token and task tracker.
#[derive(Clone)]
#[allow(dead_code)]
pub struct Runtime {
    pub config: std::sync::Arc<Config>,
    pub bus: EventBus,
    pub storage: Storage,
    pub shutdown: CancellationToken,
    pub tasks: TaskTracker,
}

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

    let rt = Runtime {
        config: std::sync::Arc::new(config),
        bus: EventBus::new(),
        storage,
        shutdown: CancellationToken::new(),
        tasks: TaskTracker::new(),
    };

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
