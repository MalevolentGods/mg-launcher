CREATE TABLE steps(
 operation TEXT NOT NULL REFERENCES operations, ordinal INTEGER NOT NULL CHECK(ordinal>=0),
 root TEXT NOT NULL REFERENCES roots, old_path TEXT, new_path TEXT, recovery TEXT NOT NULL,
 old_inventory BLOB, new_inventory BLOB, intent TEXT NOT NULL CHECK(intent IN ('place','remove','replace')),
 completed INTEGER NOT NULL DEFAULT 0 CHECK(completed IN (0,1)),
 verified INTEGER NOT NULL DEFAULT 0 CHECK(verified IN (0,1) AND verified<=completed),
 CHECK(old_path IS NOT NULL OR new_path IS NOT NULL),
 PRIMARY KEY(operation,ordinal)
) STRICT;
