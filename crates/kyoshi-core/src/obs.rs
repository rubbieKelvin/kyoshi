use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObsStatus {
    /// `[obs] enabled` is off.
    #[default]
    Disabled,
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsState {
    pub status: ObsStatus,
    /// The program scene while connected.
    pub scene: Option<String>,
}

/// Things kyoshid can ask OBS to do. A `None` for `visible` or `enabled` means toggle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObsAction {
    SwitchScene {
        scene: String,
    },
    SetSourceVisible {
        scene: String,
        source: String,
        visible: Option<bool>,
    },
    SetFilterEnabled {
        source: String,
        filter: String,
        enabled: Option<bool>,
    },
}
