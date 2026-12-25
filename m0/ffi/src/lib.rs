uniffi::setup_scaffolding!();

use notey_core::vault::{Draft, Entry};
use std::sync::{Arc, Mutex};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StorageError {
    #[error("{reason}")]
    Failed { reason: String },
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed {
            reason: error.to_string(),
        }
    }
}

#[derive(uniffi::Object)]
pub struct LocalDraft(Mutex<Draft>);

#[uniffi::export]
impl LocalDraft {
    #[uniffi::constructor]
    pub fn editor(root: String, device: String) -> Result<Arc<Self>, StorageError> {
        Ok(Arc::new(Self(Mutex::new(Draft::open_editor(
            root.as_ref(),
            &device,
        )?))))
    }
    pub fn finish_checks(&self) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().finish_checks()?)
    }
    pub fn trash_count(&self) -> Result<u64, StorageError> {
        Ok(self.0.lock().unwrap().trash_count()?)
    }
    pub fn body(&self) -> String {
        self.0.lock().unwrap().body.clone()
    }
}

#[derive(uniffi::Record)]
pub struct NoteEntry {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub modified: String,
    pub date: String,
}

impl From<Entry> for NoteEntry {
    fn from(e: Entry) -> Self {
        Self {
            id: e.id,
            title: e.title,
            excerpt: e.excerpt,
            modified: e.modified,
            date: e.date,
        }
    }
}

#[uniffi::export]
impl LocalDraft {
    pub fn note_id(&self) -> String {
        self.0.lock().unwrap().id().into()
    }
    pub fn title(&self) -> String {
        self.0.lock().unwrap().title().into()
    }
    pub fn notes(&self) -> Result<Vec<NoteEntry>, StorageError> {
        let mut d = self.0.lock().unwrap();
        Ok(d.cards()?.into_iter().map(Into::into).collect())
    }
    pub fn select(&self, target: Option<String>) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().select(target.as_deref())?)
    }
    pub fn date(&self) -> String {
        self.0.lock().unwrap().date()
    }
    pub fn set_date(&self, id: String, day: String) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().set_date(&id, &day)?)
    }
    pub fn save_note(&self, id: String, title: String, text: String) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().save_note(&id, &title, &text)?)
    }
}

#[uniffi::export]
impl LocalDraft {
    pub fn find_notes(&self, query: String, trash: bool) -> Result<Vec<NoteEntry>, StorageError> {
        let mut d = self.0.lock().unwrap();
        let entries = if trash { d.trash()? } else { d.search(&query)? };
        Ok(entries.into_iter().map(Into::into).collect())
    }
    pub fn set_trashed(&self, id: String, deleted: bool) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().set_trashed(&id, deleted)?)
    }
    pub fn import_path(&self, name: String, path: String) -> Result<String, StorageError> {
        let mut d = self.0.lock().unwrap();
        Ok(d.import_path(&name, path.as_ref())?.to_string())
    }
    pub fn export_path(&self, path: String) -> Result<(), StorageError> {
        let out = std::fs::File::create(path)?;
        self.0.lock().unwrap().write_zip(out)?.sync_all()?;
        Ok(())
    }
}

#[derive(uniffi::Object)]
pub struct EditHistory(Mutex<notey_core::history::History>);

#[derive(uniffi::Record)]
pub struct Revision {
    pub title: String,
    pub text: String,
}

#[uniffi::export]
impl EditHistory {
    #[uniffi::constructor]
    pub fn new(title: String, text: String) -> Arc<Self> {
        Arc::new(Self(Mutex::new(notey_core::history::History::new(
            title, text,
        ))))
    }
    pub fn set_cache(&self, path: String) {
        self.0.lock().unwrap().temp_dir = Some(path.into());
    }
    pub fn history_warning(&self) -> bool {
        self.0.lock().unwrap().warning
    }
    pub fn record(&self, title: String, text: String) {
        self.0.lock().unwrap().record(&title, &text);
    }
    pub fn can_undo(&self) -> bool {
        self.0.lock().unwrap().can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.0.lock().unwrap().can_redo()
    }
    pub fn step(&self, redo: bool) -> Revision {
        let mut h = self.0.lock().unwrap();
        h.step(redo);
        let (title, text) = h.text();
        Revision {
            title: title.into(),
            text: text.into(),
        }
    }
}

#[uniffi::export]
impl LocalDraft {
    pub fn recovery_messages(&self) -> Vec<String> {
        self.0.lock().unwrap().problems().to_vec()
    }
    pub fn maintain_trash(&self) -> Result<u64, StorageError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .expire_trash(std::time::SystemTime::now())? as u64)
    }
    pub fn delete_forever(&self, id: String) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().delete_forever(&id)?)
    }
    pub fn empty_trash(&self) -> Result<u32, StorageError> {
        let count = self.0.lock().unwrap().empty_trash()?;
        u32::try_from(count).map_err(|e| StorageError::Failed {
            reason: e.to_string(),
        })
    }
}

#[derive(uniffi::Record)]
pub struct EditedText {
    pub text: String,
    pub cursor: u32,
}

fn storage_err(reason: impl Into<String>) -> StorageError {
    StorageError::Failed {
        reason: reason.into(),
    }
}

fn utf16_to_char(s: &str, u16_off: u32) -> Result<usize, StorageError> {
    let target = u16_off as usize;
    let mut u16_pos = 0;
    for (char_pos, ch) in s.chars().enumerate() {
        if u16_pos == target {
            return Ok(char_pos);
        }
        let width = ch.len_utf16();
        if target < u16_pos + width {
            return Err(storage_err(format!(
                "UTF-16 offset {u16_off} splits a surrogate pair"
            )));
        }
        u16_pos += width;
    }
    if u16_pos == target {
        Ok(s.chars().count())
    } else {
        Err(storage_err(format!(
            "UTF-16 offset {u16_off} out of bounds"
        )))
    }
}

/// Enter inside a list, with offsets in UTF-16 units. Fails outside one.
#[uniffi::export]
pub fn new_line(source: String, at: u32) -> Result<EditedText, StorageError> {
    use notey_core::edit::{EditCommand, apply};
    let pos = utf16_to_char(&source, at)?;
    let edit = apply(
        &source,
        EditCommand::NewLine {
            start: pos,
            end: pos,
        },
    )
    .map_err(storage_err)?;
    let before = edit.text.chars().take(edit.sel_end);
    Ok(EditedText {
        cursor: before.map(char::len_utf16).sum::<usize>() as u32,
        text: edit.text,
    })
}

#[derive(uniffi::Record)]
pub struct EditorBlock {
    pub start: i32,
    pub end: i32,
    pub marker: i32,
    pub done: bool,
    pub heading: bool,
}

#[uniffi::export]
pub fn editor_blocks(source: String) -> Vec<EditorBlock> {
    // Compose indexes UTF-16 units. Walk UTF-8 ranges once in source order.
    let mut last = 0;
    let mut offset = 0;
    let mut units = |pos: i32| {
        offset += source[last..pos as usize].encode_utf16().count() as i32;
        last = pos as usize;
        offset
    };
    notey_core::blocks(&source, usize::MAX)
        .into_iter()
        .map(|b| EditorBlock {
            start: units(b.start),
            end: units(b.end),
            marker: b.marker,
            done: b.done,
            heading: b.heading,
        })
        .collect()
}
#[derive(uniffi::Record)]
pub struct DisplayRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[uniffi::export]
pub fn display_runs(text: String, done: bool) -> Vec<DisplayRun> {
    notey_core::display_runs(&text, done)
        .into_iter()
        .map(|r| DisplayRun {
            text: r.text,
            bold: r.bold,
            italic: r.italic,
            strike: r.strike,
            code: r.code,
            link: r.link,
        })
        .collect()
}

#[uniffi::export]
pub fn toggle_task(source: String, marker: i32) -> Option<String> {
    notey_core::toggle(&source, marker as usize)
}
#[test]
fn android_ranges() {
    let b = editor_blocks("📝\n~~~\n- [ ] demo\n~~~\n- [ ] real".into());
    assert_eq!(b.len(), 2);
    assert_eq!(b[1].end - b[1].start, 4);
    assert_eq!(b[0].marker, -1);
}
