-- What a file was, each time that somebody kept it or ran it.
CREATE TABLE file_versions (
    id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL REFERENCES files (id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    content TEXT NOT NULL,
    bytes BIGINT NOT NULL,
    -- What its author says of it. Empty if nothing.
    message TEXT NOT NULL,
    -- Empty once they are gone.
    author_id TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at BIGINT NOT NULL
);

CREATE INDEX file_versions_file_id ON file_versions (file_id, created_at);
CREATE INDEX file_versions_project_id ON file_versions (project_id);
CREATE INDEX file_versions_author_id ON file_versions (author_id);

-- The file that a job ran, and what it was then. Empty if its circuits are from elsewhere, or once the file is gone.
ALTER TABLE jobs ADD COLUMN file_id TEXT REFERENCES files (id) ON DELETE SET NULL;
ALTER TABLE jobs ADD COLUMN file_version_id TEXT REFERENCES file_versions (id) ON DELETE SET NULL;
CREATE INDEX jobs_file_id ON jobs (file_id);
CREATE INDEX jobs_file_version_id ON jobs (file_version_id);
