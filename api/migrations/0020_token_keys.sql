-- The key of its encrypted project for the public key of the token, until the token has taken it, and then as the token knows it. As
-- project_members has them.
ALTER TABLE tokens ADD COLUMN given_key TEXT;
ALTER TABLE tokens ADD COLUMN known_key TEXT;
