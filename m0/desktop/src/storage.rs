use super::Editor;
use notey_core::vault::Draft;
use slint::{CloseRequestResponse, ComponentHandle, Timer, TimerMode};
use std::{cell::Cell, io, path::PathBuf, rc::Rc, sync::mpsc, time::Duration};

struct Snapshot {
    id: String,
    title: String,
    body: String,
    modified: String,
    day: String,
}

impl Snapshot {
    fn capture(ui: &Editor) -> Self {
        Self {
            modified: ui.get_modified().to_string(),
            day: ui.get_day().to_string(),
            id: ui.get_note_id().to_string(),
            title: ui.get_heading().to_string(),
            body: ui.get_body().to_string(),
        }
    }
    fn read(draft: &Draft) -> Self {
        Self {
            modified: format!(
                "Last edited {}",
                notey_core::vault::relative_date(draft.modified())
            ),
            day: draft.date(),
            id: draft.id().into(),
            title: draft.title().into(),
            body: draft.body.clone(),
        }
    }
    fn display(self, ui: &Editor) {
        ui.set_edit_warning("".into());
        ui.set_modified(self.modified.into());
        show_day(ui, &self.day);
        if ui.get_note_id() != self.id.as_str() {
            ui.set_sel_from(-1);
        }
        ui.set_note_id(self.id.into());
        ui.set_heading(self.title.into());
        ui.set_body(self.body.into());
        super::update(ui);
    }
    fn save(self, draft: &mut Draft) -> io::Result<()> {
        draft.save_note(&self.id, &self.title, &self.body)
    }
}

pub fn calendar_day(day: &str) -> super::Date {
    let mut parts = day.splitn(3, '-').map(|p| p.parse().unwrap_or_default());
    let mut next = || parts.next().unwrap_or_default();
    super::Date {
        year: next(),
        month: next(),
        day: next(),
    }
}

fn show_day(ui: &Editor, day: &str) {
    ui.set_day_date(calendar_day(day));
    ui.set_day_label(notey_core::vault::day_label(day).into());
    ui.set_day(day.into());
}

enum Request {
    Save(Snapshot, u64),
    Navigate(Snapshot, String, u64),
    Flush(Snapshot, mpsc::Sender<io::Result<()>>),
}

enum Outcome {
    Reconcile(Snapshot, io::Error),
    Recovery(String),
    // The note's day, which a blank note takes from its first save.
    Saved(String),
    List(
        Vec<notey_core::vault::Entry>,
        bool,
        Option<Snapshot>,
        String,
    ),
    Opened(Snapshot),
    NavigationError(io::Error),
}
fn navigate(draft: &mut Draft, target: &str) -> io::Result<Outcome> {
    draft.finish_checks()?;
    let mut trash = false;
    let mut message = String::new();
    let mut changed = false;
    if target == "trash" {
        trash = true;
    } else if let Some(id) = target.strip_prefix("move:") {
        draft.set_trashed(id, true)?;
        changed = true;
        message = "Moved to Trash".into();
    } else if let Some(id) = target.strip_prefix("restore:") {
        draft.set_trashed(id, false)?;
        trash = true;
        message = "Restored".into();
    } else if let Some(id) = target.strip_prefix("purge:") {
        draft.delete_forever(id)?;
        trash = true;
        message = "Deleted forever".into();
    } else if target == "empty-trash" {
        let count = draft.empty_trash()?;
        trash = true;
        message = if count == 1 {
            "1 note deleted forever".into()
        } else {
            format!("{count} notes deleted forever")
        };
    } else if let Some(day) = target.strip_prefix("date:") {
        let id = draft.id().to_owned();
        draft.set_date(&id, day)?;
        return Ok(Outcome::Opened(Snapshot::read(draft)));
    } else if let Some(query) = target.strip_prefix("search:") {
        return Ok(Outcome::List(draft.search(query)?, false, None, message));
    } else if let Some(path) = target.strip_prefix("import:") {
        message = draft.import_path(path, path.as_ref())?.to_string();
    } else if let Some(path) = target
        .strip_prefix("md:")
        .or_else(|| target.strip_prefix("zip:"))
    {
        use std::io::Write;
        let path = std::path::Path::new(path);
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Invalid export path"))?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        if target.starts_with("md:") {
            tmp.write_all(draft.body.as_bytes())?;
            message = "Exported current note".into();
        } else {
            draft.write_zip(tmp.as_file_mut())?;
            message = "Exported active notes".into();
        }
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path).map_err(|e| e.error)?;
    } else if target != "list" {
        draft.select((!target.is_empty()).then_some(target))?;
        return Ok(Outcome::Opened(Snapshot::read(draft)));
    }
    let rows = if trash {
        draft.trash()?
    } else {
        draft.cards()?
    };
    Ok(Outcome::List(
        rows,
        trash,
        changed.then(|| Snapshot::read(draft)),
        message,
    ))
}

pub fn default_path() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("NOTEY_VAULT") {
        return Ok(path.into());
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .ok_or_else(|| io::Error::other("Set NOTEY_VAULT to a writable directory"))?;
    Ok(PathBuf::from(home).join("Documents/Notey"))
}

pub fn attach(ui: &Editor, mut draft: Draft) {
    let (tx, rx) = mpsc::channel();
    let (results, replies) = mpsc::channel();
    let initial = Snapshot::read(&draft);
    let history = Rc::new(std::cell::RefCell::new(notey_core::history::History::new(
        initial.title.clone(),
        initial.body.clone(),
    )));
    let undo = history.clone();
    let weak = ui.as_weak();
    ui.on_history_step(move |redo| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_busy() || ui.get_listing() {
            return;
        }
        let mut h = undo.borrow_mut();
        h.record(ui.get_heading().as_str(), ui.get_body().as_str());
        h.step(redo);
        let (title, body) = h.text();
        ui.set_heading(title.into());
        let old = ui.get_body();
        if old != body {
            // The caret goes to the end of whatever changed.
            let same = old.chars().rev().zip(body.chars().rev());
            let tail: usize = same
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len_utf8())
                .sum();
            let caret = (body.len() - tail) as i32;
            super::apply_edit(&ui, body.into());
            super::place_caret(&ui, caret, caret);
        }
        ui.set_can_undo(h.can_undo());
        ui.set_can_redo(h.can_redo());
    });
    let switched = history.clone();
    // Slint may deliver a property change after the worker has replied.
    // Track the last submitted values so deferred notifications cannot hide errors.
    let observed = Rc::new(std::cell::RefCell::new((
        slint::SharedString::from(initial.title.as_str()),
        slint::SharedString::from(initial.body.as_str()),
    )));
    std::thread::spawn(move || {
        if let Err(e) = draft.finish_checks() {
            let _ = results.send((u64::MAX, Ok(Outcome::NavigationError(e))));
        }
        let mut told = 0;
        let mut checked = std::time::Instant::now();
        let daily = Duration::from_secs(86400);
        loop {
            // Saving can add a notice too, when another program changed the open note.
            if draft.problems().len() > told {
                told = draft.problems().len();
                let _ = results.send((
                    u64::MAX,
                    Ok(Outcome::Recovery(format!(
                        "{}\nQuarantine: {}",
                        draft.problems().join("\n"),
                        draft.quarantine().display()
                    ))),
                ));
            }
            let request = match rx.recv_timeout(daily.saturating_sub(checked.elapsed())) {
                Ok(r) => Some(r),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => None,
            };
            if checked.elapsed() >= daily {
                if let Err(e) = draft.expire_trash(std::time::SystemTime::now()) {
                    let _ = results.send((u64::MAX, Ok(Outcome::NavigationError(e))));
                }
                checked = std::time::Instant::now();
            }
            let Some(request) = request else { continue };
            match request {
                Request::Save(note, version) => {
                    let _ = results.send((
                        version,
                        note.save(&mut draft).map(|_| Outcome::Saved(draft.date())),
                    ));
                }
                Request::Navigate(note, target, version) => {
                    let result = note.save(&mut draft).map(|_| {
                        let previous = draft.id().to_owned();
                        navigate(&mut draft, &target).unwrap_or_else(|e| {
                            if draft.id() != previous {
                                Outcome::Reconcile(Snapshot::read(&draft), e)
                            } else {
                                Outcome::NavigationError(e)
                            }
                        })
                    });
                    let _ = results.send((version, result));
                }
                Request::Flush(note, response) => {
                    let _ = response.send(note.save(&mut draft));
                }
            }
        }
    });

    let timer = Rc::new(Timer::default());
    let revision = Rc::new(Cell::new(0u64));
    let weak = ui.as_weak();
    let start = {
        let timer = timer.clone();
        let tx = tx.clone();
        let weak = weak.clone();
        let revision = revision.clone();
        move |delay| {
            let weak = weak.clone();
            let tx = tx.clone();
            let version = revision.get();
            timer.start(TimerMode::SingleShot, delay, move || {
                if let Some(ui) = weak.upgrade()
                    && tx
                        .send(Request::Save(Snapshot::capture(&ui), version))
                        .is_err()
                {
                    ui.set_status("Save error · Storage worker stopped".into());
                }
            });
        }
    };
    let poll = Timer::default();
    let rev = revision.clone();
    let retry = start.clone();
    let flush = start.clone();
    let pending = timer.clone();
    ui.on_flush_soon(move || {
        if pending.running() {
            flush(Duration::ZERO);
        }
    });
    let loaded = observed.clone();
    let failures = Cell::new(0usize);
    poll.start(TimerMode::Repeated, Duration::from_millis(60), move || {
        let Some(ui) = weak.upgrade() else { return };
        while let Ok((version, result)) = replies.try_recv() {
            if version == u64::MAX {
                if let Ok(Outcome::Recovery(ref message)) = result {
                    ui.set_notices(message.lines().count() as i32 - 1);
                    ui.set_notice(message.as_str().into());
                }
                if let Ok(Outcome::NavigationError(err)) = result {
                    ui.set_notices(1);
                    ui.set_notice(format!("Vault maintenance failed · {err}").into());
                }
                continue;
            }
            if version != rev.get() {
                continue;
            }
            ui.set_busy(false);
            ui.set_searching(false);
            match result {
                Ok(Outcome::NavigationError(e)) => {
                    ui.set_status(format!("Open error · {e}").into())
                }
                Ok(outcome) => {
                    let mut status = String::from("Saved on this device");
                    let outcome = match outcome {
                        Outcome::Reconcile(s, e) => {
                            status = format!("Operation failed · {e}");
                            Outcome::Opened(s)
                        }
                        other => other,
                    };
                    let display = |snapshot: Snapshot| {
                        if ui.get_note_id().as_str() != snapshot.id
                            || switched.borrow().text()
                                != (snapshot.title.as_str(), snapshot.body.as_str())
                        {
                            switched.replace(notey_core::history::History::new(
                                snapshot.title.clone(),
                                snapshot.body.clone(),
                            ));
                            ui.set_can_undo(false);
                            ui.set_can_redo(false);
                        }
                        snapshot.display(&ui);
                        loaded.replace((ui.get_heading(), ui.get_body()));
                    };
                    match outcome {
                        Outcome::Opened(snapshot) => {
                            display(snapshot);
                            ui.set_listing(false);
                        }
                        Outcome::List(entries, trash, snapshot, message) => {
                            if let Some(snapshot) = snapshot {
                                display(snapshot);
                            }
                            if !message.is_empty() {
                                status = message;
                            }
                            ui.set_in_trash(trash);
                            let rows: Vec<_> = entries
                                .into_iter()
                                .map(|e| super::NoteItem {
                                    date: format!(
                                        "{} · {} {}",
                                        notey_core::vault::day_label(&e.date),
                                        if trash { "Deleted" } else { "Edited" },
                                        notey_core::vault::relative_date(&e.modified)
                                    )
                                    .into(),
                                    id: e.id.into(),
                                    heading: e.title.into(),
                                    excerpt: e.excerpt.into(),
                                })
                                .collect();
                            ui.set_notes(slint::ModelRc::new(slint::VecModel::from(rows)));
                            ui.set_listing(true);
                        }
                        Outcome::Recovery(_)
                        | Outcome::Reconcile(_, _)
                        | Outcome::NavigationError(_) => {
                            unreachable!("handled before successful outcomes")
                        }
                        Outcome::Saved(day) => {
                            show_day(&ui, &day);
                            ui.set_modified("Last edited just now".into())
                        }
                    }
                    failures.set(0);
                    ui.set_status(status.into());
                }
                Err(err) => {
                    ui.set_status(format!("Save error · {err} · Retrying").into());
                    let index = failures.get().min(4);
                    failures.set(index + 1);
                    retry(Duration::from_secs([1, 2, 5, 10, 30][index]));
                }
            }
        }
    });
    initial.display(ui);
    let nav = tx.clone();
    let nav_timer = timer.clone();
    let weak = ui.as_weak();
    let nav_rev = revision.clone();
    let submitted = observed.clone();
    ui.on_navigate(move |target| {
        let Some(ui) = weak.upgrade() else { return };
        let searching = target.starts_with("search:");
        if ui.get_busy() && !(searching && ui.get_searching()) {
            return;
        }
        ui.set_searching(searching);
        if !searching {
            ui.set_query("".into());
        }
        ui.set_confirm_delete_id("".into());
        ui.set_confirm_empty(false);
        nav_timer.stop();
        submitted.replace((ui.get_heading(), ui.get_body()));
        nav_rev.set(nav_rev.get() + 1);
        ui.set_busy(true);
        ui.set_status(
            if target == "list" {
                "Loading library…"
            } else {
                "Opening…"
            }
            .into(),
        );
        if nav
            .send(Request::Navigate(
                Snapshot::capture(&ui),
                target.into(),
                nav_rev.get(),
            ))
            .is_err()
        {
            ui.set_busy(false);
            ui.set_status("Save error · Storage worker stopped".into());
        }
    });
    ui.set_status("Saved on this device".into());
    let weak = ui.as_weak();
    let rev = revision.clone();
    let retry_close = start.clone();
    ui.on_queue_save(move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_busy() || ui.get_listing() {
            return;
        }
        let current = (ui.get_heading(), ui.get_body());
        if *observed.borrow() == current {
            return;
        }
        history
            .borrow_mut()
            .record(current.0.as_str(), current.1.as_str());
        if history.borrow().warning {
            ui.set_edit_warning("Undo history cleared after a storage error".into());
        }
        ui.set_can_undo(history.borrow().can_undo());
        ui.set_can_redo(history.borrow().can_redo());
        observed.replace(current);
        rev.set(rev.get() + 1);
        ui.set_status("On this device · Saving…".into());
        start(Duration::from_millis(350));
    });

    let weak = ui.as_weak();
    let worker = tx.clone();
    ui.on_update_save(move || {
        let Some(ui) = weak.upgrade().filter(|ui| !ui.get_busy()) else {
            return false;
        };
        let (response, done) = mpsc::channel();
        worker
            .send(Request::Flush(Snapshot::capture(&ui), response))
            .is_ok()
            && matches!(done.recv(), Ok(Ok(())))
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        let _keep_poll_alive = &poll;
        let Some(ui) = weak.upgrade() else {
            return CloseRequestResponse::HideWindow;
        };
        // Closing halfway through an install could leave no working program.
        if ui.get_busy() || ui.get_update_installing() {
            return CloseRequestResponse::KeepWindowShown;
        }
        timer.stop();
        // The flush supersedes any save replies still waiting for the UI poll.
        revision.set(revision.get() + 1);
        let (response, done) = mpsc::channel();
        let result = tx
            .send(Request::Flush(Snapshot::capture(&ui), response))
            .map_err(|_| io::Error::other("Storage worker stopped"))
            .and_then(|_| done.recv().map_err(io::Error::other)?);
        match result {
            Ok(()) => {
                ui.invoke_closing();
                CloseRequestResponse::HideWindow
            }
            Err(err) => {
                ui.set_status(format!("Save error · {err} · Window kept open · Retrying").into());
                retry_close(Duration::from_secs(1));
                CloseRequestResponse::KeepWindowShown
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn an_update_waits_for_the_note() {
        i_slint_backend_testing::init_no_event_loop();
        let dir = tempdir().unwrap();
        let ui = crate::editor().unwrap();
        assert!(!ui.invoke_update_save());
        attach(&ui, Draft::open(dir.path(), "test").unwrap());
        ui.set_body("just typed".into());
        assert!(ui.invoke_update_save());
        let note = dir.path().join(format!("notes/{}.md", ui.get_note_id()));
        assert_eq!(std::fs::read_to_string(note).unwrap(), "just typed");
        ui.set_body("a".repeat(2_000_001).into());
        assert!(!ui.invoke_update_save());
    }

    #[test]
    fn exports_never_replace_an_existing_file() {
        let dir = tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("original 📝").unwrap();
        for format in ["md", "zip"] {
            let path = dir.path().join(format!("backup.{format}"));
            let command = format!("{format}:{}", path.display());
            navigate(&mut draft, &command).unwrap();
            let original = std::fs::read(&path).unwrap();
            if format == "md" {
                assert_eq!(original, draft.body.as_bytes());
            }
            draft.save(format).unwrap();
            assert!(
                matches!(navigate(&mut draft, &command), Err(e) if e.kind() == io::ErrorKind::AlreadyExists)
            );
            assert_eq!(std::fs::read(path).unwrap(), original);
        }
    }

    #[test]
    fn moving_open_note_switches_editor_and_restore_keeps_contents() {
        let dir = tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("keep me").unwrap();
        let id = draft.id().to_owned();
        let Outcome::List(rows, false, Some(next), _) =
            navigate(&mut draft, &format!("move:{id}")).unwrap()
        else {
            panic!("expected active notes and replacement editor")
        };
        assert_ne!(next.id, id);
        assert_eq!(next.id, draft.id());
        assert!(rows.iter().all(|row| row.id != id));
        let Outcome::List(trash, true, None, _) =
            navigate(&mut draft, &format!("restore:{id}")).unwrap()
        else {
            panic!("expected updated trash")
        };
        assert!(trash.is_empty());
        let Outcome::Opened(restored) = navigate(&mut draft, &id).unwrap() else {
            panic!("expected restored note")
        };
        assert_eq!(restored.body, "keep me");
    }

    #[test]
    fn failed_backup_leaves_destination_available_for_retry() {
        let dir = tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("saved").unwrap();
        let body = dir.path().join(format!("notes/{}.md", draft.id()));
        let path = dir.path().join("backup.zip");
        let command = format!("zip:{}", path.display());
        std::fs::write(&body, "external").unwrap();
        assert!(navigate(&mut draft, &command).is_err());
        assert!(!path.exists());
        std::fs::write(body, "saved").unwrap();
        navigate(&mut draft, &command).unwrap();
        assert!(path.is_file());
    }

    #[test]
    fn delete_forever_and_empty_trash_leave_active_note_safe() {
        let dir = tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("Keep").unwrap();
        let active = draft.id().to_owned();

        draft.select(None).unwrap();
        draft.save("One").unwrap();
        let id_one = draft.id().to_owned();
        draft.set_trashed(&id_one, true).unwrap();

        draft.select(None).unwrap();
        draft.save("Two").unwrap();
        let id_two = draft.id().to_owned();
        draft.set_trashed(&id_two, true).unwrap();

        draft.select(Some(&active)).unwrap();

        let Outcome::List(trash, true, None, _) =
            navigate(&mut draft, &format!("purge:{id_one}")).unwrap()
        else {
            panic!("expected updated trash")
        };
        assert_eq!(trash.len(), 1);
        assert_eq!(trash[0].id, id_two);

        assert!(navigate(&mut draft, &format!("purge:{active}")).is_err());

        let Outcome::List(trash, true, None, _) = navigate(&mut draft, "empty-trash").unwrap()
        else {
            panic!("expected empty trash")
        };
        assert!(trash.is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.path().join(format!("notes/{active}.md"))).unwrap(),
            "Keep"
        );
    }
}
