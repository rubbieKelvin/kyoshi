use crate::config::MascotConfig;
use crate::moderation::{self, ModerationHistory};
use crate::runtime::Runtime;
use crate::storage::{Result, Storage};
use kyoshi_core::{
    ChatMessage, Event, MascotAction, MascotDecisionSource, MascotMood, MascotProp, MascotSpeech,
    MascotState, MascotTelemetryEntry, MessageKind, PomodoroPhase,
    mascot::{DEFAULT_MASCOT_MODEL, MAX_MASCOT_TELEMETRY},
};

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;

const TICK: Duration = Duration::from_millis(100);
const DEFAULT_SPEECH_SECS: u32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submit {
    Play(MascotAction),
    Queued(usize),
    Full,
}

/// One shared queue for every mascot action: at most one plays per `gap`, up to `cap` wait.
#[derive(Debug)]
pub struct Player {
    gap: Duration,
    cap: usize,
    queue: VecDeque<MascotAction>,
    last_play: Option<Instant>,
}

impl Player {
    pub fn new(gap: Duration, cap: usize) -> Self {
        return Self {
            gap,
            cap,
            queue: VecDeque::new(),
            last_play: None,
        };
    }

    fn ready(&self, now: Instant) -> bool {
        return self
            .last_play
            .is_none_or(|t| now.saturating_duration_since(t) >= self.gap);
    }

    pub fn submit(&mut self, action: MascotAction, now: Instant) -> Submit {
        if self.queue.is_empty() && self.ready(now) {
            self.last_play = Some(now);
            return Submit::Play(action);
        }

        if self.queue.len() >= self.cap {
            return Submit::Full;
        }

        self.queue.push_back(action);
        return Submit::Queued(self.queue.len());
    }

    pub fn poll(&mut self, now: Instant) -> Option<MascotAction> {
        if self.queue.is_empty() || !self.ready(now) {
            return None;
        }

        self.last_play = Some(now);
        return self.queue.pop_front();
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn set_limits(&mut self, gap: Duration, cap: usize) {
        self.gap = gap;
        self.cap = cap;
        self.queue.truncate(cap);
    }
}

/// Where a request came from; only chat is blocked by the kill switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Chat,
    Reaction,
    Test,
}

#[derive(Clone)]
pub struct MascotService {
    player: Arc<Mutex<Player>>,
    enabled: Arc<AtomicBool>,
    ai_enabled: Arc<AtomicBool>,
    brb_mode: Arc<AtomicBool>,
    mood: Arc<Mutex<MascotMood>>,
    prop: Arc<Mutex<MascotProp>>,
    model: Arc<Mutex<String>>,
    speech_seq: Arc<AtomicU64>,
    telemetry_seq: Arc<AtomicU64>,
    telemetry: Arc<Mutex<VecDeque<MascotTelemetryEntry>>>,
    mod_history: Arc<Mutex<ModerationHistory>>,
    live_speech_cooldown: Arc<Mutex<Duration>>,
}

impl MascotService {
    pub fn new(cfg: &MascotConfig) -> Self {
        let gap = Duration::from_secs_f64(cfg.gap_secs.max(0.0));
        return Self {
            player: Arc::new(Mutex::new(Player::new(gap, cfg.queue_cap))),
            enabled: Arc::new(AtomicBool::new(cfg.enabled)),
            ai_enabled: Arc::new(AtomicBool::new(true)),
            brb_mode: Arc::new(AtomicBool::new(false)),
            mood: Arc::default(),
            prop: Arc::default(),
            model: Arc::new(Mutex::new(DEFAULT_MASCOT_MODEL.into())),
            speech_seq: Arc::new(AtomicU64::new(1)),
            telemetry_seq: Arc::new(AtomicU64::new(1)),
            telemetry: Arc::default(),
            mod_history: Arc::default(),
            live_speech_cooldown: Arc::new(Mutex::new(Duration::from_secs_f64(
                cfg.live_speech_cooldown_secs.max(0.0),
            ))),
        };
    }

    /// Applies a changed gap, queue length, and live speech cooldown straight away.
    pub fn reconfigure(&self, cfg: &MascotConfig) {
        let gap = Duration::from_secs_f64(cfg.gap_secs.max(0.0));
        self.player
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_limits(gap, cfg.queue_cap);
        *self
            .live_speech_cooldown
            .lock()
            .unwrap_or_else(|e| e.into_inner()) =
            Duration::from_secs_f64(cfg.live_speech_cooldown_secs.max(0.0));
    }

    pub fn live_speech_cooldown(&self) -> Duration {
        return *self
            .live_speech_cooldown
            .lock()
            .unwrap_or_else(|e| e.into_inner());
    }

    pub fn enabled(&self) -> bool {
        return self.enabled.load(Ordering::Relaxed);
    }

    pub fn ai_enabled(&self) -> bool {
        return self.ai_enabled.load(Ordering::Relaxed);
    }

    pub fn brb_mode(&self) -> bool {
        return self.brb_mode.load(Ordering::Relaxed);
    }

    pub fn state(&self) -> MascotState {
        return MascotState {
            enabled: self.enabled(),
            ai_enabled: self.ai_enabled(),
            brb_mode: self.brb_mode(),
            mood: *self.mood.lock().unwrap_or_else(|e| e.into_inner()),
            prop: *self.prop.lock().unwrap_or_else(|e| e.into_inner()),
            model: self.model.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            telemetry: self
                .telemetry
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .cloned()
                .collect(),
        };
    }

    /// A choice saved earlier wins over the config default.
    pub async fn load(&self, storage: &Storage) -> Result<()> {
        if let Some(enabled) = storage.mascot_enabled().await? {
            self.enabled.store(enabled, Ordering::Relaxed);
        }

        if let Some(ai_enabled) = storage.mascot_ai_enabled().await? {
            self.ai_enabled.store(ai_enabled, Ordering::Relaxed);
        }

        if let Some(model) = storage.mascot_model().await? {
            *self.model.lock().unwrap_or_else(|e| e.into_inner()) = model;
        }

        return Ok(());
    }

    pub async fn set_model(&self, storage: &Storage, model: String) -> Result<Vec<Event>> {
        let clean = model.trim().to_string();
        if clean.is_empty() {
            return Ok(vec![]);
        }

        storage.set_mascot_model(&clean).await?;
        let mut guard = self.model.lock().unwrap_or_else(|e| e.into_inner());
        if *guard == clean {
            return Ok(vec![]);
        }

        *guard = clean.clone();
        return Ok(vec![Event::MascotModelChanged { model: clean }]);
    }

    pub async fn set_enabled(&self, storage: &Storage, enabled: bool) -> Result<Vec<Event>> {
        storage.set_mascot_enabled(enabled).await?;
        let was = self.enabled.swap(enabled, Ordering::Relaxed);
        if !enabled {
            self.player
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }

        return Ok(if was != enabled {
            vec![Event::MascotEnabledChanged { enabled }]
        } else {
            vec![]
        });
    }

    pub async fn set_ai_enabled(&self, storage: &Storage, enabled: bool) -> Result<Vec<Event>> {
        storage.set_mascot_ai_enabled(enabled).await?;
        let was = self.ai_enabled.swap(enabled, Ordering::Relaxed);
        return Ok(if was != enabled {
            vec![Event::MascotAiEnabledChanged { enabled }]
        } else {
            vec![]
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_telemetry(
        &self,
        source: MascotDecisionSource,
        summary: impl Into<String>,
        context: Option<String>,
        action: Option<MascotAction>,
        mood: Option<MascotMood>,
        prop: Option<MascotProp>,
        raw_speech: Option<String>,
        final_speech: Option<String>,
        blocked_reason: Option<String>,
        tokens: Option<(u64, u64)>,
    ) -> Event {
        let id = self.telemetry_seq.fetch_add(1, Ordering::Relaxed);
        let at_ms = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)) as i64;
        let entry = MascotTelemetryEntry {
            id,
            at_ms,
            source,
            summary: summary.into(),
            context,
            action,
            mood,
            prop,
            raw_speech,
            final_speech,
            blocked_reason,
            tokens_in: tokens.map(|(i, _)| i),
            tokens_out: tokens.map(|(_, o)| o),
        };

        let mut guard = self.telemetry.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_MASCOT_TELEMETRY {
            guard.pop_front();
        }

        guard.push_back(entry.clone());
        return Event::MascotTelemetry { entry };
    }

    pub fn clear_telemetry(&self) -> Event {
        self.telemetry
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        return Event::MascotTelemetryCleared;
    }

    pub fn set_brb_mode(&self, enabled: bool) -> Vec<Event> {
        let was = self.brb_mode.swap(enabled, Ordering::Relaxed);
        if was == enabled {
            return vec![];
        }

        let mut events = vec![Event::BrbModeChanged { enabled }];
        if enabled {
            events.extend(self.direct_tracked(
                MascotDecisionSource::Manual,
                "BRB mode enabled",
                None,
                Some(MascotAction::Wave),
                Some(MascotMood::Happy),
                Some(MascotProp::Coffee),
                Some("BRB mode on! I'll hang out with chat until you're back.".into()),
                &[],
                None,
                Instant::now(),
            ));
        } else {
            events.extend(self.direct_tracked(
                MascotDecisionSource::Manual,
                "BRB mode disabled",
                None,
                Some(MascotAction::Celebrate),
                Some(MascotMood::Excited),
                Some(MascotProp::None),
                Some("Welcome back! Let's get right back to it!".into()),
                &[],
                None,
                Instant::now(),
            ));
        }

        return events;
    }

    /// Emits a moderated directive updating mood, prop, action, and/or speech bubble.
    pub fn direct(
        &self,
        action: Option<MascotAction>,
        mood: Option<MascotMood>,
        prop: Option<MascotProp>,
        raw_speech: Option<String>,
        word_filter: &[String],
        now: Instant,
    ) -> Vec<Event> {
        return self.direct_tracked(
            MascotDecisionSource::Manual,
            "Manual directive",
            None,
            action,
            mood,
            prop,
            raw_speech,
            word_filter,
            None,
            now,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn direct_tracked(
        &self,
        source: MascotDecisionSource,
        summary: impl Into<String>,
        context: Option<String>,
        action: Option<MascotAction>,
        mood: Option<MascotMood>,
        prop: Option<MascotProp>,
        raw_speech: Option<String>,
        word_filter: &[String],
        tokens: Option<(u64, u64)>,
        now: Instant,
    ) -> Vec<Event> {
        if let Some(m) = mood {
            *self.mood.lock().unwrap_or_else(|e| e.into_inner()) = m;
        }

        if let Some(p) = prop {
            *self.prop.lock().unwrap_or_else(|e| e.into_inner()) = p;
        }

        let current_mood = *self.mood.lock().unwrap_or_else(|e| e.into_inner());
        let raw_copy = raw_speech.clone();
        let mut blocked_reason = None;
        let speech = raw_speech.and_then(|raw| {
            let mut history = self.mod_history.lock().unwrap_or_else(|e| e.into_inner());
            match moderation::moderate_speech(&raw, word_filter, &mut history, now) {
                Ok(text) => {
                    let id = self.speech_seq.fetch_add(1, Ordering::Relaxed);
                    let duration_secs = ((text.split_whitespace().count() as u32 / 3) + 5)
                        .clamp(DEFAULT_SPEECH_SECS, 12);
                    Some(MascotSpeech {
                        id,
                        text,
                        duration_secs,
                        mood: current_mood,
                    })
                }

                Err(reason) => {
                    tracing::warn!(?reason, "mascot speech blocked by moderation");
                    blocked_reason = Some(format!("{reason:?}"));
                    None
                }
            }
        });

        let final_speech = speech.as_ref().map(|s| s.text.clone());
        let mut out = Vec::new();
        if action.is_some() || mood.is_some() || prop.is_some() || speech.is_some() {
            out.push(Event::MascotDirect {
                action,
                mood,
                prop,
                speech,
            });
        }

        if !out.is_empty() || blocked_reason.is_some() || tokens.is_some() {
            out.push(self.record_telemetry(
                source,
                summary,
                context,
                action,
                mood,
                prop,
                raw_copy,
                final_speech,
                blocked_reason,
                tokens,
            ));
        }

        return out;
    }

    /// Events to publish right away; queued actions come out of `poll` later.
    pub fn submit(&self, action: MascotAction, source: Source, now: Instant) -> Vec<Event> {
        if source == Source::Chat && !self.enabled() {
            return vec![];
        }

        let outcome = self
            .player
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .submit(action, now);
        return match outcome {
            Submit::Play(action) => vec![Event::MascotPlay { action }],
            Submit::Queued(_) | Submit::Full => vec![],
        };
    }

    fn poll(&self, now: Instant) -> Option<Event> {
        let action = self
            .player
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .poll(now)?;
        return Some(Event::MascotPlay { action });
    }
}

fn message_reaction(m: &ChatMessage) -> Option<MascotAction> {
    return match m.kind {
        MessageKind::NewMember { .. }
        | MessageKind::MemberMilestone { .. }
        | MessageKind::MembershipGift { .. } => Some(MascotAction::Wave),

        MessageKind::SuperChat { .. } => Some(MascotAction::Dance),
        MessageKind::Text => None,
    };
}

/// How the mascot reacts to what happens on stream.
pub fn reaction(event: &Event) -> Option<MascotAction> {
    return match event {
        Event::ChatMessage { message } => message_reaction(message),
        Event::TaskDone { .. } => Some(MascotAction::Jump),
        Event::PomodoroPhaseChanged {
            phase: PomodoroPhase::Focus,
        } => Some(MascotAction::Wave),
        Event::PomodoroPhaseChanged { .. } => Some(MascotAction::Sleep),
        _ => None,
    };
}

/// Releases queued actions on schedule and reacts to stream events.
pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    let mut events = rt.bus.subscribe();
    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => {
                    if let Some(e) = rt.mascot.poll(Instant::now()) {
                        rt.bus.publish(e);
                    }
                }

                ev = events.recv() => match ev {
                    Ok(event) => {
                        if let Some(action) = reaction(&event) {
                            let mut published = rt.mascot.submit(action, Source::Reaction, Instant::now());
                            if !published.is_empty() {
                                published.push(rt.mascot.record_telemetry(
                                    MascotDecisionSource::StreamReaction,
                                    format!("Stream event triggered {action:?}"),
                                    Some(format!("{event:?}").chars().take(240).collect()),
                                    Some(action),
                                    None,
                                    None,
                                    None,
                                    None,
                                    None,
                                    None,
                                ));
                            }

                            for e in published {
                                rt.bus.publish(e);
                            }
                        }
                    }

                    Err(RecvError::Lagged(n)) => tracing::warn!(skipped = n, "mascot lagged"),
                    Err(RecvError::Closed) => return,
                },
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use MascotAction::*;
    use kyoshi_core::{Author, Badges, Platform, TaskId};

    const S: Duration = Duration::from_secs(1);

    fn player() -> Player {
        return Player::new(3 * S, 2);
    }

    #[test]
    fn first_action_plays_at_once_then_the_gap_applies_to_every_action() {
        let mut p = player();
        let t = Instant::now();
        assert_eq!(p.submit(Jump, t), Submit::Play(Jump));
        assert_eq!(
            p.submit(Wave, t + S),
            Submit::Queued(1),
            "a different action still waits for the shared gap"
        );
        assert_eq!(p.poll(t + 2 * S), None);
        assert_eq!(p.poll(t + 3 * S), Some(Wave));
        assert_eq!(
            p.submit(Dance, t + 7 * S),
            Submit::Play(Dance),
            "idle again after the gap"
        );
    }

    #[test]
    fn queue_is_capped_and_plays_in_order() {
        let mut p = player();
        let t = Instant::now();
        p.submit(Jump, t);
        assert_eq!(p.submit(Wave, t), Submit::Queued(1));
        assert_eq!(p.submit(Dance, t), Submit::Queued(2));
        assert_eq!(p.submit(Spin, t), Submit::Full);
        assert_eq!(p.poll(t + 3 * S), Some(Wave));
        assert_eq!(p.poll(t + 6 * S), Some(Dance));
        assert_eq!(p.poll(t + 9 * S), None);
    }

    #[test]
    fn new_submissions_do_not_jump_the_queue() {
        let mut p = player();
        let t = Instant::now();
        p.submit(Jump, t);
        p.submit(Wave, t);
        assert_eq!(p.submit(Spin, t + 3 * S), Submit::Queued(2));
        assert_eq!(p.poll(t + 3 * S), Some(Wave));
    }

    #[tokio::test]
    async fn kill_switch_blocks_chat_only_and_clears_the_queue() {
        let svc = MascotService::new(&MascotConfig::default());
        let storage = Storage::open_memory().await.unwrap();
        let t = Instant::now();
        assert_eq!(
            svc.submit(Jump, Source::Chat, t),
            [Event::MascotPlay { action: Jump }]
        );
        svc.submit(Wave, Source::Chat, t);

        let ev = svc.set_enabled(&storage, false).await.unwrap();
        assert_eq!(ev, [Event::MascotEnabledChanged { enabled: false }]);
        assert!(
            svc.set_enabled(&storage, false).await.unwrap().is_empty(),
            "no change, no event"
        );
        assert!(svc.submit(Spin, Source::Chat, t + 10 * S).is_empty());
        assert!(svc.poll(t + 10 * S).is_none(), "queued action was dropped");
        assert_eq!(svc.submit(Dance, Source::Reaction, t + 10 * S).len(), 1);
        assert_eq!(svc.submit(Sleep, Source::Test, t + 20 * S).len(), 1);

        svc.set_enabled(&storage, true).await.unwrap();
        assert!(svc.enabled());
    }

    #[tokio::test]
    async fn saved_choice_overrides_the_config_default() {
        let storage = Storage::open_memory().await.unwrap();
        let svc = MascotService::new(&MascotConfig::default());
        svc.set_enabled(&storage, false).await.unwrap();
        let fresh = MascotService::new(&MascotConfig::default());
        assert!(fresh.enabled());
        fresh.load(&storage).await.unwrap();
        assert!(!fresh.enabled());
    }

    fn chat(kind: MessageKind) -> Event {
        return Event::ChatMessage {
            message: ChatMessage {
                id: "1".into(),
                platform: Platform::YouTube,
                author: Author {
                    id: "a".into(),
                    name: "n".into(),
                    avatar_url: None,
                    badges: Badges::default(),
                },
                text: "x".into(),
                kind,
                published_at_ms: 1,
            },
        };
    }

    #[test]
    fn reactions_follow_the_prd() {
        assert_eq!(
            reaction(&chat(MessageKind::NewMember { level: None })),
            Some(Wave)
        );
        assert_eq!(
            reaction(&chat(MessageKind::MembershipGift { count: 3 })),
            Some(Wave)
        );
        let sc = MessageKind::SuperChat {
            amount_micros: 1,
            currency: "USD".into(),
            amount_display: "$1".into(),
            tier: 1,
        };
        assert_eq!(reaction(&chat(sc)), Some(Dance));
        assert_eq!(reaction(&chat(MessageKind::Text)), None);
        assert_eq!(reaction(&Event::TaskDone { id: TaskId(1) }), Some(Jump));
        assert_eq!(
            reaction(&Event::PomodoroPhaseChanged {
                phase: PomodoroPhase::ShortBreak
            }),
            Some(Sleep)
        );
        assert_eq!(
            reaction(&Event::PomodoroPhaseChanged {
                phase: PomodoroPhase::LongBreak
            }),
            Some(Sleep)
        );
        assert_eq!(
            reaction(&Event::PomodoroPhaseChanged {
                phase: PomodoroPhase::Focus
            }),
            Some(Wave)
        );
        assert_eq!(
            reaction(&Event::MascotPlay { action: Jump }),
            None,
            "its own output never triggers it"
        );
    }

    #[tokio::test]
    async fn direct_applies_moderation_and_brb_mode_toggles() {
        let storage = Storage::open_memory().await.unwrap();
        let svc = MascotService::new(&MascotConfig::default());
        assert!(svc.ai_enabled());
        let ev = svc.set_ai_enabled(&storage, false).await.unwrap();
        assert_eq!(ev, [Event::MascotAiEnabledChanged { enabled: false }]);

        let brb = svc.set_brb_mode(true);
        assert!(svc.brb_mode());
        assert!(matches!(brb[0], Event::BrbModeChanged { enabled: true }));
        assert_eq!(svc.state().prop, MascotProp::Coffee);

        let blocked = svc.direct(None, None, None, Some("!jump".into()), &[], Instant::now());
        assert!(
            !blocked
                .iter()
                .any(|e| matches!(e, Event::MascotDirect { .. }))
        );
        assert!(matches!(
            blocked.last(),
            Some(Event::MascotTelemetry { entry }) if entry.blocked_reason.is_some()
        ));

        let allowed = svc.direct(
            Some(MascotAction::Drink),
            Some(MascotMood::Happy),
            Some(MascotProp::WaterBottle),
            Some("Stay hydrated chat!".into()),
            &[],
            Instant::now(),
        );
        assert_eq!(allowed.len(), 2);
        assert_eq!(svc.state().prop, MascotProp::WaterBottle);
    }
}
