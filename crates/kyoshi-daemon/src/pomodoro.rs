use crate::config::PomodoroConfig;
use crate::runtime::Runtime;
use kyoshi_core::{Event, PomodoroAction, PomodoroPhase, PomodoroState, PomodoroStatus};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TICK: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub focus_secs: u32,
    pub short_break_secs: u32,
    pub long_break_secs: u32,
    pub rounds_before_long: u32,
    pub auto_start_next: bool,
}

impl From<&PomodoroConfig> for Settings {
    fn from(c: &PomodoroConfig) -> Self {
        let secs = |minutes: f64| ((minutes * 60.0).round() as u32).max(1);
        return Self {
            focus_secs: secs(c.focus_minutes),
            short_break_secs: secs(c.short_break_minutes),
            long_break_secs: secs(c.long_break_minutes),
            rounds_before_long: c.rounds_before_long.max(1),
            auto_start_next: c.auto_start_next,
        };
    }
}

/// What an operation did: whether the state changed and, if so, the phase it entered.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub changed: bool,
    pub entered: Option<PomodoroPhase>,
}

/// Pure state machine; the caller supplies the current time.
#[derive(Debug, Clone)]
pub struct Timer {
    cfg: Settings,
    st: PomodoroState,
}

impl Timer {
    pub fn new(cfg: Settings) -> Self {
        let mut t = Self {
            cfg,
            st: PomodoroState::default(),
        };
        t.st.rounds_before_long = cfg.rounds_before_long;
        t.enter(PomodoroPhase::Focus, 1, false, 0);
        return t;
    }

    pub fn state(&self) -> PomodoroState {
        return self.st;
    }

    /// Applies new lengths. An idle timer picks them up at once; one that is running or paused keeps the
    /// phase it is in and uses them from the next phase on.
    pub fn set_settings(&mut self, cfg: Settings, now_ms: i64) -> Change {
        let before = self.st;
        self.cfg = cfg;
        self.st.rounds_before_long = cfg.rounds_before_long;
        if self.st.status == PomodoroStatus::Idle {
            self.enter(self.st.phase, self.st.round, false, now_ms);
        }

        return Change {
            changed: self.st != before,
            entered: None,
        };
    }

    fn duration(&self, phase: PomodoroPhase) -> u32 {
        return match phase {
            PomodoroPhase::Focus => self.cfg.focus_secs,
            PomodoroPhase::ShortBreak => self.cfg.short_break_secs,
            PomodoroPhase::LongBreak => self.cfg.long_break_secs,
        };
    }

    fn next(&self) -> (PomodoroPhase, u32) {
        let round = self.st.round;
        return match self.st.phase {
            PomodoroPhase::Focus if round >= self.cfg.rounds_before_long => {
                (PomodoroPhase::LongBreak, round)
            }
            PomodoroPhase::Focus => (PomodoroPhase::ShortBreak, round),
            PomodoroPhase::ShortBreak => (PomodoroPhase::Focus, round + 1),
            PomodoroPhase::LongBreak => (PomodoroPhase::Focus, 1),
        };
    }

    fn enter(&mut self, phase: PomodoroPhase, round: u32, running: bool, now_ms: i64) {
        let duration = self.duration(phase);
        self.st.phase = phase;
        self.st.round = round;
        self.st.duration_secs = duration;
        self.st.remaining_secs = duration;
        self.st.status = if running {
            PomodoroStatus::Running
        } else {
            PomodoroStatus::Idle
        };
        self.st.ends_at_ms = running.then(|| now_ms + i64::from(duration) * 1000);
    }

    pub fn apply(&mut self, action: PomodoroAction, now_ms: i64) -> Change {
        match (action, self.st.status) {
            (PomodoroAction::Start, PomodoroStatus::Idle | PomodoroStatus::Paused) => {
                self.st.status = PomodoroStatus::Running;
                self.st.ends_at_ms = Some(now_ms + i64::from(self.st.remaining_secs) * 1000);
                return Change {
                    changed: true,
                    entered: None,
                };
            }

            (PomodoroAction::Pause, PomodoroStatus::Running) => {
                let left_ms = self.st.ends_at_ms.unwrap_or(now_ms) - now_ms;
                self.st.remaining_secs =
                    ((left_ms + 999) / 1000).clamp(1, i64::from(self.st.duration_secs)) as u32;
                self.st.status = PomodoroStatus::Paused;
                self.st.ends_at_ms = None;
                return Change {
                    changed: true,
                    entered: None,
                };
            }

            (PomodoroAction::Skip, status) => {
                let (phase, round) = self.next();
                self.enter(phase, round, status == PomodoroStatus::Running, now_ms);
                return Change {
                    changed: true,
                    entered: Some(phase),
                };
            }

            (PomodoroAction::Reset, _) => {
                let before = self.st;
                let was_focus = before.phase == PomodoroPhase::Focus;
                self.enter(PomodoroPhase::Focus, 1, false, now_ms);
                return Change {
                    changed: self.st != before,
                    entered: (!was_focus).then_some(PomodoroPhase::Focus),
                };
            }

            _ => return Change::default(),
        }
    }

    /// Moves on when the running phase has run out.
    pub fn tick(&mut self, now_ms: i64) -> Change {
        let Some(ends) = self.st.ends_at_ms else {
            return Change::default();
        };

        if now_ms < ends {
            return Change::default();
        }

        let (phase, round) = self.next();
        self.enter(phase, round, self.cfg.auto_start_next, now_ms);
        return Change {
            changed: true,
            entered: Some(phase),
        };
    }
}

fn events(change: Change, state: PomodoroState) -> Vec<Event> {
    if !change.changed {
        return vec![];
    }

    let mut out = vec![Event::PomodoroChanged { state }];
    if let Some(phase) = change.entered {
        out.push(Event::PomodoroPhaseChanged { phase });
    }

    return out;
}

/// Shared handle to the timer.
#[derive(Clone)]
pub struct PomodoroService {
    timer: Arc<Mutex<Timer>>,
}

impl PomodoroService {
    pub fn new(cfg: &PomodoroConfig) -> Self {
        return Self {
            timer: Arc::new(Mutex::new(Timer::new(Settings::from(cfg)))),
        };
    }

    pub fn state(&self) -> PomodoroState {
        return self.timer.lock().unwrap_or_else(|e| e.into_inner()).state();
    }

    pub fn apply(&self, action: PomodoroAction, now_ms: i64) -> Vec<Event> {
        let mut t = self.timer.lock().unwrap_or_else(|e| e.into_inner());
        let change = t.apply(action, now_ms);
        return events(change, t.state());
    }

    pub fn reconfigure(&self, cfg: &PomodoroConfig, now_ms: i64) -> Vec<Event> {
        let mut t = self.timer.lock().unwrap_or_else(|e| e.into_inner());
        let change = t.set_settings(Settings::from(cfg), now_ms);
        return events(change, t.state());
    }

    fn tick(&self, now_ms: i64) -> Vec<Event> {
        let mut t = self.timer.lock().unwrap_or_else(|e| e.into_inner());
        let change = t.tick(now_ms);
        return events(change, t.state());
    }
}

fn announcement(state: &PomodoroState) -> String {
    let minutes = (state.duration_secs as f64 / 60.0).round().max(1.0) as u32;
    return match state.phase {
        PomodoroPhase::Focus => format!(
            "Focus time! {minutes} min, round {}/{}.",
            state.round, state.rounds_before_long
        ),
        PomodoroPhase::ShortBreak => format!("Short break: {minutes} min."),
        PomodoroPhase::LongBreak => format!("Long break: {minutes} min. Nice work!"),
    };
}

/// Advances the timer as time passes and optionally announces phase changes in chat.
pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => {
                    for event in rt.pomodoro.tick(crate::notices::now_ms()) {
                        if let (Event::PomodoroPhaseChanged { .. }, true) = (&event, rt.cfg().pomodoro.announce_in_chat) {
                            rt.bot.send(&announcement(&rt.pomodoro.state()));
                        }

                        rt.bus.publish(event);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use PomodoroAction::*;
    use PomodoroPhase::*;
    use PomodoroStatus::*;

    fn cfg(auto: bool) -> Settings {
        return Settings {
            focus_secs: 100,
            short_break_secs: 20,
            long_break_secs: 60,
            rounds_before_long: 2,
            auto_start_next: auto,
        };
    }

    fn ms(secs: i64) -> i64 {
        return secs * 1000;
    }

    #[test]
    fn starts_idle_at_the_full_focus_length() {
        let t = Timer::new(cfg(true));
        let s = t.state();
        assert_eq!(
            (
                s.phase,
                s.status,
                s.round,
                s.duration_secs,
                s.remaining_secs,
                s.ends_at_ms
            ),
            (Focus, Idle, 1, 100, 100, None)
        );
        assert_eq!(s.rounds_before_long, 2);
    }

    #[test]
    fn start_pause_resume_keeps_the_remaining_time() {
        let mut t = Timer::new(cfg(true));
        assert!(t.apply(Start, ms(10)).changed);
        assert_eq!(t.state().ends_at_ms, Some(ms(110)));
        assert_eq!(t.apply(Start, ms(20)), Change::default(), "already running");

        assert!(t.apply(Pause, ms(40)).changed);
        let s = t.state();
        assert_eq!(
            (s.status, s.remaining_secs, s.ends_at_ms),
            (Paused, 70, None)
        );
        assert_eq!(t.apply(Pause, ms(50)), Change::default());
        assert_eq!(
            t.tick(ms(9_999)),
            Change::default(),
            "paused timers never advance"
        );

        t.apply(Start, ms(1_000));
        assert_eq!(t.state().ends_at_ms, Some(ms(1_070)));
    }

    #[test]
    fn pause_rounds_partial_seconds_up() {
        let mut t = Timer::new(cfg(true));
        t.apply(Start, 0);
        t.apply(Pause, 10_400);
        assert_eq!(t.state().remaining_secs, 90);
    }

    #[test]
    fn full_cycle_with_a_long_break_after_the_configured_rounds() {
        let mut t = Timer::new(cfg(true));
        t.apply(Start, 0);
        let mut now = 0;
        let mut seen = Vec::new();
        for _ in 0..5 {
            now = t.state().ends_at_ms.unwrap();
            let c = t.tick(now);
            let s = t.state();
            seen.push((c.entered.unwrap(), s.round, s.duration_secs, s.status));
        }

        assert_eq!(
            seen,
            [
                (ShortBreak, 1, 20, Running),
                (Focus, 2, 100, Running),
                (LongBreak, 2, 60, Running),
                (Focus, 1, 100, Running),
                (ShortBreak, 1, 20, Running)
            ]
        );
        assert!(now > 0);
    }

    #[test]
    fn without_auto_start_each_phase_waits_for_start() {
        let mut t = Timer::new(cfg(false));
        t.apply(Start, 0);
        let c = t.tick(ms(100));
        assert_eq!(c.entered, Some(ShortBreak));
        let s = t.state();
        assert_eq!((s.status, s.ends_at_ms, s.remaining_secs), (Idle, None, 20));
        assert_eq!(t.tick(ms(500)), Change::default());
        t.apply(Start, ms(500));
        assert_eq!(t.state().ends_at_ms, Some(ms(520)));
    }

    #[test]
    fn tick_before_the_end_does_nothing() {
        let mut t = Timer::new(cfg(true));
        t.apply(Start, 0);
        assert_eq!(t.tick(ms(99)), Change::default());
        assert!(t.tick(ms(100)).changed);
    }

    #[test]
    fn skip_moves_on_and_keeps_running_state() {
        let mut t = Timer::new(cfg(true));
        let c = t.apply(Skip, 0);
        assert_eq!(c.entered, Some(ShortBreak));
        assert_eq!(
            (t.state().status, t.state().remaining_secs),
            (Idle, 20),
            "idle stays idle"
        );

        t.apply(Start, ms(5));
        t.apply(Skip, ms(10));
        let s = t.state();
        assert_eq!(
            (s.phase, s.round, s.status, s.ends_at_ms),
            (Focus, 2, Running, Some(ms(110)))
        );

        t.apply(Pause, ms(20));
        t.apply(Skip, ms(30));
        assert_eq!(
            (t.state().phase, t.state().status),
            (LongBreak, Idle),
            "paused skip starts fresh and idle"
        );
    }

    #[test]
    fn reset_returns_to_the_first_focus_round() {
        let mut t = Timer::new(cfg(true));
        assert!(!t.apply(Reset, 0).changed, "already fresh");
        t.apply(Start, 0);
        t.apply(Skip, ms(5));
        let c = t.apply(Reset, ms(6));
        assert_eq!(
            c,
            Change {
                changed: true,
                entered: Some(Focus)
            }
        );
        let s = t.state();
        assert_eq!(
            (s.phase, s.status, s.round, s.remaining_secs),
            (Focus, Idle, 1, 100)
        );
        t.apply(Start, ms(7));
        let c = t.apply(Reset, ms(8));
        assert_eq!(
            c,
            Change {
                changed: true,
                entered: None
            },
            "still in focus, so no phase change"
        );
    }

    #[test]
    fn new_lengths_apply_at_once_when_idle_and_from_the_next_phase_otherwise() {
        let mut t = Timer::new(cfg(true));
        let longer = Settings {
            focus_secs: 200,
            short_break_secs: 40,
            rounds_before_long: 3,
            ..cfg(true)
        };
        assert_eq!(
            t.set_settings(longer, 0),
            Change {
                changed: true,
                entered: None
            }
        );
        let s = t.state();
        assert_eq!(
            (s.duration_secs, s.remaining_secs, s.rounds_before_long),
            (200, 200, 3),
            "idle: the shown time updates"
        );

        let mut t = Timer::new(cfg(true));
        t.apply(Start, 0);
        t.set_settings(longer, ms(10));
        let s = t.state();
        assert_eq!(
            (s.duration_secs, s.ends_at_ms),
            (100, Some(ms(100))),
            "running: this phase is untouched"
        );
        t.tick(ms(100));
        assert_eq!(
            t.state().duration_secs,
            40,
            "the next phase uses the new length"
        );
        assert_eq!(
            t.set_settings(longer, ms(110)),
            Change::default(),
            "no change, no event"
        );
    }

    #[test]
    fn settings_from_config_round_and_clamp() {
        let c = PomodoroConfig {
            focus_minutes: 0.1,
            short_break_minutes: 0.0,
            rounds_before_long: 0,
            ..Default::default()
        };
        let s = Settings::from(&c);
        assert_eq!(
            (s.focus_secs, s.short_break_secs, s.rounds_before_long),
            (6, 1, 1)
        );
    }

    #[test]
    fn service_emits_state_and_phase_events() {
        let svc = PomodoroService::new(&PomodoroConfig {
            focus_minutes: 0.5,
            ..Default::default()
        });
        assert!(svc.apply(Pause, 0).is_empty(), "no change, no events");
        let ev = svc.apply(Start, 0);
        assert!(matches!(ev.as_slice(), [Event::PomodoroChanged { .. }]));
        let ev = svc.apply(Skip, 1_000);
        assert!(matches!(
            ev.as_slice(),
            [
                Event::PomodoroChanged { .. },
                Event::PomodoroPhaseChanged { phase: ShortBreak }
            ]
        ));
    }

    #[test]
    fn announcements_read_naturally() {
        let mut s = PomodoroState {
            duration_secs: 1500,
            round: 2,
            rounds_before_long: 4,
            ..Default::default()
        };
        assert_eq!(announcement(&s), "Focus time! 25 min, round 2/4.");
        s.phase = ShortBreak;
        s.duration_secs = 300;
        assert_eq!(announcement(&s), "Short break: 5 min.");
    }
}
