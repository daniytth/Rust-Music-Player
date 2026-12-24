CREATE TABLE IF NOT EXISTS downloads (
    id                TEXT PRIMARY KEY,
    url               TEXT NOT NULL,
    filename          TEXT NOT NULL DEFAULT '',
    destination       TEXT NOT NULL,
    size_bytes        INTEGER,
    downloaded_bytes  INTEGER NOT NULL DEFAULT 0,
    status            TEXT NOT NULL,
    error             TEXT,
    started_at        INTEGER NOT NULL DEFAULT (unixepoch()),
    completed_at      INTEGER
);

CREATE INDEX IF NOT EXISTS idx_downloads_started ON downloads(started_at DESC);