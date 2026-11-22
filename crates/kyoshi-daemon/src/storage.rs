use kyoshi_core::{
    Author, ChatEntry, ChatMessage, MessageKind, Notice, NoticeId, NoticeMode, Platform, StateSnapshot, Task, TaskId,
    TodoList,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::Path;

const KEY_ACTIVE_TASK: &str = "active_task";
const KEY_PINNED: &str = "pinned_message";
const KEY_WORD_FILTER: &str = "word_filter";
const KEY_MASCOT: &str = "mascot_enabled";

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
    #[error("migration: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("encoding: {0}")]
    Json(#[from] serde_json::Error),
    #[error("creating data dir: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, StorageError>;

#[derive(Debug, Clone)]
pub struct Storage {
    pool: SqlitePool,
}

impl Storage {
    /// Opens (creating if needed) `<dir>/kyoshi.db` and applies migrations.
    pub async fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let opts = SqliteConnectOptions::new()
            .filename(dir.join("kyoshi.db"))
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;

        return Self::migrated(pool).await;
    }

    #[cfg(test)]
    pub async fn open_memory() -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().in_memory(true))
            .await?;
        return Self::migrated(pool).await;
    }

    async fn migrated(pool: SqlitePool) -> Result<Self> {
        sqlx::migrate!("./migrations").run(&pool).await?;
        return Ok(Self { pool });
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }

    pub async fn snapshot(&self, chat_limit: u32) -> Result<StateSnapshot> {
        return Ok(StateSnapshot {
            chat: self.recent_chat(chat_limit).await?,
            pinned: self.pinned().await?,
            word_filter: self.word_filter().await?,
            todo: self.todo().await?,
            notices: self.notices().await?,
            pomodoro: Default::default(),
            mascot: Default::default(),
            quota: Default::default(),
            obs: Default::default(),
            youtube: Default::default(),
            voice: Default::default(),
            summary: Default::default(),
            health: Default::default(),
            theme: Default::default(),
            info: Default::default(),
            commands: Vec::new(),
            settings: Vec::new(),
            auth: Default::default(),
            secrets: Default::default(),
        });
    }

    // chat

    /// Returns false when the message id was already stored.
    pub async fn insert_message(&self, m: &ChatMessage) -> Result<bool> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO chat_messages (id, platform, author_id, author, text, kind, published_at_ms)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&m.id)
        .bind(serde_json::to_string(&m.platform)?.trim_matches('"'))
        .bind(&m.author.id)
        .bind(serde_json::to_string(&m.author)?)
        .bind(&m.text)
        .bind(serde_json::to_string(&m.kind)?)
        .bind(m.published_at_ms)
        .execute(&self.pool)
        .await?;
        return Ok(res.rows_affected() > 0);
    }

    pub async fn add_segment(&self, stream: &str, at_ms: i64, start_s: f64, end_s: f64, text: &str) -> Result<i64> {
        let res = sqlx::query("INSERT INTO transcript (stream, at_ms, start_s, end_s, text) VALUES (?, ?, ?, ?, ?)")
            .bind(stream)
            .bind(at_ms)
            .bind(start_s)
            .bind(end_s)
            .bind(text)
            .execute(&self.pool)
            .await?;
        return Ok(res.last_insert_rowid());
    }

    /// Segments of a stream whose start time is in `[from_ms, to_ms)`, oldest first.
    pub async fn transcript_between(&self, stream: &str, from_ms: i64, to_ms: i64) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, stream, at_ms, text FROM transcript WHERE stream = ? AND at_ms >= ? AND at_ms < ? ORDER BY at_ms, id")
            .bind(stream)
            .bind(from_ms)
            .bind(to_ms)
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Segments saved after row `after_id`, oldest first; the newest `limit` if there are more.
    pub async fn transcript_after(&self, stream: &str, after_id: i64, limit: u32) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, stream, at_ms, text FROM (SELECT * FROM transcript WHERE stream = ? AND id > ? ORDER BY id DESC LIMIT ?) ORDER BY id")
            .bind(stream)
            .bind(after_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    pub async fn add_summary(&self, s: &StoredSummary) -> Result<i64> {
        let res = sqlx::query(
            "INSERT INTO summaries (stream, kind, at_ms, through_id, summary, topics, current_task, input_hit, input_miss, output)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&s.stream)
        .bind(&s.kind)
        .bind(s.at_ms)
        .bind(s.through_id)
        .bind(&s.summary)
        .bind(serde_json::to_string(&s.topics)?)
        .bind(&s.current_task)
        .bind(s.input_hit as i64)
        .bind(s.input_miss as i64)
        .bind(s.output as i64)
        .execute(&self.pool)
        .await?;
        return Ok(res.last_insert_rowid());
    }

    /// A stream's summaries of one kind (`rolling` or `stream`), oldest first.
    pub async fn summaries(&self, stream: &str, kind: &str) -> Result<Vec<StoredSummary>> {
        let rows = sqlx::query("SELECT * FROM summaries WHERE stream = ? AND kind = ? ORDER BY at_ms, id")
            .bind(stream)
            .bind(kind)
            .fetch_all(&self.pool)
            .await?;
        return rows.iter().map(summary_row).collect();
    }

    /// Total tokens spent on a stream's summaries: (cached input, uncached input, output).
    pub async fn summary_usage(&self, stream: &str) -> Result<(u64, u64, u64)> {
        let r = sqlx::query("SELECT COALESCE(SUM(input_hit),0) h, COALESCE(SUM(input_miss),0) m, COALESCE(SUM(output),0) o FROM summaries WHERE stream = ?")
            .bind(stream)
            .fetch_one(&self.pool)
            .await?;
        return Ok((r.get::<i64, _>("h") as u64, r.get::<i64, _>("m") as u64, r.get::<i64, _>("o") as u64));
    }

    /// The newest `limit` segments of a stream, oldest first.
    pub async fn transcript_tail(&self, stream: &str, limit: u32) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, stream, at_ms, text FROM (SELECT * FROM transcript WHERE stream = ? ORDER BY at_ms DESC, id DESC LIMIT ?) ORDER BY at_ms, id")
            .bind(stream)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Full-text search over every stream (or one), best match first. The words are matched as given,
    /// so characters FTS5 treats as syntax can't break the query; matching is stemmed, so "building"
    /// finds "build".
    pub async fn search_transcript(&self, query: &str, stream: Option<&str>, limit: u32) -> Result<Vec<TranscriptSegment>> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|w| format!("\"{}\"", w.replace('"', "")))
            .filter(|w| w != "\"\"")
            .collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            "SELECT t.id, t.stream, t.at_ms, t.text FROM transcript_fts f JOIN transcript t ON t.id = f.rowid
             WHERE transcript_fts MATCH ? AND (? IS NULL OR t.stream = ?) ORDER BY f.rank LIMIT ?",
        )
        .bind(terms.join(" "))
        .bind(stream)
        .bind(stream)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Deletes a stream's transcript and summaries, or all of them; returns how many segments went.
    pub async fn wipe_transcript(&self, stream: Option<&str>) -> Result<u64> {
        sqlx::query("DELETE FROM summaries WHERE ? IS NULL OR stream = ?").bind(stream).bind(stream).execute(&self.pool).await?;
        let res = sqlx::query("DELETE FROM transcript WHERE ? IS NULL OR stream = ?")
            .bind(stream)
            .bind(stream)
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected());
    }

    /// The newest `limit` segments of one stream, or of all of them, oldest first.
    pub async fn transcript_lines(&self, stream: Option<&str>, limit: u32) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, stream, at_ms, text FROM (SELECT * FROM transcript WHERE ? IS NULL OR stream = ? ORDER BY at_ms DESC, id DESC LIMIT ?) ORDER BY at_ms, id")
            .bind(stream)
            .bind(stream)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Every summary and answer of one stream, or of all of them, oldest first.
    pub async fn summary_rows(&self, stream: Option<&str>) -> Result<Vec<StoredSummary>> {
        let rows = sqlx::query("SELECT * FROM summaries WHERE ? IS NULL OR stream = ? ORDER BY at_ms, id")
            .bind(stream)
            .bind(stream)
            .fetch_all(&self.pool)
            .await?;
        return rows.iter().map(summary_row).collect();
    }

    pub async fn add_command_log(&self, stream: &str, at_ms: i64, user: &str, text: &str, outcome: &str) -> Result<()> {
        sqlx::query("INSERT INTO command_log (stream, at_ms, user, text, outcome) VALUES (?, ?, ?, ?, ?)")
            .bind(stream)
            .bind(at_ms)
            .bind(user)
            .bind(text)
            .bind(outcome)
            .execute(&self.pool)
            .await?;
        return Ok(());
    }

    /// The newest `limit` commands of one stream, or of all of them, oldest first.
    pub async fn command_history(&self, stream: Option<&str>, limit: u32) -> Result<Vec<kyoshi_core::CommandLine>> {
        let rows = sqlx::query("SELECT stream, at_ms, user, text, outcome FROM (SELECT * FROM command_log WHERE ? IS NULL OR stream = ? ORDER BY at_ms DESC, id DESC LIMIT ?) ORDER BY at_ms, id")
            .bind(stream)
            .bind(stream)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .iter()
            .map(|r| kyoshi_core::CommandLine { at_ms: r.get("at_ms"), stream: r.get("stream"), user: r.get("user"), text: r.get("text"), outcome: r.get("outcome") })
            .collect());
    }

    /// Every stream that has anything recorded, newest first.
    pub async fn streams(&self) -> Result<Vec<kyoshi_core::StreamInfo>> {
        let rows = sqlx::query(
            "SELECT stream, MIN(t) first_ms, MAX(t) last_ms, SUM(s) segs, SUM(m) sums, SUM(c) cmds FROM (
                 SELECT stream, at_ms t, 1 s, 0 m, 0 c FROM transcript
                 UNION ALL SELECT stream, at_ms, 0, CASE WHEN kind = 'answer' THEN 0 ELSE 1 END, 0 FROM summaries
                 UNION ALL SELECT stream, at_ms, 0, 0, 1 FROM command_log
             ) GROUP BY stream ORDER BY last_ms DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        return Ok(rows
            .iter()
            .map(|r| kyoshi_core::StreamInfo {
                id: r.get("stream"),
                first_ms: r.get("first_ms"),
                last_ms: r.get("last_ms"),
                segments: r.get::<i64, _>("segs") as u64,
                summaries: r.get::<i64, _>("sums") as u64,
                commands: r.get::<i64, _>("cmds") as u64,
            })
            .collect());
    }

    pub async fn message_exists(&self, id: &str) -> Result<bool> {
        let row = sqlx::query("SELECT 1 FROM chat_messages WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row.is_some());
    }

    pub async fn set_hidden(&self, id: &str, hidden: bool) -> Result<bool> {
        let res = sqlx::query("UPDATE chat_messages SET hidden = ? WHERE id = ?")
            .bind(hidden)
            .bind(id)
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    pub async fn set_highlighted(&self, id: &str, highlighted: bool) -> Result<bool> {
        let res = sqlx::query("UPDATE chat_messages SET highlighted = ? WHERE id = ?")
            .bind(highlighted)
            .bind(id)
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    /// Newest `limit` messages, oldest first.
    pub async fn recent_chat(&self, limit: u32) -> Result<Vec<ChatEntry>> {
        let rows = sqlx::query(
            "SELECT id, author, text, kind, published_at_ms, hidden, highlighted FROM (
                SELECT rowid AS r, * FROM chat_messages ORDER BY rowid DESC LIMIT ?
             ) ORDER BY r ASC",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let author: Author = serde_json::from_str(row.get("author"))?;
            let kind: MessageKind = serde_json::from_str(row.get("kind"))?;
            out.push(ChatEntry {
                message: ChatMessage {
                    id: row.get("id"),
                    platform: Platform::YouTube,
                    author,
                    text: row.get("text"),
                    kind,
                    published_at_ms: row.get("published_at_ms"),
                },
                hidden: row.get("hidden"),
                highlighted: row.get("highlighted"),
            });
        }
        return Ok(out);
    }

    // tasks

    pub async fn add_task(&self, title: &str) -> Result<Task> {
        let row = sqlx::query(
            "INSERT INTO tasks (title, position) VALUES (?, COALESCE((SELECT MAX(position) + 1 FROM tasks), 0)) RETURNING id",
        )
        .bind(title)
        .fetch_one(&self.pool)
        .await?;
        let id: i64 = row.get("id");
        return Ok(Task {
            id: TaskId(id as u64),
            title: title.to_string(),
            done: false,
        });
    }

    pub async fn complete_task(&self, id: TaskId) -> Result<bool> {
        let res = sqlx::query("UPDATE tasks SET done = 1 WHERE id = ?")
            .bind(id.0 as i64)
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    pub async fn remove_task(&self, id: TaskId) -> Result<bool> {
        let res = sqlx::query("DELETE FROM tasks WHERE id = ?")
            .bind(id.0 as i64)
            .execute(&self.pool)
            .await?;
        if self.active_task().await? == Some(id) {
            self.set_active_task(None).await?;
        }
        return Ok(res.rows_affected() > 0);
    }

    /// Positions follow `order`; ids not listed keep their relative order after it.
    pub async fn reorder_tasks(&self, order: &[TaskId]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (i, id) in order.iter().enumerate() {
            sqlx::query("UPDATE tasks SET position = ? WHERE id = ?")
                .bind(i as i64)
                .bind(id.0 as i64)
                .execute(&mut *tx)
                .await?;
        }
        let base = order.len() as i64;
        sqlx::query("UPDATE tasks SET position = position + ? WHERE id NOT IN (SELECT value FROM json_each(?))")
            .bind(base)
            .bind(serde_json::to_string(&order.iter().map(|i| i.0).collect::<Vec<_>>())?)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }

    pub async fn todo(&self) -> Result<TodoList> {
        let rows = sqlx::query("SELECT id, title, done FROM tasks ORDER BY position ASC, id ASC")
            .fetch_all(&self.pool)
            .await?;
        let tasks = rows
            .into_iter()
            .map(|r| Task {
                id: TaskId(r.get::<i64, _>("id") as u64),
                title: r.get("title"),
                done: r.get("done"),
            })
            .collect();
        return Ok(TodoList {
            tasks,
            active: self.active_task().await?,
        });
    }

    pub async fn active_task(&self) -> Result<Option<TaskId>> {
        let v = self.get_state(KEY_ACTIVE_TASK).await?;
        return Ok(v.and_then(|s| s.parse::<u64>().ok()).map(TaskId));
    }

    pub async fn set_active_task(&self, id: Option<TaskId>) -> Result<()> {
        return self
            .put_state(KEY_ACTIVE_TASK, id.map(|i| i.0.to_string()))
            .await;
    }

    // quota

    /// Adds to a day's usage and returns the new total.
    pub async fn add_quota_usage(&self, day: &str, units: u32) -> Result<u32> {
        let row = sqlx::query(
            "INSERT INTO quota_usage (day, units) VALUES (?, ?)
             ON CONFLICT(day) DO UPDATE SET units = units + excluded.units RETURNING units",
        )
        .bind(day)
        .bind(i64::from(units))
        .fetch_one(&self.pool)
        .await?;
        return Ok(row.get::<i64, _>("units") as u32);
    }

    /// Raises a day's usage to at least `units`, for when the API says the quota is spent.
    pub async fn raise_quota_usage(&self, day: &str, units: u32) -> Result<u32> {
        let row = sqlx::query(
            "INSERT INTO quota_usage (day, units) VALUES (?, ?)
             ON CONFLICT(day) DO UPDATE SET units = MAX(units, excluded.units) RETURNING units",
        )
        .bind(day)
        .bind(i64::from(units))
        .fetch_one(&self.pool)
        .await?;
        return Ok(row.get::<i64, _>("units") as u32);
    }

    pub async fn quota_used(&self, day: &str) -> Result<u32> {
        let row = sqlx::query("SELECT units FROM quota_usage WHERE day = ?").bind(day).fetch_optional(&self.pool).await?;
        return Ok(row.map(|r| r.get::<i64, _>("units") as u32).unwrap_or(0));
    }

    // notices

    pub async fn add_notice(&self, text: &str, mode: NoticeMode, expires_at_ms: Option<i64>) -> Result<Notice> {
        let row = sqlx::query("INSERT INTO notices (text, mode, expires_at_ms) VALUES (?, ?, ?) RETURNING id")
            .bind(text)
            .bind(mode_str(mode))
            .bind(expires_at_ms)
            .fetch_one(&self.pool)
            .await?;
        let id: i64 = row.get("id");
        return Ok(Notice { id: NoticeId(id as u64), text: text.to_string(), mode, expires_at_ms });
    }

    /// Oldest first.
    pub async fn notices(&self) -> Result<Vec<Notice>> {
        let rows = sqlx::query("SELECT id, text, mode, expires_at_ms FROM notices ORDER BY id ASC")
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .into_iter()
            .map(|r| Notice {
                id: NoticeId(r.get::<i64, _>("id") as u64),
                text: r.get("text"),
                mode: if r.get::<String, _>("mode") == "static" { NoticeMode::Static } else { NoticeMode::Scroll },
                expires_at_ms: r.get("expires_at_ms"),
            })
            .collect());
    }

    pub async fn remove_notice(&self, id: NoticeId) -> Result<bool> {
        let res = sqlx::query("DELETE FROM notices WHERE id = ?").bind(id.0 as i64).execute(&self.pool).await?;
        return Ok(res.rows_affected() > 0);
    }

    /// Deletes every notice and returns their ids.
    pub async fn clear_notices(&self) -> Result<Vec<NoticeId>> {
        let rows = sqlx::query("DELETE FROM notices RETURNING id").fetch_all(&self.pool).await?;
        return Ok(rows.into_iter().map(|r| NoticeId(r.get::<i64, _>("id") as u64)).collect());
    }

    /// Deletes notices whose expiry is at or before `now_ms` and returns their ids.
    pub async fn take_expired_notices(&self, now_ms: i64) -> Result<Vec<NoticeId>> {
        let rows = sqlx::query("DELETE FROM notices WHERE expires_at_ms IS NOT NULL AND expires_at_ms <= ? RETURNING id")
            .bind(now_ms)
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.into_iter().map(|r| NoticeId(r.get::<i64, _>("id") as u64)).collect());
    }

    // overlay settings

    pub async fn pinned(&self) -> Result<Option<String>> {
        return self.get_state(KEY_PINNED).await;
    }

    pub async fn set_pinned(&self, id: Option<&str>) -> Result<()> {
        return self.put_state(KEY_PINNED, id.map(str::to_string)).await;
    }

    pub async fn word_filter(&self) -> Result<Vec<String>> {
        return match self.get_state(KEY_WORD_FILTER).await? {
            Some(s) => Ok(serde_json::from_str(&s)?),
            None => Ok(Vec::new()),
        };
    }

    pub async fn set_word_filter(&self, words: &[String]) -> Result<()> {
        return self
            .put_state(KEY_WORD_FILTER, Some(serde_json::to_string(words)?))
            .await;
    }

    pub async fn account_channel(&self, key: &str) -> Result<Option<String>> {
        return self.get_state(key).await;
    }

    pub async fn set_account_channel(&self, key: &str, channel: Option<&str>) -> Result<()> {
        return self.put_state(key, channel.map(str::to_string)).await;
    }

    pub async fn mascot_enabled(&self) -> Result<Option<bool>> {
        return Ok(self.get_state(KEY_MASCOT).await?.map(|v| v == "1"));
    }

    pub async fn set_mascot_enabled(&self, enabled: bool) -> Result<()> {
        return self.put_state(KEY_MASCOT, Some(if enabled { "1" } else { "0" }.to_string())).await;
    }

    async fn get_state(&self, key: &str) -> Result<Option<String>> {
        let row = sqlx::query("SELECT value FROM state WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row.map(|r| r.get("value")));
    }

    async fn put_state(&self, key: &str, value: Option<String>) -> Result<()> {
        match value {
            Some(v) => {
                sqlx::query("INSERT INTO state (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
                    .bind(key)
                    .bind(v)
                    .execute(&self.pool)
                    .await?;
            }
            None => {
                sqlx::query("DELETE FROM state WHERE key = ?")
                    .bind(key)
                    .execute(&self.pool)
                    .await?;
            }
        }
        return Ok(());
    }
}

/// One stored phrase of the voice log.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptSegment {
    pub id: i64,
    pub stream: String,
    pub at_ms: i64,
    pub text: String,
}

/// A summary row. `kind` is `rolling` or `stream`.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredSummary {
    pub stream: String,
    pub kind: String,
    pub at_ms: i64,
    pub through_id: i64,
    pub summary: String,
    pub topics: Vec<String>,
    pub current_task: Option<String>,
    pub input_hit: u64,
    pub input_miss: u64,
    pub output: u64,
}

fn summary_row(r: &sqlx::sqlite::SqliteRow) -> Result<StoredSummary> {
    return Ok(StoredSummary {
        stream: r.get("stream"),
        kind: r.get("kind"),
        at_ms: r.get("at_ms"),
        through_id: r.get("through_id"),
        summary: r.get("summary"),
        topics: serde_json::from_str(&r.get::<String, _>("topics"))?,
        current_task: r.get("current_task"),
        input_hit: r.get::<i64, _>("input_hit") as u64,
        input_miss: r.get::<i64, _>("input_miss") as u64,
        output: r.get::<i64, _>("output") as u64,
    });
}

fn segment_row(r: &sqlx::sqlite::SqliteRow) -> TranscriptSegment {
    return TranscriptSegment { id: r.get("id"), stream: r.get("stream"), at_ms: r.get("at_ms"), text: r.get("text") };
}

fn mode_str(m: NoticeMode) -> &'static str {
    return match m {
        NoticeMode::Scroll => "scroll",
        NoticeMode::Static => "static",
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyoshi_core::Badges;

    fn msg(id: &str, at: i64) -> ChatMessage {
        return ChatMessage {
            id: id.into(),
            platform: Platform::YouTube,
            author: Author {
                id: "c1".into(),
                name: "viewer".into(),
                avatar_url: Some("http://a/b.png".into()),
                badges: Badges {
                    member: true,
                    ..Default::default()
                },
            },
            text: format!("hello {id}"),
            kind: MessageKind::SuperChat {
                amount_micros: 5_000_000,
                currency: "USD".into(),
                amount_display: "$5.00".into(),
                tier: 2,
            },
            published_at_ms: at,
        };
    }

    #[tokio::test]
    async fn chat_dedupes_and_returns_recent_in_order() {
        let s = Storage::open_memory().await.unwrap();
        assert!(s.insert_message(&msg("a", 1)).await.unwrap());
        assert!(!s.insert_message(&msg("a", 1)).await.unwrap());
        s.insert_message(&msg("b", 2)).await.unwrap();
        s.insert_message(&msg("c", 3)).await.unwrap();
        assert!(s.set_hidden("b", true).await.unwrap());
        assert!(s.set_highlighted("c", true).await.unwrap());
        assert!(!s.set_hidden("zzz", true).await.unwrap());

        let recent = s.recent_chat(2).await.unwrap();
        assert_eq!(
            recent
                .iter()
                .map(|e| e.message.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "c"]
        );
        assert!(recent[0].hidden && !recent[0].highlighted);
        assert!(recent[1].highlighted);
        assert_eq!(recent[1].message, msg("c", 3));
    }

    #[tokio::test]
    async fn tasks_order_complete_remove_and_active() {
        let s = Storage::open_memory().await.unwrap();
        let a = s.add_task("a").await.unwrap();
        let b = s.add_task("b").await.unwrap();
        let c = s.add_task("c").await.unwrap();
        s.set_active_task(Some(b.id)).await.unwrap();
        s.complete_task(a.id).await.unwrap();
        s.reorder_tasks(&[c.id, a.id]).await.unwrap();

        let list = s.todo().await.unwrap();
        assert_eq!(
            list.tasks
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>(),
            ["c", "a", "b"]
        );
        assert!(list.tasks[1].done);
        assert_eq!(list.active, Some(b.id));

        assert!(s.remove_task(b.id).await.unwrap());
        assert_eq!(s.todo().await.unwrap().active, None);
        assert!(!s.remove_task(b.id).await.unwrap());
    }

    #[tokio::test]
    async fn settings_roundtrip() {
        let s = Storage::open_memory().await.unwrap();
        assert_eq!(s.pinned().await.unwrap(), None);
        s.set_pinned(Some("m1")).await.unwrap();
        assert_eq!(s.pinned().await.unwrap().as_deref(), Some("m1"));
        s.set_pinned(None).await.unwrap();
        assert_eq!(s.pinned().await.unwrap(), None);
        assert!(s.word_filter().await.unwrap().is_empty());
        s.set_word_filter(&["bad".into(), "worse".into()])
            .await
            .unwrap();
        assert_eq!(s.word_filter().await.unwrap(), ["bad", "worse"]);
    }

    #[tokio::test]
    async fn survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let s = Storage::open(dir.path()).await.unwrap();
        s.insert_message(&msg("a", 1)).await.unwrap();
        let t = s.add_task("keep me").await.unwrap();
        s.set_active_task(Some(t.id)).await.unwrap();
        s.close().await;

        let s = Storage::open(dir.path()).await.unwrap();
        assert_eq!(s.recent_chat(10).await.unwrap().len(), 1);
        let list = s.todo().await.unwrap();
        assert_eq!(list.tasks[0].title, "keep me");
        assert_eq!(list.active, Some(t.id));
        assert!(!s.insert_message(&msg("a", 1)).await.unwrap());
    }

    #[tokio::test]
    async fn notices_persist_expire_and_clear() {
        let s = Storage::open_memory().await.unwrap();
        let a = s.add_notice("back in 5", NoticeMode::Static, Some(1_000)).await.unwrap();
        let b = s.add_notice("repo in description", NoticeMode::Scroll, None).await.unwrap();
        let c = s.add_notice("later", NoticeMode::Scroll, Some(5_000)).await.unwrap();
        assert_eq!(s.notices().await.unwrap(), [a.clone(), b.clone(), c.clone()]);
        assert!(s.take_expired_notices(999).await.unwrap().is_empty());
        assert_eq!(s.take_expired_notices(1_000).await.unwrap(), [a.id]);
        assert!(!s.remove_notice(a.id).await.unwrap());
        assert!(s.remove_notice(c.id).await.unwrap());
        assert_eq!(s.clear_notices().await.unwrap(), [b.id]);
        assert!(s.notices().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn quota_usage_accumulates_per_day_and_can_be_raised() {
        let s = Storage::open_memory().await.unwrap();
        assert_eq!(s.quota_used("2026-11-21").await.unwrap(), 0);
        assert_eq!(s.add_quota_usage("2026-11-21", 5).await.unwrap(), 5);
        assert_eq!(s.add_quota_usage("2026-11-21", 20).await.unwrap(), 25);
        assert_eq!(s.add_quota_usage("2026-11-22", 1).await.unwrap(), 1);
        assert_eq!(s.raise_quota_usage("2026-11-21", 10).await.unwrap(), 25, "never lowers");
        assert_eq!(s.raise_quota_usage("2026-11-21", 10_000).await.unwrap(), 10_000);
        assert_eq!(s.quota_used("2026-11-21").await.unwrap(), 10_000);
    }

    #[tokio::test]
    async fn fts5_is_available() {
        let s = Storage::open_memory().await.unwrap();
        sqlx::query("CREATE VIRTUAL TABLE t USING fts5(x)")
            .execute(&s.pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn transcript_is_stored_ranged_searched_and_wiped() {
        let s = Storage::open_memory().await.unwrap();
        s.add_segment("a", 1_000, 0.0, 2.0, "we are building the overlay today").await.unwrap();
        s.add_segment("a", 5_000, 2.0, 4.0, "the Pomodoro timer is next").await.unwrap();
        s.add_segment("b", 9_000, 0.0, 1.0, "another stream builds a mascot").await.unwrap();

        let span = s.transcript_between("a", 0, 5_000).await.unwrap();
        assert_eq!(span.len(), 1, "the end of the range is exclusive");
        assert_eq!(s.transcript_tail("a", 1).await.unwrap()[0].at_ms, 5_000);

        let hits = s.search_transcript("build overlay", None, 10).await.unwrap();
        assert_eq!(hits.len(), 1, "every word must match, and building stems to build");
        assert_eq!(s.search_transcript("build", None, 10).await.unwrap().len(), 2);
        assert_eq!(s.search_transcript("build", Some("b"), 10).await.unwrap().len(), 1);
        assert!(s.search_transcript("pomodoro", None, 10).await.unwrap().len() == 1, "case-insensitive");
        for hostile in ["\"", "AND OR", "foo*", "a:b", "(", "-x NEAR"] {
            s.search_transcript(hostile, None, 10).await.expect("FTS syntax in the query must not error");
        }
        assert!(s.search_transcript("   ", None, 10).await.unwrap().is_empty());

        let stored = StoredSummary { stream: "a".into(), kind: "rolling".into(), at_ms: 9, through_id: 2, summary: "x".into(), topics: vec!["t".into()], current_task: None, input_hit: 1, input_miss: 2, output: 3 };
        s.add_summary(&stored).await.unwrap();
        assert_eq!(s.summaries("a", "rolling").await.unwrap(), [stored]);
        assert_eq!(s.summary_usage("a").await.unwrap(), (1, 2, 3));
        assert_eq!(s.transcript_after("a", 1, 10).await.unwrap().len(), 1, "only rows after the given id");

        assert_eq!(s.wipe_transcript(Some("a")).await.unwrap(), 2);
        assert!(s.summaries("a", "rolling").await.unwrap().is_empty(), "summaries go with the transcript");
        assert!(s.search_transcript("overlay", None, 10).await.unwrap().is_empty(), "the search index is wiped too");
        assert_eq!(s.search_transcript("mascot", None, 10).await.unwrap().len(), 1);
        assert_eq!(s.wipe_transcript(None).await.unwrap(), 1);
    }
}
