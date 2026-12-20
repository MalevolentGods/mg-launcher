CREATE TABLE installations(
 product TEXT PRIMARY KEY, generation TEXT UNIQUE NOT NULL, version TEXT NOT NULL,
 health TEXT NOT NULL CHECK(health IN ('ready','damaged','unavailable','recovering')),
 revision INTEGER NOT NULL CHECK(revision>0),
 FOREIGN KEY(generation,product,version) REFERENCES generations(id,product,version)
) STRICT;
