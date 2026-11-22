-- Every chat command a viewer or the streamer typed, and what the router did with it.
CREATE TABLE command_log (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    stream  TEXT NOT NULL,
    at_ms   INTEGER NOT NULL,
    user    TEXT NOT NULL,
    text    TEXT NOT NULL,
    outcome TEXT NOT NULL
);
CREATE INDEX command_log_stream_at ON command_log (stream, at_ms);
