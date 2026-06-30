use anyhow::Result;
use rusqlite::{params, Connection};
use std::path::Path;

/// One image row as stored in the database.
#[derive(Clone, Debug)]
pub struct ImageRecord {
    pub id: i64,
    pub path: String,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub mtime: i64,
    pub hash: String,
}

/// A freshly hashed image to be inserted or updated.
pub struct NewImage {
    pub path: String,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub mtime: i64,
    pub hash: String,
}

pub struct Db {
    pub conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS images (
                id         INTEGER PRIMARY KEY,
                path       TEXT    NOT NULL UNIQUE,
                file_size  INTEGER NOT NULL,
                width      INTEGER NOT NULL,
                height     INTEGER NOT NULL,
                mtime      INTEGER NOT NULL,
                hash       TEXT    NOT NULL,
                created_at TEXT    NOT NULL DEFAULT (datetime('now'))
             );
             CREATE INDEX IF NOT EXISTS idx_images_hash ON images(hash);
             CREATE TABLE IF NOT EXISTS duplicate_groups (
                group_id  INTEGER NOT NULL,
                image_id  INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
                is_keeper INTEGER NOT NULL,
                PRIMARY KEY (group_id, image_id)
             );",
        )?;
        Ok(Db { conn })
    }

    /// Insert or update an image keyed by its path.
    pub fn upsert(&self, rec: &NewImage) -> Result<()> {
        self.conn.execute(
            "INSERT INTO images (path, file_size, width, height, mtime, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(path) DO UPDATE SET
                file_size = excluded.file_size,
                width     = excluded.width,
                height    = excluded.height,
                mtime     = excluded.mtime,
                hash      = excluded.hash",
            params![
                rec.path,
                rec.file_size as i64,
                rec.width as i64,
                rec.height as i64,
                rec.mtime,
                rec.hash,
            ],
        )?;
        Ok(())
    }

    /// Move a record to a new path (after the file is relocated on disk).
    pub fn update_path(&self, id: i64, new_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE images SET path = ?1 WHERE id = ?2",
            params![new_path, id],
        )?;
        Ok(())
    }

    /// All image rows currently in the database.
    pub fn all(&self) -> Result<Vec<ImageRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, file_size, width, height, mtime, hash FROM images",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ImageRecord {
                id: row.get(0)?,
                path: row.get(1)?,
                file_size: row.get::<_, i64>(2)? as u64,
                width: row.get::<_, i64>(3)? as u32,
                height: row.get::<_, i64>(4)? as u32,
                mtime: row.get(5)?,
                hash: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Replace the recorded duplicate groups with the supplied ones.
    /// Each entry is (image_id, is_keeper) grouped per Vec.
    pub fn record_groups(&mut self, groups: &[Vec<(i64, bool)>]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM duplicate_groups", [])?;
        for (gi, group) in groups.iter().enumerate() {
            for (image_id, is_keeper) in group {
                tx.execute(
                    "INSERT INTO duplicate_groups (group_id, image_id, is_keeper)
                     VALUES (?1, ?2, ?3)",
                    params![gi as i64, image_id, *is_keeper as i64],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
