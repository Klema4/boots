-- Persist emoji reactions per message as a JSON array of strings (e.g. ["👍","❤️"]).

ALTER TABLE messages ADD COLUMN reactions_json TEXT CHECK(
    reactions_json IS NULL OR json_valid(reactions_json)
);
