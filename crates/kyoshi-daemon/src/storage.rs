use kyoshi_core::{
    Author, ChatEntry, ChatMessage, HudLayout, MessageKind, Notice, NoticeId, NoticeMode, Platform,
    ScreenSnapshotInfo, SessionId, SessionInfo, SessionSource, SessionStatus, Task, TaskId,
    TodoList,
};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::Path;

const KEY_WORD_FILTER: &str = "word_filter";
const KEY_MASCOT: &str = "mascot_enabled";
const KEY_MASCOT_AI: &str = "mascot_ai_enabled";
const KEY_MASCOT_MODEL: &str = "mascot_model";
const KEY_HUD_LAYOUT: &str = "hud_layout";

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

    // sessions

    const SESSION_COLUMNS: &'static str = "id, title, topic, status, created_at_ms, started_at_ms, ended_at_ms, carried_over, quota_units";

    /// The planned or live session, if there is one. Should there be several, the newest wins.
    pub async fn open_session(&self) -> Result<Option<SessionInfo>> {
        let sql = format!(
            "SELECT {} FROM sessions WHERE status != 'ended' ORDER BY id DESC LIMIT 1",
            Self::SESSION_COLUMNS
        );
        let Some(row) = sqlx::query(&sql).fetch_optional(&self.pool).await? else {
            return Ok(None);
        };

        return Ok(Some(self.with_sources(session_row(&row)).await?));
    }

    pub async fn session(&self, session: SessionId) -> Result<Option<SessionInfo>> {
        let sql = format!(
            "SELECT {} FROM sessions WHERE id = ?",
            Self::SESSION_COLUMNS
        );
        let Some(row) = sqlx::query(&sql)
            .bind(sid(session))
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(None);
        };

        return Ok(Some(self.with_sources(session_row(&row)).await?));
    }

    async fn with_sources(&self, mut info: SessionInfo) -> Result<SessionInfo> {
        let rows = sqlx::query("SELECT live_chat_id, broadcast_id, title, linked_at_ms FROM session_sources WHERE session_id = ? ORDER BY linked_at_ms")
            .bind(sid(info.id))
            .fetch_all(&self.pool)
            .await?;
        info.sources = rows
            .iter()
            .map(|r| SessionSource {
                platform: Platform::YouTube,
                live_chat_id: r.get("live_chat_id"),
                broadcast_id: r.get("broadcast_id"),
                title: r.get("title"),
                linked_at_ms: r.get("linked_at_ms"),
            })
            .collect();
        return Ok(info);
    }

    pub async fn create_session(&self, now_ms: i64) -> Result<SessionInfo> {
        let row = sqlx::query(
            "INSERT INTO sessions (status, created_at_ms) VALUES ('planned', ?) RETURNING id",
        )
        .bind(now_ms)
        .fetch_one(&self.pool)
        .await?;
        let id = SessionId(row.get::<i64, _>("id") as u64);
        return Ok(SessionInfo {
            id,
            created_at_ms: now_ms,
            ..SessionInfo::default()
        });
    }

    /// Moves a session to `status`, stamping when it started or ended the first time it gets there.
    pub async fn set_session_status(
        &self,
        session: SessionId,
        status: SessionStatus,
        now_ms: i64,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE sessions SET status = ?1,
                 started_at_ms = CASE WHEN ?1 = 'live' THEN COALESCE(started_at_ms, ?2) ELSE started_at_ms END,
                 ended_at_ms = CASE WHEN ?1 = 'ended' THEN ?2 ELSE ended_at_ms END
             WHERE id = ?3",
        )
        .bind(status.as_str())
        .bind(now_ms)
        .bind(sid(session))
        .execute(&self.pool)
        .await?;
        return Ok(());
    }

    pub async fn update_session(
        &self,
        session: SessionId,
        title: Option<&str>,
        topic: Option<&str>,
    ) -> Result<()> {
        sqlx::query("UPDATE sessions SET title = COALESCE(?, title), topic = COALESCE(?, topic) WHERE id = ?")
            .bind(title)
            .bind(topic)
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(());
    }

    /// Links a broadcast to a session; returns false when it already was.
    pub async fn add_session_source(
        &self,
        session: SessionId,
        source: &SessionSource,
    ) -> Result<bool> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO session_sources (session_id, platform, live_chat_id, broadcast_id, title, linked_at_ms) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(sid(session))
        .bind(serde_json::to_string(&source.platform)?.trim_matches('"'))
        .bind(&source.live_chat_id)
        .bind(&source.broadcast_id)
        .bind(&source.title)
        .bind(source.linked_at_ms)
        .execute(&self.pool)
        .await?;
        return Ok(res.rows_affected() > 0);
    }

    /// Counts quota against whichever session is open.
    pub async fn add_open_session_quota(&self, units: u32) -> Result<()> {
        sqlx::query("UPDATE sessions SET quota_units = quota_units + ? WHERE status != 'ended'")
            .bind(i64::from(units))
            .execute(&self.pool)
            .await?;
        return Ok(());
    }

    /// The newest ended session before `session`, with what could be carried over from it.
    pub async fn previous_session(
        &self,
        session: SessionId,
    ) -> Result<Option<kyoshi_core::PreviousSession>> {
        let row = sqlx::query(
            "SELECT s.id, s.title, s.ended_at_ms,
                 (SELECT COUNT(*) FROM tasks t WHERE t.session_id = s.id AND t.done = 0) open_tasks,
                 (SELECT COUNT(*) FROM notices n WHERE n.session_id = s.id AND n.expires_at_ms IS NULL) lasting
             FROM sessions s WHERE s.status = 'ended' AND s.id < ? ORDER BY s.id DESC LIMIT 1",
        )
        .bind(sid(session))
        .fetch_optional(&self.pool)
        .await?;
        return Ok(row.map(|r| kyoshi_core::PreviousSession {
            id: SessionId(r.get::<i64, _>("id") as u64),
            title: r.get("title"),
            ended_at_ms: r.get("ended_at_ms"),
            open_tasks: r.get::<i64, _>("open_tasks") as u32,
            lasting_notices: r.get::<i64, _>("lasting") as u32,
        }));
    }

    /// Copies `from`'s unfinished tasks (in order, after any already in `to`) and its notices without an
    /// expiry into `to`, and marks `to` as carried over. Returns how many tasks and notices were copied.
    pub async fn carry_over(&self, from: SessionId, to: SessionId) -> Result<(u64, u64)> {
        let mut tx = self.pool.begin().await?;
        let tasks = sqlx::query(
            "INSERT INTO tasks (session_id, title, position)
             SELECT ?2, title, (SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE session_id = ?2) + ROW_NUMBER() OVER (ORDER BY position, id) - 1
             FROM tasks WHERE session_id = ?1 AND done = 0",
        )
        .bind(sid(from))
        .bind(sid(to))
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let notices = sqlx::query("INSERT INTO notices (session_id, text, mode) SELECT ?2, text, mode FROM notices WHERE session_id = ?1 AND expires_at_ms IS NULL ORDER BY id")
            .bind(sid(from))
            .bind(sid(to))
            .execute(&mut *tx)
            .await?
            .rows_affected();
        sqlx::query("UPDATE sessions SET carried_over = 1 WHERE id = ?")
            .bind(sid(to))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok((tasks, notices));
    }

    /// Deletes a session and, through the foreign keys, everything recorded in it.
    pub async fn delete_session(&self, session: SessionId) -> Result<bool> {
        let res = sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    /// Every session, newest first, with counts of what it holds.
    pub async fn session_stats(&self) -> Result<Vec<SessionStats>> {
        let sql = format!(
            "SELECT {},
                 (SELECT COUNT(*) FROM chat_messages c WHERE c.session_id = s.id) messages,
                 (SELECT COUNT(*) FROM tasks t WHERE t.session_id = s.id AND t.done = 1) tasks_done,
                 (SELECT COUNT(*) FROM tasks t WHERE t.session_id = s.id) tasks_total,
                 (SELECT COUNT(*) FROM transcript t WHERE t.session_id = s.id) segments,
                 (SELECT COUNT(*) FROM summaries m WHERE m.session_id = s.id AND m.kind != 'answer') summaries,
                 (SELECT COUNT(*) FROM command_log l WHERE l.session_id = s.id) commands,
                 (SELECT COALESCE(SUM(input_hit), 0) FROM summaries m WHERE m.session_id = s.id) hit,
                 (SELECT COALESCE(SUM(input_miss), 0) FROM summaries m WHERE m.session_id = s.id) miss,
                 (SELECT COALESCE(SUM(output), 0) FROM summaries m WHERE m.session_id = s.id) out,
                 (SELECT summary FROM summaries m WHERE m.session_id = s.id AND m.kind = 'stream' ORDER BY at_ms DESC, id DESC LIMIT 1) recap
             FROM sessions s ORDER BY s.id DESC",
            Self::SESSION_COLUMNS.split(", ").map(|c| format!("s.{c}")).collect::<Vec<_>>().join(", ")
        );
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let count = |c: &str| r.get::<i64, _>(c) as u64;
            out.push(SessionStats {
                info: self.with_sources(session_row(&r)).await?,
                messages: count("messages"),
                tasks_done: count("tasks_done"),
                tasks_total: count("tasks_total"),
                segments: count("segments"),
                summaries: count("summaries"),
                commands: count("commands"),
                tokens: (count("hit"), count("miss"), count("out")),
                recap: r.get("recap"),
            });
        }

        return Ok(out);
    }

    // chat

    /// Returns false when the message id was already stored.
    pub async fn insert_message(&self, session: SessionId, m: &ChatMessage) -> Result<bool> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO chat_messages (id, platform, author_id, author, text, kind, published_at_ms, session_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&m.id)
        .bind(serde_json::to_string(&m.platform)?.trim_matches('"'))
        .bind(&m.author.id)
        .bind(serde_json::to_string(&m.author)?)
        .bind(&m.text)
        .bind(serde_json::to_string(&m.kind)?)
        .bind(m.published_at_ms)
        .bind(sid(session))
        .execute(&self.pool)
        .await?;
        return Ok(res.rows_affected() > 0);
    }

    pub async fn add_segment(
        &self,
        session: SessionId,
        at_ms: i64,
        start_s: f64,
        end_s: f64,
        text: &str,
    ) -> Result<i64> {
        let res = sqlx::query("INSERT INTO transcript (session_id, at_ms, start_s, end_s, text) VALUES (?, ?, ?, ?, ?)")
            .bind(sid(session))
            .bind(at_ms)
            .bind(start_s)
            .bind(end_s)
            .bind(text)
            .execute(&self.pool)
            .await?;
        return Ok(res.last_insert_rowid());
    }

    /// Segments of a session whose start time is in `[from_ms, to_ms)`, oldest first.
    #[allow(dead_code)]
    pub async fn transcript_between(
        &self,
        session: SessionId,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, session_id, at_ms, text FROM transcript WHERE session_id = ? AND at_ms >= ? AND at_ms < ? ORDER BY at_ms, id")
            .bind(sid(session))
            .bind(from_ms)
            .bind(to_ms)
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Segments saved after row `after_id`, oldest first; the newest `limit` if there are more.
    pub async fn transcript_after(
        &self,
        session: SessionId,
        after_id: i64,
        limit: u32,
    ) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, session_id, at_ms, text FROM (SELECT * FROM transcript WHERE session_id = ? AND id > ? ORDER BY id DESC LIMIT ?) ORDER BY id")
            .bind(sid(session))
            .bind(after_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    pub async fn add_summary(&self, s: &StoredSummary) -> Result<i64> {
        let res = sqlx::query(
            "INSERT INTO summaries (session_id, kind, at_ms, through_id, summary, topics, current_task, input_hit, input_miss, output)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(sid(s.session))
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

    /// A session's summaries of one kind (`rolling` or `stream`), oldest first.
    pub async fn summaries(&self, session: SessionId, kind: &str) -> Result<Vec<StoredSummary>> {
        let rows = sqlx::query(
            "SELECT * FROM summaries WHERE session_id = ? AND kind = ? ORDER BY at_ms, id",
        )
        .bind(sid(session))
        .bind(kind)
        .fetch_all(&self.pool)
        .await?;
        return rows.iter().map(summary_row).collect();
    }

    /// Total tokens spent on a session's summaries: (cached input, uncached input, output).
    pub async fn summary_usage(&self, session: SessionId) -> Result<(u64, u64, u64)> {
        let r = sqlx::query("SELECT COALESCE(SUM(input_hit),0) h, COALESCE(SUM(input_miss),0) m, COALESCE(SUM(output),0) o FROM summaries WHERE session_id = ?")
            .bind(sid(session))
            .fetch_one(&self.pool)
            .await?;
        return Ok((
            r.get::<i64, _>("h") as u64,
            r.get::<i64, _>("m") as u64,
            r.get::<i64, _>("o") as u64,
        ));
    }

    /// The newest `limit` segments of a session, oldest first.
    #[allow(dead_code)]
    pub async fn transcript_tail(
        &self,
        session: SessionId,
        limit: u32,
    ) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query("SELECT id, session_id, at_ms, text FROM (SELECT * FROM transcript WHERE session_id = ? ORDER BY at_ms DESC, id DESC LIMIT ?) ORDER BY at_ms, id")
            .bind(sid(session))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Full-text search over every session (or one), best match first. The words are matched as given,
    /// so characters FTS5 treats as syntax can't break the query; matching is stemmed, so "building"
    /// finds "build".
    pub async fn search_transcript(
        &self,
        query: &str,
        session: Option<SessionId>,
        limit: u32,
    ) -> Result<Vec<TranscriptSegment>> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|w| format!("\"{}\"", w.replace('"', "")))
            .filter(|w| w != "\"\"")
            .collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            "SELECT t.id, t.session_id, t.at_ms, t.text FROM transcript_fts f JOIN transcript t ON t.id = f.rowid
             WHERE transcript_fts MATCH ? AND (? IS NULL OR t.session_id = ?) ORDER BY f.rank LIMIT ?",
        )
        .bind(terms.join(" "))
        .bind(session.map(sid))
        .bind(session.map(sid))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Deletes a session's transcript and summaries, or all of them; returns how many segments went.
    pub async fn wipe_transcript(&self, session: Option<SessionId>) -> Result<u64> {
        sqlx::query("DELETE FROM summaries WHERE ? IS NULL OR session_id = ?")
            .bind(session.map(sid))
            .bind(session.map(sid))
            .execute(&self.pool)
            .await?;
        let res = sqlx::query("DELETE FROM transcript WHERE ? IS NULL OR session_id = ?")
            .bind(session.map(sid))
            .bind(session.map(sid))
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected());
    }

    /// The newest `limit` segments of one session, or of all of them (optionally before `before_id`), oldest first.
    pub async fn transcript_lines(
        &self,
        session: Option<SessionId>,
        limit: u32,
        before_id: Option<i64>,
    ) -> Result<Vec<TranscriptSegment>> {
        let rows = sqlx::query(
            "SELECT id, session_id, at_ms, text FROM (SELECT * FROM transcript WHERE (? IS NULL OR session_id = ?) AND (? IS NULL OR id < ?) ORDER BY id DESC LIMIT ?) ORDER BY id ASC",
        )
            .bind(session.map(sid))
            .bind(session.map(sid))
            .bind(before_id)
            .bind(before_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows.iter().map(segment_row).collect());
    }

    /// Every summary and answer of one session, or of all of them, oldest first.
    pub async fn summary_rows(&self, session: Option<SessionId>) -> Result<Vec<StoredSummary>> {
        let rows = sqlx::query(
            "SELECT * FROM summaries WHERE ? IS NULL OR session_id = ? ORDER BY at_ms, id",
        )
        .bind(session.map(sid))
        .bind(session.map(sid))
        .fetch_all(&self.pool)
        .await?;
        return rows.iter().map(summary_row).collect();
    }

    pub async fn add_command_log(
        &self,
        session: SessionId,
        at_ms: i64,
        user: &str,
        text: &str,
        outcome: &str,
    ) -> Result<()> {
        sqlx::query("INSERT INTO command_log (session_id, at_ms, user, text, outcome) VALUES (?, ?, ?, ?, ?)")
            .bind(sid(session))
            .bind(at_ms)
            .bind(user)
            .bind(text)
            .bind(outcome)
            .execute(&self.pool)
            .await?;
        return Ok(());
    }

    /// The newest `limit` commands of one session, or of all of them, oldest first.
    pub async fn command_history(
        &self,
        session: Option<SessionId>,
        limit: u32,
    ) -> Result<Vec<kyoshi_core::CommandLine>> {
        let rows = sqlx::query("SELECT session_id, at_ms, user, text, outcome FROM (SELECT * FROM command_log WHERE ? IS NULL OR session_id = ? ORDER BY at_ms DESC, id DESC LIMIT ?) ORDER BY at_ms, id")
            .bind(session.map(sid))
            .bind(session.map(sid))
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .iter()
            .map(|r| kyoshi_core::CommandLine {
                at_ms: r.get("at_ms"),
                session: session_of(r),
                user: r.get("user"),
                text: r.get("text"),
                outcome: r.get("outcome"),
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

    /// A session's newest `limit` messages, oldest first.
    pub async fn recent_chat(&self, session: SessionId, limit: u32) -> Result<Vec<ChatEntry>> {
        let rows = sqlx::query(
            "SELECT id, author, text, kind, published_at_ms, hidden, highlighted FROM (
                SELECT rowid AS r, * FROM chat_messages WHERE session_id = ? ORDER BY rowid DESC LIMIT ?
             ) ORDER BY r ASC",
        )
        .bind(sid(session))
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

    pub async fn add_task(&self, session: SessionId, title: &str) -> Result<Task> {
        let row = sqlx::query(
            "INSERT INTO tasks (session_id, title, position)
             VALUES (?1, ?2, COALESCE((SELECT MAX(position) + 1 FROM tasks WHERE session_id = ?1), 0)) RETURNING id",
        )
        .bind(sid(session))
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

    /// Only a task of `session` is changed, so an id from another session can't reach across.
    pub async fn complete_task(&self, session: SessionId, task: TaskId) -> Result<bool> {
        let res = sqlx::query("UPDATE tasks SET done = 1 WHERE id = ? AND session_id = ?")
            .bind(task.0 as i64)
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    pub async fn remove_task(&self, session: SessionId, task: TaskId) -> Result<bool> {
        let res = sqlx::query("DELETE FROM tasks WHERE id = ? AND session_id = ?")
            .bind(task.0 as i64)
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        if self.active_task(session).await? == Some(task) {
            self.set_active_task(session, None).await?;
        }

        return Ok(res.rows_affected() > 0);
    }

    /// Positions follow `order`; the session's ids not listed keep their relative order after it.
    pub async fn reorder_tasks(&self, session: SessionId, order: &[TaskId]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (i, task) in order.iter().enumerate() {
            sqlx::query("UPDATE tasks SET position = ? WHERE id = ? AND session_id = ?")
                .bind(i as i64)
                .bind(task.0 as i64)
                .bind(sid(session))
                .execute(&mut *tx)
                .await?;
        }

        let base = order.len() as i64;
        sqlx::query("UPDATE tasks SET position = position + ? WHERE session_id = ? AND id NOT IN (SELECT value FROM json_each(?))")
            .bind(base)
            .bind(sid(session))
            .bind(serde_json::to_string(&order.iter().map(|i| i.0).collect::<Vec<_>>())?)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }

    pub async fn todo(&self, session: SessionId) -> Result<TodoList> {
        let rows = sqlx::query(
            "SELECT id, title, done FROM tasks WHERE session_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(sid(session))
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
            active: self.active_task(session).await?,
        });
    }

    pub async fn active_task(&self, session: SessionId) -> Result<Option<TaskId>> {
        let row = sqlx::query("SELECT active_task_id FROM sessions WHERE id = ?")
            .bind(sid(session))
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row
            .and_then(|r| r.get::<Option<i64>, _>("active_task_id"))
            .map(|v| TaskId(v as u64)));
    }

    pub async fn set_active_task(&self, session: SessionId, task: Option<TaskId>) -> Result<()> {
        sqlx::query("UPDATE sessions SET active_task_id = ? WHERE id = ?")
            .bind(task.map(|t| t.0 as i64))
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(());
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
        let row = sqlx::query("SELECT units FROM quota_usage WHERE day = ?")
            .bind(day)
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row.map(|r| r.get::<i64, _>("units") as u32).unwrap_or(0));
    }

    // notices

    pub async fn add_notice(
        &self,
        session: SessionId,
        text: &str,
        mode: NoticeMode,
        expires_at_ms: Option<i64>,
    ) -> Result<Notice> {
        let row = sqlx::query("INSERT INTO notices (session_id, text, mode, expires_at_ms) VALUES (?, ?, ?, ?) RETURNING id")
            .bind(sid(session))
            .bind(text)
            .bind(mode_str(mode))
            .bind(expires_at_ms)
            .fetch_one(&self.pool)
            .await?;
        let id: i64 = row.get("id");
        return Ok(Notice {
            id: NoticeId(id as u64),
            text: text.to_string(),
            mode,
            expires_at_ms,
        });
    }

    /// A session's notices, oldest first.
    pub async fn notices(&self, session: SessionId) -> Result<Vec<Notice>> {
        let rows = sqlx::query("SELECT id, text, mode, expires_at_ms FROM notices WHERE session_id = ? ORDER BY id ASC")
            .bind(sid(session))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .into_iter()
            .map(|r| Notice {
                id: NoticeId(r.get::<i64, _>("id") as u64),
                text: r.get("text"),
                mode: if r.get::<String, _>("mode") == "static" {
                    NoticeMode::Static
                } else {
                    NoticeMode::Scroll
                },
                expires_at_ms: r.get("expires_at_ms"),
            })
            .collect());
    }

    pub async fn remove_notice(&self, session: SessionId, notice: NoticeId) -> Result<bool> {
        let res = sqlx::query("DELETE FROM notices WHERE id = ? AND session_id = ?")
            .bind(notice.0 as i64)
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(res.rows_affected() > 0);
    }

    /// Deletes every notice of a session and returns their ids.
    pub async fn clear_notices(&self, session: SessionId) -> Result<Vec<NoticeId>> {
        let rows = sqlx::query("DELETE FROM notices WHERE session_id = ? RETURNING id")
            .bind(sid(session))
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .into_iter()
            .map(|r| NoticeId(r.get::<i64, _>("id") as u64))
            .collect());
    }

    /// Deletes a session's notices whose expiry is at or before `now_ms` and returns their ids.
    pub async fn take_expired_notices(
        &self,
        session: SessionId,
        now_ms: i64,
    ) -> Result<Vec<NoticeId>> {
        let rows = sqlx::query("DELETE FROM notices WHERE session_id = ? AND expires_at_ms IS NOT NULL AND expires_at_ms <= ? RETURNING id")
            .bind(sid(session))
            .bind(now_ms)
            .fetch_all(&self.pool)
            .await?;
        return Ok(rows
            .into_iter()
            .map(|r| NoticeId(r.get::<i64, _>("id") as u64))
            .collect());
    }

    // screen context snapshots

    #[allow(clippy::too_many_arguments)]
    pub async fn insert_screen_snapshot(
        &self,
        session: SessionId,
        at_ms: i64,
        file_name: &str,
        width: u32,
        height: u32,
        bytes: u64,
        summary: &str,
        vibe: &str,
        activity: &str,
    ) -> Result<ScreenSnapshotInfo> {
        let row = sqlx::query(
            "INSERT INTO screen_snapshots (session_id, at_ms, file_name, width, height, bytes, summary, vibe, activity)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(sid(session))
        .bind(at_ms)
        .bind(file_name)
        .bind(i64::from(width))
        .bind(i64::from(height))
        .bind(bytes as i64)
        .bind(summary)
        .bind(vibe)
        .bind(activity)
        .fetch_one(&self.pool)
        .await?;
        let id = row.get::<i64, _>("id");
        return Ok(ScreenSnapshotInfo {
            id,
            session_id: session,
            at_ms,
            image_url: format!("/media/screenshots/{}/{file_name}", session.0),
            width,
            height,
            bytes,
            summary: summary.to_string(),
            vibe: vibe.to_string(),
            activity: activity.to_string(),
        });
    }

    pub async fn screen_snapshots(&self, session: SessionId) -> Result<Vec<ScreenSnapshotInfo>> {
        let rows = sqlx::query(
            "SELECT id, session_id, at_ms, file_name, width, height, bytes, summary, vibe, activity
             FROM screen_snapshots WHERE session_id = ? ORDER BY at_ms ASC, id ASC",
        )
        .bind(sid(session))
        .fetch_all(&self.pool)
        .await?;
        return Ok(rows
            .into_iter()
            .map(|r| {
                let sess = SessionId(r.get::<i64, _>("session_id") as u64);
                let file_name: String = r.get("file_name");
                ScreenSnapshotInfo {
                    id: r.get("id"),
                    session_id: sess,
                    at_ms: r.get("at_ms"),
                    image_url: format!("/media/screenshots/{}/{file_name}", sess.0),
                    width: r.get::<i64, _>("width").max(0) as u32,
                    height: r.get::<i64, _>("height").max(0) as u32,
                    bytes: r.get::<i64, _>("bytes").max(0) as u64,
                    summary: r.get("summary"),
                    vibe: r.get("vibe"),
                    activity: r.get("activity"),
                }
            })
            .collect());
    }

    /// Removes logged screen snapshots for sessions other than `keep_a` and `keep_b`, returning pruned session ids.
    pub async fn prune_screen_snapshots_except(
        &self,
        keep_a: SessionId,
        keep_b: Option<SessionId>,
    ) -> Result<Vec<SessionId>> {
        let rows = match keep_b {
            Some(b) => sqlx::query(
                "DELETE FROM screen_snapshots WHERE session_id NOT IN (?, ?) RETURNING session_id",
            )
            .bind(sid(keep_a))
            .bind(sid(b))
            .fetch_all(&self.pool)
            .await?,
            None => {
                sqlx::query(
                    "DELETE FROM screen_snapshots WHERE session_id != ? RETURNING session_id",
                )
                .bind(sid(keep_a))
                .fetch_all(&self.pool)
                .await?
            }
        };

        let mut pruned: Vec<SessionId> = rows
            .into_iter()
            .map(|r| SessionId(r.get::<i64, _>("session_id") as u64))
            .collect();
        pruned.sort_by_key(|s| s.0);
        pruned.dedup();
        return Ok(pruned);
    }

    // overlay settings

    pub async fn pinned(&self, session: SessionId) -> Result<Option<String>> {
        let row = sqlx::query("SELECT pinned_message_id FROM sessions WHERE id = ?")
            .bind(sid(session))
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row.and_then(|r| r.get("pinned_message_id")));
    }

    pub async fn set_pinned(&self, session: SessionId, message: Option<&str>) -> Result<()> {
        sqlx::query("UPDATE sessions SET pinned_message_id = ? WHERE id = ?")
            .bind(message)
            .bind(sid(session))
            .execute(&self.pool)
            .await?;
        return Ok(());
    }

    /// Whether a message belongs to the session, for moderation that must stay within it.
    pub async fn message_in_session(&self, session: SessionId, message: &str) -> Result<bool> {
        let row = sqlx::query("SELECT 1 FROM chat_messages WHERE id = ? AND session_id = ?")
            .bind(message)
            .bind(sid(session))
            .fetch_optional(&self.pool)
            .await?;
        return Ok(row.is_some());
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
        return self
            .put_state(
                KEY_MASCOT,
                Some(if enabled { "1" } else { "0" }.to_string()),
            )
            .await;
    }

    pub async fn mascot_ai_enabled(&self) -> Result<Option<bool>> {
        return Ok(self.get_state(KEY_MASCOT_AI).await?.map(|v| v == "1"));
    }

    pub async fn set_mascot_ai_enabled(&self, enabled: bool) -> Result<()> {
        return self
            .put_state(
                KEY_MASCOT_AI,
                Some(if enabled { "1" } else { "0" }.to_string()),
            )
            .await;
    }

    pub async fn mascot_model(&self) -> Result<Option<String>> {
        return self.get_state(KEY_MASCOT_MODEL).await;
    }

    pub async fn set_mascot_model(&self, model: &str) -> Result<()> {
        return self
            .put_state(KEY_MASCOT_MODEL, Some(model.to_string()))
            .await;
    }

    pub async fn hud_layout(&self) -> Result<HudLayout> {
        return match self.get_state(KEY_HUD_LAYOUT).await? {
            Some(s) => Ok(serde_json::from_str::<HudLayout>(&s)?.normalized()),
            None => Ok(HudLayout::default()),
        };
    }

    pub async fn set_hud_layout(&self, layout: &HudLayout) -> Result<()> {
        return self
            .put_state(
                KEY_HUD_LAYOUT,
                Some(serde_json::to_string(&layout.clone().normalized())?),
            )
            .await;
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

/// A session and what was recorded in it. `tokens` are (cached input, uncached input, output).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionStats {
    pub info: SessionInfo,
    pub messages: u64,
    pub tasks_done: u64,
    pub tasks_total: u64,
    pub segments: u64,
    pub summaries: u64,
    pub commands: u64,
    pub tokens: (u64, u64, u64),
    pub recap: Option<String>,
}

fn session_row(r: &sqlx::sqlite::SqliteRow) -> SessionInfo {
    return SessionInfo {
        id: SessionId(r.get::<i64, _>("id") as u64),
        title: r.get("title"),
        topic: r.get("topic"),
        status: SessionStatus::parse(r.get("status")),
        created_at_ms: r.get("created_at_ms"),
        started_at_ms: r.get("started_at_ms"),
        ended_at_ms: r.get("ended_at_ms"),
        sources: Vec::new(),
        carried_over: r.get("carried_over"),
        quota_units: r.get::<i64, _>("quota_units") as u32,
    };
}

/// One stored phrase of the voice log.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptSegment {
    pub id: i64,
    pub session: SessionId,
    pub at_ms: i64,
    pub text: String,
}

/// A summary row. `kind` is `rolling` or `stream`.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredSummary {
    pub session: SessionId,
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
        session: session_of(r),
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
    return TranscriptSegment {
        id: r.get("id"),
        session: session_of(r),
        at_ms: r.get("at_ms"),
        text: r.get("text"),
    };
}

fn sid(s: SessionId) -> i64 {
    return s.0 as i64;
}

fn session_of(r: &sqlx::sqlite::SqliteRow) -> SessionId {
    return SessionId(r.get::<Option<i64>, _>("session_id").unwrap_or(0) as u64);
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

    /// The planned session a fresh database opens with.
    const A: SessionId = SessionId(1);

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
        assert!(s.insert_message(A, &msg("a", 1)).await.unwrap());
        assert!(!s.insert_message(A, &msg("a", 1)).await.unwrap());
        s.insert_message(A, &msg("b", 2)).await.unwrap();
        s.insert_message(A, &msg("c", 3)).await.unwrap();
        assert!(s.set_hidden("b", true).await.unwrap());
        assert!(s.set_highlighted("c", true).await.unwrap());
        assert!(!s.set_hidden("zzz", true).await.unwrap());

        let recent = s.recent_chat(A, 2).await.unwrap();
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
        let a = s.add_task(A, "a").await.unwrap();
        let b = s.add_task(A, "b").await.unwrap();
        let c = s.add_task(A, "c").await.unwrap();
        s.set_active_task(A, Some(b.id)).await.unwrap();
        s.complete_task(A, a.id).await.unwrap();
        s.reorder_tasks(A, &[c.id, a.id]).await.unwrap();

        let list = s.todo(A).await.unwrap();
        assert_eq!(
            list.tasks
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>(),
            ["c", "a", "b"]
        );
        assert!(list.tasks[1].done);
        assert_eq!(list.active, Some(b.id));

        assert!(s.remove_task(A, b.id).await.unwrap());
        assert_eq!(s.todo(A).await.unwrap().active, None);
        assert!(!s.remove_task(A, b.id).await.unwrap());
    }

    #[tokio::test]
    async fn settings_roundtrip() {
        let s = Storage::open_memory().await.unwrap();
        assert_eq!(s.pinned(A).await.unwrap(), None);
        s.set_pinned(A, Some("m1")).await.unwrap();
        assert_eq!(s.pinned(A).await.unwrap().as_deref(), Some("m1"));
        s.set_pinned(A, None).await.unwrap();
        assert_eq!(s.pinned(A).await.unwrap(), None);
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
        s.insert_message(A, &msg("a", 1)).await.unwrap();
        let t = s.add_task(A, "keep me").await.unwrap();
        s.set_active_task(A, Some(t.id)).await.unwrap();
        s.close().await;

        let s = Storage::open(dir.path()).await.unwrap();
        assert_eq!(s.recent_chat(A, 10).await.unwrap().len(), 1);
        let list = s.todo(A).await.unwrap();
        assert_eq!(list.tasks[0].title, "keep me");
        assert_eq!(list.active, Some(t.id));
        assert!(!s.insert_message(A, &msg("a", 1)).await.unwrap());
    }

    #[tokio::test]
    async fn notices_persist_expire_and_clear() {
        let s = Storage::open_memory().await.unwrap();
        let a = s
            .add_notice(A, "back in 5", NoticeMode::Static, Some(1_000))
            .await
            .unwrap();
        let b = s
            .add_notice(A, "repo in description", NoticeMode::Scroll, None)
            .await
            .unwrap();
        let c = s
            .add_notice(A, "later", NoticeMode::Scroll, Some(5_000))
            .await
            .unwrap();
        assert_eq!(
            s.notices(A).await.unwrap(),
            [a.clone(), b.clone(), c.clone()]
        );
        assert!(s.take_expired_notices(A, 999).await.unwrap().is_empty());
        assert_eq!(s.take_expired_notices(A, 1_000).await.unwrap(), [a.id]);
        assert!(!s.remove_notice(A, a.id).await.unwrap());
        assert!(s.remove_notice(A, c.id).await.unwrap());
        assert_eq!(s.clear_notices(A).await.unwrap(), [b.id]);
        assert!(s.notices(A).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn quota_usage_accumulates_per_day_and_can_be_raised() {
        let s = Storage::open_memory().await.unwrap();
        assert_eq!(s.quota_used("2026-11-21").await.unwrap(), 0);
        assert_eq!(s.add_quota_usage("2026-11-21", 5).await.unwrap(), 5);
        assert_eq!(s.add_quota_usage("2026-11-21", 20).await.unwrap(), 25);
        assert_eq!(s.add_quota_usage("2026-11-22", 1).await.unwrap(), 1);
        assert_eq!(
            s.raise_quota_usage("2026-11-21", 10).await.unwrap(),
            25,
            "never lowers"
        );
        assert_eq!(
            s.raise_quota_usage("2026-11-21", 10_000).await.unwrap(),
            10_000
        );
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
        let b = s.create_session(0).await.unwrap().id;
        s.add_segment(A, 1_000, 0.0, 2.0, "we are building the overlay today")
            .await
            .unwrap();
        s.add_segment(A, 5_000, 2.0, 4.0, "the Pomodoro timer is next")
            .await
            .unwrap();
        s.add_segment(b, 9_000, 0.0, 1.0, "another stream builds a mascot")
            .await
            .unwrap();

        let span = s.transcript_between(A, 0, 5_000).await.unwrap();
        assert_eq!(span.len(), 1, "the end of the range is exclusive");
        assert_eq!(s.transcript_tail(A, 1).await.unwrap()[0].at_ms, 5_000);

        let hits = s
            .search_transcript("build overlay", None, 10)
            .await
            .unwrap();
        assert_eq!(
            hits.len(),
            1,
            "every word must match, and building stems to build"
        );
        assert_eq!(
            s.search_transcript("build", None, 10).await.unwrap().len(),
            2
        );
        assert_eq!(
            s.search_transcript("build", Some(b), 10)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(
            s.search_transcript("pomodoro", None, 10)
                .await
                .unwrap()
                .len()
                == 1,
            "case-insensitive"
        );
        for hostile in ["\"", "AND OR", "foo*", "a:b", "(", "-x NEAR"] {
            s.search_transcript(hostile, None, 10)
                .await
                .expect("FTS syntax in the query must not error");
        }

        assert!(
            s.search_transcript("   ", None, 10)
                .await
                .unwrap()
                .is_empty()
        );

        let stored = StoredSummary {
            session: A,
            kind: "rolling".into(),
            at_ms: 9,
            through_id: 2,
            summary: "x".into(),
            topics: vec!["t".into()],
            current_task: None,
            input_hit: 1,
            input_miss: 2,
            output: 3,
        };

        s.add_summary(&stored).await.unwrap();
        assert_eq!(s.summaries(A, "rolling").await.unwrap(), [stored]);
        assert_eq!(s.summary_usage(A).await.unwrap(), (1, 2, 3));
        assert_eq!(
            s.transcript_after(A, 1, 10).await.unwrap().len(),
            1,
            "only rows after the given id"
        );

        assert_eq!(s.wipe_transcript(Some(A)).await.unwrap(), 2);
        assert!(
            s.summaries(A, "rolling").await.unwrap().is_empty(),
            "summaries go with the transcript"
        );
        assert!(
            s.search_transcript("overlay", None, 10)
                .await
                .unwrap()
                .is_empty(),
            "the search index is wiped too"
        );
        assert_eq!(
            s.search_transcript("mascot", None, 10).await.unwrap().len(),
            1
        );
        assert_eq!(s.wipe_transcript(None).await.unwrap(), 1);
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[tokio::test]
    async fn sessions_move_through_their_lifecycle_and_scope_their_records() {
        let s = Storage::open_memory().await.unwrap();
        let first = s.open_session().await.unwrap().unwrap();
        assert_eq!(
            (first.id, first.status),
            (SessionId(1), SessionStatus::Planned)
        );

        s.set_session_status(first.id, SessionStatus::Live, 100)
            .await
            .unwrap();
        s.set_session_status(first.id, SessionStatus::Live, 200)
            .await
            .unwrap();
        let src = SessionSource {
            platform: Platform::YouTube,
            live_chat_id: "c".into(),
            broadcast_id: Some("b".into()),
            title: Some("T".into()),
            linked_at_ms: 100,
        };

        assert!(s.add_session_source(first.id, &src).await.unwrap());
        assert!(
            !s.add_session_source(first.id, &src).await.unwrap(),
            "linked once"
        );
        s.add_open_session_quota(5).await.unwrap();
        let live = s.session(first.id).await.unwrap().unwrap();
        assert_eq!(
            (live.started_at_ms, live.sources, live.quota_units),
            (Some(100), vec![src], 5),
            "the first start counts"
        );

        let task = s.add_task(first.id, "mine").await.unwrap();
        s.set_session_status(first.id, SessionStatus::Ended, 300)
            .await
            .unwrap();
        assert!(s.open_session().await.unwrap().is_none());
        let next = s.create_session(400).await.unwrap();
        assert_eq!(s.open_session().await.unwrap().unwrap().id, next.id);
        assert!(
            !s.complete_task(next.id, task.id).await.unwrap(),
            "a task can't be reached from another session"
        );
        assert!(s.todo(next.id).await.unwrap().tasks.is_empty());

        let prev = s.previous_session(next.id).await.unwrap().unwrap();
        assert_eq!(
            (prev.id, prev.open_tasks, prev.ended_at_ms),
            (first.id, 1, Some(300))
        );
        let stats = s.session_stats().await.unwrap();
        assert_eq!(
            stats
                .iter()
                .map(|x| (x.info.id, x.tasks_total))
                .collect::<Vec<_>>(),
            [(next.id, 0), (first.id, 1)]
        );
    }
}
