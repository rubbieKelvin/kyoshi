use crate::chat::{ChatEntry, Platform};
use crate::notice::Notice;
use crate::summary::SummaryState;
use crate::todo::TodoList;
use serde::{Deserialize, Serialize};

/// Kyoshi's own id for a stream, shown as `#14`. Not a platform id: one session can span broadcasts.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SessionId(pub u64);

impl std::fmt::Display for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        return write!(f, "#{}", self.0);
    }
}

/// `Planned` and `Live` are open; exactly one session is open at a time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// The next stream, being prepared.
    #[default]
    Planned,
    Live,
    /// History: read-only.
    Ended,
}

impl SessionStatus {
    pub fn as_str(self) -> &'static str {
        return match self {
            SessionStatus::Planned => "planned",
            SessionStatus::Live => "live",
            SessionStatus::Ended => "ended",
        };
    }

    pub fn parse(s: &str) -> Self {
        return match s {
            "live" => SessionStatus::Live,
            "ended" => SessionStatus::Ended,
            _ => SessionStatus::Planned,
        };
    }
}

/// A platform broadcast whose chat fed the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSource {
    pub platform: Platform,
    pub live_chat_id: String,
    pub broadcast_id: Option<String>,
    pub title: Option<String>,
    pub linked_at_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: SessionId,
    /// Empty until the streamer names it or a broadcast with a title is linked.
    pub title: String,
    /// What the stream is about, in the streamer's words; given to the summariser.
    pub topic: String,
    pub status: SessionStatus,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub sources: Vec<SessionSource>,
    /// Whether the previous session's leftovers were already carried into this one.
    pub carried_over: bool,
    /// YouTube quota units spent while this session was open.
    pub quota_units: u32,
}

impl SessionInfo {
    pub fn is_open(&self) -> bool {
        return self.status != SessionStatus::Ended;
    }

    /// The title, or a stand-in such as "Stream #14" when it has none.
    pub fn display_title(&self) -> String {
        let t = self.title.trim();
        if t.is_empty() {
            return format!("Stream {}", self.id);
        }

        return t.to_string();
    }
}

/// The session before the open one, and what could be carried over from it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviousSession {
    pub id: SessionId,
    pub title: String,
    pub ended_at_ms: Option<i64>,
    pub open_tasks: u32,
    /// Notices without an expiry, which are the ones worth carrying.
    pub lasting_notices: u32,
}

/// A compressed screen snapshot logged in a session along with the AI-derived visual context.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenSnapshotInfo {
    pub id: i64,
    pub session_id: SessionId,
    pub at_ms: i64,
    pub image_url: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub summary: String,
    pub vibe: String,
    pub activity: String,
}

/// Everything that belongs to the open session. Clients replace it whole on `SessionOpened`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionState {
    pub info: SessionInfo,
    pub chat: Vec<ChatEntry>,
    pub pinned: Option<String>,
    pub todo: TodoList,
    pub notices: Vec<Notice>,
    pub summary: SummaryState,
    #[serde(default)]
    pub screen_snapshots: Vec<ScreenSnapshotInfo>,
    pub previous: Option<PreviousSession>,
}

impl SessionState {
    /// Whether the planned session can still take the previous session's leftovers.
    pub fn can_carry_over(&self) -> bool {
        return self.info.status == SessionStatus::Planned
            && !self.info.carried_over
            && self
                .previous
                .as_ref()
                .is_some_and(|p| p.open_tasks + p.lasting_notices > 0);
    }
}

/// One row of the Sessions page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub info: SessionInfo,
    pub messages: u64,
    pub tasks_done: u64,
    pub tasks_total: u64,
    pub segments: u64,
    pub summaries: u64,
    pub commands: u64,
    /// Estimated summary spend, in millionths of a US dollar.
    pub spend_micro_usd: u64,
    /// The newest stream-level summary, as a recap.
    pub recap: Option<String>,
}
