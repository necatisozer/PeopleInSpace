//! Rust replacement of the KMP `db` module: the `People` table, its queries
//! (`insertItem`, `selectAll`, `deleteAll` in `PeopleInSpace.sq`) and the database file name.

use rusqlite::{params, Connection};

/// Errors from the database, so callers need not depend on rusqlite.
pub use rusqlite::Error;

/// File name of the on-device people cache, unchanged from the KMP build so an existing
/// install keeps its file. See `DatabaseName.kt` in the KMP history for why it has a `-v3`.
pub const DATABASE_NAME: &str = "peopleinspace-v3.db";
/// The pre-rename file, deleted on Android.
pub const LEGACY_DATABASE_NAME: &str = "peopleinspace.db";
/// Opens an in-memory database instead of a file (tests, and the web build, which kept the
/// people list in memory with SQLDelight's web worker driver too).
pub const IN_MEMORY: &str = ":memory:";

const SCHEMA: &str = include_str!("people_in_space.sql");

/// One row of `People`. The `common` crate maps it to its `Assignment` model.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonRow {
    pub name: String,
    pub craft: String,
    pub person_image_url: Option<String>,
    pub person_bio: Option<String>,
    pub nationality: String,
}

pub struct PeopleInSpaceDatabase {
    conn: Connection,
}

impl PeopleInSpaceDatabase {
    pub fn open(path: &str) -> rusqlite::Result<Self> {
        let conn = if path == IN_MEMORY { Connection::open_in_memory()? } else { Connection::open(path)? };
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    /// `selectAll`
    pub fn select_all(&self) -> rusqlite::Result<Vec<PersonRow>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT name, craft, personImageUrl, personBio, nationality FROM People")?;
        let rows = stmt.query_map([], |row| {
            Ok(PersonRow {
                name: row.get(0)?,
                craft: row.get(1)?,
                person_image_url: row.get(2)?,
                person_bio: row.get(3)?,
                nationality: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    /// `deleteAll` followed by `insertItem` for each row, in one transaction.
    pub fn replace_all(&mut self, people: &[PersonRow]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM People", [])?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT OR REPLACE INTO People(name, craft, personImageUrl, personBio, nationality) VALUES(?,?,?,?,?)",
            )?;
            for p in people {
                insert.execute(params![p.name, p.craft, p.person_image_url, p.person_bio, p.nationality])?;
            }
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str) -> PersonRow {
        PersonRow {
            name: name.into(),
            craft: "ISS".into(),
            person_image_url: None,
            person_bio: Some("bio".into()),
            nationality: String::new(),
        }
    }

    #[test]
    fn replace_all_swaps_the_whole_table() {
        let mut db = PeopleInSpaceDatabase::open(IN_MEMORY).unwrap();
        db.replace_all(&[row("a"), row("b")]).unwrap();
        db.replace_all(&[row("c")]).unwrap();
        assert_eq!(db.select_all().unwrap(), vec![row("c")]);
    }

    #[test]
    fn rows_survive_reopening_the_file() {
        let dir = std::env::temp_dir().join(format!("pis-db-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(DATABASE_NAME);
        let path = path.to_str().unwrap();
        PeopleInSpaceDatabase::open(path).unwrap().replace_all(&[row("a")]).unwrap();
        assert_eq!(PeopleInSpaceDatabase::open(path).unwrap().select_all().unwrap(), vec![row("a")]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
