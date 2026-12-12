//! Every few minutes while live: summarises what was said since the last summary (with the active
//! to-do item as context), then refreshes the stream summary from all the rolling ones. A failed call
//! changes nothing, so the next cycle retries the same text.

use crate::bus::EventBus;
use crate::runtime::Runtime;
use crate::storage::StoredSummary;
use crate::summary::{DeepSeek, Latest, Summaries, Summariser, SummaryKind, SummaryRequest, Usage};
use kyoshi_core::{Event, SessionId, SummaryInfo, SummaryState};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Fewer words than this since the last summary means there is nothing worth sending.
const MIN_WORDS: usize = 8;
/// A window longer than this keeps its newest part, so one call never grows without bound.
const MAX_WINDOW_CHARS: usize = 24_000;
const MAX_SEGMENTS: u32 = 2_000;
/// How many rolling summaries feed one stream summary.
const MAX_ROLLING_IN_STREAM: usize = 60;

/// The newest summaries and spend, published to clients when they change.
#[derive(Clone)]
pub struct DigestHandle {
    pub summaries: Summaries,
    state: Arc<Mutex<SummaryState>>,
    bus: EventBus,
}

impl DigestHandle {
    pub fn new(bus: EventBus) -> Self {
        return Self {
            summaries: Summaries::default(),
            state: Arc::default(),
            bus,
        };
    }

    pub fn state(&self) -> SummaryState {
        return self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    /// Forgets every summary, after the voice log was wiped.
    pub fn reset(&self) {
        self.summaries.clear();
        self.publish(0);
    }

    fn publish(&self, spend_micro_usd: u64) {
        let info = |l: Latest| SummaryInfo {
            text: l.summary.summary,
            topics: l.summary.topics,
            current_task: l.summary.current_task,
            at_ms: l.at_ms,
        };
        let next = SummaryState {
            rolling: self.summaries.rolling().map(info),
            stream: self.summaries.stream().map(info),
            error: self.summaries.last_error(),
            spend_micro_usd,
        };

        let changed = {
            let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let changed = *s != next;
            *s = next.clone();
            changed
        };

        if changed {
            self.bus.publish(Event::SummaryChanged { state: next });
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Tick {
    Skipped(&'static str),
    Summarised,
    Failed,
}

fn keep_tail(text: String, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text;
    }

    return text.chars().skip(count - max_chars).collect();
}

/// One cycle for the open session.
pub async fn tick(rt: &Runtime, summariser: &impl Summariser, now_ms: i64) -> Tick {
    let session = match rt.sessions.current().await {
        Ok(info) => info,
        Err(e) => {
            tracing::error!("reading the session: {e}");
            return Tick::Failed;
        }
    };

    let (stream, title, topic) = (
        session.id,
        Some(session.title.clone()),
        Some(session.topic.clone()),
    );
    let store = &rt.storage;

    let prior = match store.summaries(stream, "rolling").await {
        Ok(all) => all.into_iter().last(),
        Err(e) => {
            tracing::error!("reading summaries: {e}");
            return Tick::Failed;
        }
    };

    let through = prior.as_ref().map_or(0, |p| p.through_id);
    let segments = match store.transcript_after(stream, through, MAX_SEGMENTS).await {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("reading transcript: {e}");
            return Tick::Failed;
        }
    };

    let text = segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    if text.split_whitespace().count() < MIN_WORDS {
        return Tick::Skipped("nothing new was said");
    }

    let through_id = segments.last().map_or(through, |s| s.id);

    let active_task = match store.todo(stream).await {
        Ok(todo) => todo
            .active
            .and_then(|id| todo.tasks.iter().find(|t| t.id == id))
            .map(|t| t.title.clone()),
        Err(_) => None,
    };

    let request = SummaryRequest {
        kind: SummaryKind::Rolling,
        text: keep_tail(text, MAX_WINDOW_CHARS),
        stream_title: title.clone(),
        stream_topic: topic.clone(),
        active_task,
        previous: prior.map(|p| p.summary),
    };

    let rolling = match rt.digest.summaries.run(summariser, &request, now_ms).await {
        Ok(done) => done,
        Err(_) => {
            publish(rt, stream).await;
            return Tick::Failed;
        }
    };

    let usage = rolling.usage;
    let stored = StoredSummary {
        session: stream,
        kind: "rolling".into(),
        at_ms: now_ms,
        through_id,
        summary: rolling.summary.summary.clone(),
        topics: rolling.summary.topics.clone(),
        current_task: rolling.summary.current_task.clone(),
        input_hit: usage.input_hit,
        input_miss: usage.input_miss,
        output: usage.output,
    };

    if let Err(e) = store.add_summary(&stored).await {
        tracing::error!("saving rolling summary: {e}");
    }

    // The stream summary is built from every rolling summary, so it covers the whole broadcast.
    let rollings = store.summaries(stream, "rolling").await.unwrap_or_default();
    let skip = rollings.len().saturating_sub(MAX_ROLLING_IN_STREAM);
    let material = rollings
        .iter()
        .skip(skip)
        .enumerate()
        .map(|(i, r)| format!("{}. {}", i + 1, r.summary))
        .collect::<Vec<_>>()
        .join("\n");
    let previous = store
        .summaries(stream, "stream")
        .await
        .unwrap_or_default()
        .into_iter()
        .last()
        .map(|s| s.summary);
    let request = SummaryRequest {
        kind: SummaryKind::Stream,
        text: material,
        stream_title: title,
        stream_topic: topic,
        active_task: None,
        previous,
    };
    if let Ok(done) = rt.digest.summaries.run(summariser, &request, now_ms).await {
        let stored = StoredSummary {
            session: stream,
            kind: "stream".into(),
            at_ms: now_ms,
            through_id: 0,
            summary: done.summary.summary,
            topics: done.summary.topics,
            current_task: done.summary.current_task,
            input_hit: done.usage.input_hit,
            input_miss: done.usage.input_miss,
            output: done.usage.output,
        };

        if let Err(e) = store.add_summary(&stored).await {
            tracing::error!("saving stream summary: {e}");
        }
    }

    publish(rt, stream).await;
    return Tick::Summarised;
}

/// Sends the current summaries and the session's spend to clients.
pub async fn publish(rt: &Runtime, session: SessionId) {
    let (hit, miss, out) = rt.storage.summary_usage(session).await.unwrap_or_default();
    let spend = Usage {
        input_hit: hit,
        input_miss: miss,
        output: out,
    }
    .cost_usd(&rt.cfg().summary);
    rt.digest.publish((spend * 1_000_000.0).round() as u64);
}

pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let deepseek = DeepSeek::new(rt.secrets.clone(), rt.settings.clone());
        loop {
            let minutes = rt.cfg().summary.interval_minutes.clamp(1.0, 60.0);
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_secs_f64(minutes * 60.0)) => {}
            }

            // Only while live and not paused: nothing leaves the Mac otherwise.
            if !crate::voice::wanted(&rt) {
                continue;
            }

            let outcome = tick(&rt, &deepseek, crate::notices::now_ms()).await;
            tracing::info!(?outcome, "summary cycle");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use crate::summary::{SummariseError, Summarised, Summary};

    struct Fake {
        seen: Mutex<Vec<SummaryRequest>>,
        fail: Mutex<bool>,
    }

    impl Fake {
        fn new() -> Self {
            return Self {
                seen: Mutex::default(),
                fail: Mutex::new(false),
            };
        }
    }

    impl Summariser for Fake {
        async fn summarise(&self, r: &SummaryRequest) -> Result<Summarised, SummariseError> {
            self.seen.lock().unwrap().push(r.clone());
            if *self.fail.lock().unwrap() {
                return Err(SummariseError::Unreachable("offline".into()));
            }

            let text = format!("summary {}", self.seen.lock().unwrap().len());
            return Ok(Summarised {
                summary: Summary {
                    summary: text,
                    topics: vec!["t".into()],
                    current_task: None,
                },
                usage: Usage {
                    input_hit: 0,
                    input_miss: 1_000_000,
                    output: 0,
                },
            });
        }
    }

    async fn rt() -> Runtime {
        return Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
    }

    async fn say(rt: &Runtime, text: &str) {
        rt.storage
            .add_segment(rt.sessions.id().await.unwrap(), 1, 0.0, 1.0, text)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn summarises_only_what_is_new_and_chains_from_the_previous_summary() {
        let rt = rt().await;
        let fake = Fake::new();
        let session = rt.sessions.id().await.unwrap();
        rt.sessions
            .update(Some("Building Kyoshi".into()), Some("the voice log".into()))
            .await
            .unwrap();
        let task = rt
            .storage
            .add_task(session, "Wire up the voice log")
            .await
            .unwrap();
        rt.storage
            .set_active_task(session, Some(task.id))
            .await
            .unwrap();

        say(&rt, "too short").await;
        assert_eq!(
            tick(&rt, &fake, 1_000).await,
            Tick::Skipped("nothing new was said")
        );
        assert!(
            fake.seen.lock().unwrap().is_empty(),
            "nothing is sent for a near-empty window"
        );

        say(&rt, "now we are connecting the speech helper to the daemon").await;
        assert_eq!(tick(&rt, &fake, 2_000).await, Tick::Summarised);
        {
            let seen = fake.seen.lock().unwrap();
            assert_eq!(seen.len(), 2, "a rolling summary then a stream summary");
            assert_eq!(seen[0].kind, SummaryKind::Rolling);
            assert!(seen[0].text.contains("too short") && seen[0].text.contains("speech helper"));
            assert_eq!(
                seen[0].active_task.as_deref(),
                Some("Wire up the voice log")
            );
            assert_eq!(
                (
                    seen[0].stream_title.as_deref(),
                    seen[0].stream_topic.as_deref()
                ),
                (Some("Building Kyoshi"), Some("the voice log")),
                "the session's own title and topic"
            );
            assert_eq!(seen[1].kind, SummaryKind::Stream);
            assert!(seen[1].text.starts_with("1. summary 1"));
        }

        assert_eq!(
            tick(&rt, &fake, 3_000).await,
            Tick::Skipped("nothing new was said"),
            "no repeat without new speech"
        );

        say(
            &rt,
            "next we write the transcript storage with full text search",
        )
        .await;
        assert_eq!(tick(&rt, &fake, 4_000).await, Tick::Summarised);
        let seen = fake.seen.lock().unwrap();
        let second = &seen[2];
        assert!(
            !second.text.contains("speech helper"),
            "only text after the last summary"
        );
        assert_eq!(second.previous.as_deref(), Some("summary 1"));
        let stream = &seen[3];
        assert!(stream.text.contains("1. summary 1") && stream.text.contains("2. summary 3"));
        assert_eq!(stream.previous.as_deref(), Some("summary 2"));
        drop(seen);

        let state = rt.digest.state();
        assert_eq!(state.rolling.unwrap().at_ms, 4_000);
        assert!(state.stream.is_some() && state.error.is_none());
        assert_eq!(
            state.spend_micro_usd, 1_200_000,
            "four calls of a million uncached tokens at $0.30"
        );
        assert_eq!(
            rt.storage
                .summaries(session, "rolling")
                .await
                .unwrap()
                .len(),
            2
        );
    }

    #[tokio::test]
    async fn a_failed_cycle_keeps_the_old_summary_and_retries_the_same_text() {
        let rt = rt().await;
        let fake = Fake::new();
        say(&rt, "we are testing the first window of speech right now").await;
        assert_eq!(tick(&rt, &fake, 1_000).await, Tick::Summarised);

        say(
            &rt,
            "and here is a second window that will fail to summarise",
        )
        .await;
        *fake.fail.lock().unwrap() = true;
        assert_eq!(tick(&rt, &fake, 2_000).await, Tick::Failed);
        let state = rt.digest.state();
        assert_eq!(
            state.rolling.as_ref().unwrap().text,
            "summary 1",
            "the last good summary stays"
        );
        assert!(state.error.unwrap().contains("offline"));

        *fake.fail.lock().unwrap() = false;
        say(&rt, "and a third bit arrives while the network was down").await;
        assert_eq!(tick(&rt, &fake, 3_000).await, Tick::Summarised);
        let seen = fake.seen.lock().unwrap();
        let retry = seen
            .iter()
            .filter(|r| r.kind == SummaryKind::Rolling)
            .last()
            .unwrap();
        assert!(
            retry.text.contains("second window") && retry.text.contains("third bit"),
            "the failed window is not lost"
        );
        assert!(rt.digest.state().error.is_none());
    }

    #[test]
    fn long_windows_keep_their_newest_part() {
        assert_eq!(keep_tail("abcdef".into(), 3), "def");
        assert_eq!(keep_tail("abc".into(), 10), "abc");
    }
}
