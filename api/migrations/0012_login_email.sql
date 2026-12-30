-- The email that this login last gave the user, in lower case. The user may have another one by now, from another login.
ALTER TABLE logins ADD COLUMN email TEXT NOT NULL DEFAULT '';
UPDATE logins SET email = (SELECT users.email FROM users WHERE users.id = logins.user_id);
