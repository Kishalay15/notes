uniffi::setup_scaffolding!();

use notey_core::edit::BlockKind;
use notey_core::shown::{Button, Edited, Run, Styles, active, press, show, type_beside};
use notey_core::vault::{Draft, Entry};
use std::ops::Range;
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

/// How text looks.
#[derive(uniffi::Record)]
pub struct TextStyles {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl From<Styles> for TextStyles {
    fn from(s: Styles) -> Self {
        let Styles {
            bold,
            italic,
            strike,
            code,
            link,
        } = s;
        TextStyles {
            bold,
            italic,
            strike,
            code,
            link,
        }
    }
}

impl From<TextStyles> for Styles {
    fn from(s: TextStyles) -> Self {
        let TextStyles {
            bold,
            italic,
            strike,
            code,
            link,
        } = s;
        Styles {
            bold,
            italic,
            strike,
            code,
            link,
        }
    }
}

/// `start` and `end` are the selection, in UTF-16 units of the whole note.
#[derive(uniffi::Record)]
pub struct EditedText {
    pub text: String,
    pub start: u32,
    pub end: u32,
    pub typing: Option<TextStyles>,
}

impl From<Edited> for EditedText {
    fn from(e: Edited) -> Self {
        EditedText {
            start: utf16_len(&e.text[..e.start]),
            end: utf16_len(&e.text[..e.end]),
            typing: e.typing.map(Into::into),
            text: e.text,
        }
    }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

fn storage_err(reason: impl Into<String>) -> StorageError {
    StorageError::Failed {
        reason: reason.into(),
    }
}

fn utf16_to_byte(s: &str, at: u32) -> Result<usize, StorageError> {
    let mut units = 0;
    let ends = s.char_indices().map(|(i, c)| (i, c.len_utf16() as u32));
    for (byte, width) in ends.chain([(s.len(), 1)]) {
        if units == at {
            return Ok(byte);
        }
        units += width;
    }
    Err(storage_err(format!(
        "no character starts at UTF-16 offset {at}"
    )))
}

/// Applies what the keyboard did to the typed text, without signs, of the block from `start` to `end`.
/// Offsets are in UTF-16 units; `caret` is in `new`.
#[uniffi::export]
pub fn type_text(
    source: String,
    start: u32,
    end: u32,
    new: String,
    caret: u32,
    typing: Option<TextStyles>,
) -> Result<EditedText, StorageError> {
    let block = utf16_to_byte(&source, start)?..utf16_to_byte(&source, end)?;
    let caret = utf16_to_byte(&new, caret)?;
    let edited = type_beside(
        &source,
        block,
        &new,
        caret,
        typing.map(Styles::from).as_ref(),
    );
    Ok(edited.map_err(storage_err)?.into())
}

#[derive(uniffi::Enum, Debug, PartialEq)]
pub enum FormatButton {
    Heading,
    Bullets,
    Numbers,
    Checklist,
    Quote,
    Bold,
    Italic,
    Strike,
    Link { url: String },
    Unlink,
    Divider,
    MoveIn,
    MoveOut,
}

/// A selection in UTF-16 units of the whole note.
#[derive(uniffi::Record)]
pub struct TextSpan {
    pub start: u32,
    pub end: u32,
}

fn selection_bytes(s: &str, at: Option<TextSpan>) -> Result<Option<Range<usize>>, StorageError> {
    at.map(|at| Ok(utf16_to_byte(s, at.start)?..utf16_to_byte(s, at.end)?))
        .transpose()
}

#[uniffi::export]
pub fn press_button(
    source: String,
    selection: Option<TextSpan>,
    typing: Option<TextStyles>,
    button: FormatButton,
) -> Result<EditedText, StorageError> {
    let button = match button {
        FormatButton::Heading => Button::Heading,
        FormatButton::Bullets => Button::Bullets,
        FormatButton::Numbers => Button::Numbers,
        FormatButton::Checklist => Button::Checklist,
        FormatButton::Quote => Button::Quote,
        FormatButton::Bold => Button::Bold,
        FormatButton::Italic => Button::Italic,
        FormatButton::Strike => Button::Strike,
        FormatButton::Link { url } => Button::Link(url),
        FormatButton::Unlink => Button::Unlink,
        FormatButton::Divider => Button::Divider,
        FormatButton::MoveIn => Button::MoveIn,
        FormatButton::MoveOut => Button::MoveOut,
    };
    let selection = selection_bytes(&source, selection)?;
    let edited = press(
        &source,
        selection,
        typing.map(Styles::from).as_ref(),
        button,
    );
    Ok(edited.map_err(storage_err)?.into())
}

#[derive(uniffi::Record)]
pub struct ActiveFormat {
    /// The line button that is on.
    pub line: Option<FormatButton>,
    pub styles: TextStyles,
    pub can_move_in: bool,
    pub can_move_out: bool,
}

#[uniffi::export]
pub fn active_format(
    source: String,
    selection: Option<TextSpan>,
    typing: Option<TextStyles>,
) -> ActiveFormat {
    let selection = selection_bytes(&source, selection).ok().flatten();
    let active = active(&source, selection, typing.map(Styles::from).as_ref());
    ActiveFormat {
        line: match active.kind {
            BlockKind::Heading(_) => Some(FormatButton::Heading),
            BlockKind::BulletList => Some(FormatButton::Bullets),
            BlockKind::NumberedList => Some(FormatButton::Numbers),
            BlockKind::Checklist => Some(FormatButton::Checklist),
            BlockKind::Quote => Some(FormatButton::Quote),
            BlockKind::Paragraph | BlockKind::CodeBlock => None,
        },
        styles: active.styles.into(),
        can_move_in: active.can_move_in,
        can_move_out: active.can_move_out,
    }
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
    pub styles: TextStyles,
    pub heading: bool,
}

/// From `shown` on, typed positions match source positions from `source` on.
#[derive(uniffi::Record)]
pub struct Shift {
    pub shown: u32,
    pub source: u32,
}

/// A bullet, number or similar, drawn before the typed character at `at`.
#[derive(uniffi::Record)]
pub struct Sign {
    pub at: u32,
    pub length: u32,
}

/// `text` is what the keyboard edits. `runs` are what is drawn, with the signs.
#[derive(uniffi::Record)]
pub struct ShownText {
    pub text: String,
    pub runs: Vec<DisplayRun>,
    pub signs: Vec<Sign>,
    pub shifts: Vec<Shift>,
}

/// A block without its Markdown symbols. `inner` means it starts after its own hidden marker.
#[uniffi::export]
pub fn show_text(block: String, inner: bool) -> ShownText {
    let shown = show(&block, inner);
    let mut out = ShownText {
        text: String::with_capacity(shown.text.len()),
        runs: vec![],
        signs: vec![],
        shifts: vec![Shift {
            shown: 0,
            source: 0,
        }],
    };
    let mut signs = shown.signs.iter().peekable();
    let (mut at, mut byte, mut source) = (0, 0, 0);
    for (i, c) in shown.text.char_indices() {
        let next = shown.map[i + c.len_utf8()];
        if let Some(sign) = signs.next_if(|sign| sign.start == i) {
            if out.shifts[out.shifts.len() - 1].shown < at {
                out.shifts.push(Shift { shown: at, source });
            }
            let end = shown.map[sign.end];
            source += utf16_len(&block[byte..end]);
            byte = end;
            let length = utf16_len(&shown.text[sign.clone()]);
            out.signs.push(Sign { at, length });
            out.shifts.push(Shift { shown: at, source });
        }
        if next <= byte {
            continue;
        }
        source += utf16_len(&block[byte..next]);
        byte = next;
        at += c.len_utf16() as u32;
        out.text.push(c);
        let last = &out.shifts[out.shifts.len() - 1];
        if source - last.source != at - last.shown {
            out.shifts.push(Shift { shown: at, source });
        }
    }
    let run = |r: Run| DisplayRun {
        text: r.text,
        styles: r.styles.into(),
        heading: r.heading,
    };
    out.runs = shown.runs.into_iter().map(run).collect();
    out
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

#[derive(uniffi::Record)]
pub struct Update {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[uniffi::export]
pub fn find_update(releases: String, current: String, ending: String) -> Option<Update> {
    let found = notey_core::update::find(&releases, &current, &ending)?;
    Some(Update {
        version: found.version,
        url: found.url,
        size: found.size,
        sha256: found.sha256,
    })
}

/// What is wrong with a download, or nothing.
#[uniffi::export]
pub fn update_problem(file: String, update: Update) -> Option<String> {
    let update = notey_core::update::Update {
        version: update.version,
        url: update.url,
        size: update.size,
        sha256: update.sha256,
    };
    notey_core::update::verify(file.as_ref(), &update).err()
}

#[uniffi::export]
pub fn should_ask_update(later: String, version: String, now: u64) -> bool {
    notey_core::update::should_ask(later.as_ref(), &version, now)
}

#[uniffi::export]
pub fn ask_update_later(later: String, version: String, now: u64) -> Result<(), StorageError> {
    Ok(notey_core::update::ask_later(
        later.as_ref(),
        &version,
        now,
    )?)
}
