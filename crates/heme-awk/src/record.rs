//! The current record: `$0`, lazily split fields, and assignments to them.

use std::rc::Rc;

use crate::input::separators;
use crate::num;
use crate::regex::{self, Regex};
use crate::scan;
use crate::utf;
use crate::value::{Value, View};
use crate::vm::{Fail, regex_fail};

#[cfg(test)]
#[path = "tests/record.rs"]
mod ported;

pub const MAX_FIELD: usize = 1_048_576;

/// `FS` in the form needed for splitting. A record keeps the one it was read with.
#[derive(Clone)]
pub enum Split {
    Blanks,
    Byte(u8),
    /// With an empty `RS`, a newline also separates fields.
    ByteOrNewline(u8),
    Chars,
    Regex(Rc<Regex>),
}

fn is_meta(b: u8) -> bool {
    b".^$*+?()[]{}|\\".contains(&b)
}

impl Split {
    pub fn new(fs: &[u8], paragraph: bool, cache: &mut regex::Cache) -> Result<Split, Fail> {
        Ok(match fs {
            [] => Split::Chars,
            b" " => Split::Blanks,
            [b] if paragraph && *b != b'\n' => Split::ByteOrNewline(*b),
            [b] => Split::Byte(*b),
            _ => Split::Regex(cache.get(fs, paragraph).map_err(regex_fail)?),
        })
    }

    /// The separator `/text/` of `split`, compiled as `re`. A blank is not special in it,
    /// but operators are.
    pub fn literal(text: &[u8], re: &Rc<Regex>) -> Split {
        match text {
            [] => Split::Chars,
            [b] if !is_meta(*b) => Split::Byte(*b),
            _ => Split::Regex(re.clone()),
        }
    }

    /// Splits `s` from `from` until `out` holds `want` fields. Returns where to resume.
    fn run(
        &self,
        s: &[u8],
        from: usize,
        want: usize,
        utf8: bool,
        out: &mut Vec<(usize, usize)>,
    ) -> Option<usize> {
        match self {
            Split::Blanks => scan::words(s, from, want, out),
            Split::Byte(b) => scan::split(s, from, [*b], want, out),
            Split::ByteOrNewline(b) => scan::split(s, from, [*b, b'\n'], want, out),
            Split::Chars => {
                let mut at = from;
                while at < s.len() {
                    if out.len() >= want {
                        return Some(at);
                    }
                    let n = utf::step(s, at, utf8);
                    out.push((at, at + n));
                    at += n;
                }
                None
            }
            Split::Regex(re) => {
                let mut lo = from;
                // One pass is cheaper unless the record is long and the rest may not be
                // needed.
                if from > 0 || (want < usize::MAX && s.len() > 256) {
                    let mut at = from;
                    while out.len() < want {
                        let sep = if at < s.len() {
                            re.find_at(s, at)
                        } else {
                            None
                        };
                        match sep {
                            None => {
                                out.push((lo, s.len()));
                                return None;
                            }
                            Some(m) if m.is_empty() => {
                                let last = m.start.min(s.len() - 1);
                                at = m.start + utf::step(s, last, utf8);
                            }
                            Some(m) => {
                                out.push((lo, m.start));
                                (lo, at) = (m.end, m.end);
                            }
                        }
                    }
                    return Some(lo);
                }
                separators(re, s, from, utf8, |a, b| {
                    out.push((lo, a));
                    lo = b;
                });
                out.push((lo, s.len()));
                None
            }
        }
    }

    pub fn all(&self, s: &[u8], utf8: bool, out: &mut Vec<(usize, usize)>) {
        out.clear();
        if !s.is_empty() {
            self.run(s, 0, usize::MAX, utf8, out);
        }
    }
}

/// Marks an entry of `fields` as an index into `assigned`.
const ASSIGNED: usize = usize::MAX;

pub struct Record {
    /// Text of `$0` when it is not a range of the reader's buffer.
    owned: Vec<u8>,
    /// An unused buffer for the next rebuilt record.
    spare: Vec<u8>,
    borrowed: Option<(usize, usize)>,
    fields: Vec<(usize, usize)>,
    assigned: Vec<Value>,
    /// Where splitting continues; `None` once every field is known.
    rest: Option<usize>,
    split: Split,
    /// Fields changed, so `$0` must be rebuilt before use.
    dirty: bool,
    /// `$0` came from input and may compare as a number.
    input: bool,
    /// The number (or empty value) last assigned to `$0`, which keeps its type.
    whole: Option<Value>,
    utf8: bool,
    /// Splitting goes at least this far once it starts.
    last_field: usize,
    /// The only field the program ever looks at. It is found without storing the others,
    /// and `fields` then begins with it.
    only_field: Option<usize>,
    /// Number of the field before the first one in `fields`.
    skipped: usize,
}

impl Record {
    pub fn new(utf8: bool, last_field: usize, only_field: Option<usize>) -> Record {
        Record {
            owned: vec![],
            spare: vec![],
            borrowed: None,
            fields: vec![],
            assigned: vec![],
            rest: None,
            split: Split::Blanks,
            dirty: false,
            input: false,
            whole: None,
            utf8,
            last_field,
            only_field,
            skipped: 0,
        }
    }

    fn reset(&mut self, split: &Split, len: usize) {
        if !self.assigned.is_empty() {
            self.assigned.clear();
        }
        self.fields.clear();
        self.skipped = 0;
        self.rest = (len > 0).then_some(0);
        if !matches!((&self.split, split), (Split::Blanks, Split::Blanks)) {
            self.split = split.clone();
        }
        self.dirty = false;
        self.whole = None;
    }

    /// Makes `$0` the range `r` of the reader's buffer.
    pub fn set_borrowed(&mut self, r: (usize, usize), split: &Split) {
        self.reset(split, r.1 - r.0);
        self.borrowed = Some(r);
        self.input = true;
    }

    /// Makes `$0` a copy of its own, swapping buffers with the caller.
    pub fn set_owned(&mut self, text: &mut Vec<u8>, split: &Split, input: bool) {
        self.reset(split, text.len());
        std::mem::swap(&mut self.owned, text);
        self.borrowed = None;
        self.input = input;
    }

    /// The buffer for a copy of its own while `$0` is in the reader's buffer.
    pub fn idle(&mut self) -> Option<&mut Vec<u8>> {
        self.borrowed.is_some().then_some(&mut self.owned)
    }

    /// Assigns `$0`.
    pub fn assign(&mut self, v: &Value, text: &mut Vec<u8>, split: &Split) {
        let input = matches!(View::from(v), View::Input(_));
        self.set_owned(text, split, input);
        if matches!(v, Value::Num(_) | Value::Uninit) {
            self.whole = Some(v.clone());
        }
    }

    /// Copies `$0` out of the reader's buffer before that changes.
    pub fn detach(&mut self, buf: &[u8]) {
        if let Some((lo, hi)) = self.borrowed.take() {
            self.owned.clear();
            self.owned.extend_from_slice(&buf[lo..hi]);
        }
    }

    /// Text of `$0` as it was read or assigned.
    pub fn raw<'a>(&'a self, buf: &'a [u8]) -> &'a [u8] {
        match self.borrowed {
            Some((lo, hi)) => &buf[lo..hi],
            None => &self.owned,
        }
    }

    /// Whether a field was assigned.
    pub fn is_changed(&self) -> bool {
        self.dirty || !self.assigned.is_empty()
    }

    /// Splits until field `k` is known or there are no more.
    pub fn split_to(&mut self, k: usize, buf: &[u8]) {
        let Some(from) = self.rest else { return };
        if self.fields.len() >= k {
            return;
        }
        let text = match self.borrowed {
            Some((lo, hi)) => &buf[lo..hi],
            None => &self.owned[..],
        };
        if self.only_field == Some(k) {
            let found = match self.split {
                Split::Blanks => Some(scan::nth_word(text, k)).filter(|(lo, hi)| lo < hi),
                Split::Byte(b) => scan::nth_field(text, b, k),
                _ => None,
            };
            if matches!(self.split, Split::Blanks | Split::Byte(_)) {
                self.fields.extend(found);
                self.skipped = k - 1;
                self.rest = None;
                return;
            }
        }
        let want = k.max(self.last_field);
        self.rest = self
            .split
            .run(text, from, want, self.utf8, &mut self.fields);
    }

    pub fn nf(&mut self, buf: &[u8]) -> usize {
        self.split_to(usize::MAX, buf);
        self.fields.len()
    }

    /// Makes `$k` readable through `view`.
    pub fn prepare(&mut self, k: usize, buf: &[u8], ofs: &[u8], convfmt: &[u8]) {
        if k > 0 {
            self.split_to(k, buf);
        } else if self.dirty {
            self.rebuild(buf, ofs, convfmt);
        }
    }

    /// `$k` after `prepare(k)`.
    pub fn view<'a>(&'a self, k: usize, buf: &'a [u8]) -> View<'a> {
        if k == 0 {
            return match &self.whole {
                Some(v) => View::from(v),
                None if self.input => View::Input(self.raw(buf)),
                None => View::Str(self.raw(buf)),
            };
        }
        match self.fields.get(k - 1 - self.skipped) {
            None => View::Uninit,
            Some((i, ASSIGNED)) => View::from(&self.assigned[*i]),
            Some((lo, hi)) => View::Input(&self.raw(buf)[*lo..*hi]),
        }
    }

    /// Joins the fields into a new `$0`.
    pub fn rebuild(&mut self, buf: &[u8], ofs: &[u8], convfmt: &[u8]) {
        if !self.dirty {
            return;
        }
        self.split_to(usize::MAX, buf);
        let mut fields = std::mem::take(&mut self.fields);
        let mut out = std::mem::take(&mut self.spare);
        out.clear();
        out.reserve(self.raw(buf).len() + 16);
        for (i, f) in fields.iter_mut().enumerate() {
            if i > 0 {
                out.extend_from_slice(ofs);
            }
            if f.1 == ASSIGNED {
                match &self.assigned[f.0] {
                    Value::Uninit => {}
                    Value::Num(x) => num::push_num(&mut out, *x, convfmt, self.utf8),
                    Value::Str(s) | Value::Input(s) => out.extend_from_slice(s.as_bytes()),
                }
            } else {
                let lo = out.len();
                out.extend_from_slice(&self.raw(buf)[f.0..f.1]);
                *f = (lo, out.len());
            }
        }
        self.fields = fields;
        self.spare = std::mem::replace(&mut self.owned, out);
        self.borrowed = None;
        self.dirty = false;
        self.input = false;
        self.whole = None;
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.input = false;
        self.whole = None;
    }

    /// Assigns `$k` for `k > 0`.
    pub fn set_field(&mut self, k: usize, v: Value, buf: &[u8]) {
        self.split_to(k, buf);
        if self.rest.is_some() && matches!(self.split, Split::Regex(_)) {
            self.split_to(usize::MAX, buf);
        }
        if self.fields.len() < k {
            self.fields.resize(k, (0, 0));
        }
        match self.fields[k - 1] {
            (i, ASSIGNED) => self.assigned[i] = v,
            _ => {
                self.fields[k - 1] = (self.assigned.len(), ASSIGNED);
                self.assigned.push(v);
            }
        }
        self.touch();
    }

    /// Assigns `NF`. `$0` is rebuilt even when the count does not change.
    pub fn set_nf(&mut self, n: usize, buf: &[u8]) {
        self.split_to(usize::MAX, buf);
        self.fields.resize(n, (0, 0));
        self.touch();
    }
}
