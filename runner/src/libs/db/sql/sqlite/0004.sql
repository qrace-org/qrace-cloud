CREATE TABLE recalibration (
	id VARCHAR NOT NULL, 
	device_name VARCHAR NOT NULL, 
	status VARCHAR NOT NULL, 
	due_at DATETIME NOT NULL, 
	interval FLOAT, 
	started_at DATETIME, 
	ended_at DATETIME, 
	error VARCHAR, 
	PRIMARY KEY (id)
);
CREATE INDEX ix_recalibration_device_name ON recalibration (device_name);
CREATE INDEX ix_recalibration_due_at ON recalibration (due_at);
CREATE INDEX ix_recalibration_status ON recalibration (status);
CREATE TABLE _alembic_tmp_job (
	device_name VARCHAR NOT NULL, 
	job_id VARCHAR NOT NULL, 
	user_id VARCHAR, 
	status VARCHAR NOT NULL, 
	updated_at DATETIME NOT NULL, 
	data VARCHAR NOT NULL, 
	stage VARCHAR DEFAULT '' NOT NULL, 
	estimated_duration FLOAT, 
	created_at DATETIME, 
	claimed_at DATETIME, 
	executed_at DATETIME, 
	is_booking_excluded BOOLEAN DEFAULT 0 NOT NULL, 
	results_file VARCHAR, 
	PRIMARY KEY (device_name, job_id)
);
INSERT INTO _alembic_tmp_job (device_name, job_id, user_id, status, updated_at, data) SELECT device_name, job_id, user_id, status, updated_at, data FROM job;
DROP TABLE job;
ALTER TABLE _alembic_tmp_job RENAME TO job;
CREATE INDEX ix_job_status ON job (status);
CREATE INDEX ix_job_updated_at ON job (updated_at);
CREATE INDEX ix_job_user_id ON job (user_id);
CREATE INDEX ix_job_created_at ON job (created_at);
CREATE INDEX ix_job_stage ON job (stage);
