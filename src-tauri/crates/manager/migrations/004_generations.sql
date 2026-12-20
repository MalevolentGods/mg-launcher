CREATE TABLE generations(
 id TEXT PRIMARY KEY, product TEXT NOT NULL, name TEXT NOT NULL, category TEXT NOT NULL, version TEXT NOT NULL,
 signed_evidence BLOB NOT NULL, selected TEXT NOT NULL CHECK(json_type(selected)='array'),
 closure TEXT NOT NULL CHECK(json_type(closure)='array'), UNIQUE(id,product,version)
) STRICT;
CREATE TABLE components(
 generation TEXT NOT NULL REFERENCES generations ON DELETE CASCADE, component TEXT NOT NULL,
 root TEXT NOT NULL REFERENCES roots, destination TEXT NOT NULL, entry TEXT,
 build_digest TEXT NOT NULL CHECK(length(build_digest)=64), inventory BLOB NOT NULL, tree_digest TEXT NOT NULL,
 PRIMARY KEY(generation,component), UNIQUE(generation,component,root)
) STRICT;
CREATE TRIGGER immutable_generation BEFORE UPDATE ON generations
 BEGIN SELECT RAISE(ABORT,'immutable generation'); END;
CREATE TRIGGER immutable_component BEFORE UPDATE ON components
 BEGIN SELECT RAISE(ABORT,'immutable component'); END;
