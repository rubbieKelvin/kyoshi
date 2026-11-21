CREATE TABLE notices (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    text          TEXT NOT NULL,
    mode          TEXT NOT NULL,
    expires_at_ms INTEGER
);
