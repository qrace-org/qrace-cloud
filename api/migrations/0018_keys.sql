-- The pair of keys of each user who has set a passphrase, which opens what is encrypted for them.
CREATE TABLE user_keys (
    user_id TEXT PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    public_key TEXT NOT NULL,
    -- What is mixed into the passphrase.
    salt TEXT NOT NULL,
    -- The private key, encrypted with the passphrase, and again with the recovery code. Neither of these is kept.
    sealed_by_passphrase TEXT NOT NULL,
    sealed_by_recovery_code TEXT NOT NULL,
    -- When the passphrase was last chosen.
    set_at BIGINT NOT NULL
);

-- The private key of its user, encrypted with what the browser shows. Empty until the passphrase was given in it.
ALTER TABLE sessions ADD COLUMN sealed_key TEXT;

-- The pair of a token that is for a project, the private one encrypted with the secret of the token.
ALTER TABLE tokens ADD COLUMN public_key TEXT;
ALTER TABLE tokens ADD COLUMN sealed_key TEXT;
