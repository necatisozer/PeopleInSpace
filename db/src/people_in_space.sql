-- Same schema as the SQLDelight file it replaces (PeopleInSpace.sq).
CREATE TABLE IF NOT EXISTS People(
  name TEXT NOT NULL PRIMARY KEY,
  craft TEXT NOT NULL,
  personImageUrl TEXT,
  personBio TEXT,
  nationality TEXT NOT NULL DEFAULT ''
);
