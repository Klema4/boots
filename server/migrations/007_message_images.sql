-- Persist user-attached images per message as a JSON array of objects:
-- [{ "name": "photo.png", "mime_type": "image/png", "data_base64": "..." }]

ALTER TABLE messages ADD COLUMN images_json TEXT CHECK(
    images_json IS NULL OR json_valid(images_json)
);
