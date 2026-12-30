ALTER TABLE mss_event RENAME TO cloud_event;
DROP INDEX ix_mss_event_device_name;
CREATE INDEX ix_cloud_event_device_name ON cloud_event (device_name);
ALTER TABLE mss_nonce RENAME TO nonce;
DROP INDEX ix_mss_nonce_expires_at;
CREATE INDEX ix_nonce_expires_at ON nonce (expires_at);
