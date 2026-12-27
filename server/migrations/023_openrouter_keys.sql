CREATE TABLE openrouter_keys (
    id BLOB PRIMARY KEY NOT NULL,
    owner BLOB NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    label TEXT NOT NULL COLLATE NOCASE,
    secret_enc TEXT NOT NULL,
    UNIQUE (owner, label)
);
