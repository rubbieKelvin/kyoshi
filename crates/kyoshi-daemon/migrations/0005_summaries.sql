-- Summaries of the voice log. `through_id` is the last transcript row a rolling summary covered, so the
-- next one starts after it even if a phrase was saved late.
CREATE TABLE summaries (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    stream       TEXT NOT NULL,
    kind         TEXT NOT NULL,
    at_ms        INTEGER NOT NULL,
    through_id   INTEGER NOT NULL DEFAULT 0,
    summary      TEXT NOT NULL,
    topics       TEXT NOT NULL,
    current_task TEXT,
    input_hit    INTEGER NOT NULL DEFAULT 0,
    input_miss   INTEGER NOT NULL DEFAULT 0,
    output       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX summaries_stream_kind ON summaries (stream, kind, at_ms);
