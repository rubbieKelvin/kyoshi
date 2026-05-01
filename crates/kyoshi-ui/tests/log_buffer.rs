//! Tests for the editor's in-memory log ring buffer.
//!
//! The log lives on `EditorSession`; `push_log` appends and evicts oldest
//! entries once the buffer hits `LOG_BUFFER_CAPACITY`. We also assert the
//! `error_count` and `last_error` derivations stay consistent across pushes.

use kyoshi_ui::editor_session::{EditorSession, LogLevel, LOG_BUFFER_CAPACITY};

#[test]
fn push_log_appends_in_order() {
    let mut session = EditorSession::new();
    session.push_log(LogLevel::Info, "first");
    session.push_log(LogLevel::Warn, "second");
    session.push_log(LogLevel::Error, "third");

    assert_eq!(session.log_entries.len(), 3);
    assert_eq!(session.log_entries[0].message, "first");
    assert_eq!(session.log_entries[1].level, LogLevel::Warn);
    assert_eq!(session.log_entries[2].level, LogLevel::Error);
}

#[test]
fn push_log_evicts_oldest_when_capacity_exceeded() {
    let mut session = EditorSession::new();
    let total_pushes = LOG_BUFFER_CAPACITY + 25;
    for entry_index in 0..total_pushes {
        session.push_log(LogLevel::Info, format!("entry {entry_index}"));
    }

    assert_eq!(session.log_entries.len(), LOG_BUFFER_CAPACITY);

    let first_remaining_message = session.log_entries.first().expect("non-empty buffer").message.clone();
    let first_kept_index = total_pushes - LOG_BUFFER_CAPACITY;
    assert_eq!(first_remaining_message, format!("entry {first_kept_index}"));

    let last_remaining_message = session.log_entries.last().expect("non-empty buffer").message.clone();
    assert_eq!(last_remaining_message, format!("entry {}", total_pushes - 1));
}

#[test]
fn last_error_returns_most_recent_error() {
    let mut session = EditorSession::new();
    session.push_log(LogLevel::Error, "first error");
    session.push_log(LogLevel::Info, "noise");
    session.push_log(LogLevel::Error, "second error");
    session.push_log(LogLevel::Warn, "more noise");

    assert_eq!(session.last_error(), Some("second error"));
}

#[test]
fn last_error_returns_none_when_no_errors_present() {
    let mut session = EditorSession::new();
    session.push_log(LogLevel::Info, "informational");
    session.push_log(LogLevel::Warn, "soft warning");

    assert_eq!(session.last_error(), None);
}

#[test]
fn error_count_matches_pushed_errors() {
    let mut session = EditorSession::new();
    session.push_log(LogLevel::Info, "noise");
    assert_eq!(session.error_count(), 0);

    session.push_log(LogLevel::Error, "boom");
    session.push_log(LogLevel::Error, "kaboom");
    assert_eq!(session.error_count(), 2);

    session.clear_log();
    assert_eq!(session.error_count(), 0);
    assert!(session.log_entries.is_empty());
}
