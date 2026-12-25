use super::*;
use std::{
    collections::HashSet,
    io::{Cursor, Read, Seek, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

#[derive(Default, Debug)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

impl std::fmt::Display for ImportReport {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (failed, errors) = (self.errors.len(), self.errors.join(", "));
        write!(
            f,
            "{} imported · {} skipped · {failed} failed {errors}",
            self.imported, self.skipped
        )
    }
}

impl Draft {
    pub fn import(&mut self, name: &str, text: &str) -> io::Result<ImportReport> {
        let path = Path::new(name);
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut report = ImportReport::default();
        let rows = match ext.as_str() {
            "json" => serde_json::from_str::<Vec<Value>>(text.trim_start_matches('\u{feff}'))?,
            "md" | "txt" => {
                vec![json!({"title":path.file_stem().unwrap().to_string_lossy(),"content":text})]
            }
            _ => {
                return Err(io::Error::other(
                    "Choose a Markdown, text or legacy JSON file",
                ));
            }
        };
        let mut keys = self.keys()?;
        for (n, row) in rows.iter().enumerate() {
            match self.import_one(row, &ext, &mut keys) {
                Ok(true) => report.imported += 1,
                Ok(false) => report.skipped += 1,
                Err(e) => report.errors.push(format!("Record {}: {e}", n + 1)),
            }
        }
        Ok(report)
    }

    fn import_one(
        &mut self,
        row: &Value,
        ext: &str,
        keys: &mut HashSet<String>,
    ) -> io::Result<bool> {
        let body = row["content"]
            .as_str()
            .ok_or_else(|| io::Error::other("Missing content"))?
            .trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let mut title = row["title"]
            .as_str()
            .ok_or_else(|| io::Error::other("Missing title"))?
            .trim()
            .to_owned();
        if title.chars().count() > 200
            || title.contains(['\n', '\r'])
            || body.chars().count() > 2_000_000
        {
            return Err(io::Error::other("Invalid title or note exceeds size limit"));
        }
        let digest = hash(&body);
        let legacy = ext == "json";
        let mut id = Uuid::now_v7().to_string();
        let mut source_key = None;
        let date = if legacy {
            let raw = row["id"].as_str().unwrap_or("");
            let when = row["lastModified"]
                .as_i64()
                .and_then(DateTime::<Utc>::from_timestamp_millis)
                .ok_or_else(|| io::Error::other("Invalid lastModified"))?;
            let key = hash(&format!("{raw:?}:{title:?}:{digest}"));
            if let Ok(uuid) = Uuid::parse_str(raw) {
                id = uuid.to_string();
            }
            let file = self.root.join(format!("notes/{id}.md"));
            let meta = self.root.join(format!("meta/{id}.json"));
            let collision = file.try_exists()? || meta.try_exists()?;
            if meta.try_exists()? && same_active_note(&read_json(&meta)?, &title, &body, &file)? {
                return Ok(false);
            }
            if keys.contains(&key) {
                return Ok(false);
            }
            source_key = Some(key);
            if collision {
                id = Uuid::now_v7().to_string();
                title = suffixed(&title, " (imported)");
            }
            when.to_rfc3339_opts(SecondsFormat::Millis, true)
        } else {
            stamp(SystemTime::now())
        };
        let origin = if legacy {
            "legacy-web"
        } else if ext == "md" {
            "imported-md"
        } else {
            "imported-txt"
        };
        let meta = json!({"schemaVersion":1,"id":id,"title":title,"createdAt":date,"modifiedAt":date,
            "labels":["imported"],"pinned":false,"deletedAt":null,"contentHash":digest,"origin":origin,
            "syncMode":"local","sync":null,"attachments":[],"importKey":source_key});

        self.publish(&meta, &body)?;
        if let Some(key) = source_key {
            keys.insert(key);
        }
        Ok(true)
    }

    fn keys(&self) -> io::Result<HashSet<String>> {
        let mut keys = HashSet::new();
        self.visit_metadata(|_, meta| {
            keys.extend(meta["importKey"].as_str().map(str::to_owned));
            Ok(())
        })?;
        Ok(keys)
    }

    pub(super) fn publish(&mut self, meta: &Value, body: &str) -> io::Result<()> {
        let pending = self.root.join(".notey/import.pending");
        finish_import(&self.root).map_err(|e| {
            let text = format!("Reopen Notey to finish pending import. {e}");
            io::Error::new(e.kind(), text)
        })?;
        self.invalidate();
        replace(&pending, &pending_record(meta, body)?)?;
        finish_import(&self.root)
    }

    pub fn import_path(&mut self, name: &str, path: &Path) -> io::Result<ImportReport> {
        let file = File::open(path)?;
        if name.to_ascii_lowercase().ends_with(".zip") {
            return self.restore(file);
        }
        let mut text = String::new();
        file.take(32 * 1024 * 1024 + 1).read_to_string(&mut text)?;
        if text.len() > 32 * 1024 * 1024 {
            return Err(io::Error::other("Split imports larger than 32 MiB"));
        }
        self.import(name, &text)
    }

    pub fn restore<R: Read + Seek>(&mut self, input: R) -> io::Result<ImportReport> {
        #[cfg(unix)]
        let available = {
            let stats = rustix::fs::statvfs(&self.root)?;
            stats.f_bavail.saturating_mul(stats.f_frsize)
        };
        #[cfg(windows)]
        let available = {
            use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
            use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
            let path: Vec<_> = self
                .root
                .canonicalize()?
                .as_os_str()
                .encode_wide()
                .chain([0])
                .collect();
            let mut bytes = 0;
            // SAFETY: the NUL-terminated path and output live through the call. Other outputs are optional.
            if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) }
                == 0
            {
                return Err(io::Error::last_os_error());
            }
            bytes
        };
        #[cfg(not(any(unix, windows)))]
        let available = u64::MAX;
        self.restore_with_space(input, available)
    }

    fn restore_with_space<R: Read + Seek>(
        &mut self,
        input: R,
        available: u64,
    ) -> io::Result<ImportReport> {
        let mut zip = zip::ZipArchive::new(input)?;
        let mut names = HashSet::new();
        if zip.len() > 50001 {
            return Err(invalid());
        }
        for i in 0..zip.len() {
            let f = zip.by_index(i)?;
            if !f.is_file()
                || f.is_symlink()
                || f.name().contains(['/', '\\', ':', '\0'])
                || !(f.name() == "manifest.json" || f.name().ends_with(".md"))
                || !names.insert(f.name().to_owned())
            {
                return Err(invalid());
            }
        }
        let mut records = if names.remove("manifest.json") {
            if zip.by_name("manifest.json")?.size() > 32 * 1024 * 1024 {
                return Err(invalid());
            }
            let m: Value =
                serde_json::from_reader(zip.by_name("manifest.json")?.take(32 * 1024 * 1024))?;
            if m["version"] != 1 {
                return Err(invalid());
            }
            let map = m["notes"].as_object().ok_or_else(invalid)?;
            if map.len() != names.len() {
                return Err(invalid());
            }
            Some(map.clone())
        } else {
            None
        };
        let mut keys = self.keys()?;
        let mut ids = HashSet::new();
        let mut plan = vec![];
        let mut required = 0;
        let mut largest_pending = 0;
        let allocated = |bytes: usize| (bytes as u64).next_multiple_of(4096);
        let mut report = ImportReport::default();
        for name in names {
            let body = read_body(&mut zip, &name)?;
            let digest = hash(&body);
            let mut meta = if let Some(map) = &mut records {
                let v = map.remove(&name).ok_or_else(invalid)?;
                if v["schemaVersion"] != 1
                    || v["contentHash"] != digest
                    || v["syncMode"] != "local"
                    || !v["deletedAt"].is_null()
                    || !v["sync"].is_null()
                    || !v["attachments"].as_array().is_some_and(Vec::is_empty)
                    || !v["pinned"].is_boolean()
                    || !v["labels"]
                        .as_array()
                        .is_some_and(|a| a.len() <= 50 && a.iter().all(Value::is_string))
                    || !(v["entryDate"].is_null()
                        || v["entryDate"]
                            .as_str()
                            .is_some_and(|d| day::parse(d).is_some()))
                    || ["createdAt", "modifiedAt"].iter().any(|k| {
                        DateTime::parse_from_rfc3339(v[*k].as_str().unwrap_or("")).is_err()
                    })
                {
                    return Err(invalid());
                }
                v
            } else {
                let stem = name.strip_suffix(".md").unwrap();
                let (title, id) = stem
                    .rsplit_once(" - ")
                    .and_then(|(t, id)| Uuid::parse_str(id).ok().map(|x| (t, x)))
                    .unwrap_or((stem, Uuid::now_v7()));
                let now = stamp(SystemTime::now());
                json!({"schemaVersion":1,"id":id.to_string(),"title":title,"createdAt":now,"modifiedAt":now,"labels":[],"pinned":false,"deletedAt":null,"contentHash":digest,"origin":"imported-md","syncMode":"local","sync":null,"attachments":[]})
            };
            let id = meta["id"].as_str().ok_or_else(invalid)?.to_owned();
            let title = meta["title"].as_str().ok_or_else(invalid)?;
            if !ids.insert(id.clone())
                || !Uuid::parse_str(&id).is_ok_and(|x| x.to_string() == id)
                || title.chars().count() > 200
                || title.contains(['\r', '\n'])
            {
                return Err(invalid());
            }
            let key = hash(&format!("zip:{name}:{title}:{digest}"));
            let path = self.root.join(format!("meta/{id}.json"));
            if path.try_exists()? {
                let old = read_json(&path)?;
                if same_active_note(
                    &old,
                    title,
                    &body,
                    &self.root.join(format!("notes/{id}.md")),
                )? || keys.contains(&key)
                {
                    report.skipped += 1;
                    continue;
                }
                meta["title"] = suffixed(title, " (imported)").into();
                meta["id"] = Uuid::now_v7().to_string().into();
            } else if records.is_none() && keys.contains(&key) {
                report.skipped += 1;
                continue;
            }
            keys.insert(key.clone());
            if path.exists() || records.is_none() {
                meta["importKey"] = key.into();
            }
            // Published files accumulate, but only one recovery record exists at a time.
            required += allocated(body.len()) + allocated(serde_json::to_vec_pretty(&meta)?.len());
            let pending = pending_record(&meta, &body)?;
            largest_pending = largest_pending.max(allocated(pending.len()));
            if required + largest_pending > available {
                return Err(io::Error::new(
                    io::ErrorKind::StorageFull,
                    "Not enough space to restore backup. No notes imported.",
                ));
            }
            plan.push((name, meta));
        }
        let total = plan.len();
        for (name, meta) in plan {
            let mut publish = || -> io::Result<()> {
                let body = read_body(&mut zip, &name)?;
                if hash(&body) != meta["contentHash"] {
                    return Err(invalid());
                }
                self.publish(&meta, &body)
            };
            publish().map_err(|err| {
                io::Error::new(
                    err.kind(),
                    format!(
                        "Restore stopped after {} of {total} notes. {err}",
                        report.imported
                    ),
                )
            })?;
            report.imported += 1;
        }
        Ok(report)
    }

    pub fn export_zip(&self) -> io::Result<Vec<u8>> {
        Ok(self.write_zip(Cursor::new(Vec::new()))?.into_inner())
    }
    pub fn write_zip<W: Write + Seek>(&self, out: W) -> io::Result<W> {
        let mut zip = ZipWriter::new(out);
        let mut notes = serde_json::Map::new();
        for entry in self.list()? {
            let safe: String = entry
                .title
                .chars()
                .map(|c| {
                    if c.is_control() || "/\\:*?\"<>|.".contains(c) {
                        '_'
                    } else {
                        c
                    }
                })
                .take(48)
                .collect();
            let stem = if safe.trim().is_empty() {
                "Untitled"
            } else {
                safe.trim()
            };
            let name = format!("{stem} - {}.md", entry.id);
            notes.insert(
                name.clone(),
                read_json(&self.root.join(format!("meta/{}.json", entry.id)))?,
            );
            zip.start_file(
                &name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
            )?;
            let src = fs::read_to_string(self.root.join(format!("notes/{}.md", entry.id)))?;
            if src.chars().count() > 2_000_000 || notes[&name]["contentHash"] != hash(&src) {
                return Err(io::Error::other(
                    "Note changed or exceeds backup limit. Reopen Notey and retry.",
                ));
            }
            zip.write_all(src.as_bytes())?;
        }
        zip.start_file(
            "manifest.json",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )?;
        if notes.len() > 50000 {
            return Err(invalid());
        }
        let manifest = serde_json::to_vec(&json!({"version":1,"notes":notes}))?;
        if manifest.len() > 32 * 1024 * 1024 {
            return Err(io::Error::other("Backup manifest too large"));
        }
        zip.write_all(&manifest)?;
        Ok(zip.finish()?)
    }
}

fn invalid() -> io::Error {
    io::Error::other("Invalid or unsupported Notey backup")
}
fn read_body<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> io::Result<String> {
    let mut text = String::new();
    zip.by_name(name)?.take(8000001).read_to_string(&mut text)?;
    if text.chars().count() > 2000000 {
        return Err(invalid());
    }
    Ok(text)
}
fn pending_record(meta: &Value, body: &str) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&json!({"metadata":meta,"body":body}))
}

pub(super) fn finish_import(root: &Path) -> io::Result<()> {
    let path = root.join(".notey/import.pending");
    if !path.try_exists()? {
        return Ok(());
    }
    let record: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let meta = &record["metadata"];
    let id = Uuid::parse_str(meta["id"].as_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let body = record["body"].as_str().ok_or_else(invalid)?;
    if meta["contentHash"] != hash(body) {
        return Err(invalid());
    }
    for (path, data) in [
        (
            root.join(format!("notes/{id}.md")),
            body.as_bytes().to_vec(),
        ),
        (
            root.join(format!("meta/{id}.json")),
            serde_json::to_vec_pretty(meta)?,
        ),
    ] {
        if path.try_exists()? {
            if fs::read(path)? != data {
                return Err(io::Error::other(
                    "Pending import conflicts with existing note",
                ));
            }
        } else if let Err(e) = replace(&path, &data) {
            // Half an import would be recovered as an untitled note. The record still holds all of it.
            if path.extension().is_some_and(|x| x == "json") {
                let _ = fs::remove_file(root.join(format!("notes/{id}.md")));
            }
            return Err(e);
        }
    }
    fs::remove_file(path)
}

fn same_active_note(meta: &Value, title: &str, body: &str, path: &Path) -> io::Result<bool> {
    Ok(meta["title"] == title && meta["deletedAt"].is_null() && fs::read_to_string(path)? == body)
}

pub(super) fn suffixed(title: &str, suffix: &str) -> String {
    format!(
        "{}{suffix}",
        title.chars().take(200 - suffix.len()).collect::<String>()
    )
}

#[cfg(test)]
mod restore_tests;
