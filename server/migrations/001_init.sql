-- Entity IDs: 16-byte UUID (v7 generated in application code).
-- Timestamps: INTEGER Unix seconds (UTC).

CREATE TABLE principals (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    display_name TEXT CHECK(
        display_name IS NULL OR length(trim(display_name)) BETWEEN 1 AND 128
    ),
    created_at INTEGER NOT NULL CHECK(created_at > 0)
);

CREATE TABLE pairing_requests (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    code TEXT NOT NULL CHECK(
        length(code) = 6
        AND code = upper(code)
        AND code GLOB '[0-9A-Z][0-9A-Z][0-9A-Z][0-9A-Z][0-9A-Z][0-9A-Z]'
    ),
    principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL CHECK(expires_at > 0),
    approved INTEGER NOT NULL DEFAULT 0 CHECK(approved IN (0, 1)),
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    UNIQUE (code)
);

CREATE INDEX idx_pairing_requests_expires ON pairing_requests(expires_at)
    WHERE approved = 1;

CREATE TABLE bots (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    owner_principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 128),
    slug TEXT CHECK(
        slug IS NULL
        OR (length(trim(slug)) BETWEEN 1 AND 64 AND slug = lower(slug))
    ),
    instructions TEXT NOT NULL CHECK(length(trim(instructions)) > 0),
    default_model TEXT CHECK(
        default_model IS NULL OR length(trim(default_model)) BETWEEN 1 AND 128
    ),
    accent_color TEXT CHECK(
        accent_color IS NULL
        OR accent_color GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'
    ),
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    archived_at INTEGER CHECK(archived_at IS NULL OR archived_at >= created_at)
);

CREATE INDEX idx_bots_owner_active ON bots(owner_principal_id)
    WHERE archived_at IS NULL;

CREATE UNIQUE INDEX idx_bots_owner_slug ON bots(owner_principal_id, slug)
    WHERE slug IS NOT NULL AND archived_at IS NULL;

CREATE TABLE sessions (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    bot_id BLOB(16) NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    title TEXT CHECK(title IS NULL OR length(trim(title)) BETWEEN 1 AND 256),
    message_count INTEGER NOT NULL DEFAULT 0 CHECK(message_count >= 0),
    continuation_token BLOB(16) NOT NULL CHECK(length(continuation_token) = 16),
    last_message_at INTEGER CHECK(last_message_at IS NULL OR last_message_at > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0)
);

CREATE INDEX idx_sessions_principal_bot ON sessions(principal_id, bot_id, last_message_at DESC);

CREATE TABLE messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id BLOB(16) NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL CHECK(seq > 0),
    role TEXT NOT NULL CHECK(role IN ('user', 'assistant', 'system')),
    content TEXT NOT NULL CHECK(length(content) > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    UNIQUE (session_id, seq)
);

CREATE INDEX idx_messages_session ON messages(session_id, seq);