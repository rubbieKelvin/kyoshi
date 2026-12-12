use crate::accounts::{AuthAccount, Secret, SecretKind};
use crate::chat::{MessageKind, Role};
use crate::commands::{CommandPatch, CustomCommandSpec};
use crate::hud::HudLayout;
use crate::mascot::{MascotAction, MascotMood, MascotProp};
use crate::notice::{NoticeId, NoticeMode};
use crate::obs::ObsAction;
use crate::pomodoro::PomodoroAction;
use crate::session::SessionId;
use crate::settings::SettingValue;
use crate::todo::TaskId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModerationAction {
    Hide,
    Unhide,
    Highlight,
    Unhighlight,
    Pin,
    Unpin,
}

/// Requests a client (app, CLI, overlay admin) can send to kyoshid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Takes the planned session live now; how streams start in manual mode.
    StartSession,
    /// Ends the live session at once and opens a new planned one.
    EndSession,
    /// Renames the open session or sets its topic; None leaves a field as it is.
    UpdateSession {
        title: Option<String>,
        topic: Option<String>,
    },
    /// Copies the previous session's unfinished tasks and lasting notices into the planned one.
    CarryOver,
    /// Deletes an ended session and everything recorded in it.
    DeleteSession {
        id: SessionId,
    },
    AddTask {
        title: String,
    },
    CompleteTask {
        id: TaskId,
    },
    RemoveTask {
        id: TaskId,
    },
    /// Ticks off the active task and promotes the next; what the tick-task hotkey sends.
    CompleteActiveTask,
    SetActiveTask {
        id: Option<TaskId>,
    },
    ReorderTasks {
        order: Vec<TaskId>,
    },
    Moderate {
        message_id: String,
        action: ModerationAction,
    },
    SetWordFilter {
        words: Vec<String>,
    },
    /// Injects a fake chat message through the normal ingest path; for testing without a stream.
    SimulateChat {
        name: String,
        role: Role,
        text: String,
        #[serde(default = "text_kind")]
        kind: MessageKind,
    },
    /// `duration_secs` of None keeps the notice until removed.
    AddNotice {
        text: String,
        mode: NoticeMode,
        duration_secs: Option<u64>,
    },
    RemoveNotice {
        id: NoticeId,
    },
    ClearNotices,
    Pomodoro {
        action: PomodoroAction,
    },
    /// Queues an action as if triggered by the app; works even with the kill switch on.
    PlayMascot {
        action: MascotAction,
    },
    SetMascotEnabled {
        enabled: bool,
    },
    SetMascotAiEnabled {
        enabled: bool,
    },
    SetBrbMode {
        enabled: bool,
    },
    MascotSpeak {
        text: String,
        #[serde(default)]
        mood: Option<MascotMood>,
        #[serde(default)]
        prop: Option<MascotProp>,
    },
    MascotSetProp {
        prop: MascotProp,
    },
    MascotSetMood {
        mood: MascotMood,
    },
    SetMascotModel {
        model: String,
    },
    ClearMascotTelemetry,
    Obs {
        action: ObsAction,
    },
    /// Deletes a chat message on YouTube through the bot (moderator) account; costs quota.
    DeleteMessage {
        message_id: String,
    },
    /// Edits a built-in or custom chat command in the config file and applies it at once.
    UpdateCommand {
        name: String,
        patch: CommandPatch,
    },
    AddCustomCommand {
        spec: CustomCommandSpec,
    },
    DeleteCustomCommand {
        name: String,
    },
    /// Sets one configuration key in the config file; it takes effect at once unless the setting needs a restart.
    SetSetting {
        key: String,
        value: SettingValue,
    },
    /// Removes a key from the config file so its default applies again.
    ResetSetting {
        key: String,
    },
    /// Updates the unified HUD overlay layout and broadcasts it to connected overlays.
    SetHudLayout {
        layout: HudLayout,
    },
    /// Resets the unified HUD overlay layout back to defaults.
    ResetHudLayout,
    /// Stores a secret in the macOS Keychain. It is never sent back; only whether it is set is.
    SetSecret {
        kind: SecretKind,
        value: Secret,
    },
    ClearSecret {
        kind: SecretKind,
    },
    /// Opens the browser for the Google sign-in. Progress comes back as `AuthChanged` events.
    SignIn {
        account: AuthAccount,
    },
    /// Forgets the account's sign-in.
    SignOut {
        account: AuthAccount,
    },
    /// Looks for the live broadcast now and starts reading its chat.
    ConnectYoutube,
    DisconnectYoutube,
    /// Pauses or resumes the voice log; while paused nothing is recorded or transcribed.
    SetVoicePaused {
        paused: bool,
    },
    /// Pauses the voice log if it is running and resumes it if it is paused; what the hotkey sends.
    ToggleVoicePaused,
    /// Runs the readiness checks now (tokens, keys, OBS, microphone, speech model).
    CheckHealth,
    /// Shows macOS's microphone prompt, then rechecks.
    RequestMicrophone,
    /// Downloads the speech model for the configured language, then rechecks.
    PrepareSpeech,
    /// Captures a compressed screenshot now and derives visual context for the current session.
    CaptureScreenNow,
    /// Deletes a session's transcript, summaries and cached answers; None is the open session. It can't
    /// recall what DeepSeek already received.
    WipeVoiceLog {
        #[serde(default)]
        session: Option<SessionId>,
    },
    /// Restarts kyoshid, for the settings that need it.
    RestartDaemon,
    /// Shuts kyoshid down cleanly; the app asks this when you quit and choose to stop it too.
    StopDaemon,
    GetSnapshot,
}

fn text_kind() -> MessageKind {
    return MessageKind::Text;
}
