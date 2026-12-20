CREATE TABLE prior_attempts(
 operation TEXT NOT NULL REFERENCES operations,
 attempt INTEGER NOT NULL CHECK(attempt>=0),
 phase TEXT NOT NULL CHECK(phase IN ('paused','waiting','failed')),
 error TEXT, received INTEGER NOT NULL CHECK(received>=0),
 reversed_steps INTEGER NOT NULL CHECK(reversed_steps>=0),
 PRIMARY KEY(operation,attempt)
) STRICT;
