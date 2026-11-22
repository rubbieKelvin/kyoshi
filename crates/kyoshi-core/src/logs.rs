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

/// A read-only question about what kyoshid has recorded. `stream` is a stream id from `Streams`; None means all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LogQuery {
    Streams,
    /// Searches the voice log when `search` is set, else lists it, oldest first.
    Transcript { stream: Option<String>, search: Option<String>, limit: u32 },
    Summaries { stream: Option<String> },
    CommandHistory { stream: Option<String>, limit: u32 },
    /// The newest lines of kyoshid's own log, oldest first.
    DaemonLog { from_ms: Option<i64>, to_ms: Option<i64>, min_level: LogLevel, limit: u32 },
}

/// One broadcast's records. Its id is the live chat id, or `unknown` for things recorded before it was known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamInfo {
    pub id: String,
    pub first_ms: i64,
    pub last_ms: i64,
    pub segments: u64,
    pub summaries: u64,
    pub commands: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptLine {
    pub at_ms: i64,
    pub stream: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryLine {
    pub at_ms: i64,
    pub stream: String,
    /// `rolling`, `stream` or `answer`.
    pub kind: String,
    pub text: String,
    pub topics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandLine {
    pub at_ms: i64,
    pub stream: String,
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
    Streams { streams: Vec<StreamInfo> },
    Transcript { lines: Vec<TranscriptLine> },
    Summaries { lines: Vec<SummaryLine> },
    CommandHistory { lines: Vec<CommandLine> },
    DaemonLog { lines: Vec<DaemonLine> },
}
