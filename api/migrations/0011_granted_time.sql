-- The time that a request was granted with, in microseconds, which may be another than was asked for.
ALTER TABLE requests ADD COLUMN granted_us BIGINT;
UPDATE requests SET granted_us = qpu_us WHERE status = 'granted';
