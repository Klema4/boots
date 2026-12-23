-- Older routines have no originating chat. Resolve one on their next run.
ALTER TABLE routines ADD COLUMN session_id BLOB REFERENCES sessions(id) ON DELETE SET NULL;
ALTER TABLE routine_runs ADD COLUMN message_id INTEGER REFERENCES messages(id) ON DELETE SET NULL;
-- Keep the original label and start time even if a routine is renamed or deleted.
ALTER TABLE messages ADD COLUMN routine_json TEXT CHECK(routine_json IS NULL OR json_valid(routine_json));
CREATE INDEX routines_session ON routines(session_id);
CREATE INDEX runs_message ON routine_runs(message_id);
