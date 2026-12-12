use serde::{Deserialize, Serialize};

/// YouTube API quota for the current Pacific-time day. The quota is per Google Cloud project,
/// so the streamer's and the bot's calls draw from the same budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaState {
    pub used: u32,
    pub budget: u32,
    /// Bot replies are refused once fewer than this many units remain.
    pub reserve: u32,
    /// Unix milliseconds of the next reset (midnight Pacific).
    pub resets_at_ms: i64,
}

impl QuotaState {
    pub fn remaining(&self) -> u32 {
        return self.budget.saturating_sub(self.used);
    }
}

impl Default for QuotaState {
    fn default() -> Self {
        return Self {
            used: 0,
            budget: 10_000,
            reserve: 1_000,
            resets_at_ms: 0,
        };
    }
}
