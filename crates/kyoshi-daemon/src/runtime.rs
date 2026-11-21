use crate::bus::EventBus;
use crate::config::Config;
use crate::storage::Storage;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

/// Shared handles every component gets: config, bus, storage, shutdown token and task tracker.
#[derive(Clone)]
pub struct Runtime {
    pub config: Arc<Config>,
    pub bus: EventBus,
    pub storage: Storage,
    pub shutdown: CancellationToken,
    pub tasks: TaskTracker,
}

impl Runtime {
    pub fn new(config: Config, storage: Storage) -> Self {
        return Self {
            config: Arc::new(config),
            bus: EventBus::new(),
            storage,
            shutdown: CancellationToken::new(),
            tasks: TaskTracker::new(),
        };
    }
}
