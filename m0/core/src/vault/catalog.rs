use super::*;
use rusqlite::{Connection, OptionalExtension, params};

fn insert_note(db: &Connection, id: &str, meta: &Value, body: &str) -> rusqlite::Result<()> {
    let title = meta["title"].as_str().unwrap_or_default();
    let modified = meta["modifiedAt"].as_str().unwrap_or_default();
    let preview = card_excerpt(&body.chars().take(140).collect::<String>());
    db.prepare_cached("INSERT INTO notes VALUES(?,?,?,?,?)")?
        .execute(params![id, title, preview, modified, day::of(meta, body)])?;
    db.prepare_cached("INSERT INTO notes_fts(rowid,title,body) VALUES(?,?,?)")?
        .execute(params![db.last_insert_rowid(), title, body])?;
    Ok(())
}

fn update_row(
    db: &mut Connection,
    id: &str,
    meta: &Value,
    body: Option<&str>,
) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    tx.execute(
        "DELETE FROM notes_fts WHERE rowid=(SELECT rowid FROM notes WHERE id=?)",
        [id],
    )?;
    tx.execute("DELETE FROM notes WHERE id=?", [id])?;
    if let Some(body) = body {
        tx.execute("DELETE FROM trash_ids WHERE id=?", [id])?;
        insert_note(&tx, id, meta, body)?;
    } else {
        tx.execute("INSERT INTO trash_ids VALUES(?)", [id])?;
    }
    tx.commit()
}

impl Draft {
    pub(super) fn invalidate(&mut self) {
        self.catalog = None;
    }

    pub fn prepare_search(&mut self) -> io::Result<()> {
        self.finish_checks()?;
        if self.catalog.is_none() || !self.root.join(".notey/index.sqlite").try_exists()? {
            self.catalog = Some(self.rebuild()?);
        }
        Ok(())
    }

    // Cache maintenance must never turn an already committed note into a save failure.
    pub(super) fn update_index(&mut self) {
        let id = self.id().to_owned();
        if let Some(db) = &mut self.catalog
            && update_row(db, &id, &self.meta, Some(&self.body)).is_err()
        {
            self.invalidate();
        }
    }

    fn rebuild(&self) -> io::Result<Connection> {
        let path = self.root.join(".notey/index.sqlite");
        let tmp = NamedTempFile::new_in(path.parent().unwrap())?;
        let mut db = Connection::open(tmp.path()).map_err(io::Error::other)?;
        let tx = db.transaction().map_err(io::Error::other)?;
        tx.execute_batch(
            "PRAGMA user_version=1;
            CREATE TABLE trash_ids(id TEXT PRIMARY KEY);
            CREATE TABLE notes(id TEXT PRIMARY KEY,title TEXT,preview TEXT,modified TEXT,day TEXT);
            CREATE VIRTUAL TABLE notes_fts USING fts5(title,body, prefix='2 3');",
        )
        .map_err(io::Error::other)?;
        self.visit_metadata(|id, meta| {
            if meta["deletedAt"].is_null() {
                let body = fs::read_to_string(self.root.join(format!("notes/{id}.md")))?;
                insert_note(&tx, &id, &meta, &body).map_err(io::Error::other)?;
            } else {
                tx.execute("INSERT INTO trash_ids VALUES(?)", [id])
                    .map_err(io::Error::other)?;
            }
            Ok(())
        })?;
        tx.commit().map_err(io::Error::other)?;
        drop(db);
        tmp.persist(&path)?;
        Connection::open(path).map_err(io::Error::other)
    }

    pub fn cards(&mut self) -> io::Result<Vec<Entry>> {
        if self.prepare_search().is_err() {
            self.finish_checks()?;
            return self.list();
        }
        let db = self.catalog.as_ref().unwrap();
        let mut stmt = db
            .prepare(
                "SELECT id,title,preview,modified,ifnull(day,?) FROM notes ORDER BY modified DESC,id DESC",
            )
            .map_err(io::Error::other)?;
        let rows = stmt
            .query_map([day::today().to_string()], |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    excerpt: r.get(2)?,
                    modified: r.get(3)?,
                    date: r.get(4)?,
                })
            })
            .map_err(io::Error::other)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)
    }
    pub fn trash_count(&mut self) -> io::Result<u64> {
        if self.prepare_search().is_err() {
            self.finish_checks()?;
            return Ok(self.trash()?.len() as u64);
        }
        self.catalog
            .as_ref()
            .unwrap()
            .query_row("SELECT count(*) FROM trash_ids", [], |r| r.get(0))
            .map_err(io::Error::other)
    }

    pub fn search(&mut self, query: &str) -> io::Result<Vec<Entry>> {
        let terms = query
            .split_whitespace()
            .filter(|s| s.chars().any(char::is_alphanumeric))
            .map(|s| format!("\"{}\"*", s.replace('"', "\"\"")))
            .collect::<Vec<_>>();
        if terms.is_empty() {
            return if query.trim().is_empty() {
                self.cards()
            } else {
                Ok(vec![])
            };
        }
        self.prepare_search()?;
        let today = day::today();
        // Diaries are full of these words, so they only mean the day.
        let day_only = ["today", "yesterday"].contains(&query.trim().to_lowercase().as_str());
        let words = if day_only {
            "\"\"".into()
        } else {
            terms.join(" AND ")
        };
        let db = self.catalog.as_ref().unwrap();
        let mut stmt = db
            .prepare(
                "SELECT id,title,preview,modified,ifnull(day,?1) AS day FROM notes
            WHERE rowid IN (SELECT rowid FROM notes_fts WHERE notes_fts MATCH ?2) OR ifnull(day,?1) LIKE ?3
            ORDER BY modified DESC,id DESC",
            )
            .map_err(io::Error::other)?;
        let rows = stmt
            .query_map(
                params![today.to_string(), words, day::pattern(query, today)],
                |row| {
                    Ok(Entry {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        excerpt: row.get(2)?,
                        modified: row.get(3)?,
                        date: row.get(4)?,
                    })
                },
            )
            .map_err(io::Error::other)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)
    }

    pub fn trash(&self) -> io::Result<Vec<Entry>> {
        self.entries(true)
    }

    pub fn set_trashed(&mut self, raw: &str, deleted: bool) -> io::Result<()> {
        self.finish_checks()?;
        let id = Uuid::parse_str(raw).map_err(io::Error::other)?.to_string();
        let path = self.root.join(format!("meta/{id}.json"));
        let mut meta = read_json(&path)?;
        if meta["id"] != id || meta["syncMode"] != "local" {
            return Err(io::Error::other("Invalid local note"));
        }
        if meta["deletedAt"].is_null() != deleted {
            return Ok(());
        }
        // Move the selection first so a crash cannot leave draft-id pointing at Trash.
        if self.id() == id {
            let next = match &self.catalog {
                Some(db) => db
                    .query_row(
                        "SELECT id FROM notes WHERE id != ? ORDER BY modified DESC,id DESC LIMIT 1",
                        [&id],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(io::Error::other)?,
                None => self.list()?.into_iter().find(|e| e.id != id).map(|e| e.id),
            };
            self.switch(next.as_deref())?;
        }
        meta["deletedAt"] = if deleted {
            stamp(SystemTime::now()).into()
        } else {
            Value::Null
        };
        replace(&path, &serde_json::to_vec_pretty(&meta)?)?;
        if let Some(db) = &mut self.catalog {
            let body = (!deleted)
                .then(|| fs::read_to_string(self.root.join(format!("notes/{id}.md"))))
                .transpose();
            if body
                .and_then(|text| {
                    update_row(db, &id, &meta, text.as_deref()).map_err(io::Error::other)
                })
                .is_err()
            {
                self.invalidate();
            }
        }
        Ok(())
    }
}
