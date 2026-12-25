use notey_core::vault::Draft;
use std::fs;
use tempfile::tempdir;

#[test]
fn rejected_edits_preserve_the_last_valid_revision() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();
    let id = draft.id().to_owned();
    let title = "📝".repeat(200);
    draft.save_note(&id, &title, "a\r\nb\rc").unwrap();
    for invalid in [format!("{title}x"), "a\nb".into(), "a\rb".into()] {
        assert!(draft.save_note(&id, &invalid, "lost").is_err());
    }
    assert!(draft.save(&"x".repeat(2_000_001)).is_err());
    assert_eq!(draft.body, "a\nb\nc");
    drop(draft);
    let reopened = Draft::open(dir.path(), "test").unwrap();
    assert_eq!(reopened.title(), title);
    assert_eq!(reopened.body, "a\nb\nc");
}

#[test]
fn delayed_save_after_switch_cannot_overwrite_either_note() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();
    let first = draft.id().to_owned();
    draft.save("first").unwrap();
    draft.select(None).unwrap();
    draft.save("second").unwrap();
    assert!(draft.save_note(&first, "stale", "late edit").is_err());
    assert_eq!(draft.body, "second");
    draft.select(Some(&first)).unwrap();
    assert_eq!(draft.body, "first");
}

#[test]
fn external_changes_to_either_file_are_kept_as_their_own_note() {
    for change_body in [true, false] {
        let dir = tempdir().unwrap();
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        draft.save("original").unwrap();
        let id = draft.id().to_owned();
        let body = dir.path().join(format!("notes/{id}.md"));
        let meta = dir.path().join(format!("meta/{id}.json"));
        if change_body {
            fs::write(&body, "external").unwrap();
        } else {
            let mut data: serde_json::Value =
                serde_json::from_slice(&fs::read(&meta).unwrap()).unwrap();
            data["title"] = "external".into();
            fs::write(&meta, data.to_string()).unwrap();
        }
        // Nothing typed: moving on must work and must not touch the other version.
        let before = [fs::read(&body).unwrap(), fs::read(&meta).unwrap()];
        draft.save_note(&id, "", "original").unwrap();
        assert_eq!([fs::read(&body).unwrap(), fs::read(&meta).unwrap()], before);

        draft.save_note(&id, "local", "local").unwrap();
        draft.save_note(&id, "local", "local, more").unwrap();
        assert_eq!(fs::read_to_string(&body).unwrap(), "local, more");
        assert_eq!(draft.problems().len(), 1);
        let cards = draft.cards().unwrap();
        assert_eq!(cards.len(), 2);
        let other = cards.iter().find(|c| c.id != id).unwrap();
        let (title, text) = if change_body {
            (" (changed outside)", "external")
        } else {
            ("external (changed outside)", "original")
        };
        assert_eq!(
            (other.title.as_str(), other.excerpt.as_str()),
            (title, text)
        );
    }
}

#[test]
fn a_note_deleted_or_garbled_elsewhere_still_saves() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();
    draft.save("one").unwrap();
    let id = draft.id().to_owned();
    let body = dir.path().join(format!("notes/{id}.md"));
    fs::remove_file(&body).unwrap();
    fs::remove_file(dir.path().join(format!("meta/{id}.json"))).unwrap();
    draft.save_note(&id, "Renamed", "one").unwrap();
    assert_eq!(fs::read_to_string(&body).unwrap(), "one");
    fs::write(&body, [0xff, 0xfe, b'x']).unwrap();
    draft.save("two").unwrap();
    assert_eq!(fs::read_to_string(&body).unwrap(), "two");
    assert!(
        fs::read_dir(dir.path().join("quarantine"))
            .unwrap()
            .any(|f| fs::read(f.unwrap().path()).unwrap() == [0xff, 0xfe, b'x'])
    );
    assert_eq!(draft.cards().unwrap().len(), 1);
}

#[test]
fn copies_left_by_sync_tools_hide_nothing() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();
    draft.save("hello").unwrap();
    let meta = dir.path().join(format!("meta/{}", draft.id()));
    fs::copy(
        meta.with_extension("json"),
        format!("{}-LAPTOP.json", meta.display()),
    )
    .unwrap();
    assert_eq!(draft.cards().unwrap().len(), 1);
    assert_eq!(draft.search("hello").unwrap().len(), 1);
    draft.export_zip().unwrap();
    assert_eq!(draft.import("a.md", "a").unwrap().imported, 1);
}

#[test]
fn retry_after_body_commit_repairs_metadata_and_search() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();
    draft.save("before").unwrap();
    draft.prepare_search().unwrap();
    // Recreate the state after the body was committed but metadata failed.
    draft.body = "after".into();
    fs::write(
        dir.path().join(format!("notes/{}.md", draft.id())),
        &draft.body,
    )
    .unwrap();
    draft.save("after").unwrap();
    assert_eq!(draft.search("after").unwrap().len(), 1);
    assert!(draft.search("before").unwrap().is_empty());
    draft.export_zip().unwrap();
}

#[test]
fn save_note_preserves_future_metadata_fields() {
    let dir = tempdir().unwrap();
    let id = {
        let mut draft = Draft::open(dir.path(), "test").unwrap();
        let id = draft.id().to_owned();
        draft.save_note(&id, "Initial", "old body").unwrap();
        id
    };
    let meta_path = dir.path().join(format!("meta/{id}.json"));
    let mut data: serde_json::Value =
        serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    let old_hash = data["contentHash"].clone();
    data["labels"] = serde_json::json!(["work"]);
    data["pinned"] = serde_json::json!(true);
    data["origin"] = serde_json::json!("legacy-web");
    fs::write(&meta_path, serde_json::to_vec_pretty(&data).unwrap()).unwrap();

    let mut reopened = Draft::open(dir.path(), "test").unwrap();
    reopened.save_note(&id, "Renamed", "new body").unwrap();
    drop(reopened);

    let updated: serde_json::Value =
        serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    assert_eq!(updated["labels"], serde_json::json!(["work"]));
    assert_eq!(updated["pinned"], serde_json::json!(true));
    assert_eq!(updated["origin"], serde_json::json!("legacy-web"));
    assert_eq!(updated["title"], "Renamed");
    assert_ne!(updated["contentHash"], old_hash);
}

#[test]
fn export_note_markdown_sanitizes_title_and_handles_blank() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "test").unwrap();

    let trip_id = draft.id().to_owned();
    let trip_body = "# Trip\n\nPack passport.";
    draft
        .save_note(&trip_id, "Trip: 2026/05 *final*?", trip_body)
        .unwrap();
    let (name, body) = draft.export_note_markdown(&trip_id).unwrap();
    assert_eq!(name, "Trip- 2026-05 -final--.md");
    let disk = fs::read(dir.path().join(format!("notes/{trip_id}.md"))).unwrap();
    assert_eq!(body.as_bytes(), disk.as_slice());

    draft.select(None).unwrap();
    let blank_id = draft.id().to_owned();
    draft.save_note(&blank_id, "   ", "blank title").unwrap();
    let (blank_name, blank_body) = draft.export_note_markdown(&blank_id).unwrap();
    assert_eq!(blank_name, "Untitled.md");
    assert_eq!(blank_body, "blank title");

    draft.select(None).unwrap();
    let long_id = draft.id().to_owned();
    draft
        .save_note(&long_id, &"a".repeat(150), "long title")
        .unwrap();
    let (long_name, long_body) = draft.export_note_markdown(&long_id).unwrap();
    assert_eq!(long_name, format!("{}.md", "a".repeat(120)));
    assert_eq!(long_name.chars().count(), 123);
    assert_eq!(long_body, "long title");

    assert!(draft.export_note_markdown("not-a-uuid").is_err());
    assert!(
        draft
            .export_note_markdown("00000000-0000-0000-0000-000000000000")
            .is_err()
    );
}
