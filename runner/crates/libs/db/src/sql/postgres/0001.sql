CREATE TABLE "user" (
	id VARCHAR NOT NULL, 
	name VARCHAR NOT NULL, 
	email VARCHAR NOT NULL, 
	is_admin BOOLEAN NOT NULL, 
	password VARCHAR NOT NULL, 
	PRIMARY KEY (id)
);
CREATE UNIQUE INDEX ix_user_email ON "user" (email);
CREATE INDEX ix_user_id ON "user" (id);
CREATE TABLE booking (
	id VARCHAR NOT NULL, 
	user_id VARCHAR, 
	start_utc TIMESTAMP WITHOUT TIME ZONE NOT NULL, 
	end_utc TIMESTAMP WITHOUT TIME ZONE NOT NULL, 
	start_event_id VARCHAR NOT NULL, 
	end_event_id VARCHAR NOT NULL, 
	idle_timer_id VARCHAR NOT NULL, 
	total_duration FLOAT NOT NULL, 
	PRIMARY KEY (id), 
	FOREIGN KEY(user_id) REFERENCES "user" (id) ON DELETE SET NULL
);
CREATE INDEX ix_booking_end_utc ON booking (end_utc);
CREATE INDEX ix_booking_id ON booking (id);
CREATE INDEX ix_booking_start_utc ON booking (start_utc);
CREATE INDEX ix_booking_user_id ON booking (user_id);
