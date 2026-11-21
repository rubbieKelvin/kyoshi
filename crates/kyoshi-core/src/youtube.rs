use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YoutubeStatus {
    /// No `[youtube] client_id` in the config.
    #[default]
    NotConfigured,
    /// Configured, but not reading a chat right now.
    Disconnected,
    Connecting,
    /// Receiving chat from a live broadcast.
    Live,
    /// The broadcast's chat ended.
    Ended,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct YoutubeState {
    pub status: YoutubeStatus,
    /// Why it is disconnected, when known.
    pub detail: Option<String>,
    /// Whether a bot account is signed in and its sender is running.
    pub bot_ready: bool,
}
