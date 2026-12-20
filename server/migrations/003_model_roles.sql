CREATE TABLE model_role_settings (
    role TEXT PRIMARY KEY NOT NULL CHECK(
        role IN (
            'chat',
            'memory_compact',
            'memory_extract',
            'embedding',
            'decision',
            'vision',
            'fast'
        )
    ),
    model_id TEXT NOT NULL CHECK(length(trim(model_id)) BETWEEN 1 AND 128),
    updated_at INTEGER NOT NULL CHECK(updated_at > 0)
);