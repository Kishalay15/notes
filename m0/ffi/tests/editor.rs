use notey_ffi::{EditHistory, LocalDraft, editor_blocks, new_line, toggle_task};

#[test]
fn android_text_ranges_and_task_markers_round_trip_after_emoji() {
    let text = "📝\n\n- [ ] café 🚀\n- [x] next";
    let blocks = editor_blocks(text.into());
    let task = blocks.iter().find(|b| b.marker >= 0).unwrap();
    let units: Vec<_> = text.encode_utf16().collect();
    assert_eq!(
        String::from_utf16(&units[task.start as usize..task.end as usize]).unwrap(),
        "café 🚀"
    );
    let checked = toggle_task(text.into(), task.marker).unwrap();
    assert_eq!(checked, text.replacen("[ ]", "[x]", 1));
    assert_eq!(toggle_task(checked, task.marker).unwrap(), text);
    assert!(toggle_task(text.into(), -1).is_none());
}

#[test]
fn branching_after_undo_discards_redo_and_restores_both_fields() {
    let history = EditHistory::new("old".into(), "before".into());
    history.record("new".into(), "after".into());
    let previous = history.step(false);
    assert_eq!(
        (previous.title.as_str(), previous.text.as_str()),
        ("new", "before")
    );
    let old = history.step(false);
    assert_eq!((old.title.as_str(), old.text.as_str()), ("old", "before"));
    assert!(history.can_redo());
    history.record("other".into(), "branch".into());
    assert!(!history.can_redo());
    history.step(false);
    let new = history.step(true);
    assert_eq!((new.title.as_str(), new.text.as_str()), ("other", "branch"));
}

#[test]
fn local_draft_delete_forever_and_empty_trash() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("notey-ffi-t4-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let draft = LocalDraft::editor(dir.to_string_lossy().into_owned(), "test".into()).unwrap();
    let id1 = draft.note_id();
    draft
        .save_note(id1.clone(), "Plan: 2026/01".into(), "body one".into())
        .unwrap();

    draft.select(None).unwrap();
    let id2 = draft.note_id();
    draft
        .save_note(id2.clone(), "Note Two".into(), "body two".into())
        .unwrap();

    draft.select(None).unwrap();
    let id3 = draft.note_id();
    draft
        .save_note(id3.clone(), "Note Three".into(), "body three".into())
        .unwrap();

    // Switch back to note 1 so note 2 and note 3 are not selected.
    draft.select(Some(id1.clone())).unwrap();

    // delete_forever rejects active (untrashed) note.
    assert!(draft.delete_forever(id2.clone()).is_err());

    // Trash note 2 and permanently delete it.
    draft.set_trashed(id2.clone(), true).unwrap();
    draft.delete_forever(id2).unwrap();

    // Trash note 3 and empty trash.
    draft.set_trashed(id3, true).unwrap();
    assert_eq!(draft.empty_trash().unwrap(), 1);
    assert_eq!(draft.trash_count().unwrap(), 0);

    assert_eq!(draft.note_id(), id1);
    assert_eq!(draft.body(), "body one");

    drop(draft);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_continues_a_checklist_after_emoji() {
    let enter = |s: &str, at| new_line(s.into(), at);
    let next = enter("📝\n- [x] Tea", 12).unwrap();
    assert_eq!(next.text, "📝\n- [x] Tea\n- [ ] ");
    assert_eq!(next.cursor, 19);
    assert_eq!(enter("- [ ] Tea\n- [ ] ", 16).unwrap().text, "- [ ] Tea\n");
    assert!(enter("plain", 5).is_err());
    // An offset inside the emoji is refused.
    assert!(enter("📝\n- [x] Tea", 1).is_err());
}
