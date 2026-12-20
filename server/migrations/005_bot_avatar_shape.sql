-- Persist user-chosen bot blob avatar shape alongside accent_color.

ALTER TABLE bots ADD COLUMN avatar_shape TEXT CHECK(
    avatar_shape IS NULL OR length(trim(avatar_shape)) BETWEEN 1 AND 32
);
