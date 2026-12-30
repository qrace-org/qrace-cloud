CREATE TABLE mss_nonce (
	device_name VARCHAR NOT NULL, 
	nonce VARCHAR NOT NULL, 
	expires_at TIMESTAMP WITHOUT TIME ZONE NOT NULL, 
	PRIMARY KEY (device_name, nonce)
);
CREATE INDEX ix_mss_nonce_expires_at ON mss_nonce (expires_at);
