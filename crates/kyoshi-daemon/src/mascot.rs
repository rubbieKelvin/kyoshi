use crate::config::MascotConfig;
use crate::runtime::Runtime;
use crate::storage::{Result, Storage};
use kyoshi_core::{ChatMessage, Event, MascotAction, MessageKind, PomodoroPhase};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;

const TICK: Duration = Duration::from_millis(100);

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
        return Self { gap, cap, queue: VecDeque::new(), last_play: None };
    }

    fn ready(&self, now: Instant) -> bool {
        return self.last_play.is_none_or(|t| now.saturating_duration_since(t) >= self.gap);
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
}

impl MascotService {
    pub fn new(cfg: &MascotConfig) -> Self {
        let gap = Duration::from_secs_f64(cfg.gap_secs.max(0.0));
        return Self {
            player: Arc::new(Mutex::new(Player::new(gap, cfg.queue_cap))),
            enabled: Arc::new(AtomicBool::new(cfg.enabled)),
        };
    }

    /// Applies a changed gap and queue length straight away.
    pub fn reconfigure(&self, cfg: &MascotConfig) {
        let gap = Duration::from_secs_f64(cfg.gap_secs.max(0.0));
        self.player.lock().unwrap_or_else(|e| e.into_inner()).set_limits(gap, cfg.queue_cap);
    }

    pub fn enabled(&self) -> bool {
        return self.enabled.load(Ordering::Relaxed);
    }

    /// A choice saved earlier wins over the config default.
    pub async fn load(&self, storage: &Storage) -> Result<()> {
        if let Some(enabled) = storage.mascot_enabled().await? {
            self.enabled.store(enabled, Ordering::Relaxed);
        }
        return Ok(());
    }

    pub async fn set_enabled(&self, storage: &Storage, enabled: bool) -> Result<Vec<Event>> {
        storage.set_mascot_enabled(enabled).await?;
        let was = self.enabled.swap(enabled, Ordering::Relaxed);
        if !enabled {
            self.player.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
        return Ok(if was != enabled { vec![Event::MascotEnabledChanged { enabled }] } else { vec![] });
    }

    /// Events to publish right away; queued actions come out of `poll` later.
    pub fn submit(&self, action: MascotAction, source: Source, now: Instant) -> Vec<Event> {
        if source == Source::Chat && !self.enabled() {
            return vec![];
        }
        let outcome = self.player.lock().unwrap_or_else(|e| e.into_inner()).submit(action, now);
        return match outcome {
            Submit::Play(action) => vec![Event::MascotPlay { action }],
            Submit::Queued(_) | Submit::Full => vec![],
        };
    }

    fn poll(&self, now: Instant) -> Option<Event> {
        let action = self.player.lock().unwrap_or_else(|e| e.into_inner()).poll(now)?;
        return Some(Event::MascotPlay { action });
    }
}

fn message_reaction(m: &ChatMessage) -> Option<MascotAction> {
    return match m.kind {
        MessageKind::NewMember { .. } | MessageKind::MemberMilestone { .. } | MessageKind::MembershipGift { .. } => {
            Some(MascotAction::Wave)
        }
        MessageKind::SuperChat { .. } => Some(MascotAction::Dance),
        MessageKind::Text => None,
    };
}

/// How the mascot reacts to what happens on stream.
pub fn reaction(event: &Event) -> Option<MascotAction> {
    return match event {
        Event::ChatMessage { message } => message_reaction(message),
        Event::TaskDone { .. } => Some(MascotAction::Jump),
        Event::PomodoroPhaseChanged { phase: PomodoroPhase::Focus } => Some(MascotAction::Wave),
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
                            for e in rt.mascot.submit(action, Source::Reaction, Instant::now()) {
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
    use kyoshi_core::{Author, Badges, Platform, TaskId};
    use MascotAction::*;

    const S: Duration = Duration::from_secs(1);

    fn player() -> Player {
        return Player::new(3 * S, 2);
    }

    #[test]
    fn first_action_plays_at_once_then_the_gap_applies_to_every_action() {
        let mut p = player();
        let t = Instant::now();
        assert_eq!(p.submit(Jump, t), Submit::Play(Jump));
        assert_eq!(p.submit(Wave, t + S), Submit::Queued(1), "a different action still waits for the shared gap");
        assert_eq!(p.poll(t + 2 * S), None);
        assert_eq!(p.poll(t + 3 * S), Some(Wave));
        assert_eq!(p.submit(Dance, t + 7 * S), Submit::Play(Dance), "idle again after the gap");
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
        assert_eq!(svc.submit(Jump, Source::Chat, t), [Event::MascotPlay { action: Jump }]);
        svc.submit(Wave, Source::Chat, t);

        let ev = svc.set_enabled(&storage, false).await.unwrap();
        assert_eq!(ev, [Event::MascotEnabledChanged { enabled: false }]);
        assert!(svc.set_enabled(&storage, false).await.unwrap().is_empty(), "no change, no event");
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
                author: Author { id: "a".into(), name: "n".into(), avatar_url: None, badges: Badges::default() },
                text: "x".into(),
                kind,
                published_at_ms: 1,
            },
        };
    }

    #[test]
    fn reactions_follow_the_prd() {
        assert_eq!(reaction(&chat(MessageKind::NewMember { level: None })), Some(Wave));
        assert_eq!(reaction(&chat(MessageKind::MembershipGift { count: 3 })), Some(Wave));
        let sc = MessageKind::SuperChat { amount_micros: 1, currency: "USD".into(), amount_display: "$1".into(), tier: 1 };
        assert_eq!(reaction(&chat(sc)), Some(Dance));
        assert_eq!(reaction(&chat(MessageKind::Text)), None);
        assert_eq!(reaction(&Event::TaskDone { id: TaskId(1) }), Some(Jump));
        assert_eq!(reaction(&Event::PomodoroPhaseChanged { phase: PomodoroPhase::ShortBreak }), Some(Sleep));
        assert_eq!(reaction(&Event::PomodoroPhaseChanged { phase: PomodoroPhase::LongBreak }), Some(Sleep));
        assert_eq!(reaction(&Event::PomodoroPhaseChanged { phase: PomodoroPhase::Focus }), Some(Wave));
        assert_eq!(reaction(&Event::MascotPlay { action: Jump }), None, "its own output never triggers it");
    }
}
