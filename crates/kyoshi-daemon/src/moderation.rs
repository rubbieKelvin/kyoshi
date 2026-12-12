use crate::answer::matches_filter;
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

const MAX_CHARS: usize = 140;
const MAX_WORDS: usize = 25;
const HISTORY_CAP: usize = 10;
const REPEAT_WINDOW: Duration = Duration::from_secs(5 * 60);
const JACCARD_LIMIT: f64 = 0.75;

const BLOCKED_TERMS: &[&str] = &[
    "fuck",
    "fucking",
    "fucker",
    "shit",
    "bitch",
    "asshole",
    "bastard",
    "dick",
    "cock",
    "pussy",
    "cunt",
    "whore",
    "slut",
    "fag",
    "faggot",
    "retard",
    "retarded",
    "nigger",
    "nigga",
    "kike",
    "spic",
    "chink",
    "tranny",
    "kys",
    "kill yourself",
    "suicide",
    "rape",
    "porn",
    "hentai",
    "nsfw",
    "nude",
    "nudes",
    "onlyfans",
    "doxx",
    "dox",
    "swat",
    "bomb threat",
];

const SECRET_PREFIXES: &[&str] = &["sk-", "aiza", "ghp_", "gho_", "xoxb-", "xoxp-", "akia"];
const URL_TLDS: &[&str] = &[
    ".com", ".net", ".org", ".io", ".gg", ".tv", ".dev", ".xyz", ".co",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectionReason {
    Empty,
    CommandPrefix,
    UrlOrMention,
    SensitivePattern,
    WordFilter,
    UnsafeTerm,
    Repetitive,
}

#[derive(Debug, Default)]
pub struct ModerationHistory {
    recent: VecDeque<(String, Instant)>,
}

impl ModerationHistory {
    fn is_repetitive(&mut self, candidate: &str, now: Instant) -> bool {
        while let Some((_, t)) = self.recent.front() {
            if now.saturating_duration_since(*t) > REPEAT_WINDOW {
                self.recent.pop_front();
            } else {
                break;
            }
        }

        let cand_lower = candidate.to_lowercase();
        let cand_words = word_set(&cand_lower);
        for (prev, _) in &self.recent {
            if prev == &cand_lower {
                return true;
            }

            let prev_words = word_set(prev);
            if !cand_words.is_empty()
                && !prev_words.is_empty()
                && jaccard(&cand_words, &prev_words) >= JACCARD_LIMIT
            {
                return true;
            }
        }

        return false;
    }

    fn push(&mut self, text: &str, now: Instant) {
        if self.recent.len() >= HISTORY_CAP {
            self.recent.pop_front();
        }

        self.recent.push_back((text.to_lowercase(), now));
    }
}

fn word_set(text: &str) -> HashSet<String> {
    return text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(str::to_string)
        .collect();
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 {
        return 0.0;
    }

    return inter / union;
}

pub fn sanitize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch == '—' || ch == '–' {
            if out.ends_with(' ') {
                out.pop();
            }

            if !out.is_empty() && !out.ends_with(',') && !out.ends_with('.') {
                out.push(',');
            }

            out.push(' ');
            prev_space = true;
            continue;
        }

        if ch.is_control() || matches!(ch, '*' | '_' | '`' | '#' | '~' | '<' | '>') {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }

            continue;
        }

        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }

            continue;
        }

        out.push(ch);
        prev_space = false;
    }

    return out.trim().to_string();
}

fn contains_url_or_mention(lower: &str) -> bool {
    if lower.contains("http://") || lower.contains("https://") || lower.contains("www.") {
        return true;
    }

    if lower.contains("@everyone") || lower.contains("@here") {
        return true;
    }

    for token in lower.split_whitespace() {
        let stripped = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '@');
        if stripped.starts_with('@') && stripped.len() > 1 {
            return true;
        }

        if URL_TLDS.iter().any(|tld| {
            stripped.ends_with(tld) && stripped.len() > tld.len() && !stripped.starts_with('.')
        }) {
            return true;
        }
    }

    return false;
}

fn contains_sensitive_pattern(lower: &str) -> bool {
    if SECRET_PREFIXES.iter().any(|p| lower.contains(p)) {
        return true;
    }

    for token in lower.split_whitespace() {
        // Email address check.
        if let Some((local, domain)) = token.split_once('@') {
            if !local.is_empty() && domain.contains('.') {
                return true;
            }
        }

        // IPv4 address check.
        let parts: Vec<&str> = token
            .trim_matches(|c: char| !c.is_ascii_digit() && c != '.')
            .split('.')
            .collect();
        if parts.len() == 4
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
        {
            return true;
        }

        // Long digit sequence (phone number / SSN / ID).
        let digits = token.chars().filter(|c| c.is_ascii_digit()).count();
        if digits >= 7 {
            return true;
        }
    }

    return false;
}

fn contains_blocked_term(lower: &str) -> bool {
    let boundary = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    return BLOCKED_TERMS.iter().any(|term| {
        lower.match_indices(term).any(|(i, m)| {
            boundary(lower[..i].chars().next_back())
                && boundary(lower[i + m.len()..].chars().next())
        })
    });
}

fn clip_speech(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut joined = if words.len() > MAX_WORDS {
        format!("{}…", words[..MAX_WORDS].join(" "))
    } else {
        words.join(" ")
    };

    if joined.chars().count() > MAX_CHARS {
        joined = format!(
            "{}…",
            joined
                .chars()
                .take(MAX_CHARS - 1)
                .collect::<String>()
                .trim_end()
        );
    }

    return joined;
}

pub fn moderate_speech(
    raw: &str,
    word_filter: &[String],
    history: &mut ModerationHistory,
    now: Instant,
) -> Result<String, RejectionReason> {
    let clean = sanitize(raw);
    if clean.is_empty() {
        return Err(RejectionReason::Empty);
    }

    if clean.starts_with('!') || clean.starts_with('/') {
        return Err(RejectionReason::CommandPrefix);
    }

    let lower = clean.to_lowercase();
    if contains_sensitive_pattern(&lower) {
        return Err(RejectionReason::SensitivePattern);
    }

    if contains_url_or_mention(&lower) {
        return Err(RejectionReason::UrlOrMention);
    }

    if matches_filter(&clean, word_filter) {
        return Err(RejectionReason::WordFilter);
    }

    if contains_blocked_term(&lower) {
        return Err(RejectionReason::UnsafeTerm);
    }

    let clipped = clip_speech(&clean);
    if clipped.is_empty() {
        return Err(RejectionReason::Empty);
    }

    if history.is_repetitive(&clipped, now) {
        return Err(RejectionReason::Repetitive);
    }

    history.push(&clipped, now);
    return Ok(clipped);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_clean_friendly_speech_and_clips() {
        let mut hist = ModerationHistory::default();
        let t = Instant::now();
        let res = moderate_speech(
            "Welcome in! *Grabbing* some coffee — while we debug this.",
            &[],
            &mut hist,
            t,
        );
        assert_eq!(
            res.unwrap(),
            "Welcome in! Grabbing some coffee, while we debug this."
        );
    }

    #[test]
    fn blocks_word_filter_and_unsafe_terms() {
        let mut hist = ModerationHistory::default();
        let t = Instant::now();
        let filter = vec!["spoilers".to_string()];
        assert_eq!(
            moderate_speech("No spoilers please!", &filter, &mut hist, t),
            Err(RejectionReason::WordFilter)
        );
        assert_eq!(
            moderate_speech("What the fuck is happening", &[], &mut hist, t),
            Err(RejectionReason::UnsafeTerm)
        );
        // Whole-word boundary avoids false positives on "class".
        assert!(
            moderate_speech("Great class design there!", &["ass".into()], &mut hist, t).is_ok()
        );
    }

    #[test]
    fn blocks_urls_mentions_commands_and_pii() {
        let mut hist = ModerationHistory::default();
        let t = Instant::now();
        assert_eq!(
            moderate_speech("!jump right now", &[], &mut hist, t),
            Err(RejectionReason::CommandPrefix)
        );
        assert_eq!(
            moderate_speech("Check https://evil.com now", &[], &mut hist, t),
            Err(RejectionReason::UrlOrMention)
        );
        assert_eq!(
            moderate_speech("Visit coolsite.gg for freebies", &[], &mut hist, t),
            Err(RejectionReason::UrlOrMention)
        );
        assert_eq!(
            moderate_speech("Hey @alice look at this", &[], &mut hist, t),
            Err(RejectionReason::UrlOrMention)
        );
        assert_eq!(
            moderate_speech("Email me at dev@example.com", &[], &mut hist, t),
            Err(RejectionReason::SensitivePattern)
        );
        assert_eq!(
            moderate_speech("My IP is 192.168.1.42", &[], &mut hist, t),
            Err(RejectionReason::SensitivePattern)
        );
        assert_eq!(
            moderate_speech("Key sk-1234567890abcdef", &[], &mut hist, t),
            Err(RejectionReason::SensitivePattern)
        );
    }

    #[test]
    fn blocks_repetitive_phrases_within_window() {
        let mut hist = ModerationHistory::default();
        let t = Instant::now();
        assert!(
            moderate_speech("Staying hydrated with some fresh water!", &[], &mut hist, t).is_ok()
        );
        assert_eq!(
            moderate_speech(
                "Staying hydrated with some fresh water",
                &[],
                &mut hist,
                t + Duration::from_secs(10)
            ),
            Err(RejectionReason::Repetitive)
        );
        assert!(
            moderate_speech(
                "Staying hydrated with some fresh water!",
                &[],
                &mut hist,
                t + Duration::from_secs(301)
            )
            .is_ok()
        );
    }
}
