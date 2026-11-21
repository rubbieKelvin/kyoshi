//! Turns daemon state into the short strings the views show. Kept free of UI code so it can be tested.

use kyoshi_core::{
    ChatMessage, MessageKind, ObsState, ObsStatus, PomodoroPhase, PomodoroState, PomodoroStatus, QuotaState, YoutubeState,
    YoutubeStatus,
};

pub fn pomodoro_line(p: &PomodoroState) -> String {
    let phase = match p.phase {
        PomodoroPhase::Focus => "Focus",
        PomodoroPhase::ShortBreak => "Short break",
        PomodoroPhase::LongBreak => "Long break",
    };
    let status = match p.status {
        PomodoroStatus::Idle => "ready",
        PomodoroStatus::Running => "running",
        PomodoroStatus::Paused => "paused",
    };
    return format!("{phase}, {status} (round {}/{})", p.round, p.rounds_before_long);
}

pub fn obs_line(o: &ObsState) -> String {
    let status = match o.status {
        ObsStatus::Disabled => "not enabled",
        ObsStatus::Disconnected => "disconnected",
        ObsStatus::Connecting => "connecting",
        ObsStatus::Connected => "connected",
    };
    return match &o.scene {
        Some(scene) => format!("{status}, scene {scene}"),
        None => status.to_string(),
    };
}

pub fn youtube_line(y: &YoutubeState) -> String {
    let status = match y.status {
        YoutubeStatus::NotConfigured => "not configured (set [youtube] client_id)".to_string(),
        YoutubeStatus::Disconnected => match &y.detail {
            Some(d) => format!("not reading chat: {d}"),
            None => "not reading chat".to_string(),
        },
        YoutubeStatus::Connecting => "connecting".to_string(),
        YoutubeStatus::Live => "live, reading chat".to_string(),
        YoutubeStatus::Ended => "chat ended".to_string(),
    };
    let bot = if y.bot_ready { "bot ready" } else { "bot not signed in" };
    return format!("{status}; {bot}");
}

pub fn quota_line(q: &QuotaState) -> String {
    return format!("{} of {} units left (replies stop at {})", q.remaining(), q.budget, q.reserve);
}

/// A chat message as one row: an optional highlight, and the text to show next to the author.
#[derive(Debug, PartialEq, Eq)]
pub struct Summary {
    pub badge: Option<String>,
    pub text: String,
}

pub fn summarize(m: &ChatMessage) -> Summary {
    let level = |l: &Option<String>| l.as_ref().map(|l| format!(" ({l})")).unwrap_or_default();
    let plural = |n: u32, word: &str| if n == 1 { format!("{n} {word}") } else { format!("{n} {word}s") };
    return match &m.kind {
        MessageKind::Text => Summary { badge: None, text: m.text.clone() },
        MessageKind::SuperChat { amount_display, .. } => Summary { badge: Some(amount_display.clone()), text: m.text.clone() },
        MessageKind::NewMember { level: l } => Summary { badge: Some("New member".into()), text: format!("joined as a member{}", level(l)) },
        MessageKind::MemberMilestone { months, .. } => {
            Summary { badge: Some(format!("Member for {}", plural(*months, "month"))), text: m.text.clone() }
        }
        MessageKind::MembershipGift { count } => {
            Summary { badge: Some("Gift".into()), text: format!("gifted {}", plural(*count, "membership")) }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::{Author, Badges, Platform};

    fn msg(kind: MessageKind, text: &str) -> ChatMessage {
        return ChatMessage {
            id: "m".into(),
            platform: Platform::YouTube,
            author: Author { id: "a".into(), name: "Ada".into(), avatar_url: None, badges: Badges::default() },
            text: text.into(),
            kind,
            published_at_ms: 1,
        };
    }

    #[test]
    fn chat_rows_describe_each_message_kind() {
        assert_eq!(summarize(&msg(MessageKind::Text, "hi")), Summary { badge: None, text: "hi".into() });
        let sc = MessageKind::SuperChat { amount_micros: 5_000_000, currency: "USD".into(), amount_display: "$5.00".into(), tier: 3 };
        assert_eq!(summarize(&msg(sc, "great")), Summary { badge: Some("$5.00".into()), text: "great".into() });
        let new = summarize(&msg(MessageKind::NewMember { level: Some("Gold".into()) }, ""));
        assert_eq!((new.badge.as_deref(), new.text.as_str()), (Some("New member"), "joined as a member (Gold)"));
        assert_eq!(summarize(&msg(MessageKind::NewMember { level: None }, "")).text, "joined as a member");
        let m = summarize(&msg(MessageKind::MemberMilestone { level: None, months: 1 }, "hello"));
        assert_eq!((m.badge.as_deref(), m.text.as_str()), (Some("Member for 1 month"), "hello"));
        assert_eq!(summarize(&msg(MessageKind::MemberMilestone { level: None, months: 6 }, "")).badge.as_deref(), Some("Member for 6 months"));
        let g = summarize(&msg(MessageKind::MembershipGift { count: 5 }, ""));
        assert_eq!(g.text, "gifted 5 memberships");
        assert_eq!(summarize(&msg(MessageKind::MembershipGift { count: 1 }, "")).text, "gifted 1 membership");
    }

    #[test]
    fn status_lines_read_naturally() {
        let y = YoutubeState { status: YoutubeStatus::Live, detail: None, bot_ready: true };
        assert_eq!(youtube_line(&y), "live, reading chat; bot ready");
        let y = YoutubeState { status: YoutubeStatus::Disconnected, detail: Some("no active broadcast".into()), bot_ready: false };
        assert_eq!(youtube_line(&y), "not reading chat: no active broadcast; bot not signed in");
        assert!(youtube_line(&YoutubeState::default()).starts_with("not configured"));

        let q = QuotaState { used: 2_660, budget: 10_000, reserve: 1_000, resets_at_ms: 0 };
        assert_eq!(quota_line(&q), "7340 of 10000 units left (replies stop at 1000)");

        let o = ObsState { status: ObsStatus::Connected, scene: Some("Main".into()) };
        assert_eq!(obs_line(&o), "connected, scene Main");
        assert_eq!(obs_line(&ObsState::default()), "not enabled");

        let p = PomodoroState { status: PomodoroStatus::Paused, round: 2, ..PomodoroState::default() };
        assert_eq!(pomodoro_line(&p), "Focus, paused (round 2/4)");
    }
}
