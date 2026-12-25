use super::*;
use std::collections::BTreeSet;

pub(super) fn archive(root: &Path, path: &Path, reason: &str) -> io::Result<()> {
    let name = format!(
        "{}-{}",
        Uuid::now_v7(),
        path.file_name().unwrap().to_string_lossy()
    );
    let folder = root.join("quarantine");
    replace(
        &folder.join(format!("{name}.reason.txt")),
        reason.as_bytes(),
    )?;
    fs::rename(path, folder.join(name))
}

fn ids(root: &Path, folder: &str, ext: &str) -> io::Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for entry in fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|v| v.to_str()) != Some(ext) {
            continue;
        }
        if !entry.file_type()?.is_file() {
            return Err(io::Error::other("Unexpected file type in vault"));
        }
        let raw = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if Uuid::parse_str(raw).is_ok_and(|id| id.to_string() == raw) {
            result.insert(raw.to_string());
        }
    }
    Ok(result)
}

pub(super) fn recover(root: &Path) -> io::Result<Vec<String>> {
    let mut reports = vec![];
    let mut all = ids(root, "notes", "md")?;
    all.extend(ids(root, "meta", "json")?);
    for id in all {
        let body = root.join(format!("notes/{id}.md"));
        let meta = root.join(format!("meta/{id}.json"));
        let mut data = None;
        if meta.try_exists()? {
            match serde_json::from_slice::<Value>(&fs::read(&meta)?) {
                Ok(v) if v["schemaVersion"].as_u64().is_some_and(|n| n != 1) => {
                    return Err(io::Error::other("Unsupported metadata version"));
                }
                Ok(v)
                    if v["schemaVersion"] == 1
                        && v["id"] == id
                        && v["title"].is_string()
                        && v["syncMode"].is_string() =>
                {
                    data = Some(v)
                }
                _ => {
                    archive(root, &meta, "Invalid metadata. Original preserved.")?;
                    reports.push(format!(
                        "Damaged metadata for {id} was moved to quarantine."
                    ));
                }
            }
        }
        let text = if body.try_exists()? {
            match String::from_utf8(fs::read(&body)?) {
                Ok(text) => text,
                Err(_) => {
                    archive(
                        root,
                        &body,
                        "Invalid UTF-8. Recover the original bytes from this file.",
                    )?;
                    if data.is_some() {
                        archive(root, &meta, "Metadata for unreadable body.")?;
                    }
                    reports.push(format!("Unreadable note {id} preserved in quarantine."));
                    continue;
                }
            }
        } else {
            if data.is_none() {
                continue;
            }
            reports.push(format!(
                "Missing body for {id}. Preserved metadata and created empty text."
            ));
            replace(&body, b"")?;
            String::new()
        };
        let modified = stamp(fs::metadata(&body)?.modified()?);
        let mut v = data.unwrap_or_else(|| {
            reports.push(format!("Rebuilt metadata for {id}."));
            json!({"schemaVersion":1,"id":id,"title":"Recovered note","createdAt":modified,
                "labels":[],"pinned":false,"deletedAt":null,"origin":"created",
                "syncMode":"local","sync":null,"attachments":[]})
        });
        let digest = hash(&text);
        if v["contentHash"] != digest {
            // Never let an old deletion date purge a changed or recovered body.
            if !v["deletedAt"].is_null() {
                v["deletedAt"] = Value::Null;
                reports.push(format!("Restored externally changed note {id} from Trash."));
            }
            v["contentHash"] = digest.into();
            v["modifiedAt"] = modified.into();
            replace(&meta, &serde_json::to_vec_pretty(&v)?)?;
        }
    }
    Ok(reports)
}

pub(super) fn choose(root: &Path) -> io::Result<String> {
    let pointer = root.join(".notey/draft-id");
    if pointer.try_exists()? {
        if let Ok(id) = Uuid::parse_str(&fs::read_to_string(&pointer)?) {
            let meta = root.join(format!("meta/{id}.json"));
            if meta.try_exists()? && read_json(&meta)?["deletedAt"].is_null() {
                return Ok(id.to_string());
            }
        }
    }
    let mut selected = Uuid::now_v7().to_string();
    for id in ids(root, "meta", "json")?.into_iter().rev() {
        let v = read_json(&root.join(format!("meta/{id}.json")))?;
        if v["deletedAt"].is_null() && v["syncMode"] == "local" {
            selected = id;
            break;
        }
    }
    replace(&pointer, selected.as_bytes())?;
    Ok(selected)
}

impl Draft {
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    fn purge_note(
        &mut self,
        id: &str,
        now: Option<DateTime<Utc>>,
    ) -> io::Result<Result<(), &'static str>> {
        if id == self.id() {
            return Ok(Err("Cannot delete the active note"));
        }
        let path = self.root.join(format!("meta/{id}.json"));
        if !path.try_exists()? || !path.symlink_metadata()?.is_file() {
            return Ok(Err("Note metadata not found"));
        }
        let meta = read_json(&path)?;
        if meta["id"] != id
            || meta["syncMode"] != "local"
            || !meta["sync"].is_null()
            || !meta["attachments"].as_array().is_some_and(Vec::is_empty)
        {
            return Ok(Err(
                "Only local unattached notes in Trash can be deleted forever",
            ));
        }
        let Some(deleted) = meta["deletedAt"]
            .as_str()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        else {
            return Ok(Err("Note is not in Trash"));
        };
        if now.is_some_and(|now| now.signed_duration_since(deleted) < chrono::Duration::days(30)) {
            return Ok(Err("Note has not reached Trash expiration"));
        }
        let body = self.root.join(format!("notes/{id}.md"));
        if !body.try_exists()?
            || !body.symlink_metadata()?.is_file()
            || meta["contentHash"] != hash(&fs::read_to_string(&body)?)
            || read_json(&path)? != meta
        {
            return Ok(Err("Note changed since deletion"));
        }
        // Stage both files outside the live folders before unlinking them.
        let staged = tempfile::tempdir_in(self.root.join(".notey"))?;
        let src = staged.path().join(format!("{id}.md"));
        fs::rename(&body, &src)?;
        if let Err(e) = fs::rename(&path, staged.path().join(format!("{id}.json"))) {
            let keep = staged.keep();
            fs::rename(keep.join(format!("{id}.md")), body)?;
            return Err(e);
        }
        self.invalidate();
        staged.close()?;
        Ok(Ok(()))
    }

    fn purge_trash(&mut self, now: Option<DateTime<Utc>>) -> io::Result<usize> {
        let mut count = 0;
        for id in ids(&self.root, "meta", "json")? {
            if self.purge_note(&id, now)?.is_ok() {
                count += 1;
            }
        }
        Ok(count)
    }

    // Called on open and daily. Unknown formats, remote replicas, missing data
    // and files changed since deletion are never automatically purged.
    pub fn expire_trash(&mut self, now: SystemTime) -> io::Result<usize> {
        self.purge_trash(Some(DateTime::<Utc>::from(now)))
    }

    pub fn empty_trash(&mut self) -> io::Result<usize> {
        self.finish_checks()?;
        self.purge_trash(None)
    }

    pub fn delete_forever(&mut self, raw: &str) -> io::Result<()> {
        self.finish_checks()?;
        let id = Uuid::parse_str(raw).map_err(io::Error::other)?.to_string();
        self.purge_note(&id, None)?.map_err(io::Error::other)
    }
}
