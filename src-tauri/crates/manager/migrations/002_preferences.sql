-- One database per OS user.
CREATE TABLE preferences(
 product TEXT PRIMARY KEY, favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN (0,1)),
 automatic INTEGER NOT NULL DEFAULT 0 CHECK(automatic IN (0,1)),
 pin TEXT, declined TEXT, revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0)
) STRICT;
