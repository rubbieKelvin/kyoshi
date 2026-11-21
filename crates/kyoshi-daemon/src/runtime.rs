use crate::bus::EventBus;
use crate::config::Config;
use crate::mascot::MascotService;
use crate::pomodoro::PomodoroService;
use crate::storage::{Result, Storage};
use kyoshi_core::{MascotState, StateSnapshot};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

/// Shared handles every component gets: config, bus, storage, shutdown token and task tracker.
#[derive(Clone)]
pub struct Runtime {
    pub config: Arc<Config>,
    pub bus: EventBus,
    pub storage: Storage,
    pub pomodoro: PomodoroService,
    pub mascot: MascotService,
    pub shutdown: CancellationToken,
    pub tasks: TaskTracker,
}

impl Runtime {
    pub fn new(config: Config, storage: Storage) -> Self {
        return Self {
            pomodoro: PomodoroService::new(&config.pomodoro),
            mascot: MascotService::new(&config.mascot),
            config: Arc::new(config),
            bus: EventBus::new(),
            storage,
            shutdown: CancellationToken::new(),
            tasks: TaskTracker::new(),
        };
    }
}

const SNAPSHOT_CHAT_LIMIT: u32 = 100;

impl Runtime {
    /// Everything a connecting client needs: persisted state plus the live timer.
    pub async fn snapshot(&self) -> Result<StateSnapshot> {
        let mut snapshot = self.storage.snapshot(SNAPSHOT_CHAT_LIMIT).await?;
        snapshot.pomodoro = self.pomodoro.state();
        snapshot.mascot = MascotState { enabled: self.mascot.enabled() };
        return Ok(snapshot);
    }
}
