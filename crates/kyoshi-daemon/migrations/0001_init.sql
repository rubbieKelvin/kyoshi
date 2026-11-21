CREATE TABLE chat_messages (
    id              TEXT PRIMARY KEY,
    platform        TEXT NOT NULL,
    author_id       TEXT NOT NULL,
    author          TEXT NOT NULL,
    text            TEXT NOT NULL,
    kind            TEXT NOT NULL,
    published_at_ms INTEGER NOT NULL,
    hidden          INTEGER NOT NULL DEFAULT 0,
    highlighted     INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX chat_messages_published ON chat_messages (published_at_ms);

CREATE TABLE tasks (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    title    TEXT NOT NULL,
    done     INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL
);

CREATE TABLE state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
