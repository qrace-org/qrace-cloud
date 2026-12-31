CREATE TABLE recalibration_result (
	recalibration_id VARCHAR NOT NULL, 
	node INTEGER NOT NULL, 
	results VARCHAR NOT NULL, 
	PRIMARY KEY (recalibration_id, node)
)