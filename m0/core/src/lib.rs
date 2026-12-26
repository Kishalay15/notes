//! Source-preserving Markdown blocks. Never serialize the preview back into a note.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, PartialEq)]
pub struct Row<'a> {
    pub text: &'a str,
    pub task: Option<(usize, bool)>,
    pub code: bool,
}

pub fn preview(source: &str) -> Vec<Row<'_>> {
    let mut tasks = Vec::new();
    let mut fences = Vec::new();
    for (event, range) in Parser::new_ext(source, Options::ENABLE_TASKLISTS).into_offset_iter() {
        match event {
            Event::TaskListMarker(done) => tasks.push((range.start, done)),
            Event::Start(Tag::CodeBlock(_)) => fences.push(range),
            _ => (),
        }
    }
    let mut tasks = tasks.into_iter().peekable();
    let mut fences = fences.into_iter().peekable();
    let mut offset = 0;
    source
        .split_inclusive('\n')
        .map(|line| {
            let end = offset + line.len();
            while fences.peek().is_some_and(|r| r.end <= offset) {
                fences.next();
            }
            let code = fences.peek().is_some_and(|r| r.start < end);
            let task = tasks.next_if(|(start, _)| *start < end);
            offset = end;
            let text = task.map_or(line, |(start, _)| source[start + 3..end].trim_start());
            Row {
                text: text.trim_end_matches(['\r', '\n']),
                task,
                code,
            }
        })
        .collect()
}

/// Revalidate against current source before acting on a cached row.
pub fn toggle(source: &str, marker: usize) -> Option<String> {
    let (_, done) = preview(source)
        .iter()
        .filter_map(|r| r.task)
        .find(|t| t.0 == marker)?;
    let mut result = source.to_owned();
    result.replace_range(marker + 1..marker + 2, if done { " " } else { "x" });
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_unicode_and_line_endings() {
        let s = "नोट 📝\r\n- [ ] one\r\n- [X] two";
        let changed = toggle(s, s.find('[').unwrap()).unwrap();
        assert_eq!(changed, s.replacen("[ ]", "[x]", 1));
        assert_eq!(toggle(&changed, s.find('[').unwrap()).unwrap(), s);
        assert_eq!(toggle(s, 1), None);
    }
    #[test]
    fn literal_markers_are_inert() {
        let s = "```\n- [ ] example\n```\n- [x] real";
        assert!(preview(s)[1].code);
        assert_eq!(toggle(s, 6), None);
        assert_eq!(preview(s)[3].text, "real");
    }
}
pub mod edit;
pub mod history;
pub mod shown;
pub mod vault;

#[derive(Default)]
pub struct Block {
    pub start: i32,
    pub end: i32,
    pub marker: i32,
    pub done: bool,
    pub heading: bool,
}
/// Plain text longer than `limit` bytes splits at the next blank line, or any line soon after.
pub fn blocks(body: &str, limit: usize) -> Vec<Block> {
    let mut lines: Vec<Block> = vec![];
    let mut start = 0;
    let mut blank = false;
    let mut code = false;
    for row in preview(body) {
        let end = start + body[start..].find('\n').unwrap_or(body.len() - start);
        let (marker, done) = row
            .task
            .map_or((-1, false), |(pos, done)| (pos as i32, done));
        let level = row.text.bytes().take_while(|c| *c == b'#').count();
        let heading = !row.code
            && marker < 0
            && (1..=6).contains(&level)
            && row.text[level..].starts_with(' ');
        let from = if heading {
            start + level + 1
        } else if marker >= 0 {
            let pos = marker as usize + 3;
            pos + usize::from(body[pos..].starts_with(' '))
        } else {
            start
        };
        if !heading
            && marker < 0
            && let Some(prev) = lines.last_mut()
            && prev.marker < 0
            && !prev.heading
            && (row.code && code || {
                let size = start - prev.start as usize;
                size < limit || !blank && size < limit.saturating_add(limit / 4)
            })
        {
            prev.end = end as i32;
        } else {
            lines.push(Block {
                start: from as i32,
                end: end as i32,
                marker,
                done,
                heading,
                ..Default::default()
            });
        }
        blank = row.text.trim().is_empty();
        code = row.code;
        start = end + 1;
    }
    // The caret needs a line to land on after a closing newline.
    if lines.is_empty()
        || body.ends_with('\n') && lines.last().is_some_and(|l| l.heading || l.marker >= 0)
    {
        lines.push(Block {
            start: body.len() as i32,
            end: body.len() as i32,
            marker: -1,
            ..Default::default()
        });
    }
    let last = lines.last_mut().unwrap();
    if !last.heading && last.marker < 0 {
        last.end = body.len() as i32;
    }
    lines
}

/// Canonical inline Markdown for showing one block, one paragraph per line. `None` when plain text looks the same.
/// Everything outside the supported subset is escaped, so it shows as typed.
pub fn display_markdown(text: &str, done: bool) -> Option<String> {
    let mut styled = done && !text.trim().is_empty();
    let mut lines = vec![];
    let rows = preview(text);
    for (line, code) in text.lines().zip(rows.iter().map(|r| r.code)) {
        let trimmed = line.trim();
        let rule = trimmed.len() >= 3
            && ["-", "*", "_"]
                .iter()
                .any(|c| trimmed.replace(c, "").is_empty());
        let mut out = String::new();
        if code {
            styled = true;
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                continue;
            }
            push_code(&mut out, line);
        } else if rule {
            styled = true;
            out.push_str(&"─".repeat(24));
        } else {
            let (indent, marker) = edit::list_marker(line).unwrap_or_default();
            let mut content = &line[indent + marker.len()..];
            out.push_str(&"\u{a0}".repeat(indent));
            if let Some(quote) = content.strip_prefix('>') {
                styled = true;
                out.push_str("│ ");
                content = quote.trim_start();
            } else if marker.len() == 2 {
                styled = true;
                out.push_str("• ");
            } else {
                push_escaped(&mut out, marker);
            }
            styled |= push_inline(&mut out, content, done);
        }
        if done && !trimmed.is_empty() {
            out = format!("~~{}~~", out.trim());
        }
        // An empty paragraph would vanish.
        lines.push(if out.trim_matches(' ').is_empty() {
            "\u{a0}".into()
        } else {
            out
        });
    }
    styled.then(|| lines.join("\n\n"))
}

/// A stretch of text that looks the same throughout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// `display_markdown` for platforms that style text themselves. Empty when plain text looks the same.
pub fn display_runs(text: &str, done: bool) -> Vec<Run> {
    let Some(markdown) = display_markdown(text, done) else {
        return vec![];
    };
    let mut runs: Vec<Run> = vec![];
    let mut now = Run::default();
    for event in Parser::new_ext(&markdown, Options::ENABLE_STRIKETHROUGH) {
        let (text, code) = match event {
            Event::Start(Tag::Paragraph) if !runs.is_empty() => ("\n".into(), false),
            Event::Start(Tag::Strong) | Event::End(TagEnd::Strong) => {
                now.bold = !now.bold;
                continue;
            }
            Event::Start(Tag::Emphasis) | Event::End(TagEnd::Emphasis) => {
                now.italic = !now.italic;
                continue;
            }
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough) => {
                now.strike = !now.strike;
                continue;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                now.link = Some(dest_url.into_string());
                continue;
            }
            Event::End(TagEnd::Link) => {
                now.link = None;
                continue;
            }
            Event::Code(text) => (text, true),
            Event::Text(text) => (text, false),
            _ => continue,
        };
        let next = Run {
            text: text.into_string(),
            code,
            ..now.clone()
        };
        match runs.last_mut() {
            Some(last)
                if Run {
                    text: last.text.clone(),
                    ..next.clone()
                } == *last =>
            {
                last.text.push_str(&next.text)
            }
            _ => runs.push(next),
        }
    }
    runs
}

fn push_escaped(out: &mut String, text: &str) {
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
}

fn push_code(out: &mut String, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    out.push_str(&format!("{fence} {} {fence}", text.replace(' ', "\u{a0}")));
}

/// Returns whether any styling was found.
fn push_inline(out: &mut String, text: &str, done: bool) -> bool {
    let mut styled = false;
    let mut link = None;
    // A leading dot keeps the line a paragraph, so it cannot turn into another block.
    let source = format!(".{text}");
    for (event, range) in Parser::new_ext(&source, Options::ENABLE_STRIKETHROUGH).into_offset_iter()
    {
        let mark = match event {
            Event::Start(Tag::Strong) | Event::End(TagEnd::Strong) => "**",
            Event::Start(Tag::Emphasis) | Event::End(TagEnd::Emphasis) => "*",
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough) => {
                if done {
                    ""
                } else {
                    "~~"
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                // Notes can be imported, so only open addresses that are safe to hand to the system.
                let url = dest_url.to_ascii_lowercase();
                let safe = ["https://", "http://", "mailto:"]
                    .iter()
                    .any(|p| url.starts_with(p));
                if safe && !dest_url.contains(['<', '>', '\\']) {
                    link = Some(dest_url);
                    out.push('[');
                    styled = true;
                }
                continue;
            }
            Event::End(TagEnd::Link) => {
                if let Some(url) = link.take() {
                    out.push_str(&format!("](<{url}>)"));
                }
                continue;
            }
            Event::Code(code) => {
                push_code(out, &code);
                styled = true;
                continue;
            }
            Event::Text(t) if range.start == 0 => {
                push_escaped(out, &t[1..]);
                continue;
            }
            Event::Text(t) | Event::InlineHtml(t) | Event::Html(t) => {
                push_escaped(out, &t);
                continue;
            }
            _ => continue,
        };
        out.push_str(mark);
        styled = true;
    }
    styled
}

#[test]
fn display_shows_the_subset_and_escapes_the_rest() {
    let show = |s| display_markdown(s, false);
    assert_eq!(show("plain 1. <b>"), None);
    assert_eq!(show("__a__ _b_").unwrap(), "**a** *b*");
    assert_eq!(show("- a\n\n> *q*").unwrap(), "• a\n\n\u{a0}\n\n│ *q*");
    assert_eq!(show("**a** <u>").unwrap(), "**a** \\<u\\>");
    assert_eq!(show("```\na  b\n```").unwrap(), "` a\u{a0}\u{a0}b `");
    assert_eq!(show("[a](https://x.y)").unwrap(), "[a](<https://x.y>)");
    assert_eq!(show("[a](file:///etc)"), None);
    assert_eq!(display_markdown("a ~~b~~", true).unwrap(), "~~a b~~");
}

#[test]
fn only_long_text_splits_and_never_inside_code() {
    let count = |s: &str| blocks(s, 20).len();
    let long = "0123456789\n0123456789\n\nnext\nlast";
    assert_eq!(blocks(long, usize::MAX).len(), 1);
    let parts: Vec<_> = blocks(long, 20)
        .iter()
        .map(|b| &long[b.start as usize..b.end as usize])
        .collect();
    assert_eq!(parts, ["0123456789\n0123456789\n", "next\nlast"]);
    assert_eq!(count("0123456789\n0123456789\n01234\nz"), 2);
    assert_eq!(count("```\n0123456789\n0123456789\n\n0123456789\n```"), 1);
}

#[test]
fn runs_carry_the_same_formatting_as_the_page() {
    assert!(display_runs("plain *", false).is_empty());
    let runs = display_runs(
        "a **b *c*** 1 * 2\n- `d`\n[e](https://x.y) [f](file:///g)",
        false,
    );
    let shown: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(shown, "a b c 1 * 2\n• d\ne f");
    let find = |t: &str| runs.iter().find(|r| r.text == t).unwrap();
    assert!(find("b ").bold && !find("b ").italic);
    assert!(find("c").bold && find("c").italic);
    assert!(find("d").code);
    assert_eq!(find("e").link.as_deref(), Some("https://x.y"));
    assert_eq!(runs.iter().filter(|r| r.link.is_some()).count(), 1);
    assert!(
        display_runs("a\n\nb", true)
            .iter()
            .any(|r| r.strike && r.text == "b")
    );
}
