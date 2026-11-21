use crate::chat::{MessageKind, Role};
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
    AddTask { title: String },
    CompleteTask { id: TaskId },
    RemoveTask { id: TaskId },
    SetActiveTask { id: Option<TaskId> },
    ReorderTasks { order: Vec<TaskId> },
    Moderate { message_id: String, action: ModerationAction },
    SetWordFilter { words: Vec<String> },
    /// Injects a fake chat message through the normal ingest path; for testing without a stream.
    SimulateChat {
        name: String,
        role: Role,
        text: String,
        #[serde(default = "text_kind")]
        kind: MessageKind,
    },
    GetSnapshot,
}

fn text_kind() -> MessageKind {
    return MessageKind::Text;
}
