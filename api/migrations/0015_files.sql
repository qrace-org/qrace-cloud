-- A circuit in OpenQASM 3 that the members of a project write together.
CREATE TABLE files (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    -- With its folders, as bell/pair.qasm. A folder is there as long as a file is in it.
    path TEXT NOT NULL,
    content TEXT NOT NULL,
    -- The length of the content.
    bytes BIGINT NOT NULL,
    -- How many changes its content has had.
    revision BIGINT NOT NULL,
    -- Who changed it last. Empty once they are gone.
    writer_id TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE UNIQUE INDEX files_path ON files (project_id, path);
CREATE INDEX files_writer_id ON files (writer_id);

-- The last changes to the files of each project, for those who write in a file at once.
CREATE TABLE file_changes (
    file_id TEXT NOT NULL REFERENCES files (id) ON DELETE CASCADE,
    -- That of the file after the change.
    revision BIGINT NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    -- The open page that made it, and not the user.
    client_id TEXT NOT NULL,
    -- JSON.
    change TEXT NOT NULL,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (file_id, revision)
);

CREATE INDEX file_changes_project_id ON file_changes (project_id, created_at);
