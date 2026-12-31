-- What the runner said as it last opened its link. Empty if it never did, or said none.
ALTER TABLE devices ADD COLUMN runner_version TEXT;
