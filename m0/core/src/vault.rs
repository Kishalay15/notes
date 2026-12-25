//! A vault owns one write lock and an active local note.
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::NamedTempFile;
use uuid::Uuid;

fn stamp(time: SystemTime) -> String {
    DateTime::<Utc>::from(time).to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn hash(text: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(text.as_bytes()))
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap();
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

fn read_json(path: &Path) -> io::Result<Value> {
    let data: Value = serde_json::from_slice(&fs::read(path)?)?;
    if data["schemaVersion"] != 1 {
        return Err(io::Error::other("Unsupported file version"));
    }
    Ok(data)
}

#[derive(Debug)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub modified: String,
    /// The day the note belongs to, as `YYYY-MM-DD`.
    pub date: String,
}

pub struct Draft {
    root: PathBuf,
    _lock: File,
    problems: Vec<String>,
    deferred: bool,
    catalog: Option<rusqlite::Connection>,
    body_path: PathBuf,
    meta_path: PathBuf,
    meta: Value,
    pub body: String,
}

impl Draft {
    pub fn open(root: &Path, device: &str) -> io::Result<Self> {
        Self::start(root, device, false)
    }
    pub fn open_editor(root: &Path, device: &str) -> io::Result<Self> {
        Self::start(root, device, true)
    }

    pub fn finish_checks(&mut self) -> io::Result<()> {
        if self.deferred {
            self.problems.extend(recovery::recover(&self.root)?);
            self.expire_trash(SystemTime::now())?;
            self.deferred = false;
        }
        Ok(())
    }

    fn start(root: &Path, device: &str, quick: bool) -> io::Result<Self> {
        for name in ["notes", "meta", "attachments", "quarantine", ".notey/logs"] {
            fs::create_dir_all(root.join(name))?;
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join(".notey/draft.lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        let now = stamp(SystemTime::now());
        let config = root.join("vault.json");
        if config.try_exists()? {
            read_json(&config)?;
        } else {
            replace(
                &config,
                &serde_json::to_vec_pretty(&json!({
                    "schemaVersion":1, "vaultId":Uuid::now_v7().to_string(),
                    "createdAt":now, "deviceId":Uuid::now_v7().to_string(), "deviceName":device
                }))?,
            )?;
        }
        let mut problems = vec![];
        if let Err(e) = transfer::finish_import(root) {
            use io::ErrorKind::{InvalidData, Other, UnexpectedEof};
            // A full disk can finish next time. A damaged or clashing record never will.
            if matches!(e.kind(), Other | InvalidData | UnexpectedEof) {
                let pending = root.join(".notey/import.pending");
                recovery::archive(root, &pending, "Unfinished import. Original preserved.")?;
            }
            problems.push(format!("An import could not be finished: {e}"));
        }
        // Only fast-open a known regular file pair. Damage takes the full recovery path.
        if quick
            && let Ok(raw) = fs::read_to_string(root.join(".notey/draft-id"))
            && let Ok(id) = Uuid::parse_str(&raw)
            && id.to_string() == raw
            && let Ok(attr) = root.join(format!("notes/{id}.md")).symlink_metadata()
            && attr.is_file()
            && let Ok(meta) = root.join(format!("meta/{id}.json")).symlink_metadata()
            && meta.is_file()
            && let Ok(v) = read_json(&root.join(format!("meta/{id}.json")))
            && v["title"].is_string()
            && let Ok(mut d) = Self::load(root, lock.try_clone()?, &raw)
        {
            d.deferred = true;
            d.problems = problems;
            return Ok(d);
        }
        problems.extend(recovery::recover(root)?);
        let id = recovery::choose(root)?;
        let mut draft = Self::load(root, lock, &id)?;
        draft.problems = problems;
        draft.expire_trash(SystemTime::now())?;
        Ok(draft)
    }

    fn load(root: &Path, lock: File, id: &str) -> io::Result<Self> {
        let body_path = root.join(format!("notes/{id}.md"));
        let meta_path = root.join(format!("meta/{id}.json"));
        let existing = meta_path.try_exists()?;
        let body = if existing || body_path.try_exists()? {
            fs::read_to_string(&body_path)?
        } else {
            replace(&body_path, b"")?;
            String::new()
        };
        let mut meta = if existing {
            let value = read_json(&meta_path)?;
            if value["id"] != id || !value["deletedAt"].is_null() || value["syncMode"] != "local" {
                return Err(io::Error::other("Cannot edit this draft safely"));
            }
            value
        } else {
            json!({"schemaVersion":1,"id":id,"title":"","createdAt":stamp(SystemTime::now()),"pinned":false,
                "labels":[],"deletedAt":null,"origin":"created","syncMode":"local",
                "sync":null,"attachments":[]})
        };
        let digest = hash(&body);
        if meta["contentHash"] != digest {
            meta["modifiedAt"] = stamp(fs::metadata(&body_path)?.modified()?).into();
            meta["contentHash"] = digest.into();
            replace(&meta_path, &serde_json::to_vec_pretty(&meta)?)?;
        }
        Ok(Self {
            deferred: false,
            problems: vec![],
            catalog: None,
            root: root.to_owned(),
            _lock: lock,
            body_path,
            meta_path,
            meta,
            body,
        })
    }

    pub fn id(&self) -> &str {
        self.meta["id"].as_str().unwrap()
    }
    pub fn quarantine(&self) -> PathBuf {
        self.root.join("quarantine")
    }
    pub fn modified(&self) -> &str {
        self.meta["modifiedAt"].as_str().unwrap_or_default()
    }
    pub fn title(&self) -> &str {
        self.meta["title"].as_str().unwrap_or_default()
    }

    /// A blank note belongs to today until something is written or a day is chosen.
    pub fn date(&self) -> String {
        day::of(&self.meta, &self.body).unwrap_or_else(|| day::today().to_string())
    }

    pub fn set_date(&mut self, id: &str, day: &str) -> io::Result<()> {
        if id != self.id() {
            return Err(io::Error::other("Stale note write"));
        }
        if day::parse(day).is_none() {
            return Err(io::Error::other("Choose a valid date"));
        }
        if read_json(&self.meta_path)? != self.meta {
            return Err(io::Error::other("Metadata changed outside Notey"));
        }
        let mut next = self.meta.clone();
        next["entryDate"] = day.into();
        replace(&self.meta_path, &serde_json::to_vec_pretty(&next)?)?;
        self.meta = next;
        self.update_index();
        Ok(())
    }

    pub fn list(&self) -> io::Result<Vec<Entry>> {
        self.entries(false)
    }

    fn visit_metadata(
        &self,
        mut visit: impl FnMut(String, Value) -> io::Result<()>,
    ) -> io::Result<()> {
        for item in fs::read_dir(self.root.join("meta"))? {
            let path = item?.path();
            // Sync tools leave copies such as "<id>-LAPTOP.json" beside the real file.
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if path.extension().and_then(|v| v.to_str()) != Some("json")
                || !Uuid::parse_str(stem).is_ok_and(|id| id.to_string() == stem)
            {
                continue;
            }
            let meta = read_json(&path)?;
            let id = Uuid::parse_str(meta["id"].as_str().unwrap_or_default())
                .map_err(io::Error::other)?
                .to_string();
            if path != self.root.join(format!("meta/{id}.json")) {
                return Err(io::Error::other("Unexpected note ID"));
            }
            visit(id, meta)?;
        }
        Ok(())
    }

    fn entries(&self, trash: bool) -> io::Result<Vec<Entry>> {
        let mut notes = Vec::new();
        self.visit_metadata(|id, meta| {
            if meta["deletedAt"].is_null() == trash {
                return Ok(());
            }
            use std::io::Read;
            let mut bytes = Vec::new();
            File::open(self.root.join(format!("notes/{id}.md")))?
                .take(560)
                .read_to_end(&mut bytes)?;
            let excerpt = String::from_utf8_lossy(&bytes)
                .chars()
                .take(140)
                .collect::<String>();
            notes.push(Entry {
                id,
                title: meta["title"].as_str().unwrap_or_default().into(),
                excerpt: card_excerpt(&excerpt),
                date: day::of(&meta, &String::from_utf8_lossy(&bytes))
                    .unwrap_or_else(|| day::today().to_string()),
                modified: meta[if trash { "deletedAt" } else { "modifiedAt" }]
                    .as_str()
                    .unwrap_or_default()
                    .into(),
            });
            Ok(())
        })?;
        notes.sort_by(|a, b| (&b.modified, &b.id).cmp(&(&a.modified, &a.id)));
        Ok(notes)
    }

    pub fn select(&mut self, target: Option<&str>) -> io::Result<()> {
        // A new note is wanted, and this one is still unused.
        if target.is_none() && day::of(&self.meta, &self.body).is_none() {
            return self.finish_checks();
        }
        self.switch(target)
    }

    fn switch(&mut self, target: Option<&str>) -> io::Result<()> {
        self.finish_checks()?;
        let id = match target {
            None => Uuid::now_v7().to_string(),
            Some(raw) => {
                let id = Uuid::parse_str(raw).map_err(io::Error::other)?.to_string();
                if !self.root.join(format!("meta/{id}.json")).try_exists()? {
                    return Err(io::Error::other("Note not found"));
                }
                id
            }
        };
        let mut next = Self::load(&self.root, self._lock.try_clone()?, &id)?;
        replace(&self.root.join(".notey/draft-id"), id.as_bytes())?;
        next.problems = std::mem::take(&mut self.problems);
        next.catalog = self.catalog.take();
        next.update_index();
        *self = next;
        Ok(())
    }

    pub fn save(&mut self, source: &str) -> io::Result<()> {
        self.save_note(&self.id().to_owned(), &self.title().to_owned(), source)
    }

    pub fn save_note(&mut self, id: &str, title: &str, source: &str) -> io::Result<()> {
        if id != self.id() {
            return Err(io::Error::other("Stale note write"));
        }
        if title.chars().count() > 200 || title.contains(['\r', '\n']) {
            return Err(io::Error::other(
                "Use a single-line title up to 200 characters",
            ));
        }

        if source.chars().count() > 2_000_000 {
            return Err(io::Error::other("Note exceeds two million characters"));
        }
        let body = source.replace("\r\n", "\n").replace('\r', "\n");
        // Nothing typed, so a version changed elsewhere stays as it is.
        if body == self.body && title == self.title() && self.meta["contentHash"] == hash(&body) {
            return Ok(());
        }
        self.keep_outside_edit(title, &body)?;
        // Read before the text changes: a blank note takes the day it is first written.
        let date = self.date();
        if body != self.body {
            replace(&self.body_path, body.as_bytes())?;
        }
        self.body = body;
        let mut next = self.meta.clone();
        next["title"] = title.into();
        next["entryDate"] = date.into();
        if let Some(m) = next.as_object_mut() {
            m.remove("importKey");
        }
        next["contentHash"] = hash(&self.body).into();
        next["modifiedAt"] = stamp(SystemTime::now()).into();
        replace(&self.meta_path, &serde_json::to_vec_pretty(&next)?)?;
        self.meta = next;
        self.update_index();
        Ok(())
    }

    /// The text being typed keeps this note. A version written by another program becomes its own note.
    fn keep_outside_edit(&mut self, title: &str, typed: &str) -> io::Result<()> {
        let missing = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
        let mut meta = match read_json(&self.meta_path) {
            Err(e) if missing(&e) => self.meta.clone(),
            other => other?,
        };
        if meta["id"] != self.meta["id"] || meta["syncMode"] != "local" {
            return Err(io::Error::other("Metadata changed outside Notey"));
        }
        let disk = match fs::read(&self.body_path) {
            Err(e) if missing(&e) => None,
            other => String::from_utf8(other?).map_or_else(
                |_| {
                    recovery::archive(&self.root, &self.body_path, "Changed outside. Not UTF-8.")?;
                    self.problems.push(
                        "A version changed outside Notey was unreadable and moved to quarantine."
                            .into(),
                    );
                    Ok::<_, io::Error>(None)
                },
                |text| Ok(Some(text)),
            )?,
        };
        let disk = match disk {
            Some(text) => text,
            None => {
                replace(&self.body_path, self.body.as_bytes())?;
                self.body.clone()
            }
        };
        let other = meta["title"].as_str().unwrap_or_default().to_owned();
        if (disk != self.body && disk != typed) || (other != self.title() && other != title) {
            let mut copy = meta.clone();
            copy["id"] = Uuid::now_v7().to_string().into();
            copy["title"] = transfer::suffixed(&other, " (changed outside)").into();
            copy["contentHash"] = hash(&disk).into();
            copy["modifiedAt"] = stamp(SystemTime::now()).into();
            copy["deletedAt"] = Value::Null;
            self.publish(&copy, &disk)?;
            self.problems.push(format!(
                "A note was changed outside Notey. That version is now \"{}\".",
                copy["title"].as_str().unwrap_or_default()
            ));
        }
        // Typing in a note brings it back if it was put in Trash elsewhere.
        meta["deletedAt"] = Value::Null;
        self.meta = meta;
        self.body = disk;
        Ok(())
    }

    pub fn export_note_markdown(&self, raw: &str) -> io::Result<(String, String)> {
        let id = Uuid::parse_str(raw).map_err(io::Error::other)?.to_string();
        let meta_path = self.root.join(format!("meta/{id}.json"));
        let body_path = self.root.join(format!("notes/{id}.md"));
        if !meta_path.symlink_metadata()?.is_file() || !body_path.symlink_metadata()?.is_file() {
            return Err(io::Error::other("Note not found"));
        }
        let meta = read_json(&meta_path)?;
        if meta["id"] != id {
            return Err(io::Error::other("Unexpected note ID"));
        }
        let sanitized: String = meta["title"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                    || c.is_control()
                {
                    '-'
                } else {
                    c
                }
            })
            .collect();
        let stem: String = sanitized.trim().chars().take(120).collect();
        let filename = format!("{}.md", if stem.is_empty() { "Untitled" } else { &stem });
        Ok((filename, fs::read_to_string(&body_path)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_and_reopen_with_duplicate_titles() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Draft::open(dir.path(), "test").unwrap();
        let mut d = open();
        let a = d.id().to_owned();
        d.save_note(&a, "Trips", "Paris").unwrap();
        d.select(None).unwrap();
        let b = d.id().to_owned();
        assert_ne!(a, b);
        assert!(d.save_note(&a, "late", "stale").is_err());
        d.save_note(&b, "Trips", "東京").unwrap();
        for _ in 0..5 {
            d.select(Some(&a)).unwrap();
            assert_eq!(d.body, "Paris");
            d.select(Some(&b)).unwrap();
            assert_eq!(d.body, "東京");
        }
        assert!(d.select(Some("../vault")).is_err());
        assert!(d.select(Some(&Uuid::now_v7().to_string())).is_err());
        assert_eq!(d.list().unwrap().len(), 2);
        drop(d);
        let d = open();
        assert_eq!(d.id(), b);
        assert_eq!(d.title(), "Trips");
        assert_eq!(d.body, "東京");
    }

    #[test]
    fn reopen_unicode_and_reject_second_writer() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Draft::open(dir.path(), "test");
        let mut draft = open().unwrap();
        assert!(open().is_err());
        draft.save("नोट 📝\r\n- [ ] test").unwrap();
        drop(draft);
        assert_eq!(open().unwrap().body, "नोट 📝\n- [ ] test");
    }
    #[test]
    fn recover_after_body_only_commit() {
        let dir = tempfile::tempdir().unwrap();
        let draft = Draft::open(dir.path(), "test").unwrap();
        fs::write(&draft.body_path, "external").unwrap();
        drop(draft);
        let draft = Draft::open(dir.path(), "test").unwrap();
        assert_eq!(draft.body, "external");
        assert_eq!(draft.meta["contentHash"], hash("external"));
    }
    #[test]
    fn invalid_files_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("keep").unwrap();
        fs::write(&draft.meta_path, "{").unwrap();
        assert!(draft.save("new").is_err());
        assert_eq!(fs::read_to_string(&draft.body_path).unwrap(), "keep");
        drop(draft);
        let restored = Draft::open(dir.path(), "test").unwrap();
        assert_eq!(restored.body, "keep");
        assert_eq!(restored.title(), "Recovered note");
        assert!(
            fs::read_dir(dir.path().join("quarantine"))
                .unwrap()
                .any(|e| fs::read(e.unwrap().path()).unwrap() == b"{")
        );
    }
}

mod catalog;
mod day;
mod transfer;
pub use day::{day_label, today};
pub use transfer::ImportReport;

mod recovery;

pub fn relative_date(value: &str) -> String {
    let Ok(date) = DateTime::parse_from_rfc3339(value) else {
        return String::new();
    };
    let elapsed = DateTime::<Utc>::from(SystemTime::now()).signed_duration_since(date);
    match elapsed.num_minutes() {
        ..=0 => "just now".into(),
        1 => "1 minute ago".into(),
        n @ 2..=59 => format!("{n} minutes ago"),
        60..=119 => "1 hour ago".into(),
        120..=1439 => format!("{} hours ago", elapsed.num_hours()),
        1440..=2879 => "1 day ago".into(),
        _ => format!("{} days ago", elapsed.num_days()),
    }
}

// Keep Markdown intact on disk and in FTS. Cards only show readable text.
fn card_excerpt(source: &str) -> String {
    crate::preview(source)
        .into_iter()
        .map(|r| {
            if r.code || r.task.is_some() {
                return r.text;
            }
            let hashes = r.text.bytes().take_while(|c| *c == b'#').count();
            if (1..=6).contains(&hashes) && r.text[hashes..].starts_with(' ') {
                &r.text[hashes + 1..]
            } else {
                r.text
            }
        })
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn readable_excerpts_survive_search_and_restore() {
    let temp = tempfile::tempdir().unwrap();
    let mut draft = Draft::open(temp.path(), "test").unwrap();
    draft.prepare_search().unwrap();
    let source = "## Agenda\n- [x] Send invite\n- [ ] Call Sam";
    draft.save(source).unwrap();
    let id = draft.id().to_string();
    let expected = "Agenda Send invite Call Sam";
    assert_eq!(draft.list().unwrap()[0].excerpt, expected);
    assert_eq!(draft.search("invite").unwrap()[0].excerpt, expected);
    draft.set_trashed(&id, true).unwrap();
    assert_eq!(draft.trash().unwrap()[0].excerpt, expected);
    draft.set_trashed(&id, false).unwrap();
    draft.select(Some(&id)).unwrap();
    assert_eq!(draft.body, source);
}

#[test]
fn trash_and_restore_keep_the_warm_index() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    d.save("## Travel\nboardingpass").unwrap();
    d.prepare_search().unwrap();
    d.catalog
        .as_ref()
        .unwrap()
        .execute_batch("CREATE TEMP TABLE warm(id)")
        .unwrap();
    for deleted in [true, false] {
        d.set_trashed(&id, deleted).unwrap();
        assert_eq!(d.trash_count().unwrap(), u64::from(deleted));
        let hits = d.search("boarding").unwrap();
        assert_eq!(hits.len(), usize::from(!deleted));
        if !deleted {
            assert_eq!(hits[0].excerpt, "Travel boardingpass");
        }
        d.catalog
            .as_ref()
            .unwrap()
            .execute("DELETE FROM warm", [])
            .unwrap();
    }
}

#[test]
fn diary_date_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    let today = day::today().to_string();
    let hits = |d: &mut Draft, q: &str| d.search(q).unwrap().len();

    // A blank note left from an earlier day takes the day it is written.
    let mut old = d.meta.clone();
    old["createdAt"] = "2020-03-05T12:00:00.000Z".into();
    replace(&d.meta_path, &serde_json::to_vec_pretty(&old).unwrap()).unwrap();
    d.meta = old;
    d.save("Dear diary").unwrap();
    assert_eq!(d.date(), today);
    assert_eq!(hits(&mut d, "today"), 1);

    // Moving it changes only the date, and later edits keep it.
    let modified = d.modified().to_owned();
    d.set_date(&id, "2024-02-29").unwrap();
    assert_eq!(d.modified(), modified);
    assert_eq!(hits(&mut d, "today"), 0);
    d.save("Dear diary, more").unwrap();
    for q in ["29 Feb", "29/2/2024", "Feb 2024", "diary"] {
        assert_eq!(hits(&mut d, q), 1, "{q}");
    }
    assert_eq!(hits(&mut d, "Feb 2025"), 0);
    assert_eq!(d.cards().unwrap()[0].date, "2024-02-29");
    assert_eq!(d.list().unwrap()[0].date, "2024-02-29");
    assert!(d.set_date(&id, "2024-02-30").is_err());
    assert!(d.set_date("other", "2024-02-28").is_err());

    // A day chosen before typing is kept.
    d.select(None).unwrap();
    let blank = d.id().to_owned();
    assert_eq!(d.date(), today);
    d.set_date(&blank, "2023-01-02").unwrap();
    d.save("Late entry").unwrap();
    assert_eq!(d.date(), "2023-01-02");

    // Notes from before this feature use the day they were created.
    let old = json!({"createdAt":"2020-03-05T12:00:00.000Z"});
    assert_eq!(day::of(&old, "text").unwrap(), "2020-03-05");

    // Backups carry the date.
    let zip = dir.path().join("backup.zip");
    fs::write(&zip, d.export_zip().unwrap()).unwrap();
    let other = tempfile::tempdir().unwrap();
    let mut e = Draft::open(other.path(), "test").unwrap();
    assert_eq!(e.import_path("backup.zip", &zip).unwrap().imported, 2);
    assert_eq!(hits(&mut e, "29 Feb 2024"), 1);
    assert_eq!(hits(&mut e, "2 Jan 2023"), 1);

    // A damaged date stops the import before anything is added.
    d.meta["entryDate"] = "soon".into();
    replace(&d.meta_path, &serde_json::to_vec_pretty(&d.meta).unwrap()).unwrap();
    fs::write(&zip, d.export_zip().unwrap()).unwrap();
    let last = tempfile::tempdir().unwrap();
    let mut f = Draft::open(last.path(), "test").unwrap();
    assert!(
        !f.import_path("backup.zip", &zip)
            .is_ok_and(|r| r.errors.is_empty())
    );
    assert_eq!(hits(&mut f, "diary"), 0);
}
