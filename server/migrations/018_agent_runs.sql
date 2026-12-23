-- A reservation survives session deletion, server restart and lost stop replies.
-- Only a runner's acknowledgement releases the allocated capacity.
CREATE TABLE runner_vms (
    generation BLOB PRIMARY KEY NOT NULL,
    owner BLOB NOT NULL,
    bot_id BLOB UNIQUE NOT NULL,
    vcpu INTEGER NOT NULL,
    ram_mib INTEGER NOT NULL,
    disk_mib INTEGER NOT NULL,
    idle_since INTEGER,
    stopping INTEGER NOT NULL DEFAULT 0,
    retry_at INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE agent_runs (
    id BLOB PRIMARY KEY NOT NULL,
    session_id BLOB NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    owner BLOB NOT NULL,
    bot_id BLOB NOT NULL,
    target TEXT NOT NULL CHECK(target IN ('local','remote')),
    agent TEXT NOT NULL CHECK(agent IN ('codex','claude','antigravity')),
    task TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN
      ('queued','starting','running','cancelling','cancelled','done','failed','expired')),
    result TEXT,
    deadline INTEGER NOT NULL,
    lease_until INTEGER
);
CREATE INDEX active_deadlines ON agent_runs(deadline)
    WHERE status IN ('queued','starting','running','cancelling');
CREATE INDEX agent_history ON agent_runs(session_id);
CREATE INDEX agent_queue ON agent_runs(owner,target,status);
CREATE UNIQUE INDEX one_active_per_workspace ON agent_runs(bot_id,target)
    WHERE status IN ('starting','running','cancelling');

-- Losing contact is not proof that the process exited. Fence this VM before reuse.
CREATE TRIGGER runner_lost AFTER DELETE ON agent_runs
WHEN OLD.target='remote' AND OLD.status IN ('starting','running','cancelling')
BEGIN
    UPDATE runner_vms SET stopping=1 WHERE bot_id=OLD.bot_id;
END;
