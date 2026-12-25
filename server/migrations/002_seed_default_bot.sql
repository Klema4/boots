-- Bootstrap principal + default bot (fixed UUIDv7-style ids, version nibble = 7).
INSERT OR IGNORE INTO principals (id, display_name, created_at)
VALUES (X'A0000000000070008000000000000001', 'Bootstrap user', (unixepoch()));

INSERT OR IGNORE INTO bots (
    id,
    owner_principal_id,
    name,
    slug,
    instructions,
    default_model,
    accent_color,
    created_at
)
VALUES (
    X'A0000000000070008000000000000002',
    X'A0000000000070008000000000000001',
    'Boots',
    'default',
    'You are Boots, a helpful Grok-like assistant. Be concise and friendly.',
    'openai/gpt-4o-mini',
    '#3b82f6',
    (unixepoch())
);