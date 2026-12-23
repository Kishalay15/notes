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
fn inline_toggle_wraps_and_unwraps_without_nesting() {
    use notey_core::edit::{EditCommand, Style, apply};

    for (style, marker) in [
        (Style::Bold, "**"),
        (Style::Italic, "*"),
        (Style::Strike, "~~"),
        (Style::Code, "`"),
    ] {
        let wrapped = apply(
            "say hello world",
            EditCommand::ToggleInline {
                start: 4,
                end: 9,
                style,
            },
        )
        .unwrap();
        assert_eq!(wrapped.text, format!("say {marker}hello{marker} world"));
        let ml = marker.len();
        assert_eq!((wrapped.sel_start, wrapped.sel_end), (4 + ml, 9 + ml));

        // Unwrap via inner selection (markers immediately outside [start..end])
        let unwrapped_outer = apply(
            &wrapped.text,
            EditCommand::ToggleInline {
                start: wrapped.sel_start,
                end: wrapped.sel_end,
                style,
            },
        )
        .unwrap();
        assert_eq!(unwrapped_outer.text, "say hello world");
        assert_eq!((unwrapped_outer.sel_start, unwrapped_outer.sel_end), (4, 9));

        // Unwrap via full selection (markers inside [start..end])
        let unwrapped_inner = apply(
            &wrapped.text,
            EditCommand::ToggleInline {
                start: 4,
                end: 9 + 2 * ml,
                style,
            },
        )
        .unwrap();
        assert_eq!(unwrapped_inner.text, "say hello world");
        assert_eq!((unwrapped_inner.sel_start, unwrapped_inner.sel_end), (4, 9));
    }

    // Italic must not misread **bold** as italic
    let bold_plus_italic = apply(
        "**bold**",
        EditCommand::ToggleInline {
            start: 2,
            end: 6,
            style: Style::Italic,
        },
    )
    .unwrap();
    assert_eq!(bold_plus_italic.text, "***bold***");
    assert_eq!((bold_plus_italic.sel_start, bold_plus_italic.sel_end), (3, 7));

    let back_to_bold = apply(
        &bold_plus_italic.text,
        EditCommand::ToggleInline {
            start: 3,
            end: 7,
            style: Style::Italic,
        },
    )
    .unwrap();
    assert_eq!(back_to_bold.text, "**bold**");
    assert_eq!((back_to_bold.sel_start, back_to_bold.sel_end), (2, 6));

    // Unwrapping bold on ***bold*** leaves *bold*
    let italic_only = apply(
        &bold_plus_italic.text,
        EditCommand::ToggleInline {
            start: 3,
            end: 7,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(italic_only.text, "*bold*");
    assert_eq!((italic_only.sel_start, italic_only.sel_end), (1, 5));

    // Empty cursor wraps and unwraps cleanly
    let empty_wrap = apply(
        "",
        EditCommand::ToggleInline {
            start: 0,
            end: 0,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(empty_wrap.text, "****");
    assert_eq!((empty_wrap.sel_start, empty_wrap.sel_end), (2, 2));
    let empty_unwrap = apply(
        &empty_wrap.text,
        EditCommand::ToggleInline {
            start: 2,
            end: 2,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(empty_unwrap.text, "");
}

#[test]
fn inline_toggle_preserves_unicode_and_crlf() {
    use notey_core::edit::{EditCommand, Style, apply};

    let src = "नोट 📝 hello\r\nsecond";
    // Char indices: न(0) ो(1) ट(2) ' '(3) 📝(4) ' '(5) h(6)..o(10) \r(11) \n(12) s(13)..d(18)
    let r = apply(
        src,
        EditCommand::ToggleInline {
            start: 6,
            end: 11,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(r.text, "नोट 📝 **hello**\r\nsecond");
    assert_eq!((r.sel_start, r.sel_end), (8, 13));

    let back = apply(
        &r.text,
        EditCommand::ToggleInline {
            start: r.sel_start,
            end: r.sel_end,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(back.text, src);

    let emoji = apply(
        src,
        EditCommand::ToggleInline {
            start: 4,
            end: 5,
            style: Style::Code,
        },
    )
    .unwrap();
    assert_eq!(emoji.text, "नोट `📝` hello\r\nsecond");
}

#[test]
fn inline_toggle_and_block_ops_respect_code_fences() {
    use notey_core::edit::{BlockKind, EditCommand, Style, apply};

    let src = "before\n```\n- [ ] code\n```\nafter";
    // Lines: 0="before\n" (0..7), 1="```\n" (7..11), 2="- [ ] code\n" (11..22), 3="```\n" (22..26), 4="after" (26..31)
    assert!(
        apply(
            src,
            EditCommand::ToggleInline {
                start: 17,
                end: 21,
                style: Style::Bold,
            }
        )
        .is_err()
    );
    // Selection overlapping fence boundary
    assert!(
        apply(
            src,
            EditCommand::ToggleInline {
                start: 0,
                end: 12,
                style: Style::Italic,
            }
        )
        .is_err()
    );
    assert!(
        apply(
            src,
            EditCommand::SetBlockType {
                line: 2,
                kind: BlockKind::Heading(1),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            src,
            EditCommand::SetBlockType {
                line: 2,
                kind: BlockKind::CodeBlock,
            }
        )
        .is_err()
    );
    assert!(apply(src, EditCommand::ToggleChecklist { line: 2 }).is_err());
    assert!(
        apply(
            src,
            EditCommand::InsertLink {
                start: 17,
                end: 21,
                url: "https://example.com".into(),
            }
        )
        .is_err()
    );

    // Outside fence still succeeds
    let ok = apply(
        src,
        EditCommand::ToggleInline {
            start: 0,
            end: 6,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert!(ok.text.starts_with("**before**\n```"));
    let ok_after = apply(
        src,
        EditCommand::SetBlockType {
            line: 4,
            kind: BlockKind::Quote,
        },
    )
    .unwrap();
    assert!(ok_after.text.ends_with("> after"));
}

#[test]
fn block_type_switches_and_checklist_round_trip() {
    use notey_core::edit::{BlockKind, EditCommand, apply};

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
        let r = apply(&cur, EditCommand::SetBlockType { line: 0, kind }).unwrap();
        assert_eq!(r.text, expected);
        cur = r.text;
    }

    // Preserves indentation, CRLF, and strips varied prefixes
    let indented = "  - [X] task\r\n  12. num\r\n  * star";
    let h2 = apply(
        indented,
        EditCommand::SetBlockType {
            line: 0,
            kind: BlockKind::Heading(2),
        },
    )
    .unwrap();
    assert_eq!(h2.text, "  ## task\r\n  12. num\r\n  * star");
    let quote = apply(
        &h2.text,
        EditCommand::SetBlockType {
            line: 1,
            kind: BlockKind::Quote,
        },
    )
    .unwrap();
    assert_eq!(quote.text, "  ## task\r\n  > num\r\n  * star");
    let para = apply(
        &quote.text,
        EditCommand::SetBlockType {
            line: 2,
            kind: BlockKind::Paragraph,
        },
    )
    .unwrap();
    assert_eq!(para.text, "  ## task\r\n  > num\r\n  star");

    // CodeBlock wraps line in ```...```
    let fenced = apply(
        "# hello\nnext",
        EditCommand::SetBlockType {
            line: 0,
            kind: BlockKind::CodeBlock,
        },
    )
    .unwrap();
    assert_eq!(fenced.text, "```\nhello\n```\nnext");

    // Checklist round trip
    let task = "- [ ] buy milk\nplain";
    let checked = apply(task, EditCommand::ToggleChecklist { line: 0 }).unwrap();
    assert_eq!(checked.text, "- [x] buy milk\nplain");
    let unchecked = apply(&checked.text, EditCommand::ToggleChecklist { line: 0 }).unwrap();
    assert_eq!(unchecked.text, task);
    assert!(apply(task, EditCommand::ToggleChecklist { line: 1 }).is_err());
}

#[test]
fn indent_outdent_enforces_3_level_list_cap() {
    use notey_core::edit::{EditCommand, apply};

    let mut cur = "- a\n- b\nplain".to_owned();
    for expected_spaces in [2, 4, 6, 6] {
        let r = apply(
            &cur,
            EditCommand::Indent {
                start_line: 0,
                end_line: 1,
            },
        )
        .unwrap();
        let pad = " ".repeat(expected_spaces);
        assert_eq!(r.text, format!("{pad}- a\n{pad}- b\nplain"));
        cur = r.text;
    }

    for expected_spaces in [4, 2, 0, 0] {
        let r = apply(
            &cur,
            EditCommand::Outdent {
                start_line: 0,
                end_line: 1,
            },
        )
        .unwrap();
        let pad = " ".repeat(expected_spaces);
        assert_eq!(r.text, format!("{pad}- a\n{pad}- b\nplain"));
        cur = r.text;
    }

    // Partial steps clamp cleanly to 6 and 0
    let clamped_up = apply(
        "     - five",
        EditCommand::Indent {
            start_line: 0,
            end_line: 0,
        },
    )
    .unwrap();
    assert_eq!(clamped_up.text, "      - five");
    let clamped_down = apply(
        " - one",
        EditCommand::Outdent {
            start_line: 0,
            end_line: 0,
        },
    )
    .unwrap();
    assert_eq!(clamped_down.text, "- one");
}

#[test]
fn insert_link_formats_canonical_markdown() {
    use notey_core::edit::{EditCommand, apply};

    let wrapped = apply(
        "see docs here",
        EditCommand::InsertLink {
            start: 4,
            end: 8,
            url: "https://example.com".into(),
        },
    )
    .unwrap();
    assert_eq!(wrapped.text, "see [docs](https://example.com) here");

    let empty = apply(
        "url: ",
        EditCommand::InsertLink {
            start: 5,
            end: 5,
            url: "https://example.com".into(),
        },
    )
    .unwrap();
    assert_eq!(empty.text, "url: [https://example.com](https://example.com)");

    for bad in ["", "   ", "https://a\nb", "https://a\rb", "https://a\0b"] {
        assert!(
            apply(
                "hi",
                EditCommand::InsertLink {
                    start: 0,
                    end: 2,
                    url: bad.into(),
                }
            )
            .is_err(),
            "expected Err for url {bad:?}"
        );
    }
}

#[test]
fn invalid_ranges_and_size_limit_fail_safely() {
    use notey_core::edit::{BlockKind, EditCommand, Style, apply};

    assert!(
        apply(
            "abc",
            EditCommand::ReplaceRange {
                start: 2,
                end: 1,
                text: "x".into(),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::InsertText {
                pos: 4,
                text: "x".into(),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::ToggleInline {
                start: 0,
                end: 4,
                style: Style::Bold,
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::InsertLink {
                start: 2,
                end: 1,
                url: "https://example.com".into(),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::SetBlockType {
                line: 0,
                kind: BlockKind::Heading(0),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::SetBlockType {
                line: 0,
                kind: BlockKind::Heading(4),
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "abc",
            EditCommand::SetBlockType {
                line: 1,
                kind: BlockKind::Quote,
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "a\nb",
            EditCommand::Indent {
                start_line: 1,
                end_line: 0,
            }
        )
        .is_err()
    );
    assert!(
        apply(
            "a\nb",
            EditCommand::Outdent {
                start_line: 0,
                end_line: 2,
            }
        )
        .is_err()
    );

    // 2_000_000 char hard limit
    let at_limit = "a".repeat(2_000_000);
    assert!(
        apply(
            &at_limit,
            EditCommand::InsertText {
                pos: 0,
                text: "x".into(),
            }
        )
        .is_err()
    );
    let still_at_limit = apply(
        &at_limit,
        EditCommand::ReplaceRange {
            start: 0,
            end: 1,
            text: "b".into(),
        },
    )
    .unwrap();
    assert!(still_at_limit.text.starts_with('b'));
}

#[test]
fn inline_toggle_rejects_multi_span_unwrap() {
    use notey_core::edit::{EditCommand, Style, apply};

    for (src, start, end, style) in [
        ("**a** and **b**", 0, 15, Style::Bold),
        ("**a** and **b**", 2, 13, Style::Bold),
        ("*a* and *b*", 0, 11, Style::Italic),
        ("*a* and *b*", 1, 10, Style::Italic),
        ("~~a~~ and ~~b~~", 0, 15, Style::Strike),
        ("~~a~~ and ~~b~~", 2, 13, Style::Strike),
        ("`a` and `b`", 0, 11, Style::Code),
        ("`a` and `b`", 1, 10, Style::Code),
    ] {
        let err = apply(
            src,
            EditCommand::ToggleInline { start, end, style },
        );
        assert!(
            err.is_err(),
            "expected Err for {src:?} [{start}..{end}] {style:?}, got {err:?}"
        );
    }

    // Single nested span still unwraps cleanly for both styles
    let un_italic = apply(
        "*a **b** c*",
        EditCommand::ToggleInline {
            start: 0,
            end: 11,
            style: Style::Italic,
        },
    )
    .unwrap();
    assert_eq!(un_italic.text, "a **b** c");
    let un_bold = apply(
        "**a *b* c**",
        EditCommand::ToggleInline {
            start: 2,
            end: 9,
            style: Style::Bold,
        },
    )
    .unwrap();
    assert_eq!(un_bold.text, "a *b* c");
}

#[test]
fn missing_or_corrupt_index_rebuilds_cleanly() {
    use std::collections::BTreeSet;

    let dir = tempdir().unwrap();
    let mut d = Draft::open(dir.path(), "test").unwrap();

    let first = d.id().to_owned();
    d.save_note(&first, "Active 1", "rebuildtoken alpha").unwrap();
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
    use notey_core::edit::{BlockKind, EditCommand, apply};
    let heading = |source: &str, line| {
        let kind = BlockKind::Heading(1);
        apply(source, EditCommand::SetBlockType { line, kind }).map(|r| r.text)
    };
    assert_eq!(heading("", 0).unwrap(), "# ");
    assert_eq!(heading("a\n", 1).unwrap(), "a\n# ");
    assert_eq!(heading("```\na\n```\n", 3).unwrap(), "```\na\n```\n# ");
    assert!(heading("```\na\n", 2).is_err());
    assert!(heading("a\n", 2).is_err());
}

#[test]
fn enter_continues_a_list_and_ends_it_on_an_empty_item() {
    use notey_core::edit::{EditCommand, apply};
    let enter = |source: &str, at: usize| {
        apply(source, EditCommand::NewLine { start: at, end: at }).map(|r| (r.text, r.sel_start))
    };
    assert_eq!(enter("- é", 3).unwrap(), ("- é\n- ".into(), 6));
    assert_eq!(enter("  9. ab", 6).unwrap().0, "  9. a\n  10. b");
    assert_eq!(enter("- [x] a\r\nz", 7).unwrap().0, "- [x] a\r\n- [ ] \r\nz");
    assert_eq!(enter("- a\n- ", 6).unwrap(), ("- a\n".into(), 4));
    for (source, at) in [("plain", 5), ("# a", 3), ("- a", 1), ("```\n- a\n```", 7)] {
        assert!(enter(source, at).is_err(), "{source}");
    }
}
