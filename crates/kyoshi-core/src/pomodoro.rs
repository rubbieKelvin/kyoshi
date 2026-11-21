use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroStatus {
    /// Waiting at the start of a phase.
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroAction {
    /// Starts, or resumes when paused.
    Start,
    Pause,
    /// Jumps to the next phase, keeping the timer running if it was.
    Skip,
    Reset,
}

/// Clients count down from `ends_at_ms` while running, so no per-second events are needed
/// and reloading an overlay never disturbs the timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PomodoroState {
    pub phase: PomodoroPhase,
    pub status: PomodoroStatus,
    /// Current focus round, starting at 1; breaks keep the round they follow.
    pub round: u32,
    pub rounds_before_long: u32,
    pub duration_secs: u32,
    /// Time left while idle or paused; stale while running.
    pub remaining_secs: u32,
    /// Unix milliseconds; set only while running.
    pub ends_at_ms: Option<i64>,
}

impl Default for PomodoroState {
    fn default() -> Self {
        return Self {
            phase: PomodoroPhase::Focus,
            status: PomodoroStatus::Idle,
            round: 1,
            rounds_before_long: 4,
            duration_secs: 25 * 60,
            remaining_secs: 25 * 60,
            ends_at_ms: None,
        };
    }
}
