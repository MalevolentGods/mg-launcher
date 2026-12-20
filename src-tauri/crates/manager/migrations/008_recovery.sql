-- Immutable, authenticated generation metadata is stored in generations.
CREATE TABLE backups(product TEXT PRIMARY KEY, generation TEXT UNIQUE NOT NULL REFERENCES generations) STRICT;
-- Small isolated archives only. The application caps these before insertion.
CREATE TABLE recovery_archives(generation TEXT NOT NULL, component TEXT NOT NULL, bytes BLOB NOT NULL,
 PRIMARY KEY(generation,component), FOREIGN KEY(generation,component) REFERENCES components ON DELETE CASCADE) STRICT;
CREATE TABLE approval_waits(product TEXT PRIMARY KEY, release TEXT NOT NULL, reason TEXT NOT NULL, token TEXT UNIQUE NOT NULL) STRICT;
CREATE TABLE refresh_policy(id INTEGER PRIMARY KEY CHECK(id=1), retry_at INTEGER) STRICT;
INSERT INTO refresh_policy VALUES(1,NULL);
