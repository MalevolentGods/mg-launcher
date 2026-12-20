CREATE TABLE transfers(
 operation TEXT NOT NULL REFERENCES operations, digest TEXT NOT NULL, expected INTEGER NOT NULL CHECK(expected>0),
 validator TEXT, data BLOB NOT NULL DEFAULT X'', prefix_digest TEXT, PRIMARY KEY(operation,digest), CHECK(length(data)<=expected)
) STRICT;
CREATE TABLE queue_state(operation TEXT PRIMARY KEY REFERENCES operations, attempt INTEGER NOT NULL DEFAULT 0, speed INTEGER NOT NULL DEFAULT 0, next_try INTEGER) STRICT;
