-- Keep existing handles, labels and encrypted OpenRouter strings intact.
ALTER TABLE openrouter_keys ADD COLUMN provider TEXT NOT NULL DEFAULT 'openrouter';
