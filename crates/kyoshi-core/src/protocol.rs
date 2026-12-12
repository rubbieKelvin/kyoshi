use crate::command::Command;
use crate::event::Event;
use crate::logs::{LogQuery, LogResult};
use crate::state::StateSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        protocol_version: u32,
    },
    Request {
        id: u64,
        command: Command,
    },
    /// A read-only question; answered by `QueryResult` with the same id.
    Query {
        id: u64,
        query: LogQuery,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        protocol_version: u32,
    },
    VersionMismatch {
        server: u32,
        client: u32,
    },
    Snapshot {
        snapshot: StateSnapshot,
    },
    Event {
        event: Event,
    },
    Response {
        id: u64,
        result: Result<(), CommandError>,
    },
    QueryResult {
        id: u64,
        result: Result<LogResult, CommandError>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CommandError {
    #[error("not found")]
    NotFound,
    #[error("invalid: {reason}")]
    Invalid { reason: String },
}
