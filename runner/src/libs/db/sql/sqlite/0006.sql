CREATE TABLE device_parameters (
	backend_name VARCHAR NOT NULL, 
	device_info VARCHAR NOT NULL, 
	calibration_info VARCHAR NOT NULL, 
	PRIMARY KEY (backend_name)
);
