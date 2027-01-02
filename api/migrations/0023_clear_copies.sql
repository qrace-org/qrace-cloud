-- The jobs from before their project was encrypted that are still stored in the clear somewhere. The job or the project may be gone by
-- now, and not what a device has of it.
CREATE TABLE clear_copies (
    job_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    -- The device that has it, or empty for the cloud itself.
    device TEXT NOT NULL,
    PRIMARY KEY (job_id, device)
);

CREATE INDEX clear_copies_project_id ON clear_copies (project_id);
CREATE INDEX clear_copies_device ON clear_copies (device);
