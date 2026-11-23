-- One row per stream as Kyoshi sees it. At most one is open (planned or live); the daemon keeps it so.
CREATE TABLE sessions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    title             TEXT NOT NULL DEFAULT '',
    topic             TEXT NOT NULL DEFAULT '',
    status            TEXT NOT NULL,
    created_at_ms     INTEGER NOT NULL,
    started_at_ms     INTEGER,
    ended_at_ms       INTEGER,
    active_task_id    INTEGER,
    pinned_message_id TEXT,
    carried_over      INTEGER NOT NULL DEFAULT 0,
    quota_units       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX sessions_status ON sessions (status);

-- The platform broadcasts whose chat fed a session.
CREATE TABLE session_sources (
    session_id   INTEGER NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    platform     TEXT NOT NULL,
    live_chat_id TEXT NOT NULL,
    broadcast_id TEXT,
    title        TEXT,
    linked_at_ms INTEGER NOT NULL,
    PRIMARY KEY (session_id, platform, live_chat_id)
);

-- Every old `stream` value becomes an ended session. `unknown` held what was recorded before a chat was found.
ALTER TABLE sessions ADD COLUMN legacy_stream TEXT;
INSERT INTO sessions (title, status, created_at_ms, started_at_ms, ended_at_ms, legacy_stream)
    SELECT CASE WHEN stream = 'unknown' THEN 'Unsorted' ELSE '' END, 'ended', MIN(at_ms), MIN(at_ms), MAX(at_ms), stream
    FROM (
        SELECT stream, at_ms FROM transcript
        UNION ALL SELECT stream, at_ms FROM summaries
        UNION ALL SELECT stream, at_ms FROM command_log
    )
    GROUP BY stream ORDER BY MIN(at_ms);
CREATE TABLE legacy_streams AS SELECT legacy_stream AS stream, id AS session_id FROM sessions WHERE legacy_stream IS NOT NULL;
ALTER TABLE sessions DROP COLUMN legacy_stream;

INSERT INTO session_sources (session_id, platform, live_chat_id, linked_at_ms)
    SELECT l.session_id, 'you_tube', l.stream, s.created_at_ms
    FROM legacy_streams l JOIN sessions s ON s.id = l.session_id
    WHERE l.stream != 'unknown';

-- Session-scoped tables gain their session. The columns are nullable only because SQLite can't add a
-- NOT NULL foreign key; the daemon always sets them.
DROP INDEX transcript_stream_at;
ALTER TABLE transcript ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE transcript SET session_id = (SELECT session_id FROM legacy_streams WHERE stream = transcript.stream);
ALTER TABLE transcript DROP COLUMN stream;
CREATE INDEX transcript_session_at ON transcript (session_id, at_ms);

DROP INDEX summaries_stream_kind;
ALTER TABLE summaries ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE summaries SET session_id = (SELECT session_id FROM legacy_streams WHERE stream = summaries.stream);
ALTER TABLE summaries DROP COLUMN stream;
CREATE INDEX summaries_session_kind ON summaries (session_id, kind, at_ms);

DROP INDEX command_log_stream_at;
ALTER TABLE command_log ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE command_log SET session_id = (SELECT session_id FROM legacy_streams WHERE stream = command_log.stream);
ALTER TABLE command_log DROP COLUMN stream;
CREATE INDEX command_log_session_at ON command_log (session_id, at_ms);

DROP TABLE legacy_streams;

-- Old chat goes to the latest session it was sent during (with an hour either side), else to one archive session.
ALTER TABLE chat_messages ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE chat_messages SET session_id = (
    SELECT s.id FROM sessions s
    WHERE chat_messages.published_at_ms BETWEEN s.started_at_ms - 3600000 AND s.ended_at_ms + 3600000
    ORDER BY s.started_at_ms DESC LIMIT 1
);
INSERT INTO sessions (title, status, created_at_ms, started_at_ms, ended_at_ms)
    SELECT 'Earlier chat', 'ended', MIN(published_at_ms), MIN(published_at_ms), MAX(published_at_ms)
    FROM chat_messages WHERE session_id IS NULL HAVING COUNT(*) > 0;
UPDATE chat_messages SET session_id = (SELECT MAX(id) FROM sessions WHERE title = 'Earlier chat') WHERE session_id IS NULL;
CREATE INDEX chat_messages_session ON chat_messages (session_id, published_at_ms);

-- What is on screen now becomes the next stream.
INSERT INTO sessions (title, status, created_at_ms, active_task_id, pinned_message_id)
    VALUES (
        '', 'planned', CAST(strftime('%s', 'now') AS INTEGER) * 1000,
        (SELECT CAST(value AS INTEGER) FROM state WHERE key = 'active_task'),
        (SELECT value FROM state WHERE key = 'pinned_message')
    );
DELETE FROM state WHERE key IN ('active_task', 'pinned_message');

ALTER TABLE tasks ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE tasks SET session_id = (SELECT MAX(id) FROM sessions);
CREATE INDEX tasks_session ON tasks (session_id, position);

ALTER TABLE notices ADD COLUMN session_id INTEGER REFERENCES sessions (id) ON DELETE CASCADE;
UPDATE notices SET session_id = (SELECT MAX(id) FROM sessions);
CREATE INDEX notices_session ON notices (session_id);
