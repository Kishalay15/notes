//! Note text as a person sees it, without Markdown symbols, and the way back to the source.
//! All positions at this boundary are UTF-8 byte offsets.

use crate::edit::list_marker;
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Styles {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// A stretch of text that looks the same throughout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub styles: Styles,
    pub heading: bool,
}

pub struct Shown {
    pub text: String,
    pub runs: Vec<Run>,
    /// `map[i]` is the source byte just after the visible character ending at visible byte `i`.
    pub map: Vec<usize>,
}

impl Shown {
    pub fn source(&self, shown: usize) -> usize {
        self.map[shown.min(self.text.len())]
    }

    pub fn visible(&self, source: usize) -> usize {
        let mut i = self.map.partition_point(|end| *end <= source) - 1;
        while !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
}

/// One visible character and the source it came from.
#[derive(Debug, Clone)]
struct Atom {
    c: char,
    start: usize,
    end: usize,
    styles: Styles,
}

#[derive(Default)]
struct Line<'a> {
    start: usize,
    /// The source without its line ending.
    body: &'a str,
    prefix: &'a str,
    /// What stands in for the prefix. Empty for headings.
    sign: Vec<Atom>,
    content: Vec<Atom>,
    eol: &'a str,
    heading: bool,
    code: bool,
}

/// `inner` means the block starts after its own hidden marker, as headings and checklist items do.
pub fn show(block: &str, inner: bool) -> Shown {
    let mut out = Shown {
        text: String::with_capacity(block.len()),
        runs: vec![],
        map: vec![0],
    };
    for line in lines(block, inner) {
        let ending = literal(line.eol, line.start + line.body.len(), &Styles::default());
        for atom in line.sign.into_iter().chain(line.content).chain(ending) {
            out.text.push(atom.c);
            let before = *out.map.last().unwrap();
            out.map.resize(out.text.len(), before);
            out.map.push(atom.end);
            match out.runs.last_mut() {
                Some(run) if run.styles == atom.styles && run.heading == line.heading => {
                    run.text.push(atom.c)
                }
                _ => out.runs.push(Run {
                    text: atom.c.into(),
                    styles: atom.styles,
                    heading: line.heading,
                }),
            }
        }
    }
    out
}

fn lines(block: &str, inner: bool) -> Vec<Line<'_>> {
    // The first line of an inner block cannot open a fence.
    let skip = if inner {
        block.find('\n').map_or(block.len(), |n| n + 1)
    } else {
        0
    };
    let mut fences = Parser::new(&block[skip..])
        .into_offset_iter()
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| skip + range.start..skip + range.end)
        .peekable();
    let mut start = 0;
    block
        .split('\n')
        .enumerate()
        .map(|(i, raw)| {
            let end = start + raw.len();
            while fences.next_if(|fence| fence.end <= start).is_some() {}
            let code = fences.peek().is_some_and(|fence| fence.start <= end);
            let more = end < block.len();
            let body = if more {
                raw.strip_suffix('\r').unwrap_or(raw)
            } else {
                raw
            };
            let eol = &block[start + body.len()..end + usize::from(more)];
            let line = read(body, start, eol, code, inner && i == 0);
            start = end + 1;
            line
        })
        .collect()
}

fn read<'a>(body: &'a str, start: usize, eol: &'a str, code: bool, inner: bool) -> Line<'a> {
    let plain = Styles::default();
    let mut line = Line {
        start,
        body,
        eol,
        code,
        ..Line::default()
    };
    // A stray carriage return ends a line for the parser but not here.
    if code || body.contains('\r') {
        line.content = literal(body, start, &plain);
        return line;
    }
    if !inner {
        let (prefix, sign) = prefix(body);
        line.prefix = &body[..prefix];
        line.heading = prefix > 0 && sign.is_empty();
        // Characters map one to one until the last, which ends where the prefix does.
        let last = sign.chars().count().saturating_sub(1);
        let rule = sign.starts_with('─');
        line.sign = (sign.chars().enumerate())
            .map(|(i, c)| Atom {
                c,
                start,
                end: start + if rule || i == last { prefix } else { i + 1 },
                styles: plain.clone(),
            })
            .collect();
    }
    let at = line.prefix.len();
    line.content = inline(&body[at..], start + at);
    line
}

/// The length of a line's marker and what is shown for it.
fn prefix(body: &str) -> (usize, String) {
    let trimmed = body.trim();
    if trimmed.len() >= 3
        && ['-', '*', '_']
            .iter()
            .any(|c| trimmed.chars().all(|t| t == *c))
    {
        return (body.len(), "─".repeat(24));
    }
    let level = body.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&level) && body[level..].starts_with(' ') {
        return (level + 1, String::new());
    }
    if let Some(quote) = body.strip_prefix('>') {
        return (1 + usize::from(quote.starts_with(' ')), "│ ".into());
    }
    let Some((indent, marker)) = list_marker(body) else {
        return (0, String::new());
    };
    let sign = match marker {
        "- [ ] " => "☐ ",
        "- [x] " | "- [X] " => "☑ ",
        "- " | "* " => "• ",
        number => number,
    };
    (indent + marker.len(), format!("{}{sign}", &body[..indent]))
}

fn literal<'a>(text: &'a str, start: usize, styles: &'a Styles) -> Vec<Atom> {
    text.char_indices()
        .map(|(i, c)| Atom {
            c,
            start: start + i,
            end: start + i + c.len_utf8(),
            styles: styles.clone(),
        })
        .collect()
}

fn inline(text: &str, start: usize) -> Vec<Atom> {
    let mut now = Styles::default();
    if !text.contains(['*', '_', '~', '`', '[', '\\', '&', '<', '!', '\0']) {
        return literal(text, start, &now);
    }
    // A leading dot keeps the line a paragraph, so it cannot turn into another block.
    let trimmed = text.trim_end_matches([' ', '\t']);
    let source = format!(".{trimmed}");
    let mut atoms: Vec<Atom> = vec![];
    let mut skip = 0;
    let mut linked = 0;
    for (event, range) in Parser::new_ext(&source, Options::ENABLE_STRIKETHROUGH).into_offset_iter()
    {
        // Links and images report their end with the range they started with.
        if range.start < skip {
            continue;
        }
        let at = start + range.start.max(1) - 1;
        let raw = &source[range.start.max(1)..range.end.max(1)];
        match event {
            Event::Start(Tag::Strong) => now.bold = true,
            Event::End(TagEnd::Strong) => now.bold = false,
            Event::Start(Tag::Emphasis) => now.italic = true,
            Event::End(TagEnd::Emphasis) => now.italic = false,
            Event::Start(Tag::Strikethrough) => now.strike = true,
            Event::End(TagEnd::Strikethrough) => now.strike = false,
            Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                title,
                ..
            }) if title.is_empty() && safe_link(&dest_url) && !raw.starts_with("[]") => {
                now.link = Some(dest_url.into_string());
                linked = atoms.len();
            }
            Event::End(TagEnd::Link) => {
                // A link with nothing to show would vanish.
                if atoms.len() == linked {
                    atoms.extend(literal(
                        raw,
                        at,
                        &Styles {
                            link: None,
                            ..now.clone()
                        },
                    ));
                }
                now.link = None;
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. })
            | Event::InlineHtml(_)
            | Event::Html(_) => {
                atoms.extend(literal(raw, at, &now));
                skip = range.end;
            }
            Event::Code(code) => {
                let ticks = raw.bytes().take_while(|b| *b == b'`').count();
                let pad = usize::from(raw.len() - 2 * ticks > code.len());
                let styles = Styles {
                    code: true,
                    ..now.clone()
                };
                atoms.extend(literal(&code, at + ticks + pad, &styles));
            }
            Event::Text(shown) => {
                let shown = &shown[usize::from(range.start == 0)..];
                if shown == raw {
                    let first = atoms.len();
                    atoms.extend(literal(raw, at, &now));
                    let from = range.start.max(1);
                    let end = first.checked_sub(1).map_or(start, |i| atoms[i].end);
                    if at > end && source[..from].ends_with('\\') {
                        atoms[first].start -= 1;
                    }
                } else {
                    // An entity such as `&amp;`.
                    atoms.extend(shown.chars().enumerate().map(|(i, c)| Atom {
                        c,
                        start: if i == 0 { at } else { at + raw.len() },
                        end: at + raw.len(),
                        styles: now.clone(),
                    }));
                }
            }
            _ => (),
        }
    }
    atoms.extend(literal(
        &text[trimmed.len()..],
        start + trimmed.len(),
        &Styles::default(),
    ));
    atoms
}

/// Notes can be imported, so only open addresses that are safe to hand to the system.
fn safe_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|p| lower.starts_with(p))
        && !url.contains(['<', '>', '\\'])
}

pub struct Edited {
    pub text: String,
    pub start: usize,
    pub end: usize,
    /// How the next typed text should look. `None` continues the text before it.
    pub typing: Option<Styles>,
}

/// A character on its way back into the source.
#[derive(Clone)]
struct Letter<'a> {
    c: char,
    styles: Styles,
    /// How the note already spells it. Empty when it was just typed.
    raw: &'a str,
    /// Where it ends in the text the keyboard sent.
    at: usize,
}

/// A line being put together. `begin` is where it starts in the text the keyboard sent.
#[derive(Clone, Default)]
struct Draft<'a> {
    begin: usize,
    prefix: String,
    content: Vec<Letter<'a>>,
    eol: &'a str,
}

/// `new` is the visible text of `block` after the keyboard changed it, with the caret at `caret` in it.
/// `typing` is the look of inserted text; `None` continues the character before it, except after a link or code.
/// The returned caret is a source offset in the whole note.
pub fn type_into(
    source: &str,
    block: std::ops::Range<usize>,
    new: &str,
    caret: usize,
    typing: Option<&Styles>,
) -> Result<Edited, String> {
    let body = source.get(block.clone()).ok_or("invalid block")?;
    if !new.is_char_boundary(caret) {
        return Err("invalid caret".into());
    }
    let inner = block.start > 0 && !source[..block.start].ends_with('\n');
    let all = lines(body, inner);
    let mut starts = vec![0];
    let mut old = String::with_capacity(body.len());
    for line in &all {
        old.extend(line.sign.iter().chain(&line.content).map(|a| a.c));
        old.push_str(line.eol);
        starts.push(old.len());
    }
    let caret_at = |shown: usize| block.start + show(body, inner).source(shown);
    if old == new {
        let caret = caret_at(caret);
        return Ok(Edited {
            text: source.into(),
            start: caret,
            end: caret,
            typing: typing.cloned(),
        });
    }

    // Repeated letters make the change ambiguous; it ends at the caret.
    let mut tail = common(old.bytes().rev(), new[caret..].bytes().rev());
    while !new.is_char_boundary(new.len() - tail) {
        tail -= 1;
    }
    let mut from = common(
        old[..old.len() - tail].bytes(),
        new[..new.len() - tail].bytes(),
    );
    while !old.is_char_boundary(from) || !new.is_char_boundary(from) {
        from -= 1;
    }
    // Autocorrect can replace a word far behind the caret.
    let mut more = common(
        old[from..old.len() - tail].bytes().rev(),
        new[from..new.len() - tail].bytes().rev(),
    );
    while !new.is_char_boundary(new.len() - tail - more) {
        more -= 1;
    }
    tail += more;
    let typed = &new[from..new.len() - tail];
    let typed_at = from;
    let mut to = old.len() - tail;
    // A Windows line ending is one key.
    if old[..from].ends_with('\r') && old[from..].starts_with('\n') {
        to = if to == from { to - 1 } else { to };
        from -= 1;
    }

    let line_at = |at: usize| starts.partition_point(|s| *s <= at).min(all.len()) - 1;
    let (first, last) = (line_at(from), line_at(to));
    let (head, foot) = (&all[first], &all[last]);
    let width = |atoms: &[Atom]| atoms.iter().map(|a| a.c.len_utf8()).sum::<usize>();
    let (head_sign, foot_sign) = (width(&head.sign), width(&foot.sign));
    let (mut left, mut right) = (from - starts[first], to - starts[last]);
    if from == to && left < head_sign {
        // Typing lands after the marker; Enter pushes the whole line down.
        left = if typed.contains('\n') { 0 } else { head_sign };
        right = left;
    }

    let letters = |atoms: &[Atom], mut at: usize| -> Vec<Letter<'_>> {
        let letter = |a: &Atom| {
            at += a.c.len_utf8();
            Letter {
                c: a.c,
                styles: a.styles.clone(),
                raw: &body[a.start..a.end],
                at,
            }
        };
        atoms.iter().map(letter).collect()
    };
    let mut before = letters(&head.content, starts[first] + head_sign);
    before.retain(|l| l.at <= starts[first] + left);
    let mut after = letters(&foot.content, starts[last] + foot_sign);
    after.retain(|l| l.at > starts[last] + right);
    let next = after.first().map(|l| &l.styles);
    let replaced = letters(&head.content, starts[first] + head_sign);
    let replaced = replaced
        .iter()
        .find(|l| l.at > starts[first] + left && from < to);
    let mut look = match (typing, replaced, before.last()) {
        (Some(styles), ..) => styles.clone(),
        (_, Some(letter), _) => letter.styles.clone(),
        (_, _, Some(letter)) => {
            let mut styles = letter.styles.clone();
            styles.code &= next.is_some_and(|n| n.code);
            styles.link = styles
                .link
                .filter(|link| next.is_some_and(|n| n.link.as_ref() == Some(link)));
            styles
        }
        _ => Styles::default(),
    };

    let keeps_foot = right == 0 && (typed.ends_with('\n') || typed.is_empty() && left == 0);
    let kept = before.len();
    let mut drafts = vec![Draft {
        begin: starts[first],
        content: before,
        ..Draft::default()
    }];
    if left >= head_sign && !(left == 0 && keeps_foot) {
        drafts[0].prefix = head.prefix.into();
    }
    for (i, c) in typed.char_indices() {
        let at = typed_at + i + c.len_utf8();
        let draft = drafts.last_mut().unwrap();
        match c {
            '\n' => {
                draft.eol = if typed[..i].ends_with('\r') {
                    "\r\n"
                } else {
                    "\n"
                };
                drafts.push(Draft {
                    begin: at,
                    ..Draft::default()
                });
                (look.code, look.link) = (false, None);
            }
            '\r' => (),
            _ => draft.content.push(Letter {
                c,
                styles: look.clone(),
                raw: "",
                at,
            }),
        }
    }
    let shift = |at: usize| at + new.len() - old.len();
    let draft = drafts.last_mut().unwrap();
    let foot_ends = starts[last] + foot_sign + width(&foot.content);
    draft.eol = &foot.eol[to.saturating_sub(foot_ends).min(foot.eol.len())..];
    after.iter_mut().for_each(|l| l.at = shift(l.at));
    draft.content.append(&mut after);
    if keeps_foot {
        draft.prefix = foot.prefix.into();
    }

    let count = drafts.len();
    let mut out = String::from(&source[..block.start + head.start]);
    let mut start = caret_at(caret.min(from));
    for (i, mut draft) in drafts.into_iter().enumerate() {
        let inner = inner && first == 0 && i == 0;
        let code = head.code || foot.code && i + 1 == count;
        if !code && !inner && !(keeps_foot && i + 1 == count) {
            mark(&mut draft, if i == 0 { kept } else { 0 });
        }
        if prefix(&draft.prefix).1.starts_with('─') && !draft.content.is_empty() {
            // Nothing fits beside a dividing line.
            if typed.is_empty() {
                draft.prefix.clear();
            } else {
                out.push_str(&draft.prefix);
                out.push('\n');
                draft.prefix.clear();
            }
        }
        let (text, atoms) = if code {
            let text: String = draft.content.iter().map(|l| l.c).collect();
            let atoms = literal(&text, 0, &Styles::default());
            (text, atoms)
        } else {
            write(&draft.prefix, &draft.content, inner)
        };
        if draft.begin <= caret {
            let before = draft.content.iter().take_while(|l| l.at <= caret).count();
            let atom = before.checked_sub(1).and_then(|i| atoms.get(i));
            start = out.len() + atom.map_or(draft.prefix.len(), |a| a.end);
        }
        out.push_str(&draft.prefix);
        out.push_str(&text);
        out.push_str(draft.eol);
    }
    let rest = foot.start + foot.body.len() + foot.eol.len();
    if caret > shift(foot_ends) {
        // The caret stayed on a later line.
        start = caret_at(caret + old.len() - new.len()) + out.len() - block.start - rest;
    }
    out.push_str(&source[block.start + rest..]);
    let typing = if typed.is_empty() {
        typing.cloned()
    } else {
        Some(look)
    };
    Ok(Edited {
        text: out,
        start,
        end: start,
        typing,
    })
}

fn common(a: impl Iterator<Item = u8>, b: impl Iterator<Item = u8>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).count()
}

/// Turns a marker typed at the start of a line into that kind of line. The first `kept` letters are old.
fn mark(draft: &mut Draft, kept: usize) {
    let text: String = draft.content.iter().map(|l| l.c).collect();
    let bullet = matches!(draft.prefix.trim_start(), "- " | "* ");
    let task = ["[ ] ", "[x] ", "[X] "].iter().any(|t| text.starts_with(t));
    let length = if bullet && task {
        4
    } else if draft.prefix.is_empty() {
        prefix(&text).0
    } else {
        0
    };
    if kept >= length
        || !text[..length].ends_with(' ')
        || text[..length].trim().len() + 1 < length - indent(&text)
    {
        return;
    }
    if bullet {
        draft.prefix.truncate(indent(&draft.prefix));
        draft.prefix.push_str("- ");
    }
    draft.prefix.push_str(&text[..length]);
    draft.content.drain(..length);
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Spells `content` so it reads back as it looks. Words beat formatting: a style that cannot be written is dropped.
/// Also returns the written letters as they read back, placed in the whole line.
fn write(prefix: &str, content: &[Letter], inner: bool) -> (String, Vec<Atom>) {
    let space = |c: char| c.is_whitespace();
    let soft = |c: char| !c.is_alphanumeric();
    let mut tidy = content.to_vec();
    settle(&mut tidy, space);
    let mut trimmed = tidy.clone();
    settle(&mut trimmed, soft);
    let mut plain = content.to_vec();
    plain.iter_mut().for_each(|l| l.styles = Styles::default());
    for letters in [&tidy, &trimmed, &plain] {
        for escape in [Escape::Never, Escape::Typed, Escape::All] {
            for italic in ['*', '_'] {
                let text = spell(letters, escape, italic);
                let body = format!("{prefix}{text}");
                if text.trim_start().starts_with("```") || text.trim_start().starts_with("~~~") {
                    continue;
                }
                let read = lines(&body, inner).swap_remove(0);
                let same = |(a, l): (&Atom, &Letter)| a.c == l.c && a.styles == l.styles;
                if !read.code
                    && read.prefix == prefix
                    && read.content.len() == letters.len()
                    && read.content.iter().zip(letters).all(same)
                {
                    return (text, read.content);
                }
            }
        }
    }
    let text = spell(&plain, Escape::All, '*');
    let atoms = inline(&text, prefix.len());
    (text, atoms)
}

/// Markdown marks must touch a word, so `edge` characters only keep a style between two that have it.
fn settle(letters: &mut [Letter], edge: fn(char) -> bool) {
    let flags: [fn(&mut Styles) -> &mut bool; 3] =
        [|s| &mut s.bold, |s| &mut s.italic, |s| &mut s.strike];
    for flag in flags {
        let mut last = false;
        let mut i = 0;
        while i < letters.len() {
            let from = i;
            while i < letters.len() && edge(letters[i].c) && !letters[i].styles.code {
                i += 1;
            }
            let next = i < letters.len() && *flag(&mut letters[i].styles);
            for letter in &mut letters[from..i] {
                *flag(&mut letter.styles) = last && next;
            }
            last = next;
            i += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Escape {
    Never,
    Typed,
    All,
}

/// Writes letters with their marks.
fn spell(letters: &[Letter], escape: Escape, italic: char) -> String {
    let mut out = String::new();
    let mut open: Vec<(usize, String)> = vec![];
    let mut leading = true;
    let mut i = 0;
    while i < letters.len() {
        let styles = &letters[i].styles;
        let wanted = [
            styles.link.as_ref().map(|url| {
                let odd = url.contains(|c: char| c.is_whitespace() || "()".contains(c));
                if odd {
                    format!("](<{url}>)")
                } else {
                    format!("]({url})")
                }
            }),
            styles.bold.then(|| "**".into()),
            styles.italic.then(|| italic.into()),
            styles.strike.then(|| "~~".into()),
        ];
        let wanted: Vec<_> = (wanted.into_iter().enumerate())
            .filter_map(|(level, mark)| Some((level, mark?)))
            .collect();
        let shared = open.iter().zip(&wanted).take_while(|(a, b)| a == b).count();
        open.drain(shared..)
            .rev()
            .for_each(|(_, mark)| out.push_str(&mark));
        for (level, mark) in &wanted[shared..] {
            out.push_str(if *level == 0 { "[" } else { mark });
        }
        open = wanted;
        if styles.code {
            let end = i + letters[i..]
                .iter()
                .take_while(|l| l.styles == *styles)
                .count();
            let code: String = letters[i..end].iter().map(|l| l.c).collect();
            let longest = code.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            let ticks = "`".repeat(longest + 1);
            let spaced = code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty();
            let pad = if spaced || code.starts_with('`') || code.ends_with('`') {
                " "
            } else {
                ""
            };
            out.push_str(&format!("{ticks}{pad}{code}{pad}{ticks}"));

            leading = false;
            i = end;
            continue;
        }
        let Letter { c, raw, .. } = letters[i];
        // At the start of a line these can make a list, heading, quote or dividing line.
        let special = "\\`*_[]<>&~!".contains(c) || leading && "-+#.)".contains(c);
        leading &= c == ' ' || c.is_ascii_digit();
        if special && (escape == Escape::All || escape == Escape::Typed && raw.is_empty()) {
            out.push('\\');
            out.push(c);
        } else if raw.is_empty() || escape == Escape::All {
            out.push(c);
        } else {
            out.push_str(raw);
        }
        i += 1;
    }
    open.into_iter()
        .rev()
        .for_each(|(_, mark)| out.push_str(&mark));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_hidden() {
        let text = |s| show(s, false).text;
        for (source, shown) in [
            ("- a\n* b\n1. c\n> d", "• a\n• b\n1. c\n│ d"),
            ("  - a", "  • a"),
            ("# Title\nx", "Title\nx"),
            ("- [ ] a\n- [x] b", "☐ a\n☑ b"),
            ("a **b** *c* ~~d~~ `e`", "a b c d e"),
            ("[a](https://x.y)", "a"),
            ("2\\*3\\*4 \\\\", "2*3*4 \\"),
            ("```\n**a**\n```", "```\n**a**\n```"),
            ("[a](file:///etc)", "[a](file:///etc)"),
            ("**[a](file:///etc)** b", "[a](file:///etc) b"),
            ("[a](https://x.y \"t\")", "[a](https://x.y \"t\")"),
            ("![p](x.png) <b>", "![p](x.png) <b>"),
            ("a\r\n- b", "a\r\n• b"),
            ("a  \n\n b ", "a  \n\n b "),
            ("&amp;", "&"),
            ("", ""),
        ] {
            assert_eq!(text(source), shown, "{source:?}");
        }
        assert_eq!(text("---"), "─".repeat(24));
        assert_eq!(show("# a", true).text, "# a");
        assert_eq!(show("- **a**", true).text, "- a");
    }

    #[test]
    fn offsets_survive_emoji_and_marks() {
        for (source, shown) in [("📝 **bö** x", "📝 bö x"), ("- a\r\n# **b**", "• a\r\nb")]
        {
            let s = show(source, false);
            assert_eq!(s.text, shown);
            assert_eq!(s.map.len(), s.text.len() + 1);
            for (i, _) in s.text.char_indices() {
                assert_eq!(s.visible(s.source(i)), i, "{source:?}");
            }
            assert_eq!(s.visible(source.len()), s.text.len());
            let runs = s.runs.iter().map(|r| r.text.as_str());
            assert_eq!(runs.collect::<String>(), s.text);
        }
        let s = show("📝 **bö** x", false);
        assert_eq!(s.source("📝 bö".len()), "📝 **bö".len());
        assert_eq!(s.visible("📝 **".len()), "📝 ".len());
        assert_eq!(show("# a", false).visible(2), 0);
    }

    #[test]
    fn runs_carry_styles() {
        let s = show("# a **b *c***\n[d](https://x.y)`e`", false);
        let run = |t: &str| s.runs.iter().find(|r| r.text == t).unwrap().clone();
        assert!(run("a ").heading && !run("a ").styles.bold);
        assert!(run("b ").styles.bold && !run("b ").styles.italic);
        assert!(run("c").styles.bold && run("c").styles.italic);
        assert_eq!(run("d").styles.link.as_deref(), Some("https://x.y"));
        assert!(run("e").styles.code && !run("e").heading && run("e").styles.link.is_none());
    }

    /// Types one character at a time, as a keyboard does, checking that nothing else shows up.
    fn keys(source: &str, caret: usize, typed: &str) -> String {
        let (mut text, mut caret, mut typing) = (source.to_string(), caret, None);
        for c in typed.chars() {
            let mut new = show(&text, false).text;
            new.insert(caret, c);
            let at = caret + c.len_utf8();
            let edited = type_into(&text, 0..text.len(), &new, at, typing.as_ref()).unwrap();
            let shown = show(&edited.text, false);
            // A space can turn the start of a line into a marker.
            assert!(
                shown.text == new || c == ' ',
                "{new:?} became {:?}",
                edited.text
            );
            caret = shown.visible(edited.start);
            (text, typing) = (edited.text, edited.typing);
        }
        text
    }

    #[test]
    fn typing_keeps_style_and_never_shows_symbols() {
        assert_eq!(keys("**bold**", 4, " and more"), "**bold and more**");
        assert_eq!(keys("[a](https://x.y)", 1, " b"), "[a](https://x.y) b");
        assert_eq!(keys("`a`", 1, "b"), "`a`b");
        assert_eq!(keys("📝 **bö**", 8, " x"), "📝 **bö x**");
        for s in [
            "2*3*4",
            "5 * 3",
            "[x]",
            "a_b_c",
            "**a**",
            "`x`",
            "<b>",
            "\\*",
            "&amp;",
            "---",
            "```",
            "~~~",
            ">a",
            "[a](https://x.y)",
        ] {
            assert_eq!(show(&keys("", 0, s), false).text, s);
        }
        for s in ["- a", "* a", "1. a", "# a", "> a", "- [ ] a", "a\n- b"] {
            assert_eq!(keys("", 0, s), s);
        }
    }

    fn edit(source: &str, new: &str, caret: usize) -> String {
        type_into(source, 0..source.len(), new, caret, None)
            .unwrap()
            .text
    }

    #[test]
    fn replacing_and_deleting() {
        for (source, new, caret, expected) in [
            ("x **teh** y", "x the y", 5, "x **the** y"),
            ("teh **b** x", "the b x", 7, "the **b** x"),
            ("**a** b", " b", 0, " b"),
            ("- a", "•a", 3, "a"),
            ("- a\n- b", "• a• b", 5, "- ab"),
            ("- a", "x• a", 1, "- xa"),
            ("- a", "\n• a", 1, "\n- a"),
            ("# a", "\na", 1, "\n# a"),
            ("a\r\n- b", "ax\r\n• b", 2, "ax\r\n- b"),
            ("```\n*a*\n```", "```\n*ab*\n```", 7, "```\n*ab*\n```"),
            ("__a__ b\n__c__", "a bd\nc", 4, "**a** bd\n__c__"),
        ] {
            assert_eq!(edit(source, new, caret), expected, "{source:?}");
        }
        let rule = "─".repeat(24);
        assert_eq!(edit("a\n---", &format!("a\n{}", &rule[3..]), 2), "a\n");
        assert_eq!(edit("---", &format!("{rule}x"), rule.len() + 1), "---\nx");
        assert_eq!(edit("---\nb", &format!("{rule}b"), rule.len()), "b");
    }

    #[test]
    fn carets_and_blocks_use_note_offsets() {
        // The checklist item's field starts after its marker.
        let e = type_into("é\n- [ ] a\nb", 9..10, "- ab", 4, None).unwrap();
        assert_eq!((e.text.as_str(), e.start), ("é\n- [ ] - ab\nb", 13));
        // Before a hidden heading marker there is nowhere to stand.
        assert_eq!(type_into("#a", 0..2, "# a", 2, None).unwrap().start, 2);
        let bold = Styles {
            bold: true,
            ..Styles::default()
        };
        assert_eq!(
            type_into("a", 0..1, "ab", 2, Some(&bold)).unwrap().text,
            "a**b**"
        );
        // Punctuation at the edge of a style must not cost the word its style.
        assert_eq!(edit("**hi!** x", "hi!x", 4), "**hi**!x");
        assert!(type_into("📝", 1..4, "", 0, None).is_err());
        assert!(type_into("a", 0..1, "📝", 1, None).is_err());
    }

    #[test]
    fn random_edits_never_lose_a_letter() {
        let seeds = [
            "",
            "**a b** *c* ~~d~~ `e` [a b](https://x.y)",
            "- a **b**\r\n- b\r\n\r\n1. a\n2. *b*",
            "# a _b_\n> a\n- [ ] b\n---\n![a](b) <b> &amp; \\*",
            "***a** b*__a__\n  - a 📝 `` ` ``\n***\nb",
        ];
        let alphabet: Vec<char> = "aabb   *_~`[]()\\<&#-1.>!\n📝é".chars().collect();
        let mut seed = 7u32;
        let mut random = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % n
        };
        // Markers may come and go, and a joined line loses its own.
        let letters = |s: &str| {
            let s = s.replace(|c| "•│☐☑─12. \r".contains(c), "");
            let lines = s
                .lines()
                .map(|l| l.trim_start_matches(|c| "-*#>[]".contains(c)));
            lines.collect::<String>()
        };
        let unmarked = |s: &str| lines(s, false).iter().all(|l| l.prefix.is_empty());
        let mut source = String::new();
        for i in 0..20_000 {
            if i % 25 == 0 {
                source = seeds[random(seeds.len())].into();
            }
            let old = show(&source, false).text;
            let at: Vec<usize> = (0..=old.len())
                .filter(|i| old.is_char_boundary(*i))
                .collect();
            let from = random(at.len());
            let to = (from + [0, 0, 0, 1, 1, 4][random(6)]).min(at.len() - 1);
            let typed: String = (0..[0, 1, 1, 1, 2, 5][random(6)])
                .map(|_| alphabet[random(alphabet.len())])
                .collect();
            let new = [&old[..at[from]], &typed, &old[at[to]..]].concat();
            let styles = Styles {
                bold: random(2) == 0,
                italic: random(3) == 0,
                strike: random(5) == 0,
                code: random(9) == 0,
                link: (random(9) == 0).then(|| "https://a.b/(c)".into()),
            };
            let typing = (random(3) == 0).then_some(&styles);
            let caret = at[from] + typed.len();
            let edited = type_into(&source, 0..source.len(), &new, caret, typing).unwrap();
            let context = format!("{source:?} + {new:?} = {:?}", edited.text);
            let shown = show(&edited.text, false).text;
            assert!(edited.text.is_char_boundary(edited.start), "{context}");
            assert_eq!(letters(&shown), letters(&new), "{context}");
            if unmarked(&source) && unmarked(&new.replace('\r', "")) {
                assert_eq!(shown.replace("\r", ""), new.replace("\r", ""), "{context}");
                let stands = show(&edited.text, false).visible(edited.start);
                let left = shown[..stands].replace('\r', "");
                assert_eq!(left, new[..caret].replace('\r', ""), "caret {context}");
            }
            let before = old[..at[from]].matches('\n').count();
            let after = old[at[to]..].matches('\n').count();
            let same = |a: Option<&str>, b: Option<&str>| assert_eq!(a, b, "{context}");
            for n in 0..before {
                same(source.split('\n').nth(n), edited.text.split('\n').nth(n));
            }
            for n in 0..after {
                same(source.rsplit('\n').nth(n), edited.text.rsplit('\n').nth(n));
            }
            source = edited.text;
        }
    }
}
