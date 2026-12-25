-- Chatting with bots on Discord through the user's own Discord application. Its token stays in
-- `connectors`, so removing the connector removes everything here.
CREATE TABLE discord_links (
    connector_id BLOB PRIMARY KEY NOT NULL REFERENCES connectors(id) ON DELETE CASCADE,
    -- Two connections of one application would both answer each message.
    application_id TEXT NOT NULL UNIQUE,
    -- The only Discord account the bots listen to.
    user_id TEXT NOT NULL,
    user_name TEXT NOT NULL,
    dm_channel TEXT,
    bot_id BLOB REFERENCES bots(id) ON DELETE SET NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    routines INTEGER NOT NULL DEFAULT 1,
    timezone TEXT
);
CREATE TABLE discord_channels (
    connector_id BLOB NOT NULL REFERENCES discord_links(connector_id) ON DELETE CASCADE,
    channel_id TEXT NOT NULL,
    bot_id BLOB REFERENCES bots(id) ON DELETE SET NULL,
    -- Answer every message of the user, not only mentions.
    listening INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (connector_id, channel_id)
);
CREATE TABLE discord_chats (
    connector_id BLOB NOT NULL REFERENCES discord_links(connector_id) ON DELETE CASCADE,
    channel_id TEXT NOT NULL,
    bot_id BLOB NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    session_id BLOB NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    PRIMARY KEY (connector_id, channel_id, bot_id)
);
CREATE INDEX discord_chats_session ON discord_chats(session_id);
-- Replying to a message on Discord continues the chat it came from.
CREATE TABLE discord_posts (
    id INTEGER PRIMARY KEY,
    connector_id BLOB NOT NULL REFERENCES discord_links(connector_id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    session_id BLOB NOT NULL REFERENCES sessions(id) ON DELETE CASCADE
);
CREATE INDEX discord_posts_message ON discord_posts(connector_id, message_id);
CREATE INDEX discord_posts_session ON discord_posts(session_id);
