CREATE TABLE operations(
 id TEXT PRIMARY KEY, request TEXT UNIQUE NOT NULL, quote TEXT UNIQUE NOT NULL, product TEXT NOT NULL,
 action TEXT NOT NULL CHECK(action IN ('install','components','update','repair','restore','uninstall','verify')),
 origin TEXT NOT NULL CHECK(origin IN ('manual','automatic')), source TEXT, target TEXT,
 selection TEXT NOT NULL CHECK(json_valid(selection)), policy_revision INTEGER NOT NULL CHECK(policy_revision>=0),
 sequence INTEGER NOT NULL CHECK(sequence>=0), position INTEGER NOT NULL CHECK(position>=0),
 phase TEXT NOT NULL CHECK(phase IN ('queued','downloading','paused','verifying','staging','waiting','prepared','replacing','checking','committed','complete','recovering','failed','cancelled')),
 error TEXT, guidance TEXT, retry_of TEXT REFERENCES operations
) STRICT;
CREATE UNIQUE INDEX one_operation ON operations(product) WHERE phase NOT IN ('complete','failed','cancelled');
