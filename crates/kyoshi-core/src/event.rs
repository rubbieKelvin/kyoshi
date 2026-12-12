use crate::accounts::{AuthState, SecretsState};
use crate::chat::ChatMessage;
use crate::commands::CommandInfo;
use crate::health::HealthState;
use crate::hud::HudLayout;
use crate::mascot::{MascotAction, MascotMood, MascotProp, MascotSpeech, MascotTelemetryEntry};
use crate::notice::{Notice, NoticeId};
use crate::obs::ObsState;
use crate::pomodoro::{PomodoroPhase, PomodoroState};
use crate::quota::QuotaState;
use crate::session::{ScreenSnapshotInfo, SessionInfo, SessionState};
use crate::settings::SettingInfo;
use crate::state::DaemonInfo;
use crate::summary::{Answer, SummaryState};
use crate::theme::Theme;
use crate::todo::{Task, TaskId};
use crate::voice::VoiceState;
use crate::youtube::YoutubeState;
use serde::{Deserialize, Serialize};

/// Everything that changes state is published as an event on the bus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A new session is open; replaces everything session-scoped a client mirrors.
    SessionOpened {
        state: Box<SessionState>,
    },
    /// The open session's title, topic, status or sources changed.
    SessionChanged {
        info: SessionInfo,
    },
    ChatMessage {
        message: ChatMessage,
    },
    MessageHidden {
        id: String,
        hidden: bool,
    },
    MessageHighlighted {
        id: String,
        highlighted: bool,
    },
    MessagePinned {
        id: Option<String>,
    },
    WordFilterChanged {
        words: Vec<String>,
    },
    TaskAdded {
        task: Task,
    },
    TaskDone {
        id: TaskId,
    },
    TaskRemoved {
        id: TaskId,
    },
    TaskActivated {
        id: Option<TaskId>,
    },
    TasksReordered {
        order: Vec<TaskId>,
    },
    TaskHighlighted {
        id: TaskId,
    },
    TodoExpanded {
        seconds: u32,
    },
    NoticeAdded {
        notice: Notice,
    },
    NoticeRemoved {
        id: NoticeId,
    },
    /// Any timer change; carries the full state.
    PomodoroChanged {
        state: PomodoroState,
    },
    /// Fires only when the phase changes, for reactions such as the mascot.
    PomodoroPhaseChanged {
        phase: PomodoroPhase,
    },
    PomodoroHighlighted,
    /// Played now; the daemon spaces these out, so overlays can just play them.
    MascotPlay {
        action: MascotAction,
    },
    /// The pointer on the main display, in thousandths of its width and height; momentary, so overlays can look at it.
    MascotCursor {
        x: i16,
        y: i16,
    },
    MascotEnabledChanged {
        enabled: bool,
    },
    MascotAiEnabledChanged {
        enabled: bool,
    },
    BrbModeChanged {
        enabled: bool,
    },
    MascotModelChanged {
        model: String,
    },
    /// Rich mascot directive (mood, prop, action, and/or moderated speech bubble).
    MascotDirect {
        action: Option<MascotAction>,
        mood: Option<MascotMood>,
        prop: Option<MascotProp>,
        speech: Option<MascotSpeech>,
    },
    MascotTelemetry {
        entry: MascotTelemetryEntry,
    },
    MascotTelemetryCleared,
    QuotaChanged {
        state: QuotaState,
    },
    ObsChanged {
        state: ObsState,
    },
    YoutubeChanged {
        state: YoutubeState,
    },
    VoiceChanged {
        state: VoiceState,
    },
    /// The open session's summaries or spend changed.
    SummaryChanged {
        state: SummaryState,
    },
    HealthChanged {
        state: HealthState,
    },
    ThemeChanged {
        theme: Theme,
    },
    HudLayoutChanged {
        layout: HudLayout,
    },
    /// A viewer asked `!whatsup` or `!about`; the answer is momentary, so it is not in the snapshot.
    AnswerShown {
        answer: Answer,
    },
    /// The effective chat commands changed (edited in the app or in the config file).
    CommandsChanged {
        commands: Vec<CommandInfo>,
    },
    AuthChanged {
        auth: AuthState,
    },
    SecretsChanged {
        secrets: SecretsState,
    },
    /// A setting changed (in the app or in the config file). `info` carries what clients derive from them.
    SettingsChanged {
        settings: Vec<SettingInfo>,
        info: DaemonInfo,
    },
    /// A new compressed screenshot and its derived visual context were logged to the open session.
    ScreenContextUpdated {
        snapshot: ScreenSnapshotInfo,
    },
}
