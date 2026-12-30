CREATE TABLE recalibration (
	id VARCHAR NOT NULL, 
	device_name VARCHAR NOT NULL, 
	status VARCHAR NOT NULL, 
	due_at TIMESTAMP WITHOUT TIME ZONE NOT NULL, 
	interval FLOAT, 
	started_at TIMESTAMP WITHOUT TIME ZONE, 
	ended_at TIMESTAMP WITHOUT TIME ZONE, 
	error VARCHAR, 
	PRIMARY KEY (id)
);
CREATE INDEX ix_recalibration_device_name ON recalibration (device_name);
CREATE INDEX ix_recalibration_due_at ON recalibration (due_at);
CREATE INDEX ix_recalibration_status ON recalibration (status);
ALTER TABLE job ADD COLUMN stage VARCHAR DEFAULT '' NOT NULL;
ALTER TABLE job ADD COLUMN estimated_duration FLOAT;
ALTER TABLE job ADD COLUMN created_at TIMESTAMP WITHOUT TIME ZONE;
ALTER TABLE job ADD COLUMN claimed_at TIMESTAMP WITHOUT TIME ZONE;
ALTER TABLE job ADD COLUMN executed_at TIMESTAMP WITHOUT TIME ZONE;
ALTER TABLE job ADD COLUMN is_booking_excluded BOOLEAN DEFAULT false NOT NULL;
ALTER TABLE job ADD COLUMN results_file VARCHAR;
CREATE INDEX ix_job_created_at ON job (created_at);
CREATE INDEX ix_job_stage ON job (stage);
