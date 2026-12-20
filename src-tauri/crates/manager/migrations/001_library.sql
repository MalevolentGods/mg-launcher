CREATE TABLE roots(
 id TEXT PRIMARY KEY, scope TEXT NOT NULL CHECK(scope IN ('user','system')),
 base TEXT UNIQUE NOT NULL, volume TEXT NOT NULL, file_id TEXT NOT NULL,
 class TEXT NOT NULL CHECK(class IN ('portable','vst3','content','private')), owner TEXT NOT NULL,
 CHECK(scope='user' OR class='vst3')
) STRICT;
CREATE TABLE library(
 id INTEGER PRIMARY KEY CHECK(id=1), default_root TEXT REFERENCES roots,
 snapshot BLOB, etag TEXT, highest_sequence INTEGER NOT NULL DEFAULT 0 CHECK(highest_sequence>=0),
 root_digest TEXT, latest_root BLOB, status TEXT NOT NULL DEFAULT 'unchecked'
 CHECK(status IN ('unchecked','refreshing','verified','offline','throttled','invalid')),
 last_success INTEGER, next_due INTEGER, revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
 CHECK((highest_sequence=0 AND root_digest IS NULL AND latest_root IS NULL) OR
 (highest_sequence>0 AND length(root_digest)=64 AND root_digest IS NOT NULL AND latest_root IS NOT NULL)),
 CHECK(snapshot IS NOT NULL OR (etag IS NULL AND last_success IS NULL))
) STRICT;
INSERT INTO library(id) VALUES(1);
CREATE TRIGGER prevent_replay BEFORE UPDATE ON library
 WHEN new.highest_sequence<old.highest_sequence OR
 (new.highest_sequence=old.highest_sequence AND new.root_digest IS NOT old.root_digest)
 BEGIN SELECT RAISE(ABORT,'catalog regression'); END;
CREATE TABLE history_pages(ordinal INTEGER PRIMARY KEY, bytes BLOB NOT NULL) STRICT;
CREATE TABLE withdrawal_roots(digest TEXT PRIMARY KEY, signed BLOB NOT NULL) STRICT;
CREATE TABLE release_history(product TEXT NOT NULL, version TEXT NOT NULL,
 release INTEGER UNIQUE NOT NULL, digest TEXT NOT NULL, PRIMARY KEY(product,version)) STRICT;
