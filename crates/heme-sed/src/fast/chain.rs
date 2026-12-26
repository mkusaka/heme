//! `s/literal/text/g`, alone or in a chain, and the literal cases of a single `s`.
use super::{Buffers, SPARE_LIMIT, State, Text, each_byte, slab, spare};
use crate::needle::Needle;
use crate::script::{Op, Script};
use crate::simd::{Padded, copy_wild};
use memchr::memmem::Finder;

/// A literal and the text that replaces it.
pub struct Literal<'a> {
    pub needle: &'a [u8],
    pub with: &'a [u8],
    /// The needle is in lower case and matches without regard to case.
    pub folded: bool,
}

impl<'a> Literal<'a> {
    pub fn of(s: &'a Script, x: usize) -> Option<Self> {
        let sub = &s.substs[x];
        let shape = &s.regexes[sub.re?].shape;
        let needle = shape.literal.as_deref()?;
        let with = sub.plain()?;
        let folded = shape.icase;
        Some(Self {
            needle,
            with,
            folded,
        })
    }

    fn changes_nothing(&self) -> bool {
        !self.folded && self.needle == self.with
    }

    /// Replaces every match where it is, for a text as long as the literal.
    fn replace_in_place(&self, data: &mut [u8]) {
        debug_assert_eq!(self.needle.len(), self.with.len());
        if self.changes_nothing() {
            return;
        }
        if let (&[from], &[to]) = (self.needle, self.with) {
            for b in data {
                *b = if *b == from { to } else { *b };
            }
            return;
        }
        let finder = Finder::new(self.needle);
        let mut at = 0;
        while let Some(p) = finder.find(&data[at..]) {
            let start = at + p;
            at = start + self.needle.len();
            data[start..at].copy_from_slice(self.with);
        }
    }

    /// Writes `data` with every match replaced into the slab, when the result is surely small
    /// enough. `first` is the first match.
    pub fn replace_into(&self, data: &[u8], first: usize, buf: &mut Vec<u8>) -> Option<usize> {
        let (n, m) = (data.len(), self.needle.len());
        let matches = (n - m - first) / m + 1;
        let size = spare(n, matches, self.with.len().saturating_sub(m))?;
        let dst = slab(buf, size);
        let text = Padded::new(self.with);
        let (mut kept, mut op) = (0, 0);
        if let [byte] = self.needle {
            each_byte(data, first, *byte, |p| {
                op = copy_wild(dst, op, data, kept, p - kept);
                op = text.emit(dst, op);
                kept = p + 1;
            });
        } else {
            for p in Finder::new(self.needle).find_iter(&data[first..]) {
                op = copy_wild(dst, op, data, kept, first + p - kept);
                op = text.emit(dst, op);
                kept = first + p + m;
            }
        }
        Some(copy_wild(dst, op, data, kept, n - kept))
    }

    /// Appends `data` with every match replaced; `false`, and nothing appended, without a match.
    pub fn append(&self, data: &[u8], out: &mut Vec<u8>) -> bool {
        let finder = Finder::new(self.needle);
        let mut kept = 0;
        for p in finder.find_iter(data) {
            out.extend_from_slice(&data[kept..p]);
            out.extend_from_slice(self.with);
            kept = p + self.needle.len();
        }
        if kept > 0 {
            out.extend_from_slice(&data[kept..]);
        }
        kept > 0
    }

    pub fn find(&self, data: &[u8]) -> Option<usize> {
        memchr::memmem::find(data, self.needle)
    }
}

fn link<'a>(s: &'a Script, k: usize) -> Literal<'a> {
    let Op::Subst(x) = s.instrs[k].op else {
        unreachable!("the plan only accepts s commands")
    };
    Literal::of(s, x).expect("the plan only accepts literals")
}

pub fn run(s: &Script, data: &mut [u8], st: &mut State, bufs: &mut Buffers) -> Text {
    // What the line structure of the input says; replacements may add separators of their own.
    let owed = data.last() != Some(&st.sep);
    st.begin(&mut bufs.stage);
    st.owed = owed;
    let last = s.instrs.len() - 1;
    if last == 0 && bufs.stage.is_empty() {
        let lit = link(s, 0);
        if lit.needle.len() == lit.with.len() {
            lit.replace_in_place(data);
            return Text::Same;
        }
        let Some(first) = lit.find(data) else {
            return Text::Same;
        };
        if let Some(n) = lit.replace_into(data, first, &mut bufs.slab) {
            return Text::Slab(n);
        }
    }
    // Stages that find nothing cost no copy: `a` holds the text only once something changed.
    let Buffers { stage, a, b, .. } = bufs;
    let mut changed = false;
    for k in 0..=last {
        let lit = link(s, k);
        if changed && k < last && lit.needle.len() == lit.with.len() {
            lit.replace_in_place(a);
            continue;
        }
        let input = if changed { &a[..] } else { &*data };
        if lit.changes_nothing() {
            continue;
        }
        if k == last {
            if lit.append(input, stage) {
                return Text::Stage;
            }
            continue;
        }
        b.clear();
        if lit.append(input, b) {
            std::mem::swap(a, b);
            changed = true;
        }
    }
    if changed {
        stage.extend_from_slice(a);
    } else if stage.is_empty() {
        return Text::Same;
    } else {
        stage.extend_from_slice(data);
    }
    Text::Stage
}

/// `s/literal/text/`, with one replacement per line. The literal holds no separator.
pub fn first_per_line(lit: &Literal, data: &mut [u8], sep: u8, stage: &mut Vec<u8>) -> Text {
    if lit.folded {
        let needle = Needle::new(lit.needle, true);
        let m = lit.needle.len();
        return replace_first(lit, data, sep, stage, |d, from| {
            needle.find(d, from, (d.len() + 1).saturating_sub(m))
        });
    }
    let finder = Finder::new(lit.needle);
    replace_first(lit, data, sep, stage, |d, from| {
        finder.find(&d[from..]).map(|p| from + p)
    })
}

fn replace_first(
    lit: &Literal,
    data: &mut [u8],
    sep: u8,
    stage: &mut Vec<u8>,
    find: impl Fn(&[u8], usize) -> Option<usize>,
) -> Text {
    let m = lit.needle.len();
    let next = |data: &[u8], from: usize| {
        let line = super::past(data, super::line_end(data, from, sep));
        find(data, line)
    };
    let mut hit = find(data, 0).filter(|_| !lit.changes_nothing());
    if stage.is_empty() && m == lit.with.len() {
        while let Some(p) = hit {
            data[p..p + m].copy_from_slice(lit.with);
            hit = next(data, p + m);
        }
        return Text::Same;
    }
    if hit.is_none() && stage.is_empty() {
        return Text::Same;
    }
    stage.reserve(data.len().min(SPARE_LIMIT));
    let mut kept = 0;
    while let Some(p) = hit {
        stage.extend_from_slice(&data[kept..p]);
        stage.extend_from_slice(lit.with);
        kept = p + m;
        hit = next(data, kept);
    }
    stage.extend_from_slice(&data[kept..]);
    Text::Stage
}
