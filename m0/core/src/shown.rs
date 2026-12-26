//! Note text as a person sees it, without Markdown symbols, and the way back to the source.
//! All positions at this boundary are UTF-8 byte offsets.

use crate::edit::{BlockKind, list_marker};
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::ops::Range;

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
    /// Visible bytes that stand in for list, quote and checklist markers.
    pub signs: Vec<Range<usize>>,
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
        signs: vec![],
    };
    for line in lines(block, inner) {
        let ending = literal(line.eol, line.start + line.body.len(), &Styles::default());
        let sign: usize = line.sign.iter().map(|a| a.c.len_utf8()).sum();
        if sign > 0 {
            out.signs.push(out.text.len()..out.text.len() + sign);
        }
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
    /// Where it ends, in the source or in the text the keyboard sent.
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
    block: Range<usize>,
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

    let (mut from, tail) = change(&old, new, caret);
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

    let letters = |atoms: &[Atom], mut at: usize| {
        let mut letters = letters(atoms, body);
        for letter in &mut letters {
            at += letter.c.len_utf8();
            letter.at = at;
        }
        letters
    };
    let mut before = letters(&head.content, starts[first] + head_sign);
    before.retain(|l| l.at <= starts[first] + left);
    let mut after = letters(&foot.content, starts[last] + foot_sign);
    after.retain(|l| l.at > starts[last] + right);
    let mut replaced = letters(&head.content, starts[first] + head_sign);
    replaced.retain(|l| l.at > starts[first] + left && l.at <= to);
    let mut look = match (typing, replaced.first()) {
        (Some(styles), _) => styles.clone(),
        (_, Some(letter)) => letter.styles.clone(),
        _ => look(
            head,
            before
                .len()
                .checked_sub(1)
                .map_or(0, |i| head.content[i].end),
        ),
    };

    // Enter continues a list, and ends it on an empty item.
    let inner_head = inner && first == 0;
    let line_start = if inner_head {
        source[..block.start].rfind('\n').map_or(0, |n| n + 1)
    } else {
        block.start + head.start
    };
    let marker = if inner_head {
        &source[line_start..block.start]
    } else {
        head.prefix
    };
    let mut next = String::new();
    if let Some((spaces, item)) = list_marker(marker)
        && typed.matches('\n').count() == 1
        && !head.code
        && left >= head_sign
    {
        if head.content.is_empty() && from == to && typed.trim().is_empty() {
            let mut text = source.to_string();
            text.replace_range(line_start..block.start + head.start + head.body.len(), "");
            return Ok(Edited {
                text,
                start: line_start,
                end: line_start,
                typing: None,
            });
        }
        let item = if kind(item) == BlockKind::Checklist {
            "- [ ] "
        } else {
            item
        };
        next = " ".repeat(spaces) + item;
    }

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
    // Corrected letters keep their look even when the next one is to differ.
    let mut corrected = replaced.into_iter().filter(|_| typing.is_some());
    for (i, c) in typed.char_indices() {
        let old = corrected.next().map(|l| l.styles);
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
                styles: old.unwrap_or_else(|| look.clone()),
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
    let continues = !next.is_empty();
    if continues {
        draft.prefix = next;
    }

    let count = drafts.len();
    let mut out = String::from(&source[..block.start + head.start]);
    let mut start = caret_at(caret.min(from));
    let mut last_line = 0;
    for (i, mut draft) in drafts.into_iter().enumerate() {
        let inner = inner && first == 0 && i == 0;
        // Text in front of a fence makes it an ordinary line.
        let fence = i > 0 || kept == 0 && draft.prefix.is_empty();
        let code = head.code || foot.code && i + 1 == count && fence;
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
            let atoms = literal(&text, draft.prefix.len(), &Styles::default());
            (text, atoms)
        } else {
            write(&draft.prefix, &draft.content, inner)
        };
        if draft.begin <= caret {
            let before = draft.content.iter().take_while(|l| l.at <= caret).count();
            let atom = before.checked_sub(1).and_then(|i| atoms.get(i));
            start = out.len() + atom.map_or(draft.prefix.len(), |a| a.end);
        }
        last_line = out.len();
        out.push_str(&draft.prefix);
        out.push_str(&text);
        out.push_str(draft.eol);
    }
    let rest = foot.start + foot.body.len() + foot.eol.len();
    let mut added = out.len()..out.len();
    let mut kept_from = (out.len(), block.start + rest);
    if continues {
        added.start = last_line;
    } else if keeps_foot {
        kept_from = (last_line, block.start + foot.start);
    }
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
    let mut edited = Edited {
        text: out,
        start,
        end: start,
        typing,
    };
    if old.matches('\n').count() != new.matches('\n').count() && !head.code {
        renumber(&mut edited, source, line_start, added, kept_from);
    }
    Ok(edited)
}

/// What the keyboard changed: how much is the same before it, and after it.
fn change(old: &str, new: &str, caret: usize) -> (usize, usize) {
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
    let (old_end, new_end) = (old.len() - tail, new.len() - tail);
    let mut more = common(
        old[from..old_end].bytes().rev(),
        new[from..new_end].bytes().rev(),
    );
    while !new.is_char_boundary(new_end - more) {
        more -= 1;
    }
    (from, tail + more)
}

/// `type_into` for a keyboard that does not know about the signs, which are drawn around its text.
/// Text the app adds restarts Android keyboards, and they drop the next key.
pub fn type_beside(
    source: &str,
    block: Range<usize>,
    new: &str,
    caret: usize,
    typing: Option<&Styles>,
) -> Result<Edited, String> {
    let body = source.get(block.clone()).ok_or("invalid block")?;
    if !new.is_char_boundary(caret) {
        return Err("invalid caret".into());
    }
    let shown = show(
        body,
        block.start > 0 && !source[..block.start].ends_with('\n'),
    );
    let full = &shown.text;
    let mut bare = String::with_capacity(full.len());
    let mut signs = vec![];
    let mut done = 0;
    for sign in &shown.signs {
        bare.push_str(&full[done..sign.start]);
        signs.push((bare.len(), sign.clone()));
        done = sign.end;
    }
    bare.push_str(&full[done..]);
    let place = |at: usize| {
        let before = signs.iter().take_while(|(start, _)| *start <= at);
        at + before.map(|(_, sign)| sign.len()).sum::<usize>()
    };
    let (from, tail) = change(&bare, new, caret);
    let to = bare.len() - tail;
    let typed = &new[from..new.len() - tail];
    if typed.is_empty()
        && &bare[from..to] == "\n"
        && let Some((_, sign)) = signs.iter().find(|(at, _)| *at == to)
    {
        // Backspace at the start of an item makes it normal text.
        let new = [&full[..sign.start], &full[sign.end..]].concat();
        return type_into(source, block, &new, sign.start, typing);
    }
    let changed = [&full[..place(from)], typed, &full[place(to)..]].concat();
    let caret = if caret < from {
        place(caret)
    } else if caret <= from + typed.len() {
        place(from) + caret - from
    } else {
        place(caret + bare.len() - new.len()) + changed.len() - full.len()
    };
    type_into(source, block, &changed, caret, typing)
}

fn letters<'a>(atoms: &[Atom], source: &'a str) -> Vec<Letter<'a>> {
    let letter = |a: &Atom| Letter {
        c: a.c,
        styles: a.styles.clone(),
        raw: &source[a.start..a.end],
        at: a.end,
    };
    atoms.iter().map(letter).collect()
}

fn common(a: impl Iterator<Item = u8>, b: impl Iterator<Item = u8>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).count()
}

/// Turns a marker typed at the start of a line into that kind of line. The first `kept` letters are old.
fn mark(draft: &mut Draft, kept: usize) {
    let text: String = draft.content.iter().map(|l| l.c).collect();
    // Lists are copied with the signs they show.
    let signs = [
        ("• ", "- "),
        ("☐ ", "- [ ] "),
        ("☑ ", "- [x] "),
        ("│ ", "> "),
    ];
    let pasted = signs
        .iter()
        .find(|(sign, _)| text.trim_start_matches(' ').starts_with(sign));
    if let Some((_, marker)) = pasted
        && kept == 0
    {
        let spaces = indent(&text);
        if draft.prefix.is_empty() {
            draft.prefix = " ".repeat(spaces.min(MAX_INDENT)) + marker;
        }
        draft.content.drain(..spaces + 2);
        return;
    }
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
    // Overlapping styles can be written when the space between them has none.
    let mut apart = tidy.clone();
    for i in 1..apart.len().max(1) - 1 {
        if space(apart[i].c) && apart[i - 1].styles != apart[i + 1].styles {
            apart[i].styles = Styles::default();
        }
    }
    let same = |(a, l): (&Atom, &Letter)| a.c == l.c && a.styles == l.styles;
    let attempt = |letters: &[Letter]| {
        for escape in [Escape::Never, Escape::Typed, Escape::All] {
            for italic in ['*', '_'] {
                let text = spell(letters, escape, italic);
                if text.trim_start().starts_with("```") || text.trim_start().starts_with("~~~") {
                    continue;
                }
                let body = format!("{prefix}{text}");
                let read = lines(&body, inner).swap_remove(0);
                if !read.code
                    && read.prefix == prefix
                    && read.content.len() == letters.len()
                    && read.content.iter().zip(letters).all(same)
                {
                    return Some((text, read.content));
                }
            }
        }
        None
    };
    if let Some(written) = [&tidy, &apart, &trimmed]
        .into_iter()
        .find_map(|l| attempt(l))
    {
        return written;
    }
    // Drop one style at a time where the text reads back wrong, so that links elsewhere survive.
    // shortcut: 50 repairs, then the whole line loses its styles. Raise it if real notes get there.
    for _ in 0..50 {
        let read = inline(&spell(&tidy, Escape::All, '*'), 0);
        let wrong = read
            .iter()
            .zip(&tidy)
            .take_while(|pair| same(*pair))
            .count();
        if !drop_style(&mut tidy, wrong) {
            break;
        }
        if let Some(written) = attempt(&tidy) {
            return written;
        }
    }
    tidy.iter_mut().for_each(|l| l.styles = Styles::default());
    let text = spell(&tidy, Escape::All, '*');
    let atoms = inline(&text, prefix.len());
    (text, atoms)
}

/// Takes one style from the stretch of letters at `at`, or the nearest that has one. Links go last.
fn drop_style(letters: &mut [Letter], at: usize) -> bool {
    let drops: [(fn(&Styles) -> bool, fn(&mut Styles)); 3] = [
        (
            |s| s.bold || s.italic || s.strike,
            |s| (s.bold, s.italic, s.strike) = (false, false, false),
        ),
        (|s| s.code, |s| s.code = false),
        (|s| s.link.is_some(), |s| s.link = None),
    ];
    for (has, clear) in drops {
        let near = (at..letters.len()).chain((0..at.min(letters.len())).rev());
        let Some(at) = near.into_iter().find(|i| has(&letters[*i].styles)) else {
            continue;
        };
        let first = letters[..at].iter().rposition(|l| !has(&l.styles));
        let rest = &mut letters[first.map_or(0, |i| i + 1)..];
        rest.iter_mut()
            .take_while(|l| has(&l.styles))
            .for_each(|l| clear(&mut l.styles));
        return true;
    }
    false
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

/// The closing marks a look needs. A link's opening mark is `[`.
fn marks(styles: &Styles, italic: char) -> Vec<(usize, String)> {
    let link = styles.link.as_ref().map(|url| {
        let odd = url.contains(|c: char| c.is_whitespace() || "()".contains(c));
        if odd {
            format!("](<{url}>)")
        } else {
            format!("]({url})")
        }
    });
    let bold = styles.bold.then(|| "**".into());
    let slanted = styles.italic.then(|| italic.into());
    let struck = styles.strike.then(|| "~~".into());
    let all = [link, bold, slanted, struck].into_iter().enumerate();
    all.filter_map(|(level, mark)| Some((level, mark?)))
        .collect()
}

/// Writes letters with their marks.
fn spell(letters: &[Letter], escape: Escape, italic: char) -> String {
    let mut out = String::new();
    let mut open: Vec<(usize, String)> = vec![];
    let mut leading = true;
    let mut i = 0;
    while i < letters.len() {
        let styles = &letters[i].styles;
        if i == 0 || letters[i - 1].styles != *styles {
            let mut wanted = marks(styles, italic);
            let shared = open.iter().take_while(|mark| wanted.contains(mark)).count();
            for (_, mark) in open.drain(shared..).rev() {
                out.push_str(&mark);
            }
            wanted.retain(|mark| !open.contains(mark));
            // What lasts longest goes outside, so it need not close and open again.
            wanted.sort_by_cached_key(|mark| {
                let lasts = |l: &&Letter| marks(&l.styles, italic).contains(mark);
                std::cmp::Reverse(letters[i..].iter().take_while(lasts).count())
            });
            for (level, mark) in wanted {
                out.push_str(if level == 0 { "[" } else { &mark });
                open.push((level, mark));
            }
        }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Button {
    Heading,
    Bullets,
    Numbers,
    Checklist,
    Quote,
    Bold,
    Italic,
    Strike,
    Code,
    Link(String),
    Unlink,
    Divider,
    MoveIn,
    MoveOut,
}

impl Button {
    fn marker(&self) -> Option<&'static str> {
        Some(match self {
            Button::Heading => "# ",
            Button::Bullets => "- ",
            Button::Numbers => "1. ",
            Button::Checklist => "- [ ] ",
            Button::Quote => "> ",
            _ => return None,
        })
    }

    fn flag(&self) -> Option<fn(&mut Styles) -> &mut bool> {
        Some(match self {
            Button::Bold => |s| &mut s.bold,
            Button::Italic => |s| &mut s.italic,
            Button::Strike => |s| &mut s.strike,
            Button::Code => |s| &mut s.code,
            _ => return None,
        })
    }
}

/// `selection` is in source bytes of the whole note. Without one, line buttons add a line at the end.
pub fn press(
    source: &str,
    selection: Option<Range<usize>>,
    typing: Option<&Styles>,
    button: Button,
) -> Result<Edited, String> {
    let Some(range) = selection else {
        let gap = button.marker().is_some() && !source.is_empty() && !source.ends_with('\n');
        let source = format!("{source}{}", if gap { "\n" } else { "" });
        return press(&source, Some(source.len()..source.len()), typing, button);
    };
    source.get(range.clone()).ok_or("invalid selection")?;
    let all = lines(source, false);
    let picked = pick(&all, &range);
    if picked.clone().all(|i| all[i].code) {
        return Err("cannot format a code block".into());
    }
    let top = all[picked.start].start;

    if button == Button::Divider {
        let last = picked.end - 1;
        let blank = |i: usize| all[i].body.trim().is_empty();
        let rule = match (blank(last), last > 0 && !blank(last - 1)) {
            (false, _) => "\n\n---",
            (_, true) => "\n---",
            _ => "---",
        };
        let end = all[last].start + all[last].body.len();
        let eol = if all[last].eol.is_empty() {
            "\n"
        } else {
            all[last].eol
        };
        let rest = &source[end + all[last].eol.len()..];
        let at = end + rule.len() + eol.len();
        let text = [&source[..end], rule, eol, rest].concat();
        return Ok(Edited {
            text,
            start: at,
            end: at,
            typing: None,
        });
    }

    if let Some(marker) = button.marker() {
        let usable = |i: &usize| !all[*i].code && !is_rule(all[*i].prefix);
        let mut targets: Vec<usize> = picked.clone().filter(usable).collect();
        if targets.iter().any(|i| !all[*i].body.trim().is_empty()) {
            targets.retain(|i| !all[*i].body.trim().is_empty());
        }
        if targets.is_empty() {
            return Err("nothing to format".into());
        }
        let wanted = kind(marker);
        let on = targets.iter().all(|i| {
            let kind = kind(all[*i].prefix);
            kind == wanted
                || matches!(
                    (kind, wanted),
                    (BlockKind::Heading(_), BlockKind::Heading(_))
                )
        });
        let mut edited = rewrite(source, &all, picked.clone(), &range, |i, letters| {
            if !targets.contains(&i) {
                return None;
            }
            if on {
                return Some(String::new());
            }
            let mut spaces = indent(all[i].prefix);
            if all[i].prefix.is_empty() {
                spaces = letters.iter().take_while(|l| l.c == ' ').count();
                letters.drain(..spaces);
            }
            let nests = !matches!(button, Button::Heading | Button::Quote);
            Some(" ".repeat(if nests { spaces.min(MAX_INDENT) } else { 0 }) + marker)
        });
        let last = &all[picked.end - 1];
        let rest = last.start + last.body.len() + last.eol.len();
        let end = edited.text.len() - (source.len() - rest);
        renumber(&mut edited, source, top, top..end, (end, rest));
        return Ok(edited);
    }

    if matches!(button, Button::MoveIn | Button::MoveOut) {
        let (can_in, can_out) = movable(&all, picked.clone());
        if !(if button == Button::MoveIn {
            can_in
        } else {
            can_out
        }) {
            return Err("cannot move this line".into());
        }
        let mut edited = rewrite(source, &all, picked.clone(), &range, |i, _| {
            let (spaces, marker) = list_marker(all[i].prefix)?;
            let spaces = match button {
                Button::MoveIn => (spaces + 2).min(MAX_INDENT),
                _ => spaces.saturating_sub(2),
            };
            let marker = if kind(marker) == BlockKind::NumberedList {
                "1. "
            } else {
                marker
            };
            Some(" ".repeat(spaces) + marker)
        });
        let last = &all[picked.end - 1];
        let rest = last.start + last.body.len() + last.eol.len();
        let end = edited.text.len() - (source.len() - rest);
        renumber(&mut edited, source, top, top..end, (end, rest));
        return Ok(edited);
    }

    if let Some(flag) = button.flag() {
        if range.is_empty() {
            let mut look = typing
                .cloned()
                .unwrap_or_else(|| look(&all[picked.start], range.start));
            *flag(&mut look) ^= true;
            return Ok(Edited {
                text: source.into(),
                start: range.start,
                end: range.start,
                typing: Some(look),
            });
        }
        let on = selected(&all[picked.clone()], &range).all(|a| *flag(&mut a.styles.clone()));
        return Ok(rewrite(source, &all, picked, &range, |i, letters| {
            let inside = letters
                .iter_mut()
                .filter(|l| l.at > range.start && l.at <= range.end);
            inside.for_each(|l| *flag(&mut l.styles) = !on);
            Some(all[i].prefix.into())
        }));
    }

    let url = match &button {
        Button::Link(url) => Some(web_address(url)?),
        _ => None,
    };
    let around = linked(&all[picked.start], &range);
    if url.is_none() && around.is_none() && range.is_empty() {
        return Err("no link here".into());
    }
    Ok(rewrite(source, &all, picked, &range, |i, letters| {
        let mut inside = range.clone();
        if range.is_empty() {
            if let Some((_, link)) = &around {
                inside = link.clone();
            } else {
                let at = letters.iter().take_while(|l| l.at <= range.start).count();
                let new = url.iter().flat_map(|url| url.chars()).map(|c| Letter {
                    c,
                    styles: Styles {
                        link: url.clone(),
                        ..Styles::default()
                    },
                    raw: "",
                    at: range.start,
                });
                letters.splice(at..at, new);
                return Some(all[i].prefix.into());
            }
        }
        for letter in letters
            .iter_mut()
            .filter(|l| l.at > inside.start && l.at <= inside.end)
        {
            letter.styles.link = url.clone();
        }
        Some(all[i].prefix.into())
    }))
}

const MAX_INDENT: usize = 6;

/// What the buttons should show for the caret or selection.
#[derive(Debug, PartialEq, Eq)]
pub struct Active {
    pub kind: BlockKind,
    /// `link` is the link the caret is in, though typing there may not continue it.
    pub styles: Styles,
    pub can_move_in: bool,
    pub can_move_out: bool,
}

pub fn active(source: &str, selection: Option<Range<usize>>, typing: Option<&Styles>) -> Active {
    let mut out = Active {
        kind: BlockKind::Paragraph,
        styles: typing.cloned().unwrap_or_default(),
        can_move_in: false,
        can_move_out: false,
    };
    let Some(range) = selection.filter(|r| source.get(r.clone()).is_some()) else {
        return out;
    };
    let all = lines(source, false);
    let picked = pick(&all, &range);
    let line = &all[picked.start];
    out.kind = if line.code {
        BlockKind::CodeBlock
    } else {
        kind(line.prefix)
    };
    (out.can_move_in, out.can_move_out) = movable(&all, picked.clone());
    if range.is_empty() {
        if typing.is_none() {
            out.styles = look(line, range.start);
        }
    } else {
        let every = |flag: fn(&Styles) -> bool| {
            let mut letters = selected(&all[picked.clone()], &range).peekable();
            letters.peek().is_some() && letters.all(|a| flag(&a.styles))
        };
        out.styles.bold = every(|s| s.bold);
        out.styles.italic = every(|s| s.italic);
        out.styles.strike = every(|s| s.strike);
        out.styles.code = every(|s| s.code);
    }
    out.styles.link = linked(line, &range).map(|(url, _)| url);
    out
}

/// The lines a selection touches. One ending at the start of a line does not touch it.
fn pick(all: &[Line], range: &Range<usize>) -> Range<usize> {
    let at = |pos: usize| all.partition_point(|l| l.start <= pos) - 1;
    let (first, last) = (at(range.start), at(range.end));
    first..last + usize::from(last == first || range.end > all[last].start)
}

fn is_rule(marker: &str) -> bool {
    prefix(marker).1.starts_with('─')
}

fn kind(marker: &str) -> BlockKind {
    match marker.trim_start_matches(' ') {
        "" => BlockKind::Paragraph,
        "- " | "* " => BlockKind::BulletList,
        m if m.starts_with('#') => BlockKind::Heading(m.len() as u8 - 1),
        m if m.starts_with('>') => BlockKind::Quote,
        m if m.starts_with("- [") => BlockKind::Checklist,
        m if m.starts_with(|c: char| c.is_ascii_digit()) => BlockKind::NumberedList,
        _ => BlockKind::Paragraph,
    }
}

/// Selected letters, spaces aside.
fn selected<'a>(lines: &'a [Line], range: &'a Range<usize>) -> impl Iterator<Item = &'a Atom> {
    let letters = lines.iter().filter(|l| !l.code).flat_map(|l| &l.content);
    letters.filter(|a| a.end > range.start && a.end <= range.end && !a.c.is_whitespace())
}

/// How text typed at `at` continues the line. Nothing would lead out of a link or code again, so those end.
fn look(line: &Line, at: usize) -> Styles {
    let split = line.content.partition_point(|a| a.end <= at);
    let before = split.checked_sub(1).map(|i| &line.content[i].styles);
    let mut look = before.cloned().unwrap_or_default();
    let next = line.content.get(split).map(|a| &a.styles);
    look.code &= next.is_some_and(|n| n.code);
    look.link = look
        .link
        .filter(|url| next.is_some_and(|n| n.link.as_ref() == Some(url)));
    look
}

/// The link at the caret or start of the selection, and the source it covers.
fn linked(line: &Line, range: &Range<usize>) -> Option<(String, Range<usize>)> {
    let split = line.content.partition_point(|a| a.end <= range.start);
    let link = |i: usize| line.content.get(i)?.styles.link.as_ref();
    let at = [split, split.wrapping_sub(1)]
        .into_iter()
        .find(|i| link(*i).is_some())?;
    if at < split && !range.is_empty() {
        return None;
    }
    let url = link(at)?;
    let first = (0..at)
        .rev()
        .take_while(|i| link(*i) == Some(url))
        .last()
        .unwrap_or(at);
    let last = (at..line.content.len())
        .take_while(|i| link(*i) == Some(url))
        .last()?;
    Some((
        url.clone(),
        line.content[first].start..line.content[last].end,
    ))
}

/// Whether the lines can move in and out. An item can only go under one above it.
fn movable(all: &[Line], picked: Range<usize>) -> (bool, bool) {
    let level = |i: usize| list_marker(all[i].prefix).map(|(indent, _)| indent);
    let mut items = picked.filter_map(|i| Some((i, level(i)?)));
    let Some((first, spaces)) = items.next() else {
        return (false, false);
    };
    let parent = first.checked_sub(1).and_then(level);
    let can_in = spaces < MAX_INDENT && parent.is_some_and(|p| p >= spaces);
    (can_in, spaces > 0 || items.any(|(_, spaces)| spaces > 0))
}

fn web_address(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    let named = typed
        .split_once(':')
        .is_some_and(|(scheme, _)| !scheme.contains(['.', '/']));
    let url = if named {
        typed.into()
    } else {
        format!("https://{typed}")
    };
    if typed.is_empty()
        || typed.contains(|c: char| c.is_whitespace() || c.is_control())
        || !safe_link(&url)
    {
        return Err("not a web address".into());
    }
    Ok(url)
}

/// Gives the picked lines a new marker and letters. `change` returns the marker, or `None` to leave a line alone.
fn rewrite<'a>(
    source: &'a str,
    all: &[Line],
    picked: Range<usize>,
    range: &Range<usize>,
    mut change: impl FnMut(usize, &mut Vec<Letter<'a>>) -> Option<String>,
) -> Edited {
    let last = &all[picked.end - 1];
    let rest = last.start + last.body.len();
    let mut text = String::from(&source[..all[picked.start].start]);
    let (mut start, mut end) = (0, 0);
    for i in picked.clone() {
        let line = &all[i];
        let mut letters = letters(&line.content, source);
        let changed = if line.code {
            None
        } else {
            change(i, &mut letters)
        };
        let changed = changed.map(|prefix| {
            let (text, atoms) = write(&prefix, &letters, false);
            (prefix, text, atoms)
        });
        let place = |at: usize| match &changed {
            None => at.clamp(line.start, line.start + line.body.len()) - line.start,
            Some((prefix, _, atoms)) => {
                let before = letters.iter().take_while(|l| l.at <= at).count();
                let atom = before.checked_sub(1).and_then(|i| atoms.get(i));
                atom.map_or(prefix.len(), |a| a.end)
            }
        };
        if i == picked.start {
            start = text.len() + place(range.start);
        }
        end = text.len() + place(range.end);
        match &changed {
            None => text.push_str(line.body),
            Some((prefix, content, _)) => text.extend([prefix.as_str(), content]),
        }
        if i + 1 < picked.end {
            text.push_str(line.eol);
        }
    }
    let end = end.max(start);
    text.push_str(&source[rest..]);
    Edited {
        text,
        start,
        end,
        typing: None,
    }
}

/// The number of the item above each numbered item, at the same level.
#[derive(Default)]
struct Counts(Vec<(usize, u64)>);

impl Counts {
    fn above(&mut self, indent: usize) -> Option<u64> {
        self.0.retain(|(level, _)| *level <= indent);
        self.0
            .pop_if(|(level, _)| *level == indent)
            .map(|(_, count)| count)
    }
}

fn number(marker: &str) -> Option<u64> {
    marker.strip_suffix(". ")?.parse().ok()
}

fn opens_code(line: &str) -> bool {
    ["```", "~~~"]
        .iter()
        .any(|f| line.trim_start().starts_with(f))
}

/// Counts on the items in `added`, and those below that counted on in `source` too. Others keep their
/// number, as `31. Dec` is a date. From the first of `kept_from` the lines are those from its second in `source`.
fn renumber(
    edited: &mut Edited,
    source: &str,
    from: usize,
    added: Range<usize>,
    kept_from: (usize, usize),
) {
    let text = &edited.text;
    let mut top = from;
    while top > 0 {
        let above = text[..top - 1].rfind('\n').map_or(0, |n| n + 1);
        if list_marker(&text[above..top]).is_none() {
            break;
        }
        top = above;
    }
    let mut counted = vec![];
    let mut counts = Counts::default();
    let mut at = top;
    for line in source[top..].split_inclusive('\n') {
        if opens_code(line) || at >= kept_from.1 && list_marker(line).is_none() {
            break;
        }
        if let Some((indent, marker)) = list_marker(line) {
            let above = counts.above(indent);
            if let Some(number) = number(marker) {
                if above.and_then(|n| n.checked_add(1)) == Some(number) {
                    counted.push(at);
                }
                counts.0.push((indent, number));
            }
        }
        at += line.len();
    }

    let (start, end) = (edited.start, edited.end);
    let mut out = String::new();
    let mut counts = Counts::default();
    let mut at = top;
    for line in text[top..].split_inclusive('\n') {
        let item = list_marker(line);
        if opens_code(line) || item.is_none() && at >= end {
            break;
        }
        let mut digits = 0..0;
        let mut new = String::new();
        if let Some((indent, marker)) = item {
            let above = counts.above(indent);
            if let Some(old) = number(marker) {
                let was = match at.checked_sub(kept_from.0) {
                    Some(0) => Some(kept_from.1),
                    Some(_) => (at + source.len()).checked_sub(text.len()),
                    None => None,
                };
                let counts_on =
                    added.contains(&at) || was.is_some_and(|at| counted.binary_search(&at).is_ok());
                let next = above
                    .filter(|_| counts_on)
                    .map_or(old, |n| n.saturating_add(1));
                if next != old {
                    digits = indent..indent + marker.len() - 2;
                    new = next.to_string();
                }
                counts.0.push((indent, next));
            }
        } else if !line.trim().is_empty() {
            counts.0.clear();
        }
        out.push_str(&line[..digits.start]);
        out.push_str(&new);
        out.push_str(&line[digits.end..]);
        at += line.len();
        let moved = |old: usize| old + top + out.len() - at;
        // Carets stand after the marker of their line.
        if (at - line.len()..=at).contains(&start) {
            edited.start = moved(start);
        }
        if (at - line.len()..=at).contains(&end) {
            edited.end = moved(end);
        }
    }
    edited.text.replace_range(top..at, &out);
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
            // A space can turn the start of a line into a marker, and Enter continues a list.
            assert!(
                shown.text == new || " \n".contains(c),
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
    fn a_style_that_cannot_be_written_costs_nothing_else() {
        let pressed = |source: &str, picked: &str| {
            let shown = show(source, false);
            let at = shown.text.find(picked).unwrap();
            let range = shown.source(at)..shown.source(at + picked.len());
            press(source, Some(range), None, Bold).unwrap().text
        };
        let links = "この[サイト](https://bank.example)を見て。[店](https://shop.example)";
        assert_eq!(pressed(links, "サイトを見て"), links);
        let code = "Use `ls`s and [Shop](https://shop.example) **now**";
        assert_eq!(pressed(code, "ls"), code);
        let bank = "See [Bank](https://bank.example) **`today`** or *so*";
        let plain = Styles::default();
        let new = "See Bank todays or so";
        let e = type_into(bank, 0..bank.len(), new, 15, Some(&plain)).unwrap();
        assert_eq!(e.text, "See [Bank](https://bank.example) `today`s or *so*");
    }

    #[test]
    fn typed_numbers_are_not_corrected() {
        for (source, new, caret, expected) in [
            ("24. D\n31. D", "24. D\n31. D\n", 12, "24. D\n31. D\n32. "),
            (
                "1999. a\n2005. b",
                "1999. a\n2005. b\n",
                16,
                "1999. a\n2005. b\n2006. ",
            ),
            (
                "- a\n3. x\n8. y",
                "• a\n\n3. x\n8. y",
                6,
                "- a\n- \n3. x\n8. y",
            ),
            (
                "1. a\n5. b\n6. c",
                "1. a\n\n5. b\n6. c",
                5,
                "1. a\n2. \n5. b\n6. c",
            ),
            (
                "1. a **b**\n2. __c__",
                "1. a \nb\n2. c",
                6,
                "1. a \n2. **b**\n3. __c__",
            ),
        ] {
            assert_eq!(edit(source, new, caret), expected, "{source:?}");
        }
        assert_eq!(
            on("a||\n1999. x\n2005. y", Heading),
            "# a||\n1999. x\n2005. y"
        );
    }

    #[test]
    fn joining_a_code_block_keeps_the_line_and_caret() {
        let source = "- say \\*hi\\* **📝**\n```\ncode\n```";
        let new = "• say *hi* 📝```\ncode\n```";
        let e = type_into(source, 0..source.len(), new, "• say *hi* 📝".len(), None).unwrap();
        assert!(e.text.starts_with("- say \\*hi\\* **📝**"), "{}", e.text);
        assert_eq!(show(&e.text, false).visible(e.start), "• say *hi* 📝".len());
        assert_eq!(edit("\n```\n*a*\n```", "```\n*a*\n```", 0), "```\n*a*\n```");
    }

    #[test]
    fn copied_lists_stay_lists() {
        assert_eq!(
            edit("", "• a\n  ☐ b\n☑ c\n│ d", 17),
            "- a\n  - [ ] b\n- [x] c\n> d"
        );
        assert_eq!(edit("- ", "• • a\n• b", 13), "- a\n- b");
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
            let s = s.replace(|c: char| "•│☐☑─. \r".contains(c) || c.is_ascii_digit(), "");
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
                // Numbers below may move along.
                let line = |s: &str| {
                    let line = s.rsplit('\n').nth(n).unwrap_or_default();
                    line.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit())
                        .to_string()
                };
                assert_eq!(line(&source), line(&edited.text), "{context}");
            }
            source = edited.text;
        }
    }

    #[test]
    fn enter_continues_and_ends_lists() {
        for (source, caret, expected) in [
            ("- a **bc**", 7, "- a **b**\n- **c**"),
            ("- a\n- ", 11, "- a\n"),
            ("- a\n- ", 5, "- a\n- \n- "),
            ("1. a\n2. b", 4, "1. a\n2. \n3. b"),
            ("  - a\nb", 7, "  - a\n  - \nb"),
            ("> a", 5, "> a\n"),
            ("- [x] a", 5, "- [x] a\n- [ ] "),
        ] {
            let mut new = show(source, false).text;
            let caret = caret.min(new.len());
            new.insert(caret, '\n');
            assert_eq!(edit(source, &new, caret + 1), expected, "{source:?}");
        }
        // A fast key can arrive together with Enter.
        assert_eq!(edit("- a", "• a\nb", 7), "- a\n- b");
        // A checklist item's own field does not hold its marker.
        let e = type_into("- [ ] ab\nc", 6..8, "a\nb", 2, None).unwrap();
        assert_eq!((e.text.as_str(), e.start), ("- [ ] a\n- [ ] b\nc", 14));
        let e = type_into("a\n- [ ] \nc", 8..8, "\n", 1, None).unwrap();
        assert_eq!((e.text.as_str(), e.start), ("a\n\nc", 2));
        assert_eq!(edit("1. a\n2. b\n3. c", "1. a\n3. c", 5), "1. a\n2. c");
    }

    use Button::*;

    /// Presses a button with the text between the two `|` selected, and marks the new selection the same way.
    fn on(source: &str, button: Button) -> String {
        let start = source.find('|').unwrap();
        let end = source.rfind('|').unwrap() - 1;
        let e = press(&source.replace('|', ""), Some(start..end), None, button).unwrap();
        let mut text = e.text;
        text.insert(e.end, '|');
        text.insert(e.start, '|');
        text
    }

    #[test]
    fn line_buttons_toggle_and_count() {
        for (source, button, expected) in [
            ("|milk\n\neggs|", Bullets, "- |milk\n\n- eggs|"),
            ("- |milk\n- eggs|", Bullets, "|milk\neggs|"),
            ("|a\nb\nc|\nd", Numbers, "1. |a\n2. b\n3. c|\nd"),
            ("1. a\n|b|\n2. c", Numbers, "1. a\n2. |b|\n3. c"),
            ("# |a|", Checklist, "- [ ] |a|"),
            ("- [x] a||", Checklist, "a||"),
            ("## a||", Heading, "a||"),
            ("a||", Quote, "> a||"),
            ("||", Bullets, "- ||"),
            ("  a||", Bullets, "  - a||"),
            ("- # a||", Bullets, "\\# a||"),
            ("a\r\nb||\r\nc", Bullets, "a\r\n- b||\r\nc"),
            ("- a\n- |b|", MoveIn, "- a\n  - |b|"),
            ("1. a\n2. b||\n3. c", MoveIn, "1. a\n  1. b||\n2. c"),
            ("1. a\n  1. b||", MoveOut, "1. a\n2. b||"),
            ("text||", Divider, "text\n\n---\n||"),
            ("a||\nb", Divider, "a\n\n---\n||b"),
            ("||", Divider, "---\n||"),
            ("a\n||", Divider, "a\n\n---\n||"),
        ] {
            assert_eq!(on(source, button), expected, "{source:?}");
        }
        assert_eq!(press("a", None, None, Heading).unwrap().text, "a\n# ");
        assert_eq!(press("a\n", None, None, Bullets).unwrap().text, "a\n- ");
        for (source, button) in [
            ("- a", MoveIn),
            ("a", MoveIn),
            ("- a", MoveOut),
            ("```\na\n```", Bullets),
            ("```\na\n```", Bold),
            ("---", Bullets),
        ] {
            assert!(
                press(source, Some(0..source.len()), None, button).is_err(),
                "{source:?}"
            );
        }
        assert!(press("📝", Some(1..4), None, Bold).is_err());
    }

    #[test]
    fn style_buttons_change_the_selection() {
        let link = |s: &str| Link(s.into());
        for (source, button, expected) in [
            ("|one\ntwo|", Bold, "|**one**\n**two|**"),
            ("- |one|", Italic, "- |*one|*"),
            ("**on|e** two|", Bold, "**on|e two|**"),
            ("**|one|**", Bold, "|one|"),
            ("**o|n|e**", Bold, "**o|**n|**e**"),
            ("|*a* b|", Strike, "|~~*a* b|~~"),
            ("|a b|", Code, "|`a b|`"),
            (
                "|docs|",
                link("example.com"),
                "|[docs|](https://example.com)",
            ),
            (
                "a ||",
                link("mailto:a@b.c"),
                "a [mailto:a@b.c||](mailto:a@b.c)",
            ),
            (
                "[a||b](https://x.y) c",
                link("http://z"),
                "[a||b](http://z) c",
            ),
            ("[a||b](https://x.y) c", Unlink, "a||b c"),
        ] {
            assert_eq!(on(source, button), expected, "{source:?}");
        }
        for url in ["javascript:x", "", " ", "file:///etc", "a b"] {
            assert!(press("a", Some(0..1), None, link(url)).is_err(), "{url:?}");
        }
    }

    #[test]
    fn styles_without_a_selection_wait_for_typing() {
        let first = press("ab", Some(1..1), None, Bold).unwrap();
        assert_eq!((first.text.as_str(), first.start), ("ab", 1));
        assert!(first.typing.as_ref().unwrap().bold);
        let e = type_into("ab", 0..2, "axb", 2, first.typing.as_ref()).unwrap();
        assert_eq!(e.text, "a**x**b");
        let second = press("ab", Some(1..1), first.typing.as_ref(), Bold).unwrap();
        assert!(!second.typing.unwrap().bold);
        // Autocorrect fixes the bold word along with the space typed after Bold was turned off.
        let off = Styles::default();
        let e = type_into("**teh**", 0..7, "the ", 4, Some(&off)).unwrap();
        assert_eq!((e.text.as_str(), e.typing), ("**the** ", Some(off)));
        // Inside bold text the first press turns it off.
        assert!(
            !press("**ab**", Some(3..3), None, Bold)
                .unwrap()
                .typing
                .unwrap()
                .bold
        );
    }

    #[test]
    fn active_matches_the_caret() {
        use crate::edit::BlockKind as Kind;
        let at = |s: &str, at: usize| active(s, Some(at..at), None);
        for (source, kind) in [
            ("a", Kind::Paragraph),
            ("## a", Kind::Heading(2)),
            ("> a", Kind::Quote),
            ("- a", Kind::BulletList),
            ("1. a", Kind::NumberedList),
            ("- [x] a", Kind::Checklist),
            ("```\na", Kind::CodeBlock),
        ] {
            assert_eq!(at(source, source.len()).kind, kind, "{source:?}");
        }
        let nested = at("- a\n  - **b**", 11);
        assert!(nested.styles.bold && !nested.can_move_in && nested.can_move_out);
        assert!(at("- a\n- b", 5).can_move_in);
        assert_eq!(
            at("[a](https://x.y)", 2).styles.link.as_deref(),
            Some("https://x.y")
        );
        assert!(active("**a** b", Some(0..3), None).styles.bold);
        assert!(!active("**a** b", Some(0..7), None).styles.bold);
        assert_eq!(active("- a", None, None).kind, Kind::Paragraph);
    }

    #[test]
    fn overlapping_styles_survive() {
        for (source, button, expected) in [
            ("|**a** b|", Italic, "|***a** b|*"),
            ("a **|b** c|", Italic, "a |***b** c|*"),
            ("|[a](https://x.y) b|", Bold, "|**[a](https://x.y) b|**"),
        ] {
            assert_eq!(on(source, button), expected, "{source:?}");
        }
    }

    #[test]
    fn typing_beside_signs_loses_nothing() {
        let bare = |source: &str| {
            let s = show(source, false);
            let mut text = s.text.clone();
            for sign in s.signs.iter().rev() {
                text.replace_range(sign.clone(), "");
            }
            text
        };
        let alphabet: Vec<char> = "abcd \n\né📝".chars().collect();
        let mut seed = 5u32;
        let mut random = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % n
        };
        let mut source = String::new();
        for i in 0..5_000 {
            if i % 20 == 0 {
                source = "- a **b**\n- c\n1. d\n2. d\n\n> a\n- [ ] b\n---\nb".into();
            }
            let old = bare(&source);
            let at: Vec<usize> = (0..=old.len())
                .filter(|i| old.is_char_boundary(*i))
                .collect();
            let from = random(at.len());
            let to = (from + [0, 0, 1, 3][random(4)]).min(at.len() - 1);
            let count = [0, 1, 1, 4][random(4)];
            let typed: String = (0..count)
                .map(|_| alphabet[random(alphabet.len())])
                .collect();
            let new = [&old[..at[from]], &typed, &old[at[to]..]].concat();
            let caret = at[from] + typed.len();
            let edited = type_beside(&source, 0..source.len(), &new, caret, None).unwrap();
            let words = |s: &str| s.split_whitespace().collect::<String>();
            let context = format!("{source:?} + {new:?} = {:?}", edited.text);
            assert_eq!(words(&bare(&edited.text)), words(&new), "{context}");
            assert!(edited.text.is_char_boundary(edited.start), "{context}");
            // Whatever is typed inside a line stays exactly as the keyboard has it.
            if !typed.contains('\n') && !typed.is_empty() && from == to && !source.contains("---") {
                assert_eq!(bare(&edited.text), new, "{context}");
            }
            source = edited.text;
        }
    }
}
