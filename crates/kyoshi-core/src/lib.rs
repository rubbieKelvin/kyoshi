//! Events, commands and state shared by kyoshid and the Kyoshi app.

pub mod accounts;
pub mod chat;
pub mod client;
pub mod command;
pub mod commands;
pub mod event;
pub mod health;
pub mod hud;
pub mod logs;
pub mod mascot;
pub mod notice;
pub mod obs;
pub mod paths;
pub mod pomodoro;
pub mod protocol;
pub mod quota;
pub mod session;
pub mod settings;
pub mod state;
pub mod summary;
pub mod theme;
pub mod todo;
pub mod voice;
pub mod youtube;

pub use accounts::{
    AuthAccount, AuthEntry, AuthState, Secret, SecretKind, SecretsState, SignInStatus,
};
pub use chat::{Author, Badges, ChatEntry, ChatMessage, MessageKind, Platform, Role};
pub use client::{Client, ClientError, Sender};
pub use command::{Command, ModerationAction};
pub use commands::{CommandAction, CommandInfo, CommandPatch, CustomCommandSpec};
pub use event::Event;
pub use health::{HealthFix, HealthItem, HealthState, HealthStatus};
pub use hud::{
    BrbBackground, BrbBackgroundKind, HudAlign, HudLayout, HudWidgetConfig, HudWidgetId, HudZone,
};
pub use logs::{
    CommandLine, DaemonLine, LogLevel, LogQuery, LogResult, SummaryLine, TranscriptLine,
};
pub use pomodoro::{PomodoroAction, PomodoroPhase, PomodoroState, PomodoroStatus};
pub use session::{
    PreviousSession, ScreenSnapshotInfo, SessionId, SessionInfo, SessionSource, SessionState,
    SessionStatus, SessionSummary,
};

pub use mascot::{
    MascotAction, MascotDecisionSource, MascotMood, MascotProp, MascotSpeech, MascotState,
    MascotTelemetryEntry,
};

pub use notice::{Notice, NoticeId, NoticeMode};
pub use obs::{ObsAction, ObsState, ObsStatus};
pub use protocol::{ClientMessage, CommandError, ServerMessage};
pub use quota::QuotaState;
pub use settings::{SettingApply, SettingInfo, SettingKind, SettingValue};
pub use state::{DaemonInfo, HotkeyBindings, StateSnapshot};
pub use summary::{Answer, AnswerKind, SummaryInfo, SummaryState};
pub use theme::Theme;
pub use todo::{Task, TaskId, TodoList};
pub use voice::{VoiceState, VoiceStatus};
pub use youtube::{YoutubeState, YoutubeStatus};

/// Bumped on any breaking change to the socket protocol.
pub const PROTOCOL_VERSION: u32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(text: &str, kind: MessageKind) -> ChatMessage {
        return ChatMessage {
            id: "m1".into(),
            platform: Platform::YouTube,
            author: Author {
                id: "c1".into(),
                name: "viewer".into(),
                avatar_url: None,
                badges: Badges {
                    member: true,
                    ..Default::default()
                },
            },
            text: text.into(),
            kind,
            published_at_ms: 1,
        };
    }

    #[test]
    fn roles_order_and_badges() {
        assert!(
            Role::Owner > Role::Moderator
                && Role::Moderator > Role::Member
                && Role::Member > Role::Everyone
        );
        assert_eq!(
            Badges {
                member: true,
                moderator: true,
                ..Default::default()
            }
            .role(),
            Role::Moderator
        );
        assert_eq!(Badges::default().role(), Role::Everyone);
    }

    #[test]
    fn command_detection_ignores_super_chats() {
        assert!(msg("!help", MessageKind::Text).is_command());
        let sc = MessageKind::SuperChat {
            amount_micros: 1,
            currency: "USD".into(),
            amount_display: "$1".into(),
            tier: 1,
        };
        assert!(!msg("!help", sc).is_command());
    }

    #[test]
    fn event_roundtrip() {
        let e = Event::ChatMessage {
            message: msg("hi", MessageKind::NewMember { level: None }),
        };
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains("\"type\":\"chat_message\""));
        assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), e);
        let t = Event::TaskDone { id: TaskId(3) };
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            r#"{"type":"task_done","id":3}"#
        );
    }

    #[test]
    fn protocol_roundtrip() {
        let c = ClientMessage::Request {
            id: 7,
            command: Command::AddTask { title: "x".into() },
        };
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<ClientMessage>(&json).unwrap(), c);
        let s = ServerMessage::Response {
            id: 7,
            result: Err(CommandError::NotFound),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<ServerMessage>(&json).unwrap(), s);
        let snap = ServerMessage::Snapshot {
            snapshot: StateSnapshot::default(),
        };
        let json = serde_json::to_string(&snap).unwrap();
        assert_eq!(serde_json::from_str::<ServerMessage>(&json).unwrap(), snap);
    }
}
