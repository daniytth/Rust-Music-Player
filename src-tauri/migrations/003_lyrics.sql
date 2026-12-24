CREATE TABLE IF NOT EXISTS lyrics_cache (
    track_path    TEXT PRIMARY KEY,
    provider_id   TEXT NOT NULL,
    sync_type     TEXT NOT NULL,
    content_json  TEXT NOT NULL,
    fetched_at    INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS idx_lyrics_cache_fetched ON lyrics_cache(fetched_at DESC);