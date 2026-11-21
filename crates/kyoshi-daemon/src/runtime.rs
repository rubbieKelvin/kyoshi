use crate::bus::EventBus;
use crate::config::Config;
use crate::bot::BotHandle;
use crate::command_store::CommandStore;
use crate::mascot::MascotService;
use crate::obs::ObsBridge;
use crate::pomodoro::PomodoroService;
use crate::quota::Quota;
use crate::settings::SettingsStore;
use crate::storage::{Result, Storage};
use kyoshi_core::{Event, MascotState, StateSnapshot, YoutubeState, YoutubeStatus};
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

/// The live chat of the broadcast being read, once known; the bot posts to it.
#[derive(Clone, Default)]
pub struct LiveChat(Arc<Mutex<Option<String>>>);

impl LiveChat {
    pub fn set(&self, id: String) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn get(&self) -> Option<String> {
        return self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }
}

/// The YouTube connection's status, updated by ingest and the bot, and published when it changes.
#[derive(Clone)]
pub struct YoutubeHandle {
    state: Arc<Mutex<YoutubeState>>,
    bus: EventBus,
}

impl YoutubeHandle {
    fn new(configured: bool, bus: EventBus) -> Self {
        let status = if configured { YoutubeStatus::Disconnected } else { YoutubeStatus::NotConfigured };
        return Self { state: Arc::new(Mutex::new(YoutubeState { status, detail: None, bot_ready: false })), bus };
    }

    pub fn get(&self) -> YoutubeState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    pub fn update(&self, f: impl FnOnce(&mut YoutubeState)) {
        let changed = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let before = s.clone();
            f(&mut s);
            (*s != before).then(|| s.clone())
        };
        if let Some(state) = changed {
            self.bus.publish(Event::YoutubeChanged { state });
        }
    }

    pub fn set_status(&self, status: YoutubeStatus, detail: Option<String>) {
        self.update(|s| (s.status, s.detail) = (status, detail));
    }
}

/// Shared handles every component gets: config, bus, storage, shutdown token and task tracker.
#[derive(Clone)]
pub struct Runtime {
    pub config: Arc<Config>,
    pub bus: EventBus,
    pub storage: Storage,
    pub pomodoro: PomodoroService,
    pub mascot: MascotService,
    pub quota: Quota,
    pub obs: ObsBridge,
    pub bot: BotHandle,
    pub live_chat: LiveChat,
    pub youtube: YoutubeHandle,
    pub commands: CommandStore,
    pub settings: SettingsStore,
    pub shutdown: CancellationToken,
    pub tasks: TaskTracker,
}

impl Runtime {
    /// The settings as they are now. `config` is what the daemon started with, and is only right for
    /// things that can't change while it runs.
    pub fn cfg(&self) -> Arc<Config> {
        return self.settings.config();
    }

    pub fn new(config: Config, storage: Storage) -> Self {
        let bus = EventBus::new();
        return Self {
            quota: Quota::new(storage.clone(), bus.clone(), config.quota.clone()),
            obs: ObsBridge::new(config.obs.enabled),
            bot: BotHandle::default(),
            commands: CommandStore::new(&config),
            settings: SettingsStore::new(&config),
            live_chat: LiveChat::default(),
            youtube: YoutubeHandle::new(config.youtube.client_id.is_some(), bus.clone()),
            pomodoro: PomodoroService::new(&config.pomodoro),
            mascot: MascotService::new(&config.mascot),
            config: Arc::new(config),
            bus,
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
        snapshot.obs = self.obs.state();
        snapshot.youtube = self.youtube.get();
        snapshot.commands = self.commands.infos();
        snapshot.info = self.settings.info();
        snapshot.settings = self.settings.infos();
        snapshot.quota = self.quota.state(crate::notices::now_ms()).await?;
        return Ok(snapshot);
    }
}
