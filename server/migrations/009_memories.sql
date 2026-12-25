-- Persistent user memories and incremental session summaries.

CREATE TABLE IF NOT EXISTS memories (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    bot_id BLOB(16) REFERENCES bots(id) ON DELETE CASCADE,
    content TEXT NOT NULL CHECK(length(trim(content)) BETWEEN 1 AND 500),
    category TEXT NOT NULL DEFAULT 'fact' CHECK(
        category IN ('preference', 'fact', 'project', 'instruction')
    ),
    source_session_id BLOB(16) REFERENCES sessions(id) ON DELETE SET NULL,
    embedding BLOB,
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);

CREATE INDEX IF NOT EXISTS idx_memories_principal_bot_updated
    ON memories(principal_id, bot_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS session_summaries (
    session_id BLOB(16) PRIMARY KEY NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    summary TEXT NOT NULL CHECK(length(trim(summary)) > 0),
    up_to_seq INTEGER NOT NULL CHECK(up_to_seq >= 0),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);
