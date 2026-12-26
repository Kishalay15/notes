use notey_ffi::{
    EditHistory, FormatButton, LocalDraft, TextSpan, active_format, editor_blocks, press_button,
    show_text, toggle_task, type_text,
};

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
    let enter =
        |s: &str, start, new: &str| type_text(s.into(), start, start + 3, new.into(), 4, None);
    let next = enter("📝\n- [x] Tea", 9, "Tea\n").unwrap();
    assert_eq!(next.text, "📝\n- [x] Tea\n- [ ] ");
    assert_eq!((next.start, next.end), (19, 19));
    // An offset inside the emoji is refused.
    assert!(enter("📝\n- [x] Tea", 1, "Tea\n").is_err());
}

#[test]
fn shown_text_round_trips_after_emoji() {
    let source = "📝 **bö**";
    let shown = show_text(source.into(), false);
    assert_eq!(shown.text, "📝 bö");
    assert!(shown.runs[1].styles.bold);
    let shifts: Vec<_> = shown.shifts.iter().map(|s| (s.shown, s.source)).collect();
    assert_eq!(shifts, [(0, 0), (4, 6)]);
    let e = type_text(source.into(), 0, 9, "📝 bö x".into(), 7, None).unwrap();
    assert_eq!((e.text.as_str(), e.start), ("📝 **bö x**", 9));
    assert!(e.typing.unwrap().bold);
}

#[test]
fn buttons_use_utf16_selections() {
    let span = |start, end| Some(TextSpan { start, end });
    let source = "📝 Tea\n- a";
    let e = press_button(source.into(), span(3, 6), None, FormatButton::Bold).unwrap();
    assert_eq!(e.text, "📝 **Tea**\n- a");
    assert_eq!((e.start, e.end), (3, 8));
    assert!(active_format(e.text, span(5, 8), None).styles.bold);
    let active = active_format(source.into(), span(10, 10), None);
    assert!(active.line == Some(FormatButton::Bullets) && !active.can_move_in);
    let link = FormatButton::Link {
        url: "example.com".into(),
    };
    let e = press_button(source.into(), None, None, link).unwrap();
    assert!(
        e.text
            .ends_with("- a[https://example.com](https://example.com)"),
        "{}",
        e.text
    );
    assert!(press_button(source.into(), span(1, 1), None, FormatButton::Bold).is_err());
}

#[test]
fn signs_are_drawn_but_not_typed() {
    let source = "- a **b**\n1. c\n---\nd";
    let shown = show_text(source.into(), false);
    assert_eq!(shown.text, "a b\nc\n\nd");
    let drawn: String = shown.runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(drawn, format!("• a b\n1. c\n{}\nd", "─".repeat(24)));
    let signs: Vec<_> = shown.signs.iter().map(|s| (s.at, s.length)).collect();
    assert_eq!(signs, [(0, 2), (4, 3), (6, 24)]);
    let shifts: Vec<_> = shown.shifts.iter().map(|s| (s.shown, s.source)).collect();
    assert_eq!(
        shifts,
        [(0, 0), (0, 2), (3, 7), (4, 10), (4, 13), (6, 15), (6, 18)]
    );

    let edit = |source: &str, new: &str, caret| {
        let end = source.encode_utf16().count() as u32;
        let e = type_text(source.into(), 0, end, new.into(), caret, None).unwrap();
        (e.text, e.start)
    };
    // Enter leaves exactly what the keyboard typed.
    let (text, at) = edit("- gas", "gas\n", 4);
    assert_eq!((text.as_str(), at), ("- gas\n- ", 8));
    assert_eq!(show_text(text, false).text, "gas\n");
    let (text, at) = edit("- gas\n- ", "gas\ns", 5);
    assert_eq!((text.as_str(), at), ("- gas\n- s", 9));
    // Backspace takes the sign first, then the line break.
    assert_eq!(edit("- a\n- b", "ab", 1), ("- a\nb".into(), 4));
    assert_eq!(edit("- a\nb", "ab", 1), ("- ab".into(), 3));
    assert_eq!(edit("a\n---\nb", "a\nb", 2).0, "a\nb");
    assert_eq!(
        edit("- 📝 a\n- teh", "📝 a\nthe ", 9),
        ("- 📝 a\n- the ".into(), 13)
    );
}
