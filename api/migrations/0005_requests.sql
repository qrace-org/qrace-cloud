-- What a user asked for, and whether they got it.
CREATE TABLE requests (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- new-project, time, pulses or membership.
    kind TEXT NOT NULL,
    -- The project it is about. A new one is there once it is granted.
    project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
    -- Of a new project.
    name TEXT,
    description TEXT,
    -- The time asked for, in microseconds.
    qpu_us BIGINT,
    reason TEXT NOT NULL,
    -- pending, granted, declined or withdrawn.
    status TEXT NOT NULL,
    -- What the one who decided had to say.
    answer TEXT,
    decided_by TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at BIGINT NOT NULL,
    decided_at BIGINT
);

CREATE INDEX requests_user_id ON requests (user_id, created_at);
CREATE INDEX requests_project_id ON requests (project_id);
CREATE INDEX requests_status ON requests (status, created_at);
