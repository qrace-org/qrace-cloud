-- The users that are being forgotten. A row goes with its user, which is last.
CREATE TABLE erasures (
    user_id TEXT PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    requested_at BIGINT NOT NULL
);

-- The devices that have yet to forget a user, whom the cloud may know no more.
CREATE TABLE device_erasures (
    user_id TEXT NOT NULL,
    device TEXT NOT NULL,
    requested_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, device)
);
