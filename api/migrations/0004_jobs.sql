CREATE TABLE jobs (
    id TEXT PRIMARY KEY,
    device TEXT NOT NULL,
    -- Empty once the project or the user is gone.
    project_id TEXT REFERENCES projects (id) ON DELETE SET NULL,
    user_id TEXT REFERENCES users (id) ON DELETE SET NULL,
    -- Of the token that is for this job alone.
    token_hash TEXT NOT NULL UNIQUE,
    calibration_date TEXT,
    is_pulse_allowed BIGINT NOT NULL,
    -- What its circuits are like, once they are there.
    circuit_count BIGINT,
    shots BIGINT,
    meas_level BIGINT,
    meas_return TEXT,
    -- pending, executing, successful, failed or cancelled.
    status TEXT NOT NULL,
    -- Why it failed or was cancelled.
    reason TEXT,
    -- JSON.
    result TEXT,
    -- JSON.
    timestamps TEXT,
    -- The time it took of its project, in microseconds. Empty until it is known.
    qpu_us BIGINT,
    -- When that became known.
    charged_at BIGINT,
    -- The length of its files here.
    kept_bytes BIGINT NOT NULL DEFAULT 0,
    -- Where the file with its circuits is: awaited, waiting for the device, sent, or delivered.
    delivery TEXT NOT NULL,
    -- Where the file of what it measured is: none, remote, kept, or missing.
    data TEXT NOT NULL,
    created_at BIGINT NOT NULL,
    -- When its device last told of it.
    updated_at BIGINT NOT NULL
);

CREATE INDEX jobs_user_id ON jobs (user_id, created_at);
CREATE INDEX jobs_project_id ON jobs (project_id, status);
CREATE INDEX jobs_device ON jobs (device, status);
CREATE INDEX jobs_charged_at ON jobs (device, charged_at);
CREATE INDEX jobs_updated_at ON jobs (updated_at, id);
