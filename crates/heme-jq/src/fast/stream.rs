//! Plans that read an array element by element, and sorting by a key without building values.
use super::doc::{length, next_element};
use super::matching::{Found, combine, is_number, parse_short};
use super::plan::{Agg, ArrayPlan, Emit, FastPlan};
use super::scan::{
    Dup, MAX_DEPTH, Span, Track, WALK, cmp_body, load_name, needs_layout, skip_deep, skip_object,
    skip_scalar, skip_str, skip_val, skip_ws,
};
use super::{Hit, Step, emitted, identity};
use crate::ast::Bin;
use crate::num;
use crate::write::{Format, Style};
use std::cmp::Ordering;

/// A running sum. One number alone keeps its text.
#[derive(Clone, Copy, Default)]
struct Sum {
    seen: usize,
    first: Option<Span>,
    total: f64,
}

impl Sum {
    fn add(&mut self, v: f64, text: Option<Span>) -> Option<()> {
        if self.seen == 0 {
            self.first = text;
            self.total = v;
        } else {
            self.total = combine(Bin::Add, self.total, v)?;
        }
        self.seen += 1;
        Some(())
    }

    /// Adds the number at `at`; null adds nothing.
    fn add_span(&mut self, d: &[u8], at: Span) -> Option<()> {
        if d[at.start] == b'n' {
            return Some(());
        }
        if !is_number(d[at.start]) {
            return None;
        }
        let long = || std::str::from_utf8(at.of(d)).ok()?.parse().ok();
        let v = parse_short(at.of(d))
            .or_else(long)
            .filter(|v| v.is_finite())?;
        self.add(v, Some(at))
    }
}

/// What the elements amounted to.
#[derive(Clone, Copy, Default)]
struct Tally {
    /// Whether the last output was truthy, if there was any.
    last: Option<bool>,
    count: usize,
    sum: Sum,
}

/// The working memory of a run.
pub struct Scratch<'a> {
    pub slots: &'a mut [Span],
    pub dup: &'a mut Dup,
}

impl ArrayPlan {
    pub fn run(&self, out: &mut Vec<u8>, s: &mut Scratch, d: &[u8], at: usize, f: &Format) -> Hit {
        let root = if self.needs_root_len() {
            length(s.dup, d, at, true)?.0
        } else {
            0
        };
        let saved = out.len();
        let mut found = None;
        let end = self.descend(out, saved, s, d, at, 0, f, root, &mut found)?;
        let t = found?;
        match self.agg {
            Agg::Stream => {
                return Some(match t.last {
                    Some(truthy) => Step::Emitted { end, truthy },
                    None => Step::Skipped { end },
                });
            }
            Agg::Map => {}
            Agg::Count => num::push_i64(out, t.count as i64),
            Agg::Add | Agg::AddSelf => match (t.sum.seen, t.sum.first) {
                (0, _) if self.zero => out.push(b'0'),
                (0, _) => {
                    out.extend_from_slice(b"null");
                    if f.style != Style::Join {
                        out.push(b'\n');
                    }
                    return Some(Step::Emitted { end, truthy: false });
                }
                (1, Some(text)) if !self.zero => {
                    if needs_layout(text.of(d)) {
                        return None;
                    }
                    out.extend_from_slice(text.of(d));
                }
                // Starting at 0 turns a lone -0 into 0.
                _ if self.zero => num::push_double(out, 0.0 + t.sum.total),
                _ => num::push_double(out, t.sum.total),
            },
        }
        if f.style != Style::Join {
            out.push(b'\n');
        }
        emitted(end)
    }

    /// Follows the prefix to the array. A repeated name starts over, because the last one counts.
    #[allow(clippy::too_many_arguments)]
    fn descend(
        &self,
        out: &mut Vec<u8>,
        saved: usize,
        s: &mut Scratch,
        d: &[u8],
        at: usize,
        step: usize,
        f: &Format,
        root: usize,
        found: &mut Option<Tally>,
    ) -> Option<usize> {
        let Some(want) = self.prefix.get(step) else {
            out.truncate(saved);
            let (tally, end) = self.elements(out, s, d, at, step, f, root)?;
            *found = Some(tally);
            return Some(end);
        };
        if step >= MAX_DEPTH || *d.get(at)? != b'{' {
            return None;
        }
        let mut i = skip_ws(d, at + 1);
        if *d.get(i)? == b'}' {
            return Some(i + 1);
        }
        loop {
            if *d.get(i)? != b'"' {
                return None;
            }
            let (end, escaped) = skip_str(d, i)?;
            let name = Span {
                start: i + 1,
                end: end - 1,
            };
            let same = cmp_body(d, name, escaped, want.as_bytes()) == Ordering::Equal;
            if same && escaped {
                return None;
            }
            i = skip_ws(d, end);
            if *d.get(i)? != b':' {
                return None;
            }
            let v = skip_ws(d, i + 1);
            if same {
                *found = None;
                i = self.descend(out, saved, s, d, v, step + 1, f, root, found)?;
            } else {
                i = skip_val(d, v, step + 1, Track::Ignore, &mut { WALK }, s.dup)?;
            }
            i = skip_ws(d, i);
            match *d.get(i)? {
                b'}' => return Some(i + 1),
                b',' => i = skip_ws(d, i + 1),
                _ => return None,
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn elements(
        &self,
        out: &mut Vec<u8>,
        s: &mut Scratch,
        d: &[u8],
        at: usize,
        depth: usize,
        f: &Format,
        root: usize,
    ) -> Option<(Tally, usize)> {
        const RESERVE: usize = 4 << 20;
        if depth >= MAX_DEPTH || *d.get(at)? != b'[' {
            return None;
        }
        let mut t = Tally::default();
        let mut i = skip_ws(d, at + 1);
        let map = self.agg == Agg::Map;
        if map {
            let left = d.len() - at;
            let whole = matches!(
                self.elem,
                Some(FastPlan {
                    emit: Emit::Whole,
                    ..
                })
            );
            out.reserve((if whole { left } else { left / 4 }).min(RESERVE));
            out.push(b'[');
        }
        if *d.get(i)? == b']' {
            if map {
                out.push(b']');
            }
            return Some((t, i + 1));
        }
        let inner = Format {
            compact: true,
            style: Style::Json,
            ..*f
        };
        loop {
            i = match (&self.elem, self.agg) {
                (_, Agg::AddSelf) => {
                    let end = skip_scalar(d, i, Track::Ignore, false, &mut true)?;
                    t.sum.add_span(d, Span { start: i, end })?;
                    end
                }
                (None, Agg::Count) => {
                    t.count += 1;
                    skip_deep(d, i, depth + 1)?
                }
                (None, _) => {
                    let step = if f.compact {
                        identity::compact(out, s.dup, d, i, false, f.style)
                    } else {
                        identity::pretty(out, s.dup, d, i, false, f.style)
                    };
                    let Step::Emitted { end, truthy } = step? else {
                        return None;
                    };
                    t.last = Some(truthy);
                    end
                }
                // Any object counts: there is no test, and one step from it cannot fail.
                (Some(e), Agg::Count) if e.pred.is_none() && e.nodes.len() == 1 => {
                    if d[i] != b'{' {
                        return None;
                    }
                    t.count += 1;
                    skip_object(d, i, depth + 1, Track::Ignore, &mut { WALK }, s.dup)?
                }
                (Some(e), agg) => {
                    let mut st = WALK;
                    let (end, keep) =
                        e.matches(d, i, depth + 1, e.track, s.slots, &mut st, s.dup)?;
                    if keep {
                        let found = Found {
                            d,
                            slots: s.slots,
                            st,
                        };
                        let at = Span { start: i, end };
                        match agg {
                            Agg::Count => t.count += 1,
                            Agg::Add => match e.emit {
                                Emit::Field(slot) if st.present >> slot & 1 == 1 => {
                                    t.sum.add_span(d, s.slots[slot])?;
                                }
                                Emit::Pair(op, a, b) => t.sum.add(found.pair(op, a, b)?, None)?,
                                _ => {}
                            },
                            Agg::Map => {
                                if t.last.is_some() {
                                    out.push(b',');
                                }
                                found.emit(out, s.dup, at, &e.emit, &inner, root)?;
                                // The line end of a separate output.
                                out.pop();
                                t.last = Some(true);
                            }
                            _ => {
                                let Step::Emitted { truthy, .. } =
                                    found.emit(out, s.dup, at, &e.emit, f, root)?
                                else {
                                    return None;
                                };
                                t.last = Some(truthy);
                            }
                        }
                    }
                    end
                }
            };
            match next_element(d, i)? {
                Ok(next) => i = next,
                Err(end) => {
                    if map {
                        out.push(b']');
                    }
                    return Some((t, end));
                }
            }
        }
    }
}

/// The first bytes of a text as a number that orders like the text.
#[inline]
pub fn prefix(text: &[u8]) -> u64 {
    load_name(text, 0, text.len()).swap_bytes()
}

/// Keys to sort: forty leading bits of each with its index, and the texts that settle ties.
#[derive(Default)]
pub struct Keyed {
    pairs: Vec<u64>,
    pub spans: Vec<Span>,
}

const INDEX: u64 = 0xff_ffff;

impl Keyed {
    pub fn push(&mut self, top: u64, at: Span) -> Option<()> {
        let i = self.spans.len() as u64;
        if i > INDEX {
            return None;
        }
        self.pairs.push(top << 24 | i);
        self.spans.push(at);
        Some(())
    }
}

/// Sorts stably. Answers each index with whether its key equals the one before.
pub fn sort_keyed(d: &[u8], k: &mut Keyed, strings: bool) -> Vec<(usize, bool)> {
    let text = |at: Span| std::str::from_utf8(at.of(d)).unwrap_or_default();
    let cmp = |a: u64, b: u64| {
        let (a, b) = (k.spans[(a & INDEX) as usize], k.spans[(b & INDEX) as usize]);
        if strings {
            a.of(d).cmp(b.of(d))
        } else {
            num::cmp_literal(text(a), text(b))
        }
    };
    k.pairs.sort_unstable();
    for run in k.pairs.chunk_by_mut(|a, b| a >> 24 == b >> 24) {
        // The indexes ascend within a run, so a stable sort keeps the input order.
        run.sort_by(|a, b| cmp(*a, *b));
    }
    let mut prev = None;
    let pairs = k.pairs.iter().map(|p| {
        let same = prev.is_some_and(|q| q >> 24 == p >> 24 && cmp(q, *p).is_eq());
        prev = Some(*p);
        ((p & INDEX) as usize, same)
    });
    pairs.collect()
}

/// `sort_by(.k)` and `group_by(.k)` of compact objects whose keys are all strings or all numbers.
pub fn by_key(
    out: &mut Vec<u8>,
    s: &mut Scratch,
    d: &[u8],
    at: usize,
    plan: &FastPlan,
    group: bool,
    style: Style,
) -> Hit {
    let nl = style != Style::Join;
    let Emit::Field(slot) = plan.emit else {
        return None;
    };
    if *d.get(at)? != b'[' {
        return None;
    }
    let mut i = skip_ws(d, at + 1);
    let mut rows = vec![];
    let mut keys = Keyed::default();
    let mut strings = None;
    let mut end = i + 1;
    if *d.get(i)? != b']' {
        loop {
            let mut st = WALK;
            let (stop, _) = plan.matches(d, i, 1, Track::Clean, s.slots, &mut st, s.dup)?;
            if !st.clean || !st.unique || st.present & st.plain >> slot & 1 == 0 {
                return None;
            }
            let key = s.slots[slot];
            let is_str = d[key.start] == b'"';
            if *strings.get_or_insert(is_str) != is_str {
                return None;
            }
            if is_str {
                let body = Span {
                    start: key.start + 1,
                    end: key.end - 1,
                };
                keys.push(prefix(body.of(d)) >> 24, body)?;
            } else if is_number(d[key.start]) {
                keys.push(num::top40(key.of(d))?, key)?;
            } else {
                return None;
            }
            rows.push(Span {
                start: i,
                end: stop,
            });
            match next_element(d, stop)? {
                Ok(next) => i = next,
                Err(e) => {
                    end = e;
                    break;
                }
            }
        }
    }
    out.reserve(end - at + rows.len() * 2 + 4);
    out.push(b'[');
    let order = sort_keyed(d, &mut keys, strings == Some(true));
    for (n, (row, same)) in order.into_iter().enumerate() {
        out.extend_from_slice(match (group, n) {
            (true, 0) => b"[",
            (true, _) if !same => b"],[",
            (false, 0) => b"",
            _ => b",",
        });
        out.extend_from_slice(rows[row].of(d));
    }
    if group && !rows.is_empty() {
        out.push(b']');
    }
    out.extend_from_slice(if nl { b"]\n" } else { b"]" });
    emitted(end)
}
