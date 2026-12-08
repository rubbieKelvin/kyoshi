-- Compressed screen snapshots and AI-derived visual context, scoped per stream session.
CREATE TABLE screen_snapshots (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id INTEGER NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    at_ms      INTEGER NOT NULL,
    file_name  TEXT NOT NULL,
    width      INTEGER NOT NULL,
    height     INTEGER NOT NULL,
    bytes      INTEGER NOT NULL,
    summary    TEXT NOT NULL,
    vibe       TEXT NOT NULL DEFAULT '',
    activity   TEXT NOT NULL DEFAULT ''
);
CREATE INDEX screen_snapshots_session_at ON screen_snapshots (session_id, at_ms);
