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
