//! Markdown line kinds, and changing one without touching the rest of the note.

use crate::Row;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Quote,
    BulletList,
    NumberedList,
    Checklist,
    CodeBlock,
}

/// Makes a line this kind of block. Also returns the byte where the caret goes.
pub fn set_block(source: &str, line: usize, kind: BlockKind) -> Result<(String, usize), String> {
    if let BlockKind::Heading(level) = kind
        && !(1..=3).contains(&level)
    {
        return Err(format!("heading level {level} outside 1..=3"));
    }
    let lines = line_spans(source);
    let &(ls, le, ref row) = lines
        .get(line)
        .ok_or_else(|| format!("line {line} out of bounds"))?;
    if row.code {
        return Err("cannot change block type inside a code block".into());
    }
    let (body, eol) = split_eol(&source[ls..le]);
    let indent_len = body
        .bytes()
        .take_while(|&b| b == b' ' || b == b'\t')
        .count();
    let indent = &body[..indent_len];
    let content = strip_block_prefix(&body[indent_len..]);
    let (replacement, cursor_tail) = match kind {
        BlockKind::CodeBlock => {
            let nl = if eol == "\r\n" { "\r\n" } else { "\n" };
            let head = format!("{indent}```{nl}{indent}{content}");
            let cursor_tail = head.len();
            (format!("{head}{nl}{indent}```{eol}"), cursor_tail)
        }
        _ => {
            let prefix = match kind {
                BlockKind::Paragraph => "",
                BlockKind::Heading(1) => "# ",
                BlockKind::Heading(2) => "## ",
                BlockKind::Heading(3) => "### ",
                BlockKind::Quote => "> ",
                BlockKind::BulletList => "- ",
                BlockKind::NumberedList => "1. ",
                BlockKind::Checklist => "- [ ] ",
                BlockKind::Heading(_) | BlockKind::CodeBlock => unreachable!(),
            };
            let head = format!("{indent}{prefix}{content}");
            let cursor_tail = head.len();
            (format!("{head}{eol}"), cursor_tail)
        }
    };
    let mut out = String::with_capacity(source.len() - (le - ls) + replacement.len());
    out.push_str(&source[..ls]);
    out.push_str(&replacement);
    out.push_str(&source[le..]);
    let cursor = source[..ls].len() + cursor_tail;
    Ok((out, cursor))
}

fn line_spans(source: &str) -> Vec<(usize, usize, Row<'_>)> {
    let mut offset = 0;
    let mut lines: Vec<_> = source
        .split_inclusive('\n')
        .zip(crate::preview(source))
        .map(|(line, row)| {
            let start = offset;
            offset += line.len();
            (start, offset, row)
        })
        .collect();
    // The caret can sit on an empty last line, which the preview does not list.
    if source.is_empty() || source.ends_with('\n') {
        let row = Row {
            text: "",
            task: None,
            code: crate::preview(&format!("{source}x"))
                .last()
                .is_some_and(|r| r.code),
        };
        lines.push((offset, offset, row));
    }
    lines
}

/// The indent width and marker of a list item, such as `(2, "- [ ] ")`.
pub fn list_marker(line: &str) -> Option<(usize, &str)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let item = &line[indent..];
    let marker = &item[..item.len() - strip_block_prefix(item).len()];
    (!marker.is_empty() && !marker.starts_with(['#', '>'])).then_some((indent, marker))
}

fn strip_block_prefix(s: &str) -> &str {
    for p in [
        "- [ ] ", "- [x] ", "- [X] ", "### ", "## ", "# ", "> ", "- ", "* ",
    ] {
        if let Some(rest) = s.strip_prefix(p) {
            return rest;
        }
    }
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && s[digits..].starts_with(". ") {
        return &s[digits + 2..];
    }
    s
}

fn split_eol(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}
