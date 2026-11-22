use serde::{Deserialize, Serialize};

/// A finished summary as clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryInfo {
    pub text: String,
    pub topics: Vec<String>,
    pub current_task: Option<String>,
    pub at_ms: i64,
}

/// The newest good summaries of the stream being read, and whether the latest attempt failed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryState {
    pub rolling: Option<SummaryInfo>,
    pub stream: Option<SummaryInfo>,
    /// Why the newest attempt failed; the summaries above are then older than they should be.
    pub error: Option<String>,
    /// Estimated spend on summaries for this stream, in millionths of a US dollar.
    pub spend_micro_usd: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerKind {
    /// `!whatsup`: what is happening right now.
    Whatsup,
    /// `!about`: what the whole stream is about.
    About,
}

/// A short answer to a viewer's `!whatsup` or `!about`, shown on `/overlay/answer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub kind: AnswerKind,
    pub text: String,
    /// How old the summary behind it is, such as "8 minutes ago"; only set when it is noticeably stale.
    pub as_of: Option<String>,
    /// How long the overlay keeps it up.
    pub seconds: u32,
}
