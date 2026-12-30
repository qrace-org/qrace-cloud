-- What a backend has told of its device. The columns are empty until it has.
CREATE TABLE devices (
    name TEXT PRIMARY KEY,
    -- JSON.
    properties TEXT,
    -- JSON.
    calibration TEXT,
    is_switched_off BIGINT NOT NULL,
    -- When its link was last opened or lost.
    last_online_at BIGINT
);
