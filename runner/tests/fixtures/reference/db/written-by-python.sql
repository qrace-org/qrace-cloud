BEGIN TRANSACTION;
CREATE TABLE alembic_version (
	version_num VARCHAR(32) NOT NULL, 
	CONSTRAINT alembic_version_pkc PRIMARY KEY (version_num)
);
INSERT INTO "alembic_version" VALUES('0011');
CREATE TABLE "booking" (
	id VARCHAR NOT NULL, 
	user_id VARCHAR, 
	start_utc DATETIME NOT NULL, 
	end_utc DATETIME NOT NULL, 
	total_duration FLOAT NOT NULL, 
	device_name VARCHAR NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(user_id) REFERENCES user (id) ON DELETE SET NULL
);
INSERT INTO "booking" VALUES('b1','u1','2030-01-02 03:04:05.123000','2030-01-02 04:04:05.123000',3600.0,'alpha');
CREATE TABLE device_parameters (
	backend_name VARCHAR NOT NULL, 
	device_info VARCHAR NOT NULL, 
	calibration_info VARCHAR NOT NULL, 
	PRIMARY KEY (backend_name)
);
CREATE TABLE "job" (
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
	results_file VARCHAR, experiment_folder VARCHAR, 
	PRIMARY KEY (device_name, job_id)
);
INSERT INTO "job" VALUES('alpha','j1','u1','pending','2030-01-02 03:04:05.123000','{}','EXEC_Q',NULL,'2030-01-02 03:04:05.123000',NULL,NULL,0,NULL,NULL);
CREATE TABLE mss_event (
	sequence INTEGER NOT NULL, 
	id VARCHAR NOT NULL, 
	device_name VARCHAR NOT NULL, 
	name VARCHAR NOT NULL, 
	data VARCHAR NOT NULL, 
	claimed_at DATETIME, 
	PRIMARY KEY (sequence), 
	UNIQUE (id)
);
CREATE TABLE mss_nonce (
	device_name VARCHAR NOT NULL, 
	nonce VARCHAR NOT NULL, 
	expires_at DATETIME NOT NULL, 
	PRIMARY KEY (device_name, nonce)
);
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
CREATE TABLE switched_off_device (
	device_name VARCHAR NOT NULL, 
	PRIMARY KEY (device_name)
);
CREATE TABLE "user" (
	id VARCHAR NOT NULL, 
	name VARCHAR NOT NULL, 
	email VARCHAR NOT NULL, 
	is_admin BOOLEAN NOT NULL, 
	PRIMARY KEY (id)
);
INSERT INTO "user" VALUES('u1','Ada','ada@example.com',0);
CREATE INDEX ix_user_id ON user (id);
CREATE UNIQUE INDEX ix_user_email ON user (email);
CREATE INDEX ix_recalibration_device_name ON recalibration (device_name);
CREATE INDEX ix_recalibration_due_at ON recalibration (due_at);
CREATE INDEX ix_recalibration_status ON recalibration (status);
CREATE INDEX ix_job_user_id ON job (user_id);
CREATE INDEX ix_job_status ON job (status);
CREATE INDEX ix_job_updated_at ON job (updated_at);
CREATE INDEX ix_job_created_at ON job (created_at);
CREATE INDEX ix_job_stage ON job (stage);
CREATE INDEX ix_mss_nonce_expires_at ON mss_nonce (expires_at);
CREATE INDEX ix_mss_event_device_name ON mss_event (device_name);
CREATE INDEX ix_booking_id ON booking (id);
CREATE INDEX ix_booking_start_utc ON booking (start_utc);
CREATE INDEX ix_booking_end_utc ON booking (end_utc);
CREATE INDEX ix_booking_user_id ON booking (user_id);
CREATE INDEX ix_booking_device_name ON booking (device_name);
COMMIT;
