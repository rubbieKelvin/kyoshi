//! Answers the app's read-only questions about what kyoshid has recorded.

use crate::runtime::Runtime;
use crate::storage::TranscriptSegment;
use kyoshi_core::{CommandError, LogQuery, LogResult, SummaryLine, TranscriptLine};

const MAX_LINES: u32 = 2_000;

fn line(s: TranscriptSegment) -> TranscriptLine {
    return TranscriptLine { at_ms: s.at_ms, stream: s.stream, text: s.text };
}

pub async fn run(rt: &Runtime, query: LogQuery) -> Result<LogResult, CommandError> {
    let store = &rt.storage;
    return Ok(match query {
        LogQuery::Streams => LogResult::Streams { streams: store.streams().await? },
        LogQuery::Transcript { stream, search, limit } => {
            let limit = limit.clamp(1, MAX_LINES);
            let found = match search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(q) => store.search_transcript(q, stream.as_deref(), limit).await?,
                None => store.transcript_lines(stream.as_deref(), limit).await?,
            };
            LogResult::Transcript { lines: found.into_iter().map(line).collect() }
        }
        LogQuery::Summaries { stream } => LogResult::Summaries {
            lines: store
                .summary_rows(stream.as_deref())
                .await?
                .into_iter()
                .map(|s| SummaryLine { at_ms: s.at_ms, stream: s.stream, kind: s.kind, text: s.summary, topics: s.topics })
                .collect(),
        },
        LogQuery::CommandHistory { stream, limit } => LogResult::CommandHistory { lines: store.command_history(stream.as_deref(), limit.clamp(1, MAX_LINES)).await? },
        LogQuery::DaemonLog { from_ms, to_ms, min_level, limit } => {
            LogResult::DaemonLog { lines: crate::logbuf::global().lines(from_ms, to_ms, min_level, limit.clamp(1, MAX_LINES) as usize) }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;

    #[tokio::test]
    async fn lists_streams_and_answers_each_kind_of_question() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let s = &rt.storage;
        s.add_segment("a", 100, 0.0, 1.0, "we are building the overlay").await.unwrap();
        s.add_segment("a", 200, 1.0, 2.0, "now the mascot").await.unwrap();
        s.add_segment("b", 900, 0.0, 1.0, "a later stream builds overlays too").await.unwrap();
        s.add_command_log("a", 150, "viewer", "!todo", "ran").await.unwrap();
        s.add_command_log("a", 160, "viewer", "!todo", "cooldown").await.unwrap();
        let stored = crate::storage::StoredSummary { stream: "a".into(), kind: "rolling".into(), at_ms: 300, through_id: 2, summary: "Overlay work.".into(), topics: vec!["overlay".into()], current_task: None, input_hit: 0, input_miss: 0, output: 0 };
        s.add_summary(&stored).await.unwrap();
        s.add_summary(&crate::storage::StoredSummary { kind: "answer".into(), at_ms: 310, ..stored.clone() }).await.unwrap();

        let LogResult::Streams { streams } = run(&rt, LogQuery::Streams).await.unwrap() else { panic!() };
        assert_eq!(streams.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "a"], "newest first");
        let a = &streams[1];
        assert_eq!((a.first_ms, a.last_ms, a.segments, a.summaries, a.commands), (100, 310, 2, 1, 2), "answers aren't counted as summaries");

        let LogResult::Transcript { lines } = run(&rt, LogQuery::Transcript { stream: Some("a".into()), search: None, limit: 10 }).await.unwrap() else { panic!() };
        assert_eq!(lines.iter().map(|l| l.at_ms).collect::<Vec<_>>(), [100, 200]);
        let LogResult::Transcript { lines } = run(&rt, LogQuery::Transcript { stream: None, search: Some("overlay".into()), limit: 10 }).await.unwrap() else { panic!() };
        assert_eq!(lines.len(), 2, "search spans streams and stems: overlays matches overlay");
        let LogResult::Transcript { lines } = run(&rt, LogQuery::Transcript { stream: Some("b".into()), search: Some("overlay".into()), limit: 10 }).await.unwrap() else { panic!() };
        assert_eq!(lines.len(), 1);

        let LogResult::Summaries { lines } = run(&rt, LogQuery::Summaries { stream: Some("a".into()) }).await.unwrap() else { panic!() };
        assert_eq!(lines.iter().map(|l| l.kind.as_str()).collect::<Vec<_>>(), ["rolling", "answer"]);
        let LogResult::CommandHistory { lines } = run(&rt, LogQuery::CommandHistory { stream: Some("a".into()), limit: 1 }).await.unwrap() else { panic!() };
        assert_eq!((lines.len(), lines[0].outcome.as_str()), (1, "cooldown"), "the newest one");
    }
}
