//! Pure, source-preserving Markdown edit command engine.
//! All positions at this boundary are Unicode scalar value (`char`) offsets.

use crate::Row;

const MAX_CHARS: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Strike,
    Code,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditCommand {
    InsertText { pos: usize, text: String },
    ReplaceRange { start: usize, end: usize, text: String },
    /// Enter inside a list: continues it, or ends it on an empty item. Fails anywhere else.
    NewLine { start: usize, end: usize },
    ToggleInline { start: usize, end: usize, style: Style },
    SetBlockType { line: usize, kind: BlockKind },
    ToggleChecklist { line: usize },
    InsertLink { start: usize, end: usize, url: String },
    Indent { start_line: usize, end_line: usize },
    Outdent { start_line: usize, end_line: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditResult {
    pub text: String,
    pub sel_start: usize,
    pub sel_end: usize,
}

pub fn apply(source: &str, cmd: EditCommand) -> Result<EditResult, String> {
    match cmd {
        EditCommand::InsertText { pos, text } => {
            let byte = char_to_byte(source, pos)?;
            let mut out = String::with_capacity(source.len() + text.len());
            out.push_str(&source[..byte]);
            out.push_str(&text);
            out.push_str(&source[byte..]);
            let cursor = pos + text.chars().count();
            finish(out, cursor, cursor)
        }
        EditCommand::ReplaceRange { start, end, text } => {
            let (start_b, end_b) = range_bytes(source, start, end)?;
            let mut out = String::with_capacity(source.len() - (end_b - start_b) + text.len());
            out.push_str(&source[..start_b]);
            out.push_str(&text);
            out.push_str(&source[end_b..]);
            let cursor = start + text.chars().count();
            finish(out, cursor, cursor)
        }
        EditCommand::NewLine { start, end } => {
            let (start_b, _) = range_bytes(source, start, end)?;
            let lines = line_spans(source);
            let &(ls, le, ref row) = lines.iter().rfind(|l| l.0 <= start_b).unwrap();
            let (body, eol) = split_eol(&source[ls..le]);
            let (indent, marker) = list_marker(body).unwrap_or_default();
            let content = indent + marker.len();
            if row.code || marker.is_empty() || start_b < ls + content {
                return Err("not in a list item".into());
            }
            let (start, text) = if start == end && body[content..].trim().is_empty() {
                (source[..ls].chars().count(), String::new())
            } else {
                let next = match marker.split_once('.') {
                    Some((n, _)) => {
                        let n: u64 = n.parse().map_err(|_| "list number too large")?;
                        format!("{}. ", n.saturating_add(1))
                    }
                    None if marker.len() > 2 => "- [ ] ".into(),
                    None => marker.into(),
                };
                let nl = if eol == "\r\n" { eol } else { "\n" };
                (start, format!("{nl}{}{next}", &body[..indent]))
            };
            apply(source, EditCommand::ReplaceRange { start, end, text })
        }
        EditCommand::ToggleInline { start, end, style } => {
            let (start_b, end_b) = range_bytes(source, start, end)?;
            reject_code_range(source, start_b, end_b)?;
            let marker = style_marker(style);
            let ml = marker.len(); // All markers are ASCII, so byte len == char len.
            let before = &source[..start_b];
            let inner = &source[start_b..end_b];
            let after = &source[end_b..];

            let (text, sel_start, sel_end) = if is_wrapped_outside(before, after, marker, style) {
                if has_inner_marker(inner, marker, style) {
                    return Err("selection spans multiple formatted ranges".into());
                }
                let mut out = String::with_capacity(source.len() - 2 * ml);
                out.push_str(&before[..before.len() - ml]);
                out.push_str(inner);
                out.push_str(&after[ml..]);
                (out, start - ml, end - ml)
            } else if is_wrapped_inside(inner, marker, style) {
                let stripped = &inner[ml..inner.len() - ml];
                if has_inner_marker(stripped, marker, style) {
                    return Err("selection spans multiple formatted ranges".into());
                }
                let mut out = String::with_capacity(source.len() - 2 * ml);
                out.push_str(before);
                out.push_str(stripped);
                out.push_str(after);
                (out, start, end - 2 * ml)
            } else {
                let mut out = String::with_capacity(source.len() + 2 * ml);
                out.push_str(before);
                out.push_str(marker);
                out.push_str(inner);
                out.push_str(marker);
                out.push_str(after);
                (out, start + ml, end + ml)
            };
            finish(text, sel_start, sel_end)
        }
        EditCommand::SetBlockType { line, kind } => {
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
            let indent_len = body.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
            let indent = &body[..indent_len];
            let content = strip_block_prefix(&body[indent_len..]);
            let (replacement, cursor_tail) = match kind {
                BlockKind::CodeBlock => {
                    let nl = if eol == "\r\n" { "\r\n" } else { "\n" };
                    let head = format!("{indent}```{nl}{indent}{content}");
                    let cursor_tail = head.chars().count();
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
                    let cursor_tail = head.chars().count();
                    (format!("{head}{eol}"), cursor_tail)
                }
            };
            let mut out = String::with_capacity(source.len() - (le - ls) + replacement.len());
            out.push_str(&source[..ls]);
            out.push_str(&replacement);
            out.push_str(&source[le..]);
            let cursor = source[..ls].chars().count() + cursor_tail;
            finish(out, cursor, cursor)
        }
        EditCommand::ToggleChecklist { line } => {
            let lines = line_spans(source);
            let row = &lines
                .get(line)
                .ok_or_else(|| format!("line {line} out of bounds"))?
                .2;
            if row.code {
                return Err("cannot toggle checklist inside a code block".into());
            }
            let (marker, _) = row
                .task
                .ok_or_else(|| format!("no checklist marker on line {line}"))?;
            let text = crate::toggle(source, marker)
                .ok_or_else(|| format!("failed to toggle checklist marker on line {line}"))?;
            let cursor = text[..marker + 3].chars().count();
            finish(text, cursor, cursor)
        }
        EditCommand::InsertLink { start, end, url } => {
            if url.trim().is_empty() || url.chars().any(|c| c.is_control()) {
                return Err("invalid link URL".into());
            }
            let (start_b, end_b) = range_bytes(source, start, end)?;
            reject_code_range(source, start_b, end_b)?;
            let label = if start_b == end_b {
                url.as_str()
            } else {
                &source[start_b..end_b]
            };
            let link = format!("[{label}]({url})");
            let mut out = String::with_capacity(source.len() - (end_b - start_b) + link.len());
            out.push_str(&source[..start_b]);
            out.push_str(&link);
            out.push_str(&source[end_b..]);
            let cursor = start + link.chars().count();
            finish(out, cursor, cursor)
        }
        cmd @ (EditCommand::Indent {
            start_line,
            end_line,
        }
        | EditCommand::Outdent {
            start_line,
            end_line,
        }) => {
            let lines = line_spans(source);
            if start_line > end_line || end_line >= lines.len() {
                return Err(format!("line range {start_line}..={end_line} out of bounds"));
            }
            let indent = matches!(cmd, EditCommand::Indent { .. });
            let mut out = String::with_capacity(source.len());
            let mut sel_start = 0;
            let mut sel_end = 0;
            for (i, &(ls, le, _)) in lines.iter().enumerate() {
                let raw = &source[ls..le];
                if i == start_line {
                    sel_start = out.chars().count();
                }
                if (start_line..=end_line).contains(&i) {
                    let spaces = raw.bytes().take_while(|&b| b == b' ').count();
                    if indent {
                        let add = 6usize.saturating_sub(spaces).min(2);
                        for _ in 0..add {
                            out.push(' ');
                        }
                        out.push_str(raw);
                    } else {
                        out.push_str(&raw[spaces.min(2)..]);
                    }
                } else {
                    out.push_str(raw);
                }
                if i == end_line {
                    let (_, eol) = split_eol(raw);
                    sel_end = out.chars().count() - eol.len();
                }
            }
            finish(out, sel_start, sel_end)
        }
    }
}

fn char_to_byte(s: &str, pos: usize) -> Result<usize, String> {
    let mut count = 0;
    for (i, _) in s.char_indices() {
        if count == pos {
            return Ok(i);
        }
        count += 1;
    }
    if count == pos {
        Ok(s.len())
    } else {
        Err(format!("char offset {pos} out of bounds"))
    }
}

fn range_bytes(s: &str, start: usize, end: usize) -> Result<(usize, usize), String> {
    if start > end {
        return Err(format!("invalid range {start}..{end}"));
    }
    Ok((char_to_byte(s, start)?, char_to_byte(s, end)?))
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

fn reject_code_range(source: &str, start_b: usize, end_b: usize) -> Result<(), String> {
    for (ls, le, row) in line_spans(source) {
        if !row.code {
            continue;
        }
        let overlaps = if start_b == end_b {
            (ls <= start_b && (start_b < le || ls == le))
                || (start_b == source.len() && le == source.len() && !source.ends_with('\n'))
        } else {
            ls < end_b && start_b < le
        };
        if overlaps {
            return Err("cannot edit inside a code block".into());
        }
    }
    Ok(())
}

fn style_marker(style: Style) -> &'static str {
    match style {
        Style::Bold => "**",
        Style::Italic => "*",
        Style::Strike => "~~",
        Style::Code => "`",
    }
}

fn is_wrapped_outside(before: &str, after: &str, marker: &str, style: Style) -> bool {
    if style == Style::Italic {
        let lb = before.bytes().rev().take_while(|&b| b == b'*').count();
        let la = after.bytes().take_while(|&b| b == b'*').count();
        lb % 2 == 1 && la % 2 == 1
    } else {
        before.ends_with(marker) && after.starts_with(marker)
    }
}

fn is_wrapped_inside(inner: &str, marker: &str, style: Style) -> bool {
    if style == Style::Italic {
        let lb = inner.bytes().take_while(|&b| b == b'*').count();
        let la = inner.bytes().rev().take_while(|&b| b == b'*').count();
        inner.len() >= 2 && lb % 2 == 1 && la % 2 == 1 && lb + la <= inner.len()
    } else {
        inner.len() >= 2 * marker.len() && inner.starts_with(marker) && inner.ends_with(marker)
    }
}

fn has_inner_marker(s: &str, marker: &str, style: Style) -> bool {
    if style == Style::Italic {
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'*' {
                let start = i;
                while i < bytes.len() && bytes[i] == b'*' {
                    i += 1;
                }
                if (i - start) % 2 == 1 {
                    return true;
                }
            } else {
                i += 1;
            }
        }
        false
    } else {
        s.contains(marker)
    }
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

fn finish(text: String, sel_start: usize, sel_end: usize) -> Result<EditResult, String> {
    if text.chars().count() > MAX_CHARS {
        return Err(format!("result exceeds {MAX_CHARS} char limit"));
    }
    Ok(EditResult {
        text,
        sel_start,
        sel_end,
    })
}
