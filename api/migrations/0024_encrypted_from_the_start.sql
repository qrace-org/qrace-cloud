-- Whether a project that has no key yet gets one before anything is stored in it, once its owner opens it. Nobody else can make it.
ALTER TABLE projects ADD COLUMN is_encryption_awaited BIGINT NOT NULL DEFAULT 0;
-- Whether the project that somebody asks for is to be like that.
ALTER TABLE requests ADD COLUMN is_encrypted BIGINT NOT NULL DEFAULT 0;
