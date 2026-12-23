//! Source-preserving Markdown blocks. Never serialize the preview back into a note.
use pulldown_cmark::{Event, Options, Parser, Tag};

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
pub mod vault;

#[derive(Default)]
pub struct Block {
    pub start: i32,
    pub end: i32,
    pub marker: i32,
    pub done: bool,
    pub heading: bool,
}
pub fn blocks(body: &str) -> Vec<Block> {
    let mut lines: Vec<Block> = vec![];
    let mut start = 0;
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
