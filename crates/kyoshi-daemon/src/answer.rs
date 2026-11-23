//! Answers to `!whatsup` and `!about`. They are built only from the streamer's own summaries and
//! transcript; nothing a viewer typed reaches the model. An answer is made once per summary and cached,
//! and chat never waits on the API: the command returns at once and the answer is published when ready.

use crate::runtime::Runtime;
use crate::summary::{DeepSeek, Summariser, SummaryKind, SummaryRequest};
use kyoshi_core::{Answer, AnswerKind, Event};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MAX_WORDS: usize = 40;
/// A cut-off to protect against a model that ignores the length it was given.
const HARD_MAX_WORDS: usize = 55;
/// How much of what was said since the last summary goes into `!whatsup`.
const RECENT_CHARS: usize = 3_000;
const NOTHING_YET: &str = "Nothing to report yet, check back in a few minutes.";

#[derive(Clone, Default)]
pub struct AnswerCache {
    /// The answer for each kind and the summary it was made from.
    made: Arc<Mutex<HashMap<AnswerKind, (i64, String)>>>,
    /// Held while an answer is being made, so simultaneous askers share one call.
    gate: Arc<tokio::sync::Mutex<()>>,
}

impl AnswerCache {
    fn get(&self, kind: AnswerKind) -> Option<(i64, String)> {
        return self.made.lock().unwrap_or_else(|e| e.into_inner()).get(&kind).cloned();
    }

    pub fn clear(&self) {
        self.made.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn put(&self, kind: AnswerKind, version: i64, text: String) {
        self.made.lock().unwrap_or_else(|e| e.into_inner()).insert(kind, (version, text));
    }
}

/// Whole-word, case-insensitive: "class" doesn't trip a filter on "ass". Matches the chat overlay's rule.
pub fn matches_filter(text: &str, words: &[String]) -> bool {
    let lower = text.to_lowercase();
    let boundary = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    return words.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).any(|w| {
        lower.match_indices(&w).any(|(i, m)| {
            boundary(lower[..i].chars().next_back()) && boundary(lower[i + m.len()..].chars().next())
        })
    });
}

fn limit_words(text: &str, max: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= max {
        return words.join(" ");
    }
    return format!("{}…", words[..max].join(" "));
}

/// Makes the answer, or says why there isn't one. Hidden when it contains a filtered word.
pub async fn answer(rt: &Runtime, summariser: &impl Summariser, kind: AnswerKind, now_ms: i64) -> Option<Answer> {
    let cfg = rt.cfg();
    let session = rt.sessions.current().await.ok()?;
    let stream = session.id;
    let (stored_kind, summary_kind) = match kind {
        AnswerKind::Whatsup => ("rolling", SummaryKind::AnswerRecent),
        AnswerKind::About => ("stream", SummaryKind::AnswerStream),
    };
    let seconds = cfg.summary.answer_seconds;
    let show = |text: String, as_of: Option<String>| Some(Answer { kind, text, as_of, seconds });

    let Some(latest) = rt.storage.summaries(stream, stored_kind).await.ok().and_then(|all| all.into_iter().last()) else {
        return show(NOTHING_YET.into(), None);
    };
    let age_mins = (now_ms - latest.at_ms).max(0) / 60_000;
    let stale_after = (cfg.summary.interval_minutes * 2.0).ceil() as i64;
    let age = crate::summary::age_label(latest.at_ms, now_ms);
    let as_of = (age_mins >= stale_after.max(2)).then(|| age.clone());

    let _gate = rt.answers.gate.lock().await;
    let text = match rt.answers.get(kind) {
        Some((version, text)) if version == latest.at_ms => text,
        cached => {
            let material = match kind {
                AnswerKind::Whatsup => {
                    let since = rt.storage.transcript_after(stream, latest.through_id, 200).await.unwrap_or_default();
                    let said = since.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
                    let said: String = said.chars().rev().take(RECENT_CHARS).collect::<Vec<_>>().into_iter().rev().collect();
                    format!("Latest rolling summary: {}\nSaid since then: {}", latest.summary, said)
                }
                AnswerKind::About => format!("Stream summary: {}", latest.summary),
            };
            let request = SummaryRequest {
                kind: summary_kind,
                text: material,
                stream_title: Some(session.title.clone()),
                stream_topic: Some(session.topic.clone()),
                active_task: None,
                previous: None,
            };
            match summariser.summarise(&request).await {
                Ok(done) => {
                    let text = limit_words(&done.summary.summary, HARD_MAX_WORDS);
                    let spent = crate::storage::StoredSummary {
                        session: stream,
                        kind: "answer".into(),
                        at_ms: now_ms,
                        through_id: 0,
                        summary: text.clone(),
                        topics: vec![],
                        current_task: None,
                        input_hit: done.usage.input_hit,
                        input_miss: done.usage.input_miss,
                        output: done.usage.output,
                    };
                    if let Err(e) = rt.storage.add_summary(&spent).await {
                        tracing::error!("recording answer usage: {e}");
                    }
                    crate::digest::publish(rt, stream).await;
                    rt.answers.put(kind, latest.at_ms, text.clone());
                    text
                }
                Err(e) => {
                    tracing::warn!("answering {kind:?}: {e}");
                    // Keep answering from what exists: the last answer, or the summary itself.
                    let text = cached.map(|(_, t)| t).unwrap_or_else(|| limit_words(&latest.summary, MAX_WORDS));
                    return finish(rt, text, Some(age), kind, seconds).await;
                }
            }
        }
    };
    return finish(rt, text, as_of, kind, seconds).await;
}

async fn finish(rt: &Runtime, text: String, as_of: Option<String>, kind: AnswerKind, seconds: u32) -> Option<Answer> {
    let words = rt.storage.word_filter().await.unwrap_or_default();
    if matches_filter(&text, &words) {
        tracing::info!("answer hidden by the word filter");
        return None;
    }
    return Some(Answer { kind, text, as_of, seconds });
}

/// Starts an answer in the background and publishes it when ready.
pub fn ask(rt: &Runtime, kind: AnswerKind) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let deepseek = DeepSeek::new(rt.secrets.clone(), rt.settings.clone());
        if let Some(answer) = answer(&rt, &deepseek, kind, crate::notices::now_ms()).await {
            rt.bus.publish(Event::AnswerShown { answer });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::{Storage, StoredSummary};
    use crate::summary::{SummariseError, Summarised, Summary, Usage};

    struct Fake {
        seen: Mutex<Vec<SummaryRequest>>,
        reply: Mutex<Result<String, SummariseError>>,
    }

    impl Fake {
        fn saying(text: &str) -> Self {
            return Self { seen: Mutex::default(), reply: Mutex::new(Ok(text.into())) };
        }
    }

    impl Summariser for Fake {
        async fn summarise(&self, r: &SummaryRequest) -> Result<Summarised, SummariseError> {
            self.seen.lock().unwrap().push(r.clone());
            return self.reply.lock().unwrap().clone().map(|t| Summarised {
                summary: Summary { summary: t, topics: vec![], current_task: None },
                usage: Usage::default(),
            });
        }
    }

    async fn rt() -> Runtime {
        return Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
    }

    async fn summarised(rt: &Runtime, kind: &str, text: &str, at_ms: i64, through_id: i64) {
        let s = StoredSummary { session: rt.sessions.id().await.unwrap(), kind: kind.into(), at_ms, through_id, summary: text.into(), topics: vec![], current_task: None, input_hit: 0, input_miss: 0, output: 0 };
        rt.storage.add_summary(&s).await.unwrap();
    }

    #[test]
    fn the_filter_matches_whole_words_only() {
        let words = vec!["ass".to_string(), " Heck ".to_string(), "".to_string()];
        assert!(!matches_filter("a class act", &words));
        assert!(matches_filter("What the HECK is this", &words));
        assert!(matches_filter("ass.", &words));
        assert!(!matches_filter("heckle", &words));
        assert!(!matches_filter("anything", &[]));
    }

    #[test]
    fn long_answers_are_cut_on_a_word() {
        assert_eq!(limit_words("a b c", 5), "a b c");
        assert_eq!(limit_words("a b c d", 2), "a b…");
    }

    #[tokio::test]
    async fn answers_once_per_summary_and_never_sends_viewer_text() {
        let rt = rt().await;
        let fake = Fake::saying("We are wiring up the voice log.");
        assert_eq!(answer(&rt, &fake, AnswerKind::Whatsup, 0).await.unwrap().text, NOTHING_YET, "no summary yet");
        assert!(fake.seen.lock().unwrap().is_empty());

        let session = rt.sessions.id().await.unwrap();
        rt.storage.add_segment(session, 1, 0.0, 1.0, "old words").await.unwrap();
        let id = rt.storage.add_segment(session, 2, 0.0, 1.0, "fresh words after the summary").await.unwrap();
        summarised(&rt, "rolling", "Setting up the overlay.", 60_000, id - 1).await;

        let a = answer(&rt, &fake, AnswerKind::Whatsup, 90_000).await.unwrap();
        assert_eq!((a.text.as_str(), a.as_of.as_deref(), a.seconds), ("We are wiring up the voice log.", None, 12));
        let again = answer(&rt, &fake, AnswerKind::Whatsup, 100_000).await.unwrap();
        assert_eq!(again.text, a.text);
        assert_eq!(fake.seen.lock().unwrap().len(), 1, "cached until the next summary");
        assert_eq!(rt.storage.summaries(session, "answer").await.unwrap().len(), 1, "the call is recorded for the spend");
        let sent = fake.seen.lock().unwrap()[0].clone();
        assert!(sent.text.contains("Setting up the overlay.") && sent.text.contains("fresh words"));
        assert!(!sent.text.contains("old words"), "only what was said after the summary");

        summarised(&rt, "rolling", "Now on storage.", 360_000, id).await;
        answer(&rt, &fake, AnswerKind::Whatsup, 370_000).await.unwrap();
        assert_eq!(fake.seen.lock().unwrap().len(), 2, "a new summary makes a new answer");

        summarised(&rt, "stream", "A coding stream about Kyoshi.", 360_000, 0).await;
        answer(&rt, &fake, AnswerKind::About, 370_000).await.unwrap();
        let about = fake.seen.lock().unwrap()[2].clone();
        assert_eq!(about.kind, SummaryKind::AnswerStream);
        assert!(about.text.contains("A coding stream about Kyoshi."));
    }

    #[tokio::test]
    async fn a_failing_model_falls_back_and_says_how_old_the_summary_is() {
        let rt = rt().await;
        summarised(&rt, "rolling", "Setting up the overlay.", 0, 0).await;
        let fake = Fake::saying("unused");
        *fake.reply.lock().unwrap() = Err(SummariseError::Unreachable("offline".into()));

        let a = answer(&rt, &fake, AnswerKind::Whatsup, 8 * 60_000).await.unwrap();
        assert_eq!(a.text, "Setting up the overlay.", "the summary itself, when there's no earlier answer");
        assert_eq!(a.as_of.as_deref(), Some("8 minutes ago"));

        *fake.reply.lock().unwrap() = Ok("Fresh answer.".into());
        assert_eq!(answer(&rt, &fake, AnswerKind::About, 0).await.unwrap().text, NOTHING_YET);
    }

    #[tokio::test]
    async fn an_answer_with_a_filtered_word_is_not_shown() {
        let rt = rt().await;
        summarised(&rt, "stream", "Anything.", 0, 0).await;
        rt.storage.set_word_filter(&["darn".to_string()]).await.unwrap();
        let fake = Fake::saying("Well, darn it all.");
        assert_eq!(answer(&rt, &fake, AnswerKind::About, 1_000).await, None);
    }
}
