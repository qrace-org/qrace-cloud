CREATE TABLE _alembic_tmp_booking (
	id VARCHAR NOT NULL, 
	user_id VARCHAR, 
	start_utc DATETIME NOT NULL, 
	end_utc DATETIME NOT NULL, 
	total_duration FLOAT NOT NULL, 
	device_name VARCHAR NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(user_id) REFERENCES user (id) ON DELETE SET NULL
);
INSERT INTO _alembic_tmp_booking (id, user_id, start_utc, end_utc, total_duration, device_name) SELECT id, user_id, start_utc, end_utc, total_duration, device_name FROM booking;
DROP TABLE booking;
ALTER TABLE _alembic_tmp_booking RENAME TO booking;
CREATE INDEX ix_booking_end_utc ON booking (end_utc);
CREATE INDEX ix_booking_id ON booking (id);
CREATE INDEX ix_booking_start_utc ON booking (start_utc);
CREATE INDEX ix_booking_user_id ON booking (user_id);
CREATE INDEX ix_booking_device_name ON booking (device_name);
