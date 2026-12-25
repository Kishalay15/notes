use notey_core::vault::Draft;
use serde_json::json;
use std::{
    fs,
    io::{Cursor, Read},
};
use tempfile::tempdir;

#[test]
fn search_rebuild_trash_and_restore() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    d.save_note(&id, "Flight", &format!("{} boardingpass", "x ".repeat(300)))
        .unwrap();
    assert_eq!(d.search("flight board").unwrap()[0].id, id);
    assert!(d.search("!!!").unwrap().is_empty());
    let db = dir.path().join(".notey/index.sqlite");
    drop(d);
    fs::write(&db, b"bad").unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    assert_eq!(d.search("boarding").unwrap().len(), 1);
    d.set_trashed(&id, true).unwrap();
    assert_ne!(d.id(), id);
    assert_eq!(d.trash().unwrap()[0].id, id);
    assert!(d.search("flight").unwrap().is_empty());
    assert!(d.select(Some(&id)).is_err());
    drop(d);
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.set_trashed(&id, false).unwrap();
    d.select(Some(&id)).unwrap();
    assert!(d.body.ends_with("boardingpass"));
    d.save("new text").unwrap();
    assert!(d.search("boarding").unwrap().is_empty());
    assert_eq!(d.search("new").unwrap().len(), 1);
}

#[test]
fn legacy_duplicates_and_zip() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    d.save("original").unwrap();
    let data =
        json!([{"id":id,"content":"hi\r\nनोट","title":"../Trip","lastModified":1734500000000i64},
                    {"id":"broken"}])
        .to_string();
    let r = d.import("web.json", &data).unwrap();
    assert_eq!((r.imported, r.errors.len()), (1, 1));
    assert_eq!(d.import("web.json", &data).unwrap().skipped, 1);
    assert_eq!(d.body, "original");
    d.import("Trip.md", "# title").unwrap();
    d.import("Trip.txt", "plain").unwrap();
    d.set_trashed(&id, true).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(d.export_zip().unwrap())).unwrap();
    assert_eq!(zip.len(), 4);
    let mut bodies = vec![];
    for i in 0..zip.len() {
        let mut item = zip.by_index(i).unwrap();
        if item.name() == "manifest.json" {
            continue;
        }
        assert!(!item.name().contains(['/', '\\']));
        let mut s = String::new();
        item.read_to_string(&mut s).unwrap();
        bodies.push(s);
    }
    bodies.sort();
    assert_eq!(bodies, ["# title", "hi\nनोट", "plain"]);
}

#[test]
#[ignore = "performance fixture"]
fn ten_thousand_notes() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let data=(1..10000).map(|i|json!({"id":uuid::Uuid::now_v7().to_string(),"title":format!("Meeting {i}"),"content":format!("notes topic{i}"),"lastModified":1734500000000i64})).collect::<Vec<_>>();
    assert_eq!(
        d.import("bulk.json", &json!(data).to_string())
            .unwrap()
            .imported,
        9999
    );
    d.save(&"a".repeat(20000)).unwrap();
    drop(d);
    let start = std::time::Instant::now();
    let mut d = Draft::open_editor(dir.path(), "test").unwrap();
    eprintln!("active note open (20k) {:?}", start.elapsed());
    let start = std::time::Instant::now();
    d.finish_checks().unwrap();
    eprintln!("background checks {:?}", start.elapsed());
    let start = std::time::Instant::now();
    assert_eq!(d.search("topic9876").unwrap().len(), 1);
    eprintln!("initial rebuild + query {:?}", start.elapsed());
    let start = std::time::Instant::now();
    for _ in 0..100 {
        assert_eq!(d.search("topic9876").unwrap().len(), 1);
    }
    eprintln!("mean warm query {:?}", start.elapsed() / 100);
    d.save("changedneedle").unwrap();
    let start = std::time::Instant::now();
    assert_eq!(d.search("changedneedle").unwrap().len(), 1);
    eprintln!("query after edit {:?}", start.elapsed());
    let id = d.id().to_owned();
    let start = std::time::Instant::now();
    d.set_trashed(&id, true).unwrap();
    assert!(d.search("changedneedle").unwrap().is_empty());
    d.set_trashed(&id, false).unwrap();
    assert_eq!(d.search("changedneedle").unwrap().len(), 1);
    eprintln!("trash + restore with queries {:?}", start.elapsed());
}

#[test]
fn damaged_body_survives_in_quarantine_and_missing_body_is_reported() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let missing = dir.path().join(format!("notes/{}.md", d.id()));
    d.save("first").unwrap();
    d.select(None).unwrap();
    let bad = dir.path().join(format!("notes/{}.md", d.id()));
    drop(d);
    fs::remove_file(&missing).unwrap();
    fs::write(&bad, [0xff, 0xfe]).unwrap();
    let d = Draft::open(dir.path(), "test").unwrap();
    assert!(d.problems().iter().any(|s| s.contains("Missing body")));
    assert!(d.problems().iter().any(|s| s.contains("Unreadable")));
    assert!(missing.exists());
    assert_eq!(d.list().unwrap().len(), 1);
    assert!(
        fs::read_dir(dir.path().join("quarantine"))
            .unwrap()
            .any(|p| fs::read(p.unwrap().path()).unwrap() == [0xff, 0xfe])
    );
}

#[test]
fn exact_retention_boundary_and_external_restore() {
    use std::time::{Duration, SystemTime};
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    d.save("archived").unwrap();
    d.set_trashed(&id, true).unwrap();
    let path = dir.path().join(format!("meta/{id}.json"));
    let v: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let deleted = SystemTime::from(
        chrono::DateTime::parse_from_rfc3339(v["deletedAt"].as_str().unwrap()).unwrap(),
    );
    let expiry = deleted + Duration::from_secs(30 * 86400);
    assert_eq!(
        d.expire_trash(expiry - Duration::from_millis(1)).unwrap(),
        0
    );
    assert_eq!(d.expire_trash(expiry).unwrap(), 1);
    assert!(!path.exists());
    assert!(!dir.path().join(format!("notes/{id}.md")).exists());
    let edited = d.id().to_owned();
    d.set_trashed(&edited, true).unwrap();
    fs::write(dir.path().join(format!("notes/{edited}.md")), "changed").unwrap();
    assert_eq!(
        d.expire_trash(expiry + Duration::from_secs(600)).unwrap(),
        0
    );
    drop(d);
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.select(Some(&edited)).unwrap();
    assert_eq!(d.body, "changed");
}

#[test]
fn backup_round_trip() {
    let a = tempdir().unwrap();
    let b = tempdir().unwrap();
    let mut d = Draft::open(a.path(), "a").unwrap();
    let id = d.id().to_owned();
    d.save_note(&id, "Title / 📝", "body").unwrap();
    let bytes = d.export_zip().unwrap();
    let mut copy = Draft::open(b.path(), "b").unwrap();
    assert_eq!(copy.restore(Cursor::new(&bytes)).unwrap().imported, 1);
    copy.select(Some(&id)).unwrap();
    assert_eq!(copy.title(), "Title / 📝");
    assert_eq!(copy.body, "body");
    assert_eq!(copy.restore(Cursor::new(&bytes)).unwrap().skipped, 1);
    copy.save("edited").unwrap();
    assert_eq!(copy.restore(Cursor::new(&bytes)).unwrap().imported, 1);
    assert_eq!(copy.body, "edited");
    assert!(copy.restore(Cursor::new(&bytes[..30])).is_err());
}

#[test]
fn pending_import_replays_before_recovery() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.import("Work.md", "hello").unwrap();
    let id = d
        .list()
        .unwrap()
        .into_iter()
        .find(|e| e.title == "Work")
        .unwrap()
        .id;
    let meta = dir.path().join(format!("meta/{id}.json"));
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&meta).unwrap()).unwrap();
    fs::write(
        dir.path().join(".notey/import.pending"),
        json!({"metadata":value,"body":"hello"}).to_string(),
    )
    .unwrap();
    fs::remove_file(meta).unwrap();
    drop(d);
    let d = Draft::open(dir.path(), "test").unwrap();
    assert_eq!(
        d.list()
            .unwrap()
            .iter()
            .filter(|e| e.title == "Work")
            .count(),
        1
    );
    assert!(d.problems().is_empty());
}

#[test]
fn deferred_checks_and_cards() {
    let t = tempdir().unwrap();
    let mut d = Draft::open(t.path(), "test").unwrap();
    d.save("active").unwrap();
    d.import("next.md", "second").unwrap();
    drop(d);
    let mut d = Draft::open_editor(t.path(), "test").unwrap();
    assert_eq!(d.body, "active");
    assert_eq!(d.cards().unwrap().len(), 2);
    let id = d.id().to_owned();
    d.set_trashed(&id, true).unwrap();
    assert_eq!(d.trash_count().unwrap(), 1);
    assert_eq!(d.cards().unwrap().len(), 1);
    d.set_trashed(&id, false).unwrap();
    assert_eq!(d.trash_count().unwrap(), 0);
}

#[test]
fn legacy_zip_and_unsafe_member() {
    use std::io::Write;
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    for name in ["../bad.md", "old.md"] {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        z.write_all(b"Legacy").unwrap();
        let data = z.finish().unwrap();
        if name == "old.md" {
            assert_eq!(d.restore(data.clone()).unwrap().imported, 1);
            assert_eq!(d.restore(data).unwrap().skipped, 1);
        } else {
            assert!(d.restore(data).is_err());
        }
    }
}

#[test]
fn legacy_import_preserves_renames_and_long_titles_once() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    let id = d.id().to_owned();
    d.save_note(&id, "local", "text").unwrap();
    let data = json!([
        {"id":id,"title":"local","content":"text","lastModified":1},
        {"id":id,"title":"renamed","content":"text","lastModified":1},
        {"id":id,"title":"📝".repeat(200),"content":"different","lastModified":1}
    ])
    .to_string();
    let report = d.import("web.json", &data).unwrap();
    assert_eq!(
        (report.imported, report.skipped, report.errors.len()),
        (2, 1, 0)
    );
    let notes = d.list().unwrap();
    assert!(notes.iter().any(|n| n.title == "renamed (imported)"));
    assert!(
        notes
            .iter()
            .any(|n| n.title == format!("{} (imported)", "📝".repeat(189)))
    );
    assert_eq!(d.import("web.json", &data).unwrap().skipped, 3);
    assert_eq!(d.title(), "local");
}

#[test]
fn a_bad_import_record_never_locks_the_notes() {
    let dir = tempdir().unwrap();
    let pending = dir.path().join(".notey/import.pending");
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.save("mine").unwrap();
    d.import("Work.md", "hello").unwrap();
    let id = d
        .cards()
        .unwrap()
        .into_iter()
        .find(|e| e.title == "Work")
        .unwrap()
        .id;
    let meta = fs::read(dir.path().join(format!("meta/{id}.json"))).unwrap();
    let meta: serde_json::Value = serde_json::from_slice(&meta).unwrap();
    d.select(Some(&id)).unwrap();
    d.save("hello, edited").unwrap();
    let clash = json!({"metadata":meta,"body":"hello"}).to_string();
    for record in [clash.as_str(), "", "{}"] {
        drop(d);
        fs::write(&pending, record).unwrap();
        d = Draft::open_editor(dir.path(), "test").unwrap();
        assert_eq!(d.body, "hello, edited");
        assert_eq!(d.problems().len(), 1, "{:?}", d.problems());
        assert!(!pending.exists());
        assert_eq!(d.cards().unwrap().len(), 2);
    }
}

#[cfg(unix)]
#[test]
fn an_import_waits_when_it_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let pending = dir.path().join(".notey/import.pending");
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.save("mine").unwrap();
    // Reopening quickly relies on the remembered note.
    let mine = d.id().to_owned();
    let lock = |mode| {
        let folder = dir.path().join("meta");
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(0o555);
    let report = d.import("Work.md", "hello").unwrap();
    assert_eq!(report.errors.len(), 1);
    drop(d);
    let mut d = Draft::open_editor(dir.path(), "test").unwrap();
    assert_eq!((d.id(), d.body.as_str()), (mine.as_str(), "mine"));
    assert_eq!(d.cards().unwrap().len(), 1);
    assert!(pending.exists());
    drop(d);
    lock(0o755);
    let mut d = Draft::open_editor(dir.path(), "test").unwrap();
    assert!(d.cards().unwrap().iter().any(|e| e.title == "Work"));
    assert!(d.problems().is_empty() && !pending.exists());
}

#[test]
fn blank_notes_belong_to_today_and_are_reused() {
    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    d.save("Today I went out").unwrap();
    let old = d.id().to_owned();
    d.set_date(&old, "2020-03-05").unwrap();
    d.select(None).unwrap();
    let blank = d.id().to_owned();
    d.select(None).unwrap();
    assert_eq!(d.id(), blank);
    let path = dir.path().join(format!("meta/{blank}.json"));
    let mut meta: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    meta["createdAt"] = "2020-01-01T12:00:00.000Z".into();
    drop(d);
    fs::write(&path, meta.to_string()).unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();
    for day in [
        d.cards()
            .unwrap()
            .iter()
            .find(|e| e.id == blank)
            .unwrap()
            .date
            .clone(),
        d.list()
            .unwrap()
            .iter()
            .find(|e| e.id == blank)
            .unwrap()
            .date
            .clone(),
    ] {
        assert_eq!(day, notey_core::vault::today().to_string());
    }
    // The word alone means the day. With other words it is an ordinary search.
    let found = |d: &mut Draft, q| {
        d.search(q)
            .unwrap()
            .into_iter()
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(found(&mut d, "Today"), [blank.clone()]);
    assert!(found(&mut d, "yesterday").is_empty());
    assert_eq!(found(&mut d, "today went"), [old.clone()]);
    // Moving the only blank note to Trash still opens another note.
    d.select(Some(&blank)).unwrap();
    d.set_trashed(&old, true).unwrap();
    d.set_trashed(&blank, true).unwrap();
    assert_ne!(d.id(), blank);
}
