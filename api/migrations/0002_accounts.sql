CREATE TABLE users (
    id TEXT PRIMARY KEY,
    -- In lower case.
    email TEXT NOT NULL UNIQUE,
    is_admin BIGINT NOT NULL,
    -- A user who is shut out keeps their account, and gets in nowhere.
    is_active BIGINT NOT NULL,
    -- What stands for them in the statistics, and leads back to nobody once they are gone.
    pseudonym TEXT NOT NULL,
    -- Whether it is given there.
    is_in_statistics BIGINT NOT NULL,
    created_at BIGINT NOT NULL,
    last_active_at BIGINT NOT NULL
);

-- How a user signs in: the name that a provider has for them, which never changes, as an email may.
CREATE TABLE logins (
    provider TEXT NOT NULL,
    subject TEXT NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (provider, subject)
);

CREATE INDEX logins_user_id ON logins (user_id);

-- A login that has begun, until the provider sends the user back.
CREATE TABLE login_attempts (
    state_hash TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    nonce TEXT NOT NULL,
    verifier TEXT NOT NULL,
    return_to TEXT NOT NULL,
    expires_at BIGINT NOT NULL
);

-- A browser that is signed in. Only the hash of what it shows is kept.
CREATE TABLE sessions (
    hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at BIGINT NOT NULL
);

CREATE INDEX sessions_user_id ON sessions (user_id);

CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    -- Who may change it, and is a member too.
    owner_id TEXT NOT NULL REFERENCES users (id),
    is_personal BIGINT NOT NULL,
    is_active BIGINT NOT NULL,
    is_pulse_allowed BIGINT NOT NULL,
    -- The time left on the devices, in microseconds. A job that took longer than was left makes it negative.
    qpu_us BIGINT NOT NULL,
    -- What its owner knows of that: 0 for enough, 1 for low, 2 for none. What it began with is no news.
    time_level BIGINT NOT NULL,
    -- What stands for it in the statistics.
    pseudonym TEXT NOT NULL,
    created_at BIGINT NOT NULL
);

CREATE INDEX projects_owner_id ON projects (owner_id);
-- A personal project has the email of its user, whatever others call theirs.
CREATE UNIQUE INDEX projects_shared_name ON projects (name) WHERE is_personal = 0;
CREATE UNIQUE INDEX projects_personal_owner ON projects (owner_id) WHERE is_personal = 1;

CREATE TABLE project_members (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, user_id)
);

CREATE INDEX project_members_user_id ON project_members (user_id);

-- What a program shows. Only the hash is kept.
CREATE TABLE tokens (
    id TEXT PRIMARY KEY,
    hash TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- The project it runs jobs for. Without one it does what its user may do, and runs no job.
    project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
    created_at BIGINT NOT NULL,
    expires_at BIGINT NOT NULL
);

CREATE INDEX tokens_user_id ON tokens (user_id);
CREATE INDEX tokens_project_id ON tokens (project_id);
