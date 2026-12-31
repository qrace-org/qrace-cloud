-- An address that signs a browser in once, on the cloud's own machine. Only the hash of its secret is kept.
CREATE TABLE sign_ins (
    hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    expires_at BIGINT NOT NULL
);
