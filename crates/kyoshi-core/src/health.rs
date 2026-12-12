use crate::accounts::AuthAccount;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
    /// Works, or isn't needed, but worth knowing about.
    Warning,
    /// Will stop something from working during the stream.
    Problem,
}

/// What a client can offer to fix a problem. The daemon runs some; the app opens System Settings itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HealthFix {
    SignIn {
        account: AuthAccount,
    },
    /// Shows macOS's own prompt for microphone access.
    RequestMicrophone,
    OpenMicrophoneSettings,
    /// Downloads the speech model for the chosen language.
    PrepareSpeech,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthItem {
    pub id: String,
    pub label: String,
    pub status: HealthStatus,
    pub detail: Option<String>,
    pub fix: Option<HealthFix>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthState {
    pub items: Vec<HealthItem>,
    /// When the checks last finished; None until the first run.
    pub checked_at_ms: Option<i64>,
    pub checking: bool,
}

impl HealthState {
    /// How many items are problems, and how many are warnings.
    pub fn counts(&self) -> (usize, usize) {
        let n = |s| self.items.iter().filter(|i| i.status == s).count();
        return (n(HealthStatus::Problem), n(HealthStatus::Warning));
    }
}
