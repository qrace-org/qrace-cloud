-- The keys of each encrypted project, one after the other. A project without any is not encrypted.
CREATE TABLE project_keys (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    -- From 1. The highest one encrypts what comes, and the others open what there was.
    generation BIGINT NOT NULL,
    -- The key itself, encrypted with the next one. Empty for the highest.
    sealed_by_next TEXT,
    -- Who was given the key, with the public key of each, encrypted with it. So nobody puts in another. Empty once there is a next.
    holders TEXT,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (project_id, generation)
);

-- The project's key for the public key of the member, until they have taken it.
ALTER TABLE project_members ADD COLUMN sealed_key TEXT;
-- The project's key that the member has taken, encrypted with one that only their private key gives.
ALTER TABLE project_members ADD COLUMN known_key TEXT;
