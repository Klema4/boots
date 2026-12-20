-- Global model policy + per-bot overrides

CREATE TABLE IF NOT EXISTS server_settings (
    key TEXT PRIMARY KEY NOT NULL CHECK(length(trim(key)) BETWEEN 1 AND 64),
    value_json TEXT NOT NULL CHECK(json_valid(value_json)),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);

ALTER TABLE bots ADD COLUMN chat_model TEXT CHECK(
    chat_model IS NULL OR length(trim(chat_model)) BETWEEN 1 AND 128
);
ALTER TABLE bots ADD COLUMN sub_agent_model TEXT CHECK(
    sub_agent_model IS NULL OR length(trim(sub_agent_model)) BETWEEN 1 AND 128
);
ALTER TABLE bots ADD COLUMN role_overrides_json TEXT CHECK(
    role_overrides_json IS NULL OR json_valid(role_overrides_json)
);

UPDATE bots SET chat_model = default_model
WHERE chat_model IS NULL AND default_model IS NOT NULL;