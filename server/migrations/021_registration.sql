-- Leave this empty until an admin overrides the installation's default.
CREATE TABLE server_registration (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    public INTEGER NOT NULL CHECK (public IN (0, 1))
);

-- Existing codes cannot be distinguished from explicit invitations.
ALTER TABLE invitations ADD COLUMN self_registration INTEGER NOT NULL DEFAULT 0;
