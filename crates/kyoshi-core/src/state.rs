use crate::chat::ChatEntry;
use crate::mascot::MascotState;
use crate::notice::Notice;
use crate::obs::ObsState;
use crate::pomodoro::PomodoroState;
use crate::quota::QuotaState;
use crate::todo::TodoList;
use serde::{Deserialize, Serialize};

/// Full state sent on connect so a reloaded client catches up at once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub chat: Vec<ChatEntry>,
    pub pinned: Option<String>,
    pub word_filter: Vec<String>,
    pub todo: TodoList,
    pub notices: Vec<Notice>,
    pub pomodoro: PomodoroState,
    pub mascot: MascotState,
    pub quota: QuotaState,
    pub obs: ObsState,
}
