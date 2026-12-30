-- What the cloud tells a user, or everyone.
CREATE TABLE notices (
    id TEXT PRIMARY KEY,
    -- Empty for everyone.
    user_id TEXT REFERENCES users (id) ON DELETE CASCADE,
    -- request, decision, membership, time, account or announcement.
    kind TEXT NOT NULL,
    -- info, warning or critical.
    severity TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    -- The request it tells of.
    request_id TEXT REFERENCES requests (id) ON DELETE CASCADE,
    starts_at BIGINT NOT NULL,
    -- Empty for no end.
    ends_at BIGINT,
    -- Where its mail is: none, waiting, sent or failed.
    mail TEXT NOT NULL,
    mail_attempts BIGINT NOT NULL,
    -- When its mail is to be sent, or tried again.
    mail_due_at BIGINT NOT NULL
);

CREATE INDEX notices_user_id ON notices (user_id, starts_at);
CREATE INDEX notices_request_id ON notices (request_id);
CREATE INDEX notices_mail ON notices (mail, mail_due_at);

CREATE TABLE notice_reads (
    notice_id TEXT NOT NULL REFERENCES notices (id) ON DELETE CASCADE,
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (notice_id, user_id)
);

CREATE INDEX notice_reads_user_id ON notice_reads (user_id);

-- The kinds of notices that a user wants no mail of.
CREATE TABLE mail_refusals (
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    PRIMARY KEY (user_id, kind)
);
