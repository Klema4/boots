-- NULL belongs to an existing delegated CLI. A paired Computer consumes the same budget.
ALTER TABLE runner_vms ADD COLUMN computer TEXT;
ALTER TABLE runner_vms ADD COLUMN started_at INTEGER;
ALTER TABLE runner_vms ADD COLUMN dispatched INTEGER NOT NULL DEFAULT 0;
ALTER TABLE runner_vms ADD COLUMN inventory TEXT;
ALTER TABLE runner_vms ADD COLUMN preview TEXT;
CREATE TABLE computer_events (
    bot_id BLOB PRIMARY KEY REFERENCES bots(id) ON DELETE CASCADE,
    event TEXT NOT NULL,
    at INTEGER NOT NULL
);
