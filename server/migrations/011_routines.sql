CREATE TABLE routines (
    id TEXT PRIMARY KEY NOT NULL,
    bot_id BLOB NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    spec TEXT NOT NULL CHECK(json_valid(spec)),
    next_at INTEGER,
    paused INTEGER NOT NULL DEFAULT 0,
    queued INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    UNIQUE(bot_id, spec)
);
CREATE INDEX routines_due ON routines(next_at);
CREATE TABLE routine_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    routine_id TEXT NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('running','done','failed')),
    result TEXT NOT NULL DEFAULT '',
    unread INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX runs_by_routine ON routine_runs(routine_id, id DESC);
CREATE UNIQUE INDEX one_active_run ON routine_runs(routine_id) WHERE status = 'running';
