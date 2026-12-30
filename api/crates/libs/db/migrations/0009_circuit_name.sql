-- The name of the first circuit of a job. Empty for a job from before.
ALTER TABLE jobs ADD COLUMN circuit_name TEXT;
