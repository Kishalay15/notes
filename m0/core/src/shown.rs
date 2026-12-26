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
}
