use notey_ffi::{EditHistory, LocalDraft, apply_edit_utf16, editor_blocks, toggle_task};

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

fn decode_sel(text: &str, start_utf16: u32, end_utf16: u32) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16(&units[start_utf16 as usize..end_utf16 as usize]).unwrap()
}

#[test]
fn utf16_edit_commands_round_trip_after_emoji() {
    let base = "📝\nhello world";
    // "📝" = 2 UTF-16 units, "\n" = 1 unit, "hello" = units 3..8.
    let bold = apply_edit_utf16(base.into(), "bold".into(), 3, 8, "".into()).unwrap();
    assert_eq!(bold.text, "📝\n**hello** world");
    assert_eq!(
        decode_sel(&bold.text, bold.sel_start_utf16, bold.sel_end_utf16),
        "hello"
    );

    let link = apply_edit_utf16(
        base.into(),
        "link".into(),
        3,
        8,
        "https://example.com".into(),
    )
    .unwrap();
    assert_eq!(link.text, "📝\n[hello](https://example.com) world");
    assert_eq!(link.sel_start_utf16, link.sel_end_utf16);
    assert_eq!(
        decode_sel(&link.text, 0, link.sel_start_utf16),
        "📝\n[hello](https://example.com)"
    );

    let h2 = apply_edit_utf16(base.into(), "heading2".into(), 1, 1, "".into()).unwrap();
    assert_eq!(h2.text, "📝\n## hello world");
    assert_eq!(h2.sel_start_utf16, h2.sel_end_utf16);
    assert_eq!(decode_sel(&h2.text, 0, h2.sel_start_utf16), h2.text);

    let check = apply_edit_utf16(base.into(), "checklist".into(), 1, 1, "".into()).unwrap();
    assert_eq!(check.text, "📝\n- [ ] hello world");
    assert_eq!(
        decode_sel(&check.text, 0, check.sel_start_utf16),
        check.text
    );

    let toggled = apply_edit_utf16(check.text, "toggle_checklist".into(), 1, 1, "".into()).unwrap();
    assert_eq!(toggled.text, "📝\n- [x] hello world");
    assert_eq!(toggled.sel_start_utf16, toggled.sel_end_utf16);
    assert_eq!(
        decode_sel(&toggled.text, 0, toggled.sel_start_utf16),
        "📝\n- [x]"
    );

    let indented = apply_edit_utf16(base.into(), "indent".into(), 1, 1, "".into()).unwrap();
    assert_eq!(indented.text, "📝\n  hello world");
    assert_eq!(
        decode_sel(
            &indented.text,
            indented.sel_start_utf16,
            indented.sel_end_utf16
        ),
        "  hello world"
    );

    let outdented = apply_edit_utf16(indented.text, "outdent".into(), 1, 1, "".into()).unwrap();
    assert_eq!(outdented.text, base);
    assert_eq!(
        decode_sel(
            &outdented.text,
            outdented.sel_start_utf16,
            outdented.sel_end_utf16
        ),
        "hello world"
    );

    // Mid-surrogate offset splitting "📝" must be rejected.
    assert!(apply_edit_utf16(base.into(), "bold".into(), 1, 8, "".into()).is_err());
    assert!(apply_edit_utf16(base.into(), "insert".into(), 1, 1, "x".into()).is_err());
}

#[test]
fn local_draft_delete_forever_empty_trash_and_export() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("notey-ffi-t4-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let draft = LocalDraft::new(dir.to_string_lossy().into_owned(), "test".into()).unwrap();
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

    let exported = draft.export_note_markdown(id1).unwrap();
    assert_eq!(exported.filename, "Plan- 2026-01.md");
    assert_eq!(exported.body, "body one");

    drop(draft);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn enter_continues_a_checklist_after_emoji() {
    let enter = |s: &str, at| apply_edit_utf16(s.into(), "newline".into(), at, at, "".into());
    let next = enter("📝\n- [x] Tea", 12).unwrap();
    assert_eq!(next.text, "📝\n- [x] Tea\n- [ ] ");
    assert_eq!(next.sel_end_utf16, 19);
    assert_eq!(enter("- [ ] Tea\n- [ ] ", 16).unwrap().text, "- [ ] Tea\n");
    assert!(enter("plain", 5).is_err());
}
