-- Payload names are random, local identifiers. A committed generation retains
-- the same immutable file when its queue row goes away.
CREATE TABLE payloads(token TEXT PRIMARY KEY CHECK(length(token)=36)) STRICT;
CREATE TABLE saved_archives(
 generation TEXT NOT NULL, component TEXT NOT NULL, token TEXT NOT NULL REFERENCES payloads,
 PRIMARY KEY(generation,component),
 FOREIGN KEY(generation,component) REFERENCES components ON DELETE CASCADE
) STRICT;
-- Legacy BLOB checkpoints have no per-part cursor. Retain the operation and
-- approval, announce the restart, and fetch again only on explicit resume.
UPDATE operations SET guidance='Storage upgraded. Resume to restart this transfer.'
 WHERE id IN (SELECT operation FROM transfers WHERE length(data)>0);
CREATE TABLE streams(
 operation TEXT NOT NULL REFERENCES operations, digest TEXT NOT NULL, expected INTEGER NOT NULL CHECK(expected>0),
 validator TEXT, prefix_digest TEXT, token TEXT UNIQUE REFERENCES payloads,
 received INTEGER NOT NULL DEFAULT 0 CHECK(received BETWEEN 0 AND expected),
 PRIMARY KEY(operation,digest)
) STRICT;
INSERT INTO streams(operation,digest,expected) SELECT operation,digest,expected FROM transfers;
DROP TABLE transfers;
ALTER TABLE streams RENAME TO transfers;
ALTER TABLE queue_state ADD COLUMN total INTEGER NOT NULL DEFAULT 0;
UPDATE queue_state SET total=coalesce((SELECT sum(expected) FROM transfers WHERE operation=queue_state.operation),0);
