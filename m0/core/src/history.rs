//! Bounded, per-note undo. Store changed spans instead of copying the entire
//! document into each undo step. All offsets below are UTF-8 byte boundaries.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

struct Change {
    title: bool,
    start: usize,
    spill: Option<(std::fs::File, usize)>,
    removed: String,
    inserted: String,
}

#[derive(Default)]
pub struct History {
    title: String,
    body: String,
    past: VecDeque<Change>,
    future: Vec<Change>,
    pub temp_dir: Option<std::path::PathBuf>,
    pub warning: bool,
    last: Option<Instant>,
}

impl History {
    pub fn new(title: String, body: String) -> Self {
        Self {
            title,
            body,
            ..Self::default()
        }
    }
    pub fn text(&self) -> (&str, &str) {
        (&self.title, &self.body)
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn record(&mut self, title: &str, body: &str) {
        if self.title != title {
            self.change(true, title);
        }
        if self.body != body {
            self.change(false, body);
        }
    }

    fn change(&mut self, title: bool, new: &str) {
        let old = if title {
            &mut self.title
        } else {
            &mut self.body
        };
        let start = old
            .chars()
            .zip(new.chars())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum::<usize>();
        let tail = old[start..]
            .chars()
            .rev()
            .zip(new[start..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum::<usize>();
        let removed = &old[start..old.len() - tail];
        let inserted = &new[start..new.len() - tail];
        let now = Instant::now();
        let typing = removed.is_empty() && inserted.chars().count() == 1 && inserted != "\n";
        if typing
            && self
                .last
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(1))
            && let Some(prev) = self.past.back_mut()
            && prev.spill.is_none()
            && prev.title == title
            && prev.start + prev.inserted.len() == start
        {
            prev.inserted.push_str(inserted);
        } else {
            self.past.push_back(Change {
                spill: None,
                title,
                start,
                removed: removed.into(),
                inserted: inserted.into(),
            });
            if self.past.len() > 200 {
                self.past.pop_front();
            }
        }
        self.last = typing.then_some(now);
        self.future.clear();
        old.clear();
        old.push_str(new);
        self.trim(16 * 1024 * 1024);
    }

    fn trim(&mut self, budget: usize) {
        use std::io::Write;
        let mut used = 0;
        for c in self.past.iter_mut().rev() {
            let size = c.removed.capacity() + c.inserted.capacity();
            if used + size <= budget {
                used += size;
                continue;
            }
            let result = (|| -> std::io::Result<_> {
                let mut f = match &self.temp_dir {
                    Some(dir) => tempfile::tempfile_in(dir)?,
                    None => tempfile::tempfile()?,
                };
                f.write_all(c.removed.as_bytes())?;
                f.write_all(c.inserted.as_bytes())?;
                Ok(f)
            })();
            let Ok(file) = result else {
                self.warning = true;
                self.past.clear();
                self.last = None;
                return;
            };
            c.spill = Some((file, c.removed.len()));
            c.removed = String::new();
            c.inserted = String::new();
        }
    }

    pub fn step(&mut self, redo: bool) {
        let item = if redo {
            self.future.pop()
        } else {
            self.past.pop_back()
        };
        let Some(c) = item else { return };
        let text = if c.title {
            &mut self.title
        } else {
            &mut self.body
        };
        use std::io::{Read, Seek};
        let mut buffer = String::new();
        let (removed, inserted) = if let Some((file, split)) = &c.spill {
            let mut f = file;
            if f.rewind()
                .and_then(|_| f.read_to_string(&mut buffer))
                .is_err()
                || !buffer.is_char_boundary(*split)
            {
                self.warning = true;
                self.past.clear();
                self.future.clear();
                return;
            }
            buffer.split_at(*split)
        } else {
            (c.removed.as_str(), c.inserted.as_str())
        };
        let (from, to) = if redo {
            (removed, inserted)
        } else {
            (inserted, removed)
        };
        text.replace_range(c.start..c.start + from.len(), to);
        if redo {
            self.past.push_back(c);
        } else {
            self.future.push(c);
        }
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_typing_and_branch() {
        let mut h = History::default();
        h.record("", "📝");
        h.record("", "📝文");
        h.record("Title", "📝文");
        h.step(false);
        assert_eq!(h.text(), ("", "📝文"));
        h.step(false);
        assert_eq!(h.text(), ("", ""));
        h.step(true);
        h.record("", "📝新");
        assert!(!h.can_redo());
        h.step(false);
        assert_eq!(h.text(), ("", "📝文"));
    }
    #[test]
    fn two_hundred_changes() {
        let mut h = History::default();
        for i in 1..=200 {
            h.record("", &"📝x".repeat(i));
        }
        for _ in 0..200 {
            assert!(h.can_undo());
            h.step(false);
        }
        assert_eq!(h.text(), ("", ""));
        for _ in 0..200 {
            assert!(h.can_redo());
            h.step(true);
        }
        assert_eq!(h.text().1, "📝x".repeat(200));
    }
}

#[test]
fn spill_preserves_undo() {
    let mut h = History::default();
    h.record("", "नोट");
    h.trim(1);
    h.step(false);
    assert_eq!(h.text().1, "");
    h.step(true);
    assert_eq!(h.text().1, "नोट");
}
