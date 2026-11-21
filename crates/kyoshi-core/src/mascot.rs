use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MascotAction {
    Jump,
    Wave,
    Dance,
    Spin,
    /// Naps until the next action.
    Sleep,
}

/// The kill switch: when disabled, viewers can't trigger the mascot from chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MascotState {
    pub enabled: bool,
}

impl Default for MascotState {
    fn default() -> Self {
        return Self { enabled: true };
    }
}
