-- The users who may calibrate a device.
CREATE TABLE calibrators (
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    device TEXT NOT NULL REFERENCES devices (name) ON DELETE CASCADE,
    granted_at BIGINT NOT NULL,
    PRIMARY KEY (user_id, device)
);

-- The bookings that a device has yet to cancel: those for calibration of a user, or all of a project that is deleted.
CREATE TABLE device_cancellations (
    device TEXT NOT NULL REFERENCES devices (name) ON DELETE CASCADE,
    -- calibration or project.
    kind TEXT NOT NULL,
    -- Of the user or the project.
    subject_id TEXT NOT NULL,
    requested_at BIGINT NOT NULL,
    PRIMARY KEY (device, kind, subject_id)
);

-- The device that one asks to calibrate, or that is booked for that.
ALTER TABLE requests ADD COLUMN device TEXT REFERENCES devices (name) ON DELETE CASCADE;
-- The booking that is to be approved, and its times.
ALTER TABLE requests ADD COLUMN booking_id TEXT;
ALTER TABLE requests ADD COLUMN starts_at BIGINT;
ALTER TABLE requests ADD COLUMN ends_at BIGINT;
