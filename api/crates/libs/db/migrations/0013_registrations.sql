-- A device is here once a runner is registered for it. What its last runner told of it is told again as the next one starts.
DROP TABLE devices;
CREATE TABLE devices (
    name TEXT PRIMARY KEY,
    -- Of its runner, in PEM.
    public_key TEXT NOT NULL,
    -- When that key was registered.
    registered_at BIGINT NOT NULL,
    -- The administrator who added the device. Empty for the operator, and once the user is gone.
    added_by TEXT REFERENCES users (id) ON DELETE SET NULL,
    -- JSON. Empty until the runner has told it.
    properties TEXT,
    -- JSON.
    calibration TEXT,
    is_switched_off BIGINT NOT NULL DEFAULT 0,
    -- When its link was last opened or lost.
    last_online_at BIGINT
);

-- The tokens with which a computer becomes the runner of a device, once. Only their hashes are kept.
CREATE TABLE registration_tokens (
    hash TEXT PRIMARY KEY,
    device TEXT NOT NULL,
    made_by TEXT REFERENCES users (id) ON DELETE CASCADE,
    expires_at BIGINT NOT NULL
);
