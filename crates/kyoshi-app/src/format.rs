//! Turns daemon state into the short strings the views show. Kept free of UI code so it can be tested.

use crate::hotkeys::{HotkeyStatus, Registration, pretty_binding};
use kyoshi_core::{
    AuthEntry, ChatMessage, CommandAction, CommandInfo, CommandPatch, Notice, Role, SettingInfo, SettingKind, SettingValue, SignInStatus, MessageKind, ObsState, ObsStatus, PomodoroPhase, PomodoroState, PomodoroStatus, QuotaState, YoutubeState,
    HealthFix, HealthItem, HealthStatus, LogLevel, PreviousSession, SessionInfo, SessionStatus, SessionSummary, SummaryState, VoiceState, VoiceStatus, YoutubeStatus,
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

/// The timer as m:ss, counted down from the end time while running (rounding up, as the overlay does).
pub fn clock_text(p: &PomodoroState, now_ms: i64) -> String {
    let secs = match (p.status, p.ends_at_ms) {
        (PomodoroStatus::Running, Some(ends)) => ((ends - now_ms).max(0) + 999) / 1000,
        _ => i64::from(p.remaining_secs),
    };
    return format!("{}:{:02}", secs / 60, secs % 60);
}

pub fn expires_text(n: &Notice, now_ms: i64) -> String {
    return match n.expires_at_ms {
        None => "until removed".into(),
        Some(at) if at <= now_ms => "expiring".into(),
        Some(at) => {
            let secs = (at - now_ms + 999) / 1000;
            format!("expires in {}:{:02}", secs / 60, secs % 60)
        }
    };
}

/// Minutes typed for a notice's lifetime: blank or 0 means it stays until removed.
pub fn parse_minutes(text: &str) -> Result<Option<u64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let minutes: f64 = t.parse().map_err(|_| format!("`{t}` is not a number of minutes"))?;
    if !minutes.is_finite() || minutes < 0.0 {
        return Err(format!("`{t}` is not a valid number of minutes"));
    }
    let secs = (minutes * 60.0).round() as u64;
    return Ok((secs > 0).then_some(secs));
}

pub fn role_label(r: Role) -> &'static str {
    return match r {
        Role::Everyone => "Everyone",
        Role::Member => "Members",
        Role::Moderator => "Moderators",
        Role::Owner => "Owner",
    };
}

/// A cooldown typed in seconds; blank means none.
pub fn parse_secs(text: &str, what: &str) -> Result<u64, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(0);
    }
    return t.trim_end_matches('s').trim().parse().map_err(|_| format!("{what} must be a whole number of seconds"));
}

/// Aliases typed separated by commas or spaces, with any leading `!` dropped.
pub fn parse_aliases(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in text.split(|c: char| c == ',' || c.is_whitespace()) {
        let a = a.trim().trim_start_matches('!').to_lowercase();
        if !a.is_empty() && !out.contains(&a) {
            out.push(a);
        }
    }
    return out;
}

/// What the edit form holds when saved.
pub struct Edited {
    pub aliases: Vec<String>,
    pub permission: Role,
    pub user_cooldown_secs: u64,
    pub global_cooldown_secs: u64,
    /// The reply text, for a custom command that has a single reply action.
    pub reply: Option<String>,
}

/// Only the fields that differ from the command as it is, so saving writes the least into the config file.
pub fn diff_patch(info: &CommandInfo, e: &Edited) -> CommandPatch {
    let mut p = CommandPatch::default();
    if e.aliases != info.aliases {
        p.aliases = Some(e.aliases.clone());
    }
    if e.permission != info.permission {
        p.permission = Some(e.permission);
    }
    if e.user_cooldown_secs != info.user_cooldown_secs {
        p.user_cooldown_secs = Some(e.user_cooldown_secs);
    }
    if e.global_cooldown_secs != info.global_cooldown_secs {
        p.global_cooldown_secs = Some(e.global_cooldown_secs);
    }
    if let (false, Some(reply)) = (info.builtin, &e.reply) {
        let current = match info.actions.as_slice() {
            [CommandAction::Reply { text }] => Some(text.as_str()),
            _ => None,
        };
        if current != Some(reply.as_str()) {
            p.actions = Some(vec![CommandAction::Reply { text: reply.clone() }]);
        }
    }
    return p;
}

/// Turns what was typed into the value a setting stores, or says what is wrong. The daemon checks the
/// range too; this only has to get the type right.
pub fn parse_setting(kind: &SettingKind, text: &str) -> Result<SettingValue, String> {
    let t = text.trim();
    return match kind {
        SettingKind::Int { .. } => t.parse::<i64>().map(SettingValue::Int).map_err(|_| format!("`{t}` is not a whole number")),
        SettingKind::Float { .. } => match t.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(SettingValue::Float(f)),
            _ => Err(format!("`{t}` is not a number")),
        },
        SettingKind::Text | SettingKind::Choice { .. } => Ok(SettingValue::Text(t.to_string())),
        SettingKind::Bool => Err("a switch is toggled, not typed".into()),
    };
}

/// A setting's allowed range, for a hint under its box.
pub fn range_hint(kind: &SettingKind) -> Option<String> {
    return match kind {
        SettingKind::Int { min, max } => Some(format!("{min} to {max}")),
        SettingKind::Float { min, max } => Some(format!("{min} to {max}")),
        _ => None,
    };
}

/// The settings split into their groups, keeping the order the daemon gave them.
pub fn groups(settings: &[SettingInfo]) -> Vec<(String, Vec<&SettingInfo>)> {
    let mut out: Vec<(String, Vec<&SettingInfo>)> = Vec::new();
    for s in settings {
        match out.iter_mut().find(|(g, _)| *g == s.group) {
            Some((_, list)) => list.push(s),
            None => out.push((s.group.clone(), vec![s])),
        }
    }
    return out;
}

pub fn sign_in_line(e: &AuthEntry) -> String {
    return match (e.status, &e.channel, &e.detail) {
        (SignInStatus::SignedOut, _, _) => "Not signed in".into(),
        (SignInStatus::SigningIn, _, _) => "Waiting for you to finish in the browser".into(),
        (SignInStatus::SignedIn, Some(channel), _) => format!("Signed in as {channel}"),
        (SignInStatus::SignedIn, None, _) => "Signed in".into(),
        (SignInStatus::Failed, _, Some(why)) => format!("Sign-in failed: {why}"),
        (SignInStatus::Failed, _, None) => "Sign-in failed".into(),
    };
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

/// The newest summary with its age, or why there isn't one, and what the stream's summaries have cost.
pub fn summary_line(s: &SummaryState, now_ms: i64) -> String {
    let latest = match (&s.rolling, &s.error) {
        (Some(r), err) => {
            let mins = (now_ms - r.at_ms).max(0) / 60_000;
            let age = if mins == 0 { "just now".to_string() } else { format!("{mins} min ago") };
            let stale = if err.is_some() { ", latest attempt failed" } else { "" };
            format!("{age}{stale}: {}", r.text)
        }
        (None, Some(e)) => format!("failed: {e}"),
        (None, None) => "none yet".to_string(),
    };
    return format!("{latest} (spent ${:.3})", s.spend_micro_usd as f64 / 1_000_000.0);
}

/// Calendar fields for a time at a fixed offset from UTC.
fn civil(ms: i64, offset_secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let secs = ms.div_euclid(1000) + offset_secs;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Days since 1970-01-01 to year, month and day (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    return (year, month, day, (rem / 3600) as u32, ((rem % 3600) / 60) as u32, (rem % 60) as u32);
}

/// The machine's offset from UTC at that moment, in seconds.
fn local_offset_secs(ms: i64) -> i64 {
    let t: libc::time_t = ms.div_euclid(1000);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return 0;
    }
    return i64::from(tm.tm_gmtoff);
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// 07:25:09 in local time.
pub fn time_text(ms: i64) -> String {
    let (_, _, _, h, m, s) = civil(ms, local_offset_secs(ms));
    return format!("{h:02}:{m:02}:{s:02}");
}

/// Nov 22 07:25 in local time.
pub fn day_time_text(ms: i64) -> String {
    let (_, mo, d, h, m, _) = civil(ms, local_offset_secs(ms));
    return format!("{} {d} {h:02}:{m:02}", MONTHS[(mo - 1) as usize]);
}

fn plural(n: u64, one: &str) -> String {
    return if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
}

/// 1:42:05, or 12:05 under an hour.
pub fn duration_text(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        return format!("{h}:{m:02}:{s:02}");
    }
    return format!("{m}:{s:02}");
}

/// "#14 Building the mascot".
pub fn session_name(info: &SessionInfo) -> String {
    if info.title.trim().is_empty() {
        return format!("Stream {}", info.id);
    }
    return format!("{} {}", info.id, info.title.trim());
}

/// What the open session is doing, for the sidebar and page headers: "LIVE 1:42:05", "Next stream", "Ended".
pub fn session_status_text(info: &SessionInfo, now_ms: i64) -> String {
    return match info.status {
        SessionStatus::Planned => "Next stream".into(),
        SessionStatus::Live => format!("LIVE {}", duration_text(now_ms - info.started_at_ms.unwrap_or(now_ms))),
        SessionStatus::Ended => "Ended".into(),
    };
}

/// When a session ran and for how long: "Nov 22 07:25, 2:01:13", or when it was set up if it never started.
pub fn session_when(info: &SessionInfo, now_ms: i64) -> String {
    let Some(start) = info.started_at_ms else {
        return format!("planned {}", day_time_text(info.created_at_ms));
    };
    let end = info.ended_at_ms.unwrap_or(now_ms);
    return format!("{}, {}", day_time_text(start), duration_text(end - start));
}

/// The counts on a Sessions row: "120 messages, 3/5 tasks, 48 phrases".
pub fn session_counts(s: &SessionSummary) -> String {
    let mut parts = vec![plural(s.messages, "message"), format!("{}/{} tasks", s.tasks_done, s.tasks_total)];
    if s.segments > 0 {
        parts.push(plural(s.segments, "phrase"));
    }
    if s.commands > 0 {
        parts.push(plural(s.commands, "command"));
    }
    return parts.join(", ");
}

/// What carrying over would bring in: "3 unfinished tasks and 1 notice".
pub fn carry_over_text(p: &PreviousSession) -> String {
    let tasks = if p.open_tasks == 1 { "1 unfinished task".to_string() } else { format!("{} unfinished tasks", p.open_tasks) };
    let notices = plural(u64::from(p.lasting_notices), "notice");
    return match (p.open_tasks, p.lasting_notices) {
        (_, 0) => tasks,
        (0, _) => notices,
        _ => format!("{tasks} and {notices}"),
    };
}

/// Dollars from millionths: "$0.062".
pub fn spend_text(micro_usd: u64) -> String {
    return format!("${:.3}", micro_usd as f64 / 1_000_000.0);
}

pub fn level_text(l: LogLevel) -> &'static str {
    return match l {
        LogLevel::Error => "ERROR",
        LogLevel::Warn => "WARN",
        LogLevel::Info => "INFO",
        LogLevel::Debug => "DEBUG",
        LogLevel::Trace => "TRACE",
    };
}

/// "All set", or how many things need a look.
pub fn health_summary(items: &[HealthItem], checked: bool) -> String {
    if !checked {
        return "Checking…".to_string();
    }
    let n = |s| items.iter().filter(|i| i.status == s).count();
    let (problems, warnings) = (n(HealthStatus::Problem), n(HealthStatus::Warning));
    return match (problems, warnings) {
        (0, 0) => "All set".to_string(),
        (p, 0) => format!("{} to fix", plural(p as u64, "problem")),
        (0, w) => format!("{} to look at", plural(w as u64, "warning")),
        (p, w) => format!("{} and {} to look at", plural(p as u64, "problem"), plural(w as u64, "warning")),
    };
}

pub fn fix_label(f: &HealthFix) -> &'static str {
    return match f {
        HealthFix::SignIn { .. } => "Sign in",
        HealthFix::RequestMicrophone => "Ask for access",
        HealthFix::OpenMicrophoneSettings => "Open System Settings",
        HealthFix::PrepareSpeech => "Download",
    };
}

/// The checks only the app can do: whether the global hotkeys and the menu-bar icon came up.
pub fn local_health(hotkeys: &[HotkeyStatus], hotkey_error: Option<&str>, tray_error: Option<&str>) -> Vec<HealthItem> {
    let item = |id: &str, label: &str, status, detail: String| HealthItem { id: id.into(), label: label.into(), status, detail: Some(detail), fix: None };
    let mut out = Vec::new();
    if let Some(e) = hotkey_error {
        out.push(item("hotkeys", "Global hotkeys", HealthStatus::Problem, e.to_string()));
    } else {
        let failed: Vec<String> = hotkeys
            .iter()
            .filter_map(|h| match &h.registration {
                Registration::Failed(why) => Some(format!("{} ({}) isn't registered: {why}", h.action.label(), pretty_binding(&h.binding))),
                _ => None,
            })
            .collect();
        if failed.is_empty() {
            let active = hotkeys.iter().filter(|h| h.registration == Registration::Active).count();
            out.push(item("hotkeys", "Global hotkeys", HealthStatus::Ok, format!("{active} active")));
        } else {
            out.push(item("hotkeys", "Global hotkeys", HealthStatus::Warning, failed.join("; ")));
        }
    }
    if let Some(e) = tray_error {
        out.push(item("tray", "Menu-bar icon", HealthStatus::Warning, e.to_string()));
    }
    return out;
}

pub fn voice_line(v: &VoiceState) -> String {
    let status = match v.status {
        VoiceStatus::Idle => "off until you go live".to_string(),
        VoiceStatus::Starting => "starting".to_string(),
        VoiceStatus::Listening => "● recording and transcribing".to_string(),
        VoiceStatus::Paused => "paused".to_string(),
        VoiceStatus::NeedsPermission => "needs microphone access (System Settings, Privacy & Security, Microphone)".to_string(),
        VoiceStatus::Restarting => "restarting".to_string(),
        VoiceStatus::Unavailable => "not available".to_string(),
        VoiceStatus::Failed => "stopped".to_string(),
    };
    let mut line = match &v.detail {
        Some(d) => format!("{status}: {d}"),
        None => status,
    };
    if v.restarts > 0 {
        line.push_str(&format!(" ({} restarts)", v.restarts));
    }
    return line;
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
    fn the_pomodoro_clock_counts_down_from_the_end_time() {
        let running = PomodoroState { status: PomodoroStatus::Running, ends_at_ms: Some(100_000), ..PomodoroState::default() };
        assert_eq!(clock_text(&running, 40_000), "1:00");
        assert_eq!(clock_text(&running, 40_001), "1:00", "partial seconds round up");
        assert_eq!(clock_text(&running, 99_999), "0:01");
        assert_eq!(clock_text(&running, 200_000), "0:00");
        let paused = PomodoroState { status: PomodoroStatus::Paused, remaining_secs: 70, ..PomodoroState::default() };
        assert_eq!(clock_text(&paused, 9_999_999), "1:10");
        assert_eq!(clock_text(&PomodoroState::default(), 0), "25:00");
    }

    fn command(builtin: bool, actions: Vec<CommandAction>) -> CommandInfo {
        return CommandInfo {
            name: "x".into(),
            builtin,
            enabled: true,
            aliases: vec!["y".into()],
            permission: Role::Everyone,
            user_cooldown_secs: 30,
            global_cooldown_secs: 0,
            actions,
            description: String::new(),
        };
    }

    fn unchanged(info: &CommandInfo) -> Edited {
        let reply = match info.actions.as_slice() {
            [CommandAction::Reply { text }] => Some(text.clone()),
            _ => None,
        };
        return Edited {
            aliases: info.aliases.clone(),
            permission: info.permission,
            user_cooldown_secs: info.user_cooldown_secs,
            global_cooldown_secs: info.global_cooldown_secs,
            reply,
        };
    }

    #[test]
    fn saving_without_changes_patches_nothing_and_otherwise_only_what_changed() {
        let info = command(true, vec![]);
        assert_eq!(diff_patch(&info, &unchanged(&info)), CommandPatch::default());
        let edited = Edited { permission: Role::Moderator, global_cooldown_secs: 10, ..unchanged(&info) };
        assert_eq!(
            diff_patch(&info, &edited),
            CommandPatch { permission: Some(Role::Moderator), global_cooldown_secs: Some(10), ..Default::default() }
        );
        let edited = Edited { aliases: vec![], ..unchanged(&info) };
        assert_eq!(diff_patch(&info, &edited).aliases, Some(vec![]), "clearing aliases is a change");
    }

    #[test]
    fn a_custom_commands_reply_is_patched_only_when_it_changes() {
        let info = command(false, vec![CommandAction::Reply { text: "hi".into() }]);
        assert_eq!(diff_patch(&info, &unchanged(&info)).actions, None);
        let edited = Edited { reply: Some("hello".into()), ..unchanged(&info) };
        assert_eq!(diff_patch(&info, &edited).actions, Some(vec![CommandAction::Reply { text: "hello".into() }]));
        // A built-in never gets actions, and a command with several actions keeps them.
        let builtin = command(true, vec![]);
        assert_eq!(diff_patch(&builtin, &Edited { reply: Some("x".into()), ..unchanged(&builtin) }).actions, None);
        let many = command(false, vec![CommandAction::SwitchScene { scene: "BRB".into() }, CommandAction::Reply { text: "hi".into() }]);
        assert_eq!(diff_patch(&many, &Edited { reply: None, ..unchanged(&many) }).actions, None);
    }

    #[test]
    fn form_text_parses_forgivingly() {
        assert_eq!(parse_secs("", "x"), Ok(0));
        assert_eq!(parse_secs(" 30 ", "x"), Ok(30));
        assert_eq!(parse_secs("45s", "x"), Ok(45));
        assert_eq!(parse_secs("soon", "User cooldown"), Err("User cooldown must be a whole number of seconds".into()));
        assert!(parse_secs("-5", "x").is_err());
        assert_eq!(parse_aliases("!Away, afk  brb,,away"), ["away", "afk", "brb"]);
        assert!(parse_aliases("  ").is_empty());
    }

    fn setting(key: &str, group: &str, kind: SettingKind) -> SettingInfo {
        return SettingInfo {
            key: key.into(),
            group: group.into(),
            label: key.into(),
            description: String::new(),
            kind,
            value: SettingValue::Int(0),
            default: SettingValue::Int(0),
            apply: kyoshi_core::SettingApply::Live,
            editable: true,
            customised: false,
        };
    }

    #[test]
    fn typed_settings_parse_by_kind() {
        let int = SettingKind::Int { min: 0, max: 10 };
        assert_eq!(parse_setting(&int, " 7 "), Ok(SettingValue::Int(7)));
        assert!(parse_setting(&int, "7.5").is_err());
        assert!(parse_setting(&int, "").is_err());
        let float = SettingKind::Float { min: 0.0, max: 10.0 };
        assert_eq!(parse_setting(&float, "2.5"), Ok(SettingValue::Float(2.5)));
        assert_eq!(parse_setting(&float, "3"), Ok(SettingValue::Float(3.0)));
        assert!(parse_setting(&float, "NaN").is_err() && parse_setting(&float, "x").is_err());
        assert_eq!(parse_setting(&SettingKind::Text, "  ctrl+alt+d "), Ok(SettingValue::Text("ctrl+alt+d".into())));
        assert_eq!(parse_setting(&SettingKind::Text, ""), Ok(SettingValue::Text(String::new())), "blank is allowed, to clear a text setting");
        assert_eq!(range_hint(&int).as_deref(), Some("0 to 10"));
        assert_eq!(range_hint(&SettingKind::Text), None);
    }

    #[test]
    fn settings_group_in_the_order_given() {
        let all = vec![
            setting("a", "General", SettingKind::Text),
            setting("b", "Bot", SettingKind::Text),
            setting("c", "General", SettingKind::Text),
        ];
        let g = groups(&all);
        assert_eq!(g.iter().map(|(n, l)| (n.as_str(), l.len())).collect::<Vec<_>>(), [("General", 2), ("Bot", 1)]);
        assert_eq!(g[0].1.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    }

    #[test]
    fn sign_in_states_read_naturally() {
        let e = |status, channel: Option<&str>, detail: Option<&str>| AuthEntry { status, channel: channel.map(str::to_string), detail: detail.map(str::to_string) };
        assert_eq!(sign_in_line(&AuthEntry::default()), "Not signed in");
        assert_eq!(sign_in_line(&e(SignInStatus::SignedIn, Some("My Channel"), None)), "Signed in as My Channel");
        assert_eq!(sign_in_line(&e(SignInStatus::SignedIn, None, None)), "Signed in");
        assert_eq!(sign_in_line(&e(SignInStatus::Failed, None, Some("access_denied"))), "Sign-in failed: access_denied");
        assert!(sign_in_line(&e(SignInStatus::SigningIn, None, None)).contains("browser"));
    }

    #[test]
    fn notice_lifetimes_read_and_parse() {
        use kyoshi_core::{NoticeId, NoticeMode};
        let n = |at| Notice { id: NoticeId(1), text: "x".into(), mode: NoticeMode::Scroll, expires_at_ms: at };
        assert_eq!(expires_text(&n(None), 0), "until removed");
        assert_eq!(expires_text(&n(Some(272_000)), 0), "expires in 4:32");
        assert_eq!(expires_text(&n(Some(1_000)), 5_000), "expiring");

        assert_eq!(parse_minutes(""), Ok(None));
        assert_eq!(parse_minutes(" 0 "), Ok(None));
        assert_eq!(parse_minutes("5"), Ok(Some(300)));
        assert_eq!(parse_minutes("0.5"), Ok(Some(30)));
        assert!(parse_minutes("soon").is_err());
        assert!(parse_minutes("-3").is_err());
        assert!(parse_minutes("NaN").is_err());
    }

    #[test]
    fn summary_line_gives_age_failure_and_spend() {
        use kyoshi_core::SummaryInfo;
        assert_eq!(summary_line(&SummaryState::default(), 0), "none yet (spent $0.000)");
        let info = SummaryInfo { text: "Wiring the overlay.".into(), topics: vec![], current_task: None, at_ms: 0 };
        let ok = SummaryState { rolling: Some(info), stream: None, error: None, spend_micro_usd: 12_500 };
        assert_eq!(summary_line(&ok, 8 * 60_000), "8 min ago: Wiring the overlay. (spent $0.013)");
        let failed = SummaryState { error: Some("offline".into()), ..ok };
        assert!(summary_line(&failed, 0).starts_with("just now, latest attempt failed"));
    }

    #[test]
    fn dates_and_times_are_worked_out_from_the_epoch() {
        assert_eq!(civil(0, 0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil(1_795_332_953_329, 0), (2026, 11, 22, 7, 35, 53));
        assert_eq!(civil(1_795_332_953_329, 3600), (2026, 11, 22, 8, 35, 53), "the offset moves the clock");
        assert_eq!(civil(951_782_400_000, 0), (2000, 2, 29, 0, 0, 0), "a leap day");
        assert_eq!(civil(-1000, 0), (1969, 12, 31, 23, 59, 59));
    }

    #[test]
    fn sessions_are_named_timed_and_counted() {
        let mut info = SessionInfo { id: kyoshi_core::SessionId(14), ..SessionInfo::default() };
        assert_eq!(session_name(&info), "Stream #14");
        info.title = " Building the mascot ".into();
        assert_eq!(session_name(&info), "#14 Building the mascot");
        assert_eq!(session_status_text(&info, 0), "Next stream");
        info.status = SessionStatus::Live;
        info.started_at_ms = Some(1_000);
        assert_eq!(session_status_text(&info, 1_000 + 6_125_000), "LIVE 1:42:05");
        assert_eq!(duration_text(65_000), "1:05");
        info.ended_at_ms = Some(1_000 + 3_600_000);
        assert!(session_when(&info, 0).ends_with(", 1:00:00"), "an ended session's length is fixed");

        let s = SessionSummary { info, messages: 1, tasks_done: 3, tasks_total: 5, segments: 0, summaries: 0, commands: 2, spend_micro_usd: 62_000, recap: None };
        assert_eq!(session_counts(&s), "1 message, 3/5 tasks, 2 commands");
        assert_eq!(spend_text(s.spend_micro_usd), "$0.062");
        let p = PreviousSession { open_tasks: 3, lasting_notices: 1, ..PreviousSession::default() };
        assert_eq!(carry_over_text(&p), "3 unfinished tasks and 1 notice");
        assert_eq!(carry_over_text(&PreviousSession { open_tasks: 1, ..PreviousSession::default() }), "1 unfinished task");
    }

    #[test]
    fn health_summaries_count_problems_and_warnings() {
        let it = |status| HealthItem { id: "x".into(), label: "x".into(), status, detail: None, fix: None };
        assert_eq!(health_summary(&[], false), "Checking…");
        assert_eq!(health_summary(&[it(HealthStatus::Ok)], true), "All set");
        assert_eq!(health_summary(&[it(HealthStatus::Problem)], true), "1 problem to fix");
        assert_eq!(health_summary(&[it(HealthStatus::Warning), it(HealthStatus::Warning)], true), "2 warnings to look at");
        assert_eq!(health_summary(&[it(HealthStatus::Problem), it(HealthStatus::Warning)], true), "1 problem and 1 warning to look at");
    }

    #[test]
    fn local_checks_name_the_hotkey_that_failed() {
        use crate::hotkeys::HotkeyAction;
        let ok = HotkeyStatus { action: HotkeyAction::TickTask, binding: "ctrl+alt+cmd+d".into(), registration: Registration::Active };
        let bad = HotkeyStatus { action: HotkeyAction::ToggleVoice, binding: "ctrl+alt+cmd+m".into(), registration: Registration::Failed("already taken".into()) };
        let good = local_health(&[ok.clone()], None, None);
        assert_eq!((good[0].status, good[0].detail.as_deref()), (HealthStatus::Ok, Some("1 active")));
        let warn = local_health(&[ok, bad], None, None);
        assert_eq!(warn[0].status, HealthStatus::Warning);
        assert!(warn[0].detail.as_ref().unwrap().contains("Pause or resume the voice log") && warn[0].detail.as_ref().unwrap().contains("already taken"));
        assert_eq!(local_health(&[], Some("unavailable"), Some("no tray")).len(), 2);
    }

    #[test]
    fn voice_status_says_what_to_do() {
        assert_eq!(voice_line(&VoiceState::default()), "off until you go live");
        let v = VoiceState { status: VoiceStatus::Restarting, detail: Some("the helper stopped (exit 3)".into()), restarts: 2 };
        assert_eq!(voice_line(&v), "restarting: the helper stopped (exit 3) (2 restarts)");
        let v = VoiceState { status: VoiceStatus::NeedsPermission, ..VoiceState::default() };
        assert!(voice_line(&v).contains("System Settings"));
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
