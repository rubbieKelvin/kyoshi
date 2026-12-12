//! Answers the app's read-only questions about what kyoshid has recorded.

use crate::runtime::Runtime;
use crate::storage::{SessionStats, TranscriptSegment};
use crate::summary::Usage;
use kyoshi_core::{CommandError, LogQuery, LogResult, SessionSummary, SummaryLine, TranscriptLine};

const MAX_LINES: u32 = 2_000;

fn line(s: TranscriptSegment) -> TranscriptLine {
    return TranscriptLine {
        id: s.id,
        at_ms: s.at_ms,
        session: s.session,
        text: s.text,
    };
}

fn summary(rt: &Runtime, s: SessionStats) -> SessionSummary {
    let (input_hit, input_miss, output) = s.tokens;
    let spend = Usage {
        input_hit,
        input_miss,
        output,
    }
    .cost_usd(&rt.cfg().summary);
    return SessionSummary {
        info: s.info,
        messages: s.messages,
        tasks_done: s.tasks_done,
        tasks_total: s.tasks_total,
        segments: s.segments,
        summaries: s.summaries,
        commands: s.commands,
        spend_micro_usd: (spend * 1_000_000.0).round() as u64,
        recap: s.recap,
    };
}

pub async fn run(rt: &Runtime, query: LogQuery) -> Result<LogResult, CommandError> {
    let store = &rt.storage;
    return Ok(match query {
        LogQuery::Sessions => {
            // Opening one first, so a fresh database lists the planned session too.
            rt.sessions.current().await?;
            LogResult::Sessions {
                sessions: store
                    .session_stats()
                    .await?
                    .into_iter()
                    .map(|s| summary(rt, s))
                    .collect(),
            }
        }

        LogQuery::Chat { session, limit } => LogResult::Chat {
            session,
            entries: store
                .recent_chat(session, limit.clamp(1, MAX_LINES))
                .await?,
        },
        LogQuery::Tasks { session } => LogResult::Tasks {
            session,
            todo: store.todo(session).await?,
        },
        LogQuery::Transcript {
            session,
            search,
            limit,
            before,
        } => {
            let limit = limit.clamp(1, MAX_LINES);
            let found = match search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(q) => store.search_transcript(q, session, limit).await?,
                None => store.transcript_lines(session, limit, before).await?,
            };

            LogResult::Transcript {
                lines: found.into_iter().map(line).collect(),
            }
        }

        LogQuery::Summaries { session } => LogResult::Summaries {
            lines: store
                .summary_rows(session)
                .await?
                .into_iter()
                .map(|s| SummaryLine {
                    at_ms: s.at_ms,
                    session: s.session,
                    kind: s.kind,
                    text: s.summary,
                    topics: s.topics,
                })
                .collect(),
        },
        LogQuery::CommandHistory { session, limit } => LogResult::CommandHistory {
            lines: store
                .command_history(session, limit.clamp(1, MAX_LINES))
                .await?,
        },
        LogQuery::DaemonLog {
            from_ms,
            to_ms,
            min_level,
            limit,
        } => LogResult::DaemonLog {
            lines: crate::logbuf::global().lines(
                from_ms,
                to_ms,
                min_level,
                limit.clamp(1, MAX_LINES) as usize,
            ),
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::storage::Storage;
    use kyoshi_core::{Command, SessionStatus};

    #[tokio::test]
    async fn lists_sessions_and_answers_each_kind_of_question() {
        let rt = Runtime::new(Config::default(), Storage::open_memory().await.unwrap());
        let s = &rt.storage;
        let a = rt.sessions.go_live().await.unwrap().id;
        s.add_segment(a, 100, 0.0, 1.0, "we are building the overlay")
            .await
            .unwrap();
        s.add_segment(a, 200, 1.0, 2.0, "now the mascot")
            .await
            .unwrap();
        s.add_command_log(a, 150, "viewer", "!todo", "ran")
            .await
            .unwrap();
        s.add_command_log(a, 160, "viewer", "!todo", "cooldown")
            .await
            .unwrap();
        let done = s.add_task(a, "overlay").await.unwrap();
        s.complete_task(a, done.id).await.unwrap();
        s.add_task(a, "mascot").await.unwrap();
        let stored = crate::storage::StoredSummary {
            session: a,
            kind: "stream".into(),
            at_ms: 300,
            through_id: 2,
            summary: "Overlay work.".into(),
            topics: vec!["overlay".into()],
            current_task: None,
            input_hit: 0,
            input_miss: 1_000_000,
            output: 0,
        };
        s.add_summary(&stored).await.unwrap();
        s.add_summary(&crate::storage::StoredSummary {
            kind: "answer".into(),
            at_ms: 310,
            ..stored.clone()
        })
        .await
        .unwrap();
        crate::dispatch::execute(&rt, Command::EndSession)
            .await
            .unwrap();
        let b = rt.sessions.id().await.unwrap();
        s.add_segment(b, 900, 0.0, 1.0, "a later stream builds overlays too")
            .await
            .unwrap();

        let LogResult::Sessions { sessions } = run(&rt, LogQuery::Sessions).await.unwrap() else {
            panic!()
        };
        assert_eq!(
            sessions.iter().map(|s| s.info.id).collect::<Vec<_>>(),
            [b, a],
            "newest first"
        );
        let first = &sessions[1];
        assert_eq!(first.info.status, SessionStatus::Ended);
        assert_eq!(
            (
                first.segments,
                first.summaries,
                first.commands,
                first.tasks_done,
                first.tasks_total
            ),
            (2, 1, 2, 1, 2),
            "answers aren't counted as summaries"
        );
        assert_eq!(first.recap.as_deref(), Some("Overlay work."));
        assert_eq!(
            first.spend_micro_usd, 600_000,
            "two calls of a million uncached tokens at $0.30"
        );

        let LogResult::Tasks { todo, .. } = run(&rt, LogQuery::Tasks { session: a }).await.unwrap()
        else {
            panic!()
        };
        assert_eq!(todo.tasks.len(), 2, "an ended session keeps its tasks");
        let LogResult::Transcript { lines } = run(
            &rt,
            LogQuery::Transcript {
                session: Some(a),
                search: None,
                limit: 10,
                before: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(
            lines.iter().map(|l| l.at_ms).collect::<Vec<_>>(),
            [100, 200]
        );
        let LogResult::Transcript { lines: page1 } = run(
            &rt,
            LogQuery::Transcript {
                session: Some(a),
                search: None,
                limit: 1,
                before: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(page1.iter().map(|l| l.at_ms).collect::<Vec<_>>(), [200]);
        let LogResult::Transcript { lines: page2 } = run(
            &rt,
            LogQuery::Transcript {
                session: Some(a),
                search: None,
                limit: 1,
                before: Some(page1[0].id),
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(page2.iter().map(|l| l.at_ms).collect::<Vec<_>>(), [100]);
        let LogResult::Transcript { lines } = run(
            &rt,
            LogQuery::Transcript {
                session: None,
                search: Some("overlay".into()),
                limit: 10,
                before: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(
            lines.len(),
            2,
            "search spans sessions and stems: overlays matches overlay"
        );
        let LogResult::Transcript { lines } = run(
            &rt,
            LogQuery::Transcript {
                session: Some(b),
                search: Some("overlay".into()),
                limit: 10,
                before: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(lines.len(), 1);

        let LogResult::Summaries { lines } = run(&rt, LogQuery::Summaries { session: Some(a) })
            .await
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(
            lines.iter().map(|l| l.kind.as_str()).collect::<Vec<_>>(),
            ["stream", "answer"]
        );
        let LogResult::CommandHistory { lines } = run(
            &rt,
            LogQuery::CommandHistory {
                session: Some(a),
                limit: 1,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(
            (lines.len(), lines[0].outcome.as_str()),
            (1, "cooldown"),
            "the newest one"
        );
    }
}
