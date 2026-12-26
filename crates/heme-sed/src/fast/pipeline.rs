//! Up to 16 single-line commands in one pass, and `N;s/\n/text/`.
use super::chain::Literal;
use super::{Buffers, State, Text, filter, line_end, past, translit};
use crate::err::Res;
use crate::regex::Regex;
use crate::script::{Addr, Op, Range, Script};
use crate::subst;
use memchr::memchr_iter;

/// A command of the pipeline and what is known about it for the current block.
#[derive(Clone, Copy)]
struct Step {
    op: Op,
    /// The regex of `/re/d` or of `s`.
    re: Option<usize>,
    /// The line numbers it applies to.
    lines: (u64, u64),
    /// It does nothing in this block.
    skip: bool,
    /// Start of the next line of the input that its regex may match; `NONE` after the last one.
    next: usize,
    /// That line surely matches.
    sure: bool,
}

const NONE: usize = usize::MAX;

impl Step {
    /// Looks for the next line to stop at, from the line start `from`.
    fn advance(&mut self, re: &mut Regex, data: &[u8], from: usize, sep: u8) -> Res<()> {
        let c = super::next_candidate(re, data, from, sep)?;
        self.next = c.map_or(NONE, |c| c.start);
        self.sure = c.is_some_and(|c| c.sure);
        Ok(())
    }
}

/// Where the current text of the line is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Input,
    A,
    B,
}

/// The line as the commands change it. `a` and `b` take turns, and an untouched line is not
/// copied at all.
struct Line<'a> {
    input: &'a [u8],
    a: &'a mut Vec<u8>,
    b: &'a mut Vec<u8>,
    slot: Slot,
}

impl Line<'_> {
    fn text(&self) -> &[u8] {
        match self.slot {
            Slot::Input => self.input,
            Slot::A => self.a,
            Slot::B => self.b,
        }
    }

    /// Lets `f` write the new text; `false` means that nothing changed.
    fn step(&mut self, f: impl FnOnce(&[u8], &mut Vec<u8>) -> Res<bool>) -> Res<()> {
        let (from, to, slot) = match self.slot {
            Slot::Input => (self.input, &mut *self.a, Slot::A),
            Slot::A => (&self.a[..], &mut *self.b, Slot::B),
            Slot::B => (&self.b[..], &mut *self.a, Slot::A),
        };
        to.clear();
        if f(from, to)? {
            self.slot = slot;
        }
        Ok(())
    }

    fn translate(&mut self, lut: &[u8; 256]) {
        if self.slot == Slot::Input {
            self.a.clear();
            self.a.extend_from_slice(self.input);
            self.slot = Slot::A;
        }
        let text = if self.slot == Slot::A {
            &mut *self.a
        } else {
            &mut *self.b
        };
        translit::apply(text, lut);
    }
}

/// `s/literal/text/g` and `/re/d`: replaces in the whole block, then filters the result.
fn replace_then_delete(
    s: &mut Script,
    data: &[u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Res<Option<Text>> {
    let [first, second] = &s.instrs[..] else {
        return Ok(None);
    };
    let (Op::Subst(x), Range::Any) = (first.op, first.addr.range) else {
        return Ok(None);
    };
    let Range::One(Addr::Regex(Some(re))) = second.addr.range else {
        return Ok(None);
    };
    let Some(lit) = Literal::of(s, x).filter(|l| !l.folded) else {
        return Ok(None);
    };
    let one_line = !lit.needle.contains(&st.sep) && !lit.with.contains(&st.sep);
    let sub = &s.substs[x];
    if st.owed || !sub.global || sub.nth > 1 || !one_line {
        return Ok(None);
    }
    let hit = lit.find(data).filter(|_| lit.needle != lit.with);
    let Some(hit) = hit else {
        return filter::lines(&mut s.regexes[re], false, data, st, &mut bufs.stage).map(Some);
    };
    let Some(n) = lit.replace_into(data, hit, &mut bufs.slab) else {
        return Ok(None);
    };
    let changed = &bufs.slab[..n];
    let text = filter::lines(&mut s.regexes[re], false, changed, st, &mut bufs.stage)?;
    Ok(Some(match text {
        Text::Same => Text::Slab(n),
        t => t,
    }))
}

fn steps(s: &Script) -> Vec<Step> {
    let step = |i: &crate::script::Instr| Step {
        op: i.op,
        re: match (i.addr.range, i.op) {
            (Range::One(Addr::Regex(re)), _) => re,
            (_, Op::Subst(x)) => s.substs[x].re,
            _ => None,
        },
        lines: match i.addr.range {
            Range::One(Addr::Line(n)) => (n, n),
            Range::Two(Addr::Line(a), Addr::Line(b), _) => (a, b.max(a)),
            _ => (0, u64::MAX),
        },
        skip: false,
        next: 0,
        sure: false,
    };
    s.instrs.iter().map(step).collect()
}

pub fn run(s: &mut Script, data: &[u8], st: &mut State, bufs: &mut Buffers) -> Res<Text> {
    if let Some(text) = replace_then_delete(s, data, st, bufs)? {
        return Ok(text);
    }
    let sep = st.sep;
    let mut steps = steps(s);
    let numbered = steps.iter().any(|p| p.lines.0 > 0);
    // Whether every active command names a regex to look for, so that other lines can be passed
    // over; and whether the commands so far leave the block as it is.
    let (mut can_jump, mut untouched) = (!numbered, true);
    for p in &mut steps {
        if st.line >= p.lines.1 {
            p.skip = true;
            continue;
        }
        match p.re {
            Some(r) if super::can_jump(&s.regexes[r], sep) => {
                p.advance(&mut s.regexes[r], data, 0, sep)?;
                p.skip = untouched && p.next == NONE;
            }
            _ => can_jump = false,
        }
        untouched &= p.skip || matches!(p.op, Op::Delete);
    }
    let Buffers { stage, a, b, .. } = bufs;
    if steps.iter().all(|p| p.skip) {
        if numbered {
            let unterminated = data.last() != Some(&sep);
            st.line += memchr_iter(sep, data).count() as u64 + u64::from(unterminated);
        }
        return Ok(st.same(stage, data));
    }
    let last = steps.len() - 1;
    // Everything before `kept` is written.
    let (mut pos, mut kept) = (0, 0);
    while pos < data.len() {
        st.line += u64::from(numbered);
        if can_jump {
            let mut nearest = NONE;
            for p in steps.iter_mut().filter(|p| !p.skip) {
                if p.next < pos {
                    p.advance(&mut s.regexes[p.re.unwrap()], data, pos, sep)?;
                }
                nearest = nearest.min(p.next);
            }
            if nearest == NONE {
                break;
            }
            pos = nearest;
        }
        let end = line_end(data, pos, sep);
        let terminated = end < data.len();
        let mut line = Line {
            input: &data[pos..end],
            a,
            b,
            slot: Slot::Input,
        };
        let (mut deleted, mut printed) = (false, false);
        for (k, p) in steps.iter().enumerate() {
            let fresh = can_jump && line.slot == Slot::Input;
            let elsewhere = st.line < p.lines.0 || (numbered && st.line > p.lines.1);
            if p.skip || elsewhere || (fresh && p.next != pos) {
                continue;
            }
            match p.op {
                Op::Translit(l) => line.translate(&s.luts[l]),
                Op::Subst(x) => {
                    let sub = &s.substs[x];
                    let re = &mut s.regexes[p.re.unwrap()];
                    let whole = |parts: [&[u8]; 2], out: &mut Vec<u8>| {
                        parts.iter().for_each(|p| out.extend_from_slice(p));
                        Ok(true)
                    };
                    let bare = sub.plain().filter(|_| sub.nth <= 1);
                    match (bare, re.is_anchor_start(), re.is_anchor_end()) {
                        (Some(t), true, _) if k == last => {
                            st.pattern(stage, [t, line.text()], terminated);
                            printed = true;
                        }
                        (Some(t), _, true) if k == last => {
                            st.pattern(stage, [line.text(), t], terminated);
                            printed = true;
                        }
                        (Some(t), true, _) => line.step(|old, new| whole([t, old], new))?,
                        (Some(t), _, true) => line.step(|old, new| whole([old, t], new))?,
                        _ => line.step(|old, new| subst::apply(sub, re, old, new))?,
                    }
                }
                _ => {
                    if fresh && p.sure || s.regexes[p.re.unwrap()].is_match(line.text())? {
                        deleted = true;
                        break;
                    }
                }
            }
        }
        let next = past(data, end);
        if !can_jump {
            if !deleted && !printed {
                st.pattern(stage, [line.text(), b""], terminated);
            }
        } else if deleted || line.slot != Slot::Input {
            st.lines(stage, &data[kept..pos]);
            if !deleted {
                st.pattern(stage, [line.text(), b""], terminated);
            }
            kept = next;
        }
        pos = next;
    }
    if can_jump {
        if kept == 0 {
            return Ok(st.same(stage, data));
        }
        st.lines(stage, &data[kept..]);
    }
    Ok(Text::Stage)
}

// ---- N;s/\n/text/ ----

/// Joins the lines of a block in pairs with `text`. A first line that ends the block waits in
/// `a`, because only the next block can tell whether a second line follows.
pub fn join(text: &[u8], data: &[u8], st: &mut State, bufs: &mut Buffers) {
    let Buffers { stage, a, .. } = bufs;
    st.begin(stage);
    let n = data.len();
    let mut pos = 0;
    for p in memchr_iter(st.sep, data) {
        if st.pair_saved {
            stage.extend_from_slice(a);
            stage.extend_from_slice(text);
            stage.extend_from_slice(&data[pos..=p]);
            st.pair_saved = false;
        } else if st.pair_open {
            stage.extend_from_slice(&data[pos..=p]);
            st.pair_open = false;
        } else if p + 1 < n {
            stage.extend_from_slice(&data[pos..p]);
            stage.extend_from_slice(text);
            st.pair_open = true;
        } else {
            a.clear();
            a.extend_from_slice(&data[pos..p]);
            st.pair_saved = true;
        }
        pos = p + 1;
    }
    if pos < n {
        if st.pair_saved {
            stage.extend_from_slice(a);
            stage.extend_from_slice(text);
        }
        // POSIX drops a last line without a partner.
        if st.pair_saved || st.pair_open || !st.posix {
            stage.extend_from_slice(&data[pos..]);
        }
        st.pair_saved = false;
        st.pair_open = false;
    }
    st.end(data);
}

/// At the end of the input: GNU sed prints a last line without a partner, POSIX does not.
pub fn join_end(st: &mut State, bufs: &mut Buffers) {
    if std::mem::take(&mut st.pair_saved) && !st.posix {
        bufs.stage.extend_from_slice(&bufs.a);
        bufs.stage.push(st.sep);
    }
}
