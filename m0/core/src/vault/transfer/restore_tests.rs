use super::*;
use tempfile::tempdir;

fn backup() -> Cursor<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in ["a.md", "b.md"] {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(&[b'x'; 16384]).unwrap();
    }
    zip.finish().unwrap()
}

#[test]
fn restore_checks_combined_size_before_writing() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "a").unwrap();
    let err = draft.restore_with_space(backup(), 48 * 1024).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::StorageFull);
    assert_eq!(draft.restore(backup()).unwrap().imported, 2);
    assert_eq!(draft.restore_with_space(backup(), 0).unwrap().skipped, 2);
}

#[test]
fn restore_reports_progress_and_cause_when_publish_fails() {
    let dir = tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "a").unwrap();
    fs::write(dir.path().join(".notey/import.pending"), "").unwrap();
    let err = draft.restore(backup()).unwrap_err().to_string();
    assert!(err.contains("0 of 2"), "{err}");
    assert!(err.contains("pending import"), "{err}");
}
