-- The real device, if the job ran on its digital twin. The device may be gone before the job.
ALTER TABLE jobs ADD COLUMN twin_of TEXT;
