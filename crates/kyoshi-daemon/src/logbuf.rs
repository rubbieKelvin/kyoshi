//! A bounded copy of kyoshid's own log lines, so the app can show them without reading a file.

use kyoshi_core::{DaemonLine, LogLevel};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

const CAPACITY: usize = 5_000;

#[derive(Default)]
pub struct LogBuffer(Mutex<VecDeque<DaemonLine>>);

static GLOBAL: OnceLock<LogBuffer> = OnceLock::new();

/// The process-wide buffer that the tracing layer writes to.
pub fn global() -> &'static LogBuffer {
    return GLOBAL.get_or_init(LogBuffer::default);
}

impl LogBuffer {
    pub fn push(&self, line: DaemonLine) {
        let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() == CAPACITY {
            q.pop_front();
        }

        q.push_back(line);
    }

    /// The newest `limit` lines in `[from_ms, to_ms]` at `min_level` or more severe, oldest first.
    pub fn lines(
        &self,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        min_level: LogLevel,
        limit: usize,
    ) -> Vec<DaemonLine> {
        let q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<DaemonLine> = q
            .iter()
            .rev()
            .filter(|l| {
                l.level <= min_level
                    && from_ms.is_none_or(|f| l.at_ms >= f)
                    && to_ms.is_none_or(|t| l.at_ms <= t)
            })
            .take(limit)
            .cloned()
            .collect();
        out.reverse();
        return out;
    }
}

#[derive(Default)]
struct Visitor {
    message: String,
    fields: String,
}

impl Visit for Visitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, " {}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            let _ = write!(self.fields, " {}={value}", field.name());
        }
    }
}

fn level(l: &Level) -> LogLevel {
    return match *l {
        Level::ERROR => LogLevel::Error,
        Level::WARN => LogLevel::Warn,
        Level::INFO => LogLevel::Info,
        Level::DEBUG => LogLevel::Debug,
        Level::TRACE => LogLevel::Trace,
    };
}

/// Copies every event that passes the subscriber's filter into the buffer.
pub struct BufferLayer;

impl<S: Subscriber> Layer<S> for BufferLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut v = Visitor::default();
        event.record(&mut v);
        global().push(DaemonLine {
            at_ms: crate::notices::now_ms(),
            level: level(event.metadata().level()),
            message: format!("{}{}", v.message, v.fields),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    fn line(at_ms: i64, level: LogLevel, message: &str) -> DaemonLine {
        return DaemonLine {
            at_ms,
            level,
            message: message.into(),
        };
    }

    #[test]
    fn keeps_the_newest_lines_and_filters_by_time_and_level() {
        let b = LogBuffer::default();
        for i in 0..(CAPACITY as i64 + 10) {
            b.push(line(
                i,
                if i % 2 == 0 {
                    LogLevel::Info
                } else {
                    LogLevel::Warn
                },
                &format!("m{i}"),
            ));
        }

        let all = b.lines(None, None, LogLevel::Trace, usize::MAX);
        assert_eq!(all.len(), CAPACITY);
        assert_eq!(all[0].message, "m10", "the oldest lines were dropped");

        let warns = b.lines(None, None, LogLevel::Warn, 3);
        assert_eq!(
            warns.iter().map(|l| l.message.as_str()).collect::<Vec<_>>(),
            ["m5005", "m5007", "m5009"]
        );
        let window = b.lines(Some(100), Some(103), LogLevel::Info, 10);
        assert_eq!(window.len(), 4);
    }

    #[test]
    fn the_layer_captures_message_and_fields() {
        let subscriber = tracing_subscriber::registry().with(BufferLayer);
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(code = "x", "something odd");
        });

        let found = global()
            .lines(None, None, LogLevel::Warn, 50)
            .into_iter()
            .any(|l| l.message == "something odd code=x");
        assert!(found);
    }
}
