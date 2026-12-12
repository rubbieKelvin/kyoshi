use crate::chat::ChatEntry;
use crate::session::{SessionId, SessionSummary};
use crate::todo::TodoList;
use serde::{Deserialize, Serialize};

/// Most severe first, so a level filter keeps everything up to and including the chosen one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

/// A read-only question about what kyoshid has recorded. `session` None means every session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LogQuery {
    /// Every session, newest first, with what was recorded in it.
    Sessions,
    /// A session's chat, oldest first: the newest `limit` messages.
    Chat {
        session: SessionId,
        limit: u32,
    },
    Tasks {
        session: SessionId,
    },
    /// Searches the voice log when `search` is set, else lists it, oldest first.
    /// `before` paginates backwards by segment id when `search` is None.
    Transcript {
        session: Option<SessionId>,
        search: Option<String>,
        limit: u32,
        #[serde(default)]
        before: Option<i64>,
    },
    Summaries {
        session: Option<SessionId>,
    },
    CommandHistory {
        session: Option<SessionId>,
        limit: u32,
    },
    /// The newest lines of kyoshid's own log, oldest first.
    DaemonLog {
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        min_level: LogLevel,
        limit: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptLine {
    #[serde(default)]
    pub id: i64,
    pub at_ms: i64,
    pub session: SessionId,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryLine {
    pub at_ms: i64,
    pub session: SessionId,
    /// `rolling`, `stream` or `answer`.
    pub kind: String,
    pub text: String,
    pub topics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandLine {
    pub at_ms: i64,
    pub session: SessionId,
    pub user: String,
    pub text: String,
    /// `ran`, `queued`, `denied`, `cooldown` or `queue full`.
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonLine {
    pub at_ms: i64,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LogResult {
    Sessions {
        sessions: Vec<SessionSummary>,
    },
    Chat {
        session: SessionId,
        entries: Vec<ChatEntry>,
    },
    Tasks {
        session: SessionId,
        todo: TodoList,
    },
    Transcript {
        lines: Vec<TranscriptLine>,
    },
    Summaries {
        lines: Vec<SummaryLine>,
    },
    CommandHistory {
        lines: Vec<CommandLine>,
    },
    DaemonLog {
        lines: Vec<DaemonLine>,
    },
}
