CREATE TABLE mss_event (
	sequence SERIAL NOT NULL, 
	id VARCHAR NOT NULL, 
	device_name VARCHAR NOT NULL, 
	name VARCHAR NOT NULL, 
	data VARCHAR NOT NULL, 
	claimed_at TIMESTAMP WITHOUT TIME ZONE, 
	PRIMARY KEY (sequence), 
	UNIQUE (id)
);
CREATE INDEX ix_mss_event_device_name ON mss_event (device_name);
