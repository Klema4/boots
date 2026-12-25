ALTER TABLE principals ADD COLUMN is_admin INTEGER NOT NULL DEFAULT 0;
ALTER TABLE principals ADD COLUMN avatar TEXT NOT NULL DEFAULT '👤';
UPDATE principals SET is_admin=1 WHERE display_name='Setup device';
-- Legacy codes were reusable. Existing signed devices remain connected.
DROP TABLE pairing_requests;
CREATE TABLE invitations (
 digest BLOB PRIMARY KEY NOT NULL,
 principal_id BLOB REFERENCES principals(id) ON DELETE CASCADE,
 expires_at INTEGER NOT NULL
);
ALTER TABLE bots ADD COLUMN is_global INTEGER NOT NULL DEFAULT 0;
CREATE TABLE bot_members (
 bot_id BLOB NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
 member BLOB NOT NULL REFERENCES principals(id) ON DELETE CASCADE,
 PRIMARY KEY(bot_id,member)
);
CREATE INDEX member_bots ON bot_members(member,bot_id);
CREATE INDEX global_bots ON bots(is_global) WHERE is_global=1;
CREATE INDEX bot_chats ON sessions(bot_id,last_message_at DESC);
CREATE VIEW bot_scope AS
 SELECT id AS bot, owner_principal_id AS owner, is_global,
   (is_global OR EXISTS(SELECT 1 FROM bot_members WHERE bot_id=bots.id)) AS shared
 FROM bots WHERE archived_at IS NULL;
CREATE VIEW bot_access AS
 SELECT bot,owner AS viewer FROM bot_scope
 UNION ALL SELECT bot,member FROM bot_scope JOIN bot_members ON bot=bot_id
 WHERE NOT is_global AND member<>owner
 UNION ALL SELECT bot,p.id FROM bot_scope CROSS JOIN principals p WHERE is_global AND p.id<>owner;
ALTER TABLE messages ADD COLUMN author BLOB REFERENCES principals(id);
UPDATE messages SET author=(SELECT principal_id FROM sessions WHERE id=session_id) WHERE role='user';
