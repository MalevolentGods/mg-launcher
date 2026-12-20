CREATE TABLE owned(
 generation TEXT NOT NULL, component TEXT NOT NULL, root TEXT NOT NULL, relative TEXT NOT NULL,
 normalized TEXT NOT NULL, kind TEXT NOT NULL CHECK(kind IN ('file','directory','symlink')),
 bytes INTEGER NOT NULL CHECK(bytes>=0), digest TEXT, mode INTEGER NOT NULL, link TEXT,
 CHECK((kind='file' AND digest IS NOT NULL AND length(digest)=64 AND link IS NULL) OR
 (kind='directory' AND digest IS NULL AND link IS NULL) OR (kind='symlink' AND digest IS NULL AND link IS NOT NULL)),
 PRIMARY KEY(generation,root,normalized),
 FOREIGN KEY(generation,component,root) REFERENCES components(generation,component,root) ON DELETE CASCADE
) STRICT;
CREATE TABLE active_ownership(
 root TEXT NOT NULL, normalized TEXT NOT NULL, generation TEXT NOT NULL REFERENCES installations(generation) ON DELETE CASCADE,
 PRIMARY KEY(root,normalized),
 FOREIGN KEY(generation,root,normalized) REFERENCES owned(generation,root,normalized)
) STRICT;
