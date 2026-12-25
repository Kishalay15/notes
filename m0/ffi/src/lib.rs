uniffi::setup_scaffolding!();

#[uniffi::export(callback_interface)]
pub trait PreviewListener: Send + Sync {
    fn preview_ready(&self, lines: u64, tasks: u64);
}

#[uniffi::export]
pub fn inspect_note(source: String, listener: Box<dyn PreviewListener>) {
    let rows = notey_core::preview(&source);
    listener.preview_ready(
        rows.len() as u64,
        rows.iter().filter(|r| r.task.is_some()).count() as u64,
    );
}

#[test]
fn sends_counts_to_listener() {
    let (sender, receiver) = std::sync::mpsc::channel();
    struct Listener(std::sync::mpsc::Sender<(u64, u64)>);
    impl PreviewListener for Listener {
        fn preview_ready(&self, lines: u64, tasks: u64) {
            self.0.send((lines, tasks)).unwrap();
        }
    }
    inspect_note("Title\n- [ ] test".into(), Box::new(Listener(sender)));
    assert_eq!(receiver.try_recv(), Ok((2, 1)));
}

use notey_core::vault::Draft;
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
    pub fn new(root: String, device: String) -> Result<Arc<Self>, StorageError> {
        Ok(Arc::new(Self(Mutex::new(Draft::open(
            root.as_ref(),
            &device,
        )?))))
    }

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

    pub fn save(&self, text: String) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().save(&text)?)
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
        Ok(d.cards()?
            .into_iter()
            .map(|e| NoteEntry {
                id: e.id,
                title: e.title,
                modified: e.modified,
                excerpt: e.excerpt,
                date: e.date,
            })
            .collect())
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
        Ok(entries
            .into_iter()
            .map(|e| NoteEntry {
                id: e.id,
                title: e.title,
                modified: e.modified,
                excerpt: e.excerpt,
                date: e.date,
            })
            .collect())
    }
    pub fn set_trashed(&self, id: String, deleted: bool) -> Result<(), StorageError> {
        Ok(self.0.lock().unwrap().set_trashed(&id, deleted)?)
    }
    pub fn import_path(&self, name: String, path: String) -> Result<String, StorageError> {
        let r = self
            .0
            .lock()
            .unwrap()
            .import_path(&name, std::path::Path::new(&path))?;
        Ok(format!(
            "{} imported · {} skipped · {} failed {}",
            r.imported,
            r.skipped,
            r.errors.len(),
            r.errors.join("\n")
        ))
    }
    pub fn export_path(&self, path: String) -> Result<(), StorageError> {
        let out = std::fs::File::create(path)?;
        self.0.lock().unwrap().write_zip(out)?.sync_all()?;
        Ok(())
    }
    pub fn import_file(&self, name: String, data: Vec<u8>) -> Result<String, StorageError> {
        let text = std::str::from_utf8(&data).map_err(std::io::Error::other)?;
        let r = self.0.lock().unwrap().import(&name, text)?;
        Ok(format!(
            "{} imported · {} skipped · {} failed {}",
            r.imported,
            r.skipped,
            r.errors.len(),
            r.errors.join("\n")
        ))
    }
    pub fn export_zip(&self) -> Result<Vec<u8>, StorageError> {
        Ok(self.0.lock().unwrap().export_zip()?)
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
    pub fn export_note_markdown(&self, id: String) -> Result<ExportedNote, StorageError> {
        let (filename, body) = self.0.lock().unwrap().export_note_markdown(&id)?;
        Ok(ExportedNote { filename, body })
    }
}

#[derive(uniffi::Record)]
pub struct ExportedNote {
    pub filename: String,
    pub body: String,
}

#[derive(uniffi::Record)]
pub struct EditedText {
    pub text: String,
    pub sel_start_utf16: u32,
    pub sel_end_utf16: u32,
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

fn char_to_utf16(s: &str, char_off: usize) -> Result<u32, StorageError> {
    let u16_pos: usize = s.chars().take(char_off).map(char::len_utf16).sum();
    u32::try_from(u16_pos).map_err(|e| storage_err(e.to_string()))
}

/// Applies an edit command using UTF-16 offsets for text/inline/link commands, 0-based `start_utf16` line index for block/checklist commands, and `start_utf16..=end_utf16` line indices for indent/outdent.
#[uniffi::export]
pub fn apply_edit_utf16(
    source: String,
    command: String,
    start_utf16: u32,
    end_utf16: u32,
    arg: String,
) -> Result<EditedText, StorageError> {
    use notey_core::edit::{BlockKind, EditCommand, Style};
    let cmd = match command.as_str() {
        "insert" => EditCommand::InsertText {
            pos: utf16_to_char(&source, start_utf16)?,
            text: arg,
        },
        "replace" => EditCommand::ReplaceRange {
            start: utf16_to_char(&source, start_utf16)?,
            end: utf16_to_char(&source, end_utf16)?,
            text: arg,
        },
        "newline" => EditCommand::NewLine {
            start: utf16_to_char(&source, start_utf16)?,
            end: utf16_to_char(&source, end_utf16)?,
        },
        "bold" | "italic" | "strike" | "code" => EditCommand::ToggleInline {
            start: utf16_to_char(&source, start_utf16)?,
            end: utf16_to_char(&source, end_utf16)?,
            style: match command.as_str() {
                "bold" => Style::Bold,
                "italic" => Style::Italic,
                "strike" => Style::Strike,
                _ => Style::Code,
            },
        },
        "paragraph" | "heading1" | "heading2" | "heading3" | "quote" | "bullet" | "numbered"
        | "checklist" | "codeblock" => EditCommand::SetBlockType {
            line: start_utf16 as usize,
            kind: match command.as_str() {
                "paragraph" => BlockKind::Paragraph,
                "heading1" => BlockKind::Heading(1),
                "heading2" => BlockKind::Heading(2),
                "heading3" => BlockKind::Heading(3),
                "quote" => BlockKind::Quote,
                "bullet" => BlockKind::BulletList,
                "numbered" => BlockKind::NumberedList,
                "checklist" => BlockKind::Checklist,
                _ => BlockKind::CodeBlock,
            },
        },
        "toggle_checklist" => EditCommand::ToggleChecklist {
            line: start_utf16 as usize,
        },
        "link" => EditCommand::InsertLink {
            start: utf16_to_char(&source, start_utf16)?,
            end: utf16_to_char(&source, end_utf16)?,
            url: arg,
        },
        "indent" => EditCommand::Indent {
            start_line: start_utf16 as usize,
            end_line: end_utf16 as usize,
        },
        "outdent" => EditCommand::Outdent {
            start_line: start_utf16 as usize,
            end_line: end_utf16 as usize,
        },
        other => return Err(storage_err(format!("Unknown edit command: {other}"))),
    };
    let res = notey_core::edit::apply(&source, cmd).map_err(storage_err)?;
    let sel_start_utf16 = char_to_utf16(&res.text, res.sel_start)?;
    let sel_end_utf16 = char_to_utf16(&res.text, res.sel_end)?;
    Ok(EditedText {
        text: res.text,
        sel_start_utf16,
        sel_end_utf16,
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
