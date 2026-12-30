-- Who did what, for an administrator to look up. A row is never changed.
CREATE TABLE audit (
    id TEXT PRIMARY KEY,
    happened_at BIGINT NOT NULL,
    -- The user, the backend, or `cloud` for what it does by itself.
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    -- What it was done to.
    subject TEXT NOT NULL,
    detail TEXT
);

CREATE INDEX audit_happened_at ON audit (happened_at);
