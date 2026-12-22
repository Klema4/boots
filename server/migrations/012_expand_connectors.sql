-- Expand connectors & oauth_states so any registered provider ID and 'none'/'basic'
-- auth kinds are accepted without rebuilding tables for every new integration.
-- Also preserves all existing connectors, oauth_states, and bot_connectors rows
-- safely inside a normal SQLite transaction (where foreign_keys=OFF is a no-op).

CREATE TABLE _bot_connectors_backup AS
SELECT bot_id, connector_id, enabled FROM bot_connectors;

DROP TABLE bot_connectors;

CREATE TABLE _connectors_backup AS
SELECT
    id,
    owner_principal_id,
    provider,
    label,
    status,
    account_label,
    auth_kind,
    credentials_enc,
    config_json,
    enabled,
    allow_write,
    last_error,
    last_checked_at,
    created_at,
    updated_at
FROM connectors;

DROP TABLE connectors;

CREATE TABLE connectors (
    id BLOB(16) PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    owner_principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK(length(trim(provider)) BETWEEN 1 AND 64),
    label TEXT NOT NULL CHECK(length(trim(label)) BETWEEN 1 AND 128),
    status TEXT NOT NULL CHECK(status IN ('connected', 'error', 'disconnected')),
    account_label TEXT CHECK(account_label IS NULL OR length(trim(account_label)) BETWEEN 1 AND 256),
    auth_kind TEXT NOT NULL CHECK(auth_kind IN ('none', 'token', 'oauth', 'mcp_http', 'basic')),
    credentials_enc TEXT NOT NULL CHECK(length(credentials_enc) > 0),
    config_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(config_json)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0, 1)),
    allow_write INTEGER NOT NULL DEFAULT 0 CHECK(allow_write IN (0, 1)),
    last_error TEXT,
    last_checked_at INTEGER CHECK(last_checked_at IS NULL OR last_checked_at > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);

INSERT INTO connectors (
    id,
    owner_principal_id,
    provider,
    label,
    status,
    account_label,
    auth_kind,
    credentials_enc,
    config_json,
    enabled,
    allow_write,
    last_error,
    last_checked_at,
    created_at,
    updated_at
)
SELECT
    id,
    owner_principal_id,
    provider,
    label,
    status,
    account_label,
    auth_kind,
    credentials_enc,
    config_json,
    enabled,
    allow_write,
    last_error,
    last_checked_at,
    created_at,
    updated_at
FROM _connectors_backup;

DROP TABLE _connectors_backup;

CREATE INDEX IF NOT EXISTS idx_connectors_owner
    ON connectors(owner_principal_id, created_at ASC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_connectors_owner_builtin_provider
    ON connectors(owner_principal_id, provider)
    WHERE provider != 'mcp';

CREATE TABLE bot_connectors (
    bot_id BLOB(16) NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    connector_id BLOB(16) NOT NULL REFERENCES connectors(id) ON DELETE CASCADE,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0, 1)),
    PRIMARY KEY (bot_id, connector_id)
);

INSERT INTO bot_connectors (bot_id, connector_id, enabled)
SELECT bot_id, connector_id, enabled FROM _bot_connectors_backup;

DROP TABLE _bot_connectors_backup;

CREATE TABLE _oauth_states_backup AS
SELECT
    state,
    owner_principal_id,
    provider,
    client_id,
    client_secret_enc,
    redirect_uri,
    config_json,
    allow_write,
    expires_at,
    created_at
FROM oauth_states;

DROP TABLE oauth_states;

CREATE TABLE oauth_states (
    state TEXT PRIMARY KEY NOT NULL CHECK(length(state) >= 16),
    owner_principal_id BLOB(16) NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK(length(trim(provider)) BETWEEN 1 AND 64),
    client_id TEXT NOT NULL CHECK(length(trim(client_id)) > 0),
    client_secret_enc TEXT NOT NULL CHECK(length(client_secret_enc) > 0),
    redirect_uri TEXT NOT NULL CHECK(length(trim(redirect_uri)) > 0),
    config_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(config_json)),
    allow_write INTEGER NOT NULL DEFAULT 0 CHECK(allow_write IN (0, 1)),
    expires_at INTEGER NOT NULL CHECK(expires_at > 0),
    created_at INTEGER NOT NULL CHECK(created_at > 0)
);

INSERT INTO oauth_states (
    state,
    owner_principal_id,
    provider,
    client_id,
    client_secret_enc,
    redirect_uri,
    config_json,
    allow_write,
    expires_at,
    created_at
)
SELECT
    state,
    owner_principal_id,
    provider,
    client_id,
    client_secret_enc,
    redirect_uri,
    config_json,
    allow_write,
    expires_at,
    created_at
FROM _oauth_states_backup;

DROP TABLE _oauth_states_backup;
