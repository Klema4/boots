-- The encrypted catalogue contains metadata and separately sealed values.
-- The revision is also authenticated and prevents lost updates across devices.
CREATE TABLE vaults (
    bot_id BLOB PRIMARY KEY NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    owner BLOB NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK(revision > 0),
    sealed BLOB NOT NULL
);
