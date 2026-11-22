use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceStatus {
    /// Not recording: not live, or the voice log is turned off.
    #[default]
    Idle,
    /// The helper is starting or downloading speech assets.
    Starting,
    Listening,
    /// Paused by the streamer.
    Paused,
    /// Microphone access was refused; fix it in System Settings.
    NeedsPermission,
    /// The helper stopped unexpectedly and will be started again.
    Restarting,
    /// The helper binary could not be found or started.
    Unavailable,
    /// The helper reported an error it can't recover from, such as an unsupported language.
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceState {
    pub status: VoiceStatus,
    pub detail: Option<String>,
    /// How many times the helper has been restarted since it last ran steadily.
    pub restarts: u32,
}
