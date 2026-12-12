use crate::auth::{MemoryStore, SecretStore};
use crate::bot::BotHandle;
use crate::bus::EventBus;
use crate::command_store::CommandStore;
use crate::config::Config;
use crate::mascot::MascotService;
use crate::obs::ObsBridge;
use crate::pomodoro::PomodoroService;
use crate::quota::Quota;
use crate::settings::SettingsStore;
use crate::signin::{AuthService, secrets_state};
use crate::storage::{Result, Storage};
use kyoshi_core::{Event, SecretsState, StateSnapshot, YoutubeState, YoutubeStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

/// The broadcast whose chat is being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broadcast {
    pub live_chat_id: String,
    pub broadcast_id: Option<String>,
    pub title: Option<String>,
}

/// The live chat of the broadcast being read, once known; the bot posts to it.
#[derive(Clone, Default)]
pub struct LiveChat(Arc<Mutex<Option<Broadcast>>>);

impl LiveChat {
    #[cfg(test)]
    pub fn set(&self, live_chat_id: String) {
        self.set_broadcast(Broadcast {
            live_chat_id,
            broadcast_id: None,
            title: None,
        });
    }

    pub fn set_broadcast(&self, b: Broadcast) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(b);
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn get(&self) -> Option<String> {
        return self.broadcast().map(|b| b.live_chat_id);
    }

    pub fn broadcast(&self) -> Option<Broadcast> {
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
        let status = if configured {
            YoutubeStatus::Disconnected
        } else {
            YoutubeStatus::NotConfigured
        };
        return Self {
            state: Arc::new(Mutex::new(YoutubeState {
                status,
                detail: None,
                bot_ready: false,
            })),
            bus,
        };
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
    /// The open session; everything the stream tools record belongs to it.
    pub sessions: crate::sessions::Sessions,
    pub pomodoro: PomodoroService,
    pub mascot: MascotService,
    pub quota: Quota,
    pub obs: ObsBridge,
    pub bot: BotHandle,
    pub live_chat: LiveChat,
    pub youtube: YoutubeHandle,
    pub voice: crate::voice::VoiceHandle,
    pub digest: crate::digest::DigestHandle,
    pub answers: crate::answer::AnswerCache,
    pub health: crate::health::HealthHandle,
    pub commands: CommandStore,
    pub settings: SettingsStore,
    /// Where passwords and tokens live: the Keychain in the daemon, memory in tests.
    pub secrets: Arc<dyn SecretStore>,
    secrets_state: Arc<Mutex<SecretsState>>,
    pub auth: AuthService,
    /// Bumped when sign-ins or secrets change, so the OBS, YouTube and bot loops can pick them up.
    pub links: Arc<watch::Sender<u64>>,
    /// Bumped to make the YouTube loop look for the live broadcast now.
    pub connect_requests: Arc<watch::Sender<u64>>,
    /// Set by Disconnect, so the YouTube loop doesn't reconnect by itself until asked to.
    pub youtube_paused: Arc<AtomicBool>,
    /// Stops the chat session currently being read, if any.
    pub youtube_session: Arc<Mutex<Option<tokio_util::sync::CancellationToken>>>,
    restart: Arc<AtomicBool>,
    pub shutdown: CancellationToken,
    pub tasks: TaskTracker,
}

impl Runtime {
    /// The settings as they are now. `config` is what the daemon started with, and is only right for
    /// things that can't change while it runs.
    pub fn cfg(&self) -> Arc<Config> {
        return self.settings.config();
    }

    pub fn secrets_state(&self) -> SecretsState {
        return *self.secrets_state.lock().unwrap_or_else(|e| e.into_inner());
    }

    /// Rereads which secrets are set, tells clients if that changed, and wakes whatever uses them.
    pub fn refresh_secrets(&self) {
        let now = secrets_state(&*self.secrets);
        let changed = {
            let mut s = self.secrets_state.lock().unwrap_or_else(|e| e.into_inner());
            let changed = *s != now;
            *s = now;
            changed
        };

        if changed {
            self.bus.publish(Event::SecretsChanged { secrets: now });
        }

        self.poke_links();
    }

    pub fn poke_links(&self) {
        self.links.send_modify(|n| *n += 1);
    }

    /// Looks for the live broadcast now, and lets the YouTube loop reconnect by itself again.
    pub fn request_connect(&self) {
        self.youtube_paused.store(false, Ordering::Relaxed);
        self.connect_requests.send_modify(|n| *n += 1);
    }

    pub fn disconnect_youtube(&self) {
        self.youtube_paused.store(true, Ordering::Relaxed);
        if let Some(session) = self
            .youtube_session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            session.cancel();
        }
    }

    /// Shuts the daemon down cleanly and starts it again. The pause lets the reply reach the client first.
    pub fn request_restart(&self) {
        self.restart.store(true, Ordering::Relaxed);
        let shutdown = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            shutdown.cancel();
        });
    }

    /// Shuts the daemon down cleanly, without starting it again.
    pub fn request_stop(&self) {
        let shutdown = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            shutdown.cancel();
        });
    }

    pub fn restart_requested(&self) -> bool {
        return self.restart.load(Ordering::Relaxed);
    }

    pub fn new(config: Config, storage: Storage) -> Self {
        let bus = EventBus::new();
        return Self {
            quota: Quota::new(storage.clone(), bus.clone(), config.quota.clone()),
            obs: ObsBridge::new(config.obs.enabled),
            bot: BotHandle::default(),
            commands: CommandStore::new(&config),
            settings: SettingsStore::new(&config),
            secrets: Arc::new(MemoryStore::default()),
            secrets_state: Arc::default(),
            auth: AuthService::new(bus.clone()),
            links: Arc::new(watch::channel(0).0),
            connect_requests: Arc::new(watch::channel(0).0),
            youtube_paused: Arc::default(),
            youtube_session: Arc::default(),
            restart: Arc::default(),
            live_chat: LiveChat::default(),
            youtube: YoutubeHandle::new(config.youtube.client_id.is_some(), bus.clone()),
            voice: crate::voice::VoiceHandle::new(bus.clone()),
            digest: crate::digest::DigestHandle::new(bus.clone()),
            answers: Default::default(),
            health: crate::health::HealthHandle::new(bus.clone()),
            pomodoro: PomodoroService::new(&config.pomodoro),
            mascot: MascotService::new(&config.mascot),
            sessions: crate::sessions::Sessions::new(storage.clone(), bus.clone()),
            config: Arc::new(config),
            bus,
            storage,
            shutdown: CancellationToken::new(),
            tasks: TaskTracker::new(),
        };
    }
}

impl Runtime {
    /// Everything a connecting client needs: persisted state plus the live timer.
    pub async fn snapshot(&self) -> Result<StateSnapshot> {
        let mut snapshot = StateSnapshot {
            session: crate::sessions::state(self).await?,
            ..StateSnapshot::default()
        };
        snapshot.word_filter = self.storage.word_filter().await?;
        snapshot.pomodoro = self.pomodoro.state();
        snapshot.mascot = self.mascot.state();
        snapshot.obs = self.obs.state();
        snapshot.youtube = self.youtube.get();
        snapshot.voice = self.voice.get();
        snapshot.health = self.health.get();
        snapshot.theme = self.cfg().theme.resolve();
        snapshot.hud = self.storage.hud_layout().await?;
        snapshot.commands = self.commands.infos();
        snapshot.info = self.settings.info();
        snapshot.settings = self.settings.infos();
        snapshot.auth = self.auth.state();
        snapshot.secrets = self.secrets_state();
        snapshot.quota = self.quota.state(crate::notices::now_ms()).await?;
        return Ok(snapshot);
    }
}
