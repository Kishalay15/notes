use notey_core::vault::Draft;
use serde_json::Value;
use std::{fs, path::Path};
use tempfile::tempdir;

fn new_note(d: &mut Draft, title: &str, body: &str) -> String {
    d.select(None).unwrap();
    let id = d.id().to_owned();
    d.save_note(&id, title, body).unwrap();
    id
}

fn edit_meta(root: &Path, id: &str, f: impl FnOnce(&mut Value)) {
    let path = root.join(format!("meta/{id}.json"));
    let mut meta: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    f(&mut meta);
    fs::write(&path, serde_json::to_vec_pretty(&meta).unwrap()).unwrap();
}

#[test]
fn delete_forever_removes_only_trashed_local_note() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let active = d.id().to_owned();
    d.save_note(&active, "Active", "keep me").unwrap();
    let trashed = new_note(&mut d, "Trashed", "remove me");
    d.set_trashed(&trashed, true).unwrap();

    assert!(d.delete_forever(&active).is_err());
    assert!(dir.path().join(format!("notes/{active}.md")).exists());
    assert!(dir.path().join(format!("meta/{active}.json")).exists());

    d.delete_forever(&trashed).unwrap();
    assert!(!dir.path().join(format!("notes/{trashed}.md")).exists());
    assert!(!dir.path().join(format!("meta/{trashed}.json")).exists());
    assert_eq!(d.trash().unwrap().len(), 0);

    drop(d);
    let reopened = Draft::open(dir.path(), "test").unwrap();
    assert_eq!(reopened.id(), active);
    assert_eq!(reopened.body, "keep me");
}

#[test]
fn delete_forever_refuses_modified_or_synced_or_attached_note() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let active = d.id().to_owned();
    d.save_note(&active, "Active", "stay").unwrap();

    let modified = new_note(&mut d, "Modified", "before");
    let synced = new_note(&mut d, "Synced", "cloud");
    let attached = new_note(&mut d, "Attached", "file");

    for id in [&modified, &synced, &attached] {
        d.set_trashed(id, true).unwrap();
    }

    fs::write(dir.path().join(format!("notes/{modified}.md")), "after").unwrap();
    edit_meta(dir.path(), &synced, |m| {
        m["syncMode"] = "drive".into();
    });
    edit_meta(dir.path(), &attached, |m| {
        m["attachments"] = serde_json::json!([{}]);
    });

    for id in [&modified, &synced, &attached] {
        assert!(d.delete_forever(id).is_err(), "expected Err for {id}");
        assert!(dir.path().join(format!("notes/{id}.md")).exists());
        assert!(dir.path().join(format!("meta/{id}.json")).exists());
    }
    assert_eq!(
        fs::read_to_string(dir.path().join(format!("notes/{modified}.md"))).unwrap(),
        "after"
    );
}

#[test]
fn empty_trash_purges_eligible_and_returns_count() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let active = d.id().to_owned();
    d.save_note(&active, "Active", "stay").unwrap();

    let gone1 = new_note(&mut d, "Gone 1", "one");
    let gone2 = new_note(&mut d, "Gone 2", "two");
    let modified = new_note(&mut d, "Modified", "before");

    for id in [&gone1, &gone2, &modified] {
        d.set_trashed(id, true).unwrap();
    }
    fs::write(dir.path().join(format!("notes/{modified}.md")), "after").unwrap();

    assert_eq!(d.empty_trash().unwrap(), 2);

    for id in [&gone1, &gone2] {
        assert!(!dir.path().join(format!("notes/{id}.md")).exists());
        assert!(!dir.path().join(format!("meta/{id}.json")).exists());
    }
    for id in [&active, &modified] {
        assert!(dir.path().join(format!("notes/{id}.md")).exists());
        assert!(dir.path().join(format!("meta/{id}.json")).exists());
    }
    assert_eq!(
        fs::read_to_string(dir.path().join(format!("notes/{modified}.md"))).unwrap(),
        "after"
    );
}

#[test]
fn block_type_switches_and_checklist_round_trip() {
    use notey_core::edit::{BlockKind, set_block};

    let cases = [
        (BlockKind::Heading(1), "# item"),
        (BlockKind::Heading(2), "## item"),
        (BlockKind::Heading(3), "### item"),
        (BlockKind::Quote, "> item"),
        (BlockKind::BulletList, "- item"),
        (BlockKind::NumberedList, "1. item"),
        (BlockKind::Checklist, "- [ ] item"),
        (BlockKind::Paragraph, "item"),
    ];
    let mut cur = "item".to_owned();
    for (kind, expected) in cases {
        cur = set_block(&cur, 0, kind).unwrap().0;
        assert_eq!(cur, expected);
    }

    // Preserves indentation, CRLF, and strips varied prefixes
    let mut cur = "  - [X] é\r\n  12. num\r\n  * star".to_owned();
    for (line, kind, expected) in [
        (
            0,
            BlockKind::Heading(2),
            ("  ## é\r\n  12. num\r\n  * star", 7),
        ),
        (1, BlockKind::Quote, ("  ## é\r\n  > num\r\n  * star", 16)),
        (2, BlockKind::Paragraph, ("  ## é\r\n  > num\r\n  star", 24)),
    ] {
        let (text, caret) = set_block(&cur, line, kind).unwrap();
        assert_eq!((text.as_str(), caret), expected);
        cur = text;
    }

    let fenced = set_block("# hello\nnext", 0, BlockKind::CodeBlock).unwrap();
    assert_eq!(fenced.0, "```\nhello\n```\nnext");
    for (source, line, kind) in [
        ("abc", 0, BlockKind::Heading(0)),
        ("abc", 0, BlockKind::Heading(4)),
        ("abc", 1, BlockKind::Quote),
        ("```\na\n```", 1, BlockKind::Quote),
    ] {
        assert!(set_block(source, line, kind).is_err());
    }
}

#[test]
fn missing_or_corrupt_index_rebuilds_cleanly() {
    use std::collections::BTreeSet;

    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();

    let first = d.id().to_owned();
    d.save_note(&first, "Active 1", "rebuildtoken alpha")
        .unwrap();
    let mut active_ids = BTreeSet::from([first]);
    for i in 2..=5 {
        let id = new_note(
            &mut d,
            &format!("Active {i}"),
            &format!("rebuildtoken item {i}"),
        );
        active_ids.insert(id);
    }
    let trashed = new_note(&mut d, "Trashed 1", "rebuildtoken gone");
    d.set_trashed(&trashed, true).unwrap();

    // Ensure index exists before corrupting/removing it.
    assert_eq!(d.trash_count().unwrap(), 1);
    drop(d);

    let all_ids: Vec<String> = active_ids
        .iter()
        .cloned()
        .chain(std::iter::once(trashed))
        .collect();
    let originals: Vec<(String, Vec<u8>, Vec<u8>)> = all_ids
        .iter()
        .map(|id| {
            let md = fs::read(dir.path().join(format!("notes/{id}.md"))).unwrap();
            let meta = fs::read(dir.path().join(format!("meta/{id}.json"))).unwrap();
            (id.clone(), md, meta)
        })
        .collect();

    let index_path = dir.path().join(".notey/index.sqlite");

    // Case A: corrupt index file
    fs::write(&index_path, b"not a sqlite database").unwrap();
    let mut reopened = Draft::open(dir.path(), "test").unwrap();
    let found_a: BTreeSet<String> = reopened
        .search("rebuildtoken")
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(found_a, active_ids);
    assert_eq!(reopened.trash_count().unwrap(), 1);
    for (id, orig_md, orig_meta) in &originals {
        assert_eq!(
            fs::read(dir.path().join(format!("notes/{id}.md"))).unwrap(),
            *orig_md,
            "md changed for {id} after corrupt index rebuild"
        );
        assert_eq!(
            fs::read(dir.path().join(format!("meta/{id}.json"))).unwrap(),
            *orig_meta,
            "meta changed for {id} after corrupt index rebuild"
        );
    }
    drop(reopened);

    // Case B: missing index file
    fs::remove_file(&index_path).unwrap();
    let mut reopened = Draft::open(dir.path(), "test").unwrap();
    let found_b: BTreeSet<String> = reopened
        .search("rebuildtoken")
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(found_b, active_ids);
    assert_eq!(reopened.trash_count().unwrap(), 1);
    for (id, orig_md, orig_meta) in &originals {
        assert_eq!(
            fs::read(dir.path().join(format!("notes/{id}.md"))).unwrap(),
            *orig_md,
            "md changed for {id} after missing index rebuild"
        );
        assert_eq!(
            fs::read(dir.path().join(format!("meta/{id}.json"))).unwrap(),
            *orig_meta,
            "meta changed for {id} after missing index rebuild"
        );
    }
}

#[test]
fn block_type_works_on_an_empty_last_line() {
    use notey_core::edit::{BlockKind, set_block};
    let heading = |source: &str, line| {
        let kind = BlockKind::Heading(1);
        set_block(source, line, kind).map(|r| r.0)
    };
    assert_eq!(heading("", 0).unwrap(), "# ");
    assert_eq!(heading("a\n", 1).unwrap(), "a\n# ");
    assert_eq!(heading("```\na\n```\n", 3).unwrap(), "```\na\n```\n# ");
    assert!(heading("```\na\n", 2).is_err());
    assert!(heading("a\n", 2).is_err());
}
