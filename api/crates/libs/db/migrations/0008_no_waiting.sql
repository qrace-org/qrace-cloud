-- Jobs do not wait here for their device any more. One whose device does not have it is kept: awaited, kept, sent or delivered.
UPDATE jobs SET status = 'failed', reason = 'the device was not available' WHERE delivery = 'waiting' AND status = 'pending';
UPDATE jobs SET delivery = 'kept' WHERE delivery = 'waiting';
