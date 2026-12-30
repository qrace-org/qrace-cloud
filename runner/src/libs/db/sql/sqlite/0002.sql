CREATE TABLE _alembic_tmp_user (
	id VARCHAR NOT NULL, 
	name VARCHAR NOT NULL, 
	email VARCHAR NOT NULL, 
	is_admin BOOLEAN NOT NULL, 
	PRIMARY KEY (id)
);
INSERT INTO _alembic_tmp_user (id, name, email, is_admin) SELECT id, name, email, is_admin FROM user;
DROP TABLE user;
ALTER TABLE _alembic_tmp_user RENAME TO user;
CREATE UNIQUE INDEX ix_user_email ON user (email);
CREATE INDEX ix_user_id ON user (id);
