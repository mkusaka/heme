//! Several edits in one pass (`edit/batch.blood`).
//!
//! Edits that are clearly apart are collected against one tree. The rest runs in order: whenever
//! an edit could see the effect of a collected one, those are applied first.
use super::{Splice, apply};
use crate::text::newline;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// What an edit does to the document.
pub enum Change {
    /// Replaces one value.
    Replace(Splice),
    /// Adds a line with one key at the end of a section.
    Insert(Insert),
    /// Deletes the lines of an entry of `section`.
    Delete { section: usize, range: Range<usize> },
    /// Anything that changes the shape of tables or containers.
    Other(Vec<Splice>),
}

/// Where and how a line is added to a section.
pub struct Insert {
    pub section: usize,
    pub at: usize,
    /// The line, with the indentation of the last entry and a line ending.
    pub line: String,
    pub key: String,
    /// What has to stand before and after the first added line.
    pub before: &'static str,
    pub after: &'static str,
}

impl Insert {
    pub fn splice(self) -> Splice {
        Splice {
            range: self.at..self.at,
            text: [self.before, &self.line, self.after].concat(),
        }
    }
}

struct Inserted {
    splice: usize,
    /// Whether more lines can follow.
    open: bool,
    keys: HashSet<String>,
}

#[derive(Default)]
pub struct Batch {
    splices: Vec<Splice>,
    inserted: HashMap<usize, Inserted>,
    /// Sections that lose an entry.
    shrunk: HashSet<usize>,
    /// The range of the document that the splices cover.
    covered: Range<usize>,
    /// Whether a splice may change the line ending that new lines get.
    eol_changed: bool,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.splices.is_empty()
    }

    /// Whether `range` neither overlaps nor touches another splice.
    fn is_apart(&self, range: &Range<usize>) -> bool {
        self.is_empty()
            || range.start > self.covered.end
            || range.end < self.covered.start
            || self
                .splices
                .iter()
                .all(|s| s.range.end < range.start || range.end < s.range.start)
    }

    /// Notes whether replacing `range` by `text` can change the first line ending.
    fn note_eol(&mut self, src: &str, cr: bool, range: &Range<usize>, text: &str) {
        if self.eol_changed {
            return;
        }
        if !cr {
            self.eol_changed = text.contains('\r');
            return;
        }
        let s = src.as_bytes();
        let nl = memchr::memchr(b'\n', s).unwrap_or(s.len());
        if range.start > nl {
            return;
        }
        let eol = if nl > 0 && newline(s, nl - 1) == 2 {
            nl - 1
        } else {
            nl
        };
        self.eol_changed = range.end > eol || text.contains(['\n', '\r']);
    }

    fn push(&mut self, splice: Splice) {
        let r = &splice.range;
        self.covered = if self.is_empty() {
            r.clone()
        } else {
            self.covered.start.min(r.start)..self.covered.end.max(r.end)
        };
        self.splices.push(splice);
    }

    /// Takes the change, or gives it back when it has to wait for the ones before.
    pub fn add(&mut self, src: &str, cr: bool, change: Change) -> Result<(), Change> {
        match change {
            Change::Replace(splice) if self.is_apart(&splice.range) => {
                self.note_eol(src, cr, &splice.range, &splice.text);
                self.push(splice);
                Ok(())
            }
            Change::Insert(insert) => self.insert(src, cr, insert).map_err(Change::Insert),
            Change::Delete { section, range }
                if !self.inserted.contains_key(&section) && self.is_apart(&range) =>
            {
                self.note_eol(src, cr, &range, "");
                let text = String::new();
                self.push(Splice { range, text });
                self.shrunk.insert(section);
                Ok(())
            }
            change => Err(change),
        }
    }

    fn insert(&mut self, src: &str, cr: bool, insert: Insert) -> Result<(), Insert> {
        if self.eol_changed || self.shrunk.contains(&insert.section) {
            return Err(insert);
        }
        let at = insert.at..insert.at;
        if let Some(section) = self.inserted.get_mut(&insert.section) {
            if !section.open || section.keys.contains(&insert.key) {
                return Err(insert);
            }
            self.splices[section.splice].text.push_str(&insert.line);
            section.keys.insert(insert.key);
            // The new line ends like the others, so only the value matters.
            let value = insert.line.trim_end_matches(['\r', '\n']);
            self.note_eol(src, cr, &at, value);
            return Ok(());
        }
        if !self.is_apart(&at) {
            return Err(insert);
        }
        let new = Inserted {
            splice: self.splices.len(),
            open: insert.after.is_empty(),
            keys: HashSet::from([insert.key.clone()]),
        };
        self.inserted.insert(insert.section, new);
        let splice = insert.splice();
        self.note_eol(src, cr, &splice.range, &splice.text);
        self.push(splice);
        Ok(())
    }

    pub fn apply(self, src: &str) -> String {
        apply(src, self.splices)
    }
}
