-- Account-wide external app connectors (credentials encrypted at rest with AES-256-GCM).

CREATE TABLE IF NOT EXISTS connectors (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    owner_principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK(
        provider IN (
            'gmail',
            'outlook',
            'github',
            'google_calendar',
            'google_drive',
            'notion',
            'linear',
            'slack',
            'mcp'
        )
    ),
    label TEXT NOT NULL CHECK(length(trim(label)) BETWEEN 1 AND 128),
    status TEXT NOT NULL CHECK(status IN ('connected', 'error', 'disconnected')),
    account_label TEXT CHECK(account_label IS NULL OR length(trim(account_label)) BETWEEN 1 AND 256),
    auth_kind TEXT NOT NULL CHECK(auth_kind IN ('token', 'oauth', 'mcp_http')),
    credentials_enc TEXT NOT NULL CHECK(length(credentials_enc) > 0),
    config_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(config_json)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0, 1)),
    allow_write INTEGER NOT NULL DEFAULT 0 CHECK(allow_write IN (0, 1)),
    last_error TEXT,
    last_checked_at INTEGER CHECK(last_checked_at IS NULL OR last_checked_at > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);

CREATE INDEX IF NOT EXISTS idx_connectors_owner
    ON connectors(owner_principal_id, created_at ASC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_connectors_owner_builtin_provider
    ON connectors(owner_principal_id, provider)
    WHERE provider != 'mcp';

-- Pending OAuth 2.0 authorization states (short-lived, single-use).
CREATE TABLE IF NOT EXISTS oauth_states (
    state TEXT PRIMARY KEY NOT NULL CHECK(length(state) >= 16),
    owner_principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK(
        provider IN (
            'gmail',
            'outlook',
            'github',
            'google_calendar',
            'google_drive',
            'notion',
            'linear',
            'slack'
        )
    ),
    client_id TEXT NOT NULL CHECK(length(trim(client_id)) > 0),
    client_secret_enc TEXT NOT NULL CHECK(length(client_secret_enc) > 0),
    redirect_uri TEXT NOT NULL CHECK(length(trim(redirect_uri)) > 0),
    config_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(config_json)),
    allow_write INTEGER NOT NULL DEFAULT 0 CHECK(allow_write IN (0, 1)),
    expires_at INTEGER NOT NULL CHECK(expires_at > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0)
);

-- Optional per-bot connector overrides (default: enabled account-wide).
CREATE TABLE IF NOT EXISTS bot_connectors (
    bot_id BLOB(16) NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    connector_id BLOB(16) NOT NULL REFERENCES connectors(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0, 1)),
    PRIMARY KEY (bot_id, connector_id)
);
