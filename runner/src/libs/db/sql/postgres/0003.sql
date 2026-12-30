CREATE TABLE job (
	device_name VARCHAR NOT NULL, 
	job_id VARCHAR NOT NULL, 
	user_id VARCHAR, 
	status VARCHAR NOT NULL, 
	updated_at TIMESTAMP WITHOUT TIME ZONE NOT NULL, 
	data VARCHAR NOT NULL, 
	PRIMARY KEY (device_name, job_id)
);
CREATE INDEX ix_job_status ON job (status);
CREATE INDEX ix_job_updated_at ON job (updated_at);
CREATE INDEX ix_job_user_id ON job (user_id);
