-- What a project may keep as files beyond the limit that the settings give to each.
ALTER TABLE projects ADD COLUMN extra_file_bytes BIGINT NOT NULL DEFAULT 0;
-- The storage asked for.
ALTER TABLE requests ADD COLUMN file_bytes BIGINT;
