-- The key of a job of an encrypted project, encrypted with that of the project and with what the token of the job gives. Both are empty
-- texts once the project is deleted, and NULL if it is not encrypted. With a key, circuit_name and result are encrypted.
ALTER TABLE jobs ADD COLUMN sealed_key TEXT;
ALTER TABLE jobs ADD COLUMN token_key TEXT;
-- The fingerprint of the runner that may have the key, encrypted with it.
ALTER TABLE jobs ADD COLUMN sealed_runner TEXT;
-- The public key that it was last encrypted for, which the runner makes anew at each start.
ALTER TABLE jobs ADD COLUMN given_to TEXT;
-- Why it failed or was cancelled, in place of reason if that may quote its circuits.
ALTER TABLE jobs ADD COLUMN sealed_reason TEXT;

-- The fingerprints of the runners that the members have sent jobs to, by device, encrypted with the key. Empty once there is a next one.
ALTER TABLE project_keys ADD COLUMN devices TEXT;
