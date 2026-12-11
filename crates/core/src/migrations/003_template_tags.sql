-- Tags found in an imported Word template (JSON array of tag paths), so the
-- app can say what data it does not show. NULL for templates imported before.
ALTER TABLE templates ADD COLUMN tags_json TEXT;
