-- What the streamer said, one row per finished phrase. `stream` is the live chat id of the broadcast.
CREATE TABLE transcript (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    stream  TEXT NOT NULL,
    at_ms   INTEGER NOT NULL,
    start_s REAL NOT NULL,
    end_s   REAL NOT NULL,
    text    TEXT NOT NULL
);
CREATE INDEX transcript_stream_at ON transcript (stream, at_ms);

CREATE VIRTUAL TABLE transcript_fts USING fts5(text, content = 'transcript', content_rowid = 'id', tokenize = 'porter unicode61');

CREATE TRIGGER transcript_ai AFTER INSERT ON transcript BEGIN
    INSERT INTO transcript_fts (rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER transcript_ad AFTER DELETE ON transcript BEGIN
    INSERT INTO transcript_fts (transcript_fts, rowid, text) VALUES ('delete', old.id, old.text);
END;
