//! One `s` command over whole blocks, with or without a regex address.
use super::chain::{Literal, first_per_line};
use super::slice::count_lines;
use super::{Buffers, Candidate, SPARE_LIMIT, State, Text, next_candidate, next_line, slab, spare};
use crate::err::Res;
use crate::regex::{Regex, Span};
use crate::script::{Part, Script, Subst};
use crate::simd::{self, AsciiClass, Padded, block, copy_wild, replace_runs};
use crate::subst;
use crate::translate::{ByteSet, Pair};
use memchr::memchr;

pub fn run(
    s: &mut Script,
    x: usize,
    data: &mut [u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Res<Text> {
    let sep = st.sep;
    let owed = data.last() != Some(&sep);
    st.begin(&mut bufs.stage);
    st.owed = owed;
    let sub = &s.substs[x];
    let r = sub.re.unwrap();
    let re = &s.regexes[r];
    if let Some(text) = sub.plain() {
        let anchored = if re.is_anchor_start() {
            anchor_start(text, data, sep, bufs)
        } else if re.is_anchor_end() {
            anchor_end(text, data, sep, bufs)
        } else {
            None
        };
        if let Some(t) = anchored {
            return Ok(t);
        }
        if let Some((set, at_end)) = re.shape.trim.filter(|(set, _)| !set.has(sep))
            && text.is_empty()
            && bufs.stage.is_empty()
        {
            return Ok(trim(&set, at_end, data, sep, &mut bufs.slab));
        }
        let literal = Literal::of(s, x).filter(|l| !l.needle.contains(&sep));
        if let Some(lit) = literal.filter(|_| !sub.global) {
            return Ok(first_per_line(&lit, data, sep, &mut bufs.stage));
        }
    }
    if sub.global
        && let Some((set, group)) = re.as_run()
        && !set.has(sep)
        && let Some(t) = runs(sub, set, group, data, bufs)
    {
        return Ok(t);
    }
    if sub.global
        && let Some(p) = re.as_pair()
        && p.byte != sep
        && !p.left.has(sep)
        && !p.right.has(sep)
    {
        return Ok(pairs(sub, p, data, bufs));
    }
    general(sub, &mut s.regexes[r], data, sep, bufs)
}

// ---- Bare anchors and trimming ----

/// `s/^/text/`.
fn anchor_start(text: &[u8], data: &[u8], sep: u8, bufs: &mut Buffers) -> Option<Text> {
    if text.is_empty() {
        return pass(data, bufs);
    }
    if !bufs.stage.is_empty() {
        return None;
    }
    let lines = count_lines(data, sep) as usize;
    let dst = slab(&mut bufs.slab, spare(data.len(), lines, text.len())?);
    let text = Padded::new(text);
    let mut kept = 0;
    let mut op = text.emit(dst, 0);
    super::each_byte(data, 0, sep, |p| {
        op = copy_wild(dst, op, data, kept, p + 1 - kept);
        kept = p + 1;
        if kept < data.len() {
            op = text.emit(dst, op);
        }
    });
    Some(Text::Slab(copy_wild(
        dst,
        op,
        data,
        kept,
        data.len() - kept,
    )))
}

/// `s/$/text/`.
fn anchor_end(text: &[u8], data: &[u8], sep: u8, bufs: &mut Buffers) -> Option<Text> {
    if text.is_empty() {
        return pass(data, bufs);
    }
    if !bufs.stage.is_empty() {
        return None;
    }
    let lines = count_lines(data, sep) as usize;
    let dst = slab(&mut bufs.slab, spare(data.len(), lines, text.len())?);
    let text = Padded::new(text);
    let (mut kept, mut op) = (0, 0);
    super::each_byte(data, 0, sep, |p| {
        op = copy_wild(dst, op, data, kept, p - kept);
        op = text.emit(dst, op);
        dst[op] = sep;
        op += 1;
        kept = p + 1;
    });
    if kept < data.len() {
        op = copy_wild(dst, op, data, kept, data.len() - kept);
        op = text.emit(dst, op);
    }
    Some(Text::Slab(op))
}

fn pass(data: &[u8], bufs: &mut Buffers) -> Option<Text> {
    if bufs.stage.is_empty() {
        return Some(Text::Same);
    }
    bufs.stage.extend_from_slice(data);
    Some(Text::Stage)
}

/// `s/^[set]*//` or `s/[set]*$//`.
fn trim(set: &ByteSet, at_end: bool, data: &[u8], sep: u8, buf: &mut Vec<u8>) -> Text {
    let table = set.table();
    let is_in = |b: &u8| table[usize::from(*b)];
    let dst = slab(buf, data.len());
    let (mut kept, mut op) = (0, 0);
    let mut drop = |from: usize, to: usize| {
        if from < to {
            op = copy_wild(dst, op, data, kept, from - kept);
            kept = to;
        }
    };
    if at_end {
        let mut cut = |p: usize| {
            let n = data[..p].iter().rev().take_while(|b| is_in(b)).count();
            drop(p - n, p);
        };
        super::each_byte(data, 0, sep, &mut cut);
        if data.last() != Some(&sep) {
            cut(data.len());
        }
    } else {
        let mut cut = |p: usize| {
            let n = data[p..].iter().take_while(|b| is_in(b)).count();
            drop(p, p + n);
        };
        cut(0);
        super::each_byte(data, 0, sep, |p| cut(p + 1));
    }
    if kept == 0 {
        return Text::Same;
    }
    Text::Slab(copy_wild(dst, op, data, kept, data.len() - kept))
}

// ---- [set]+ ----

/// The texts around the match in a replacement such as `<&>`, or `None` for other forms.
fn affixes(sub: &Subst, group: usize) -> Option<[&[u8]; 2]> {
    let is_match = |g: usize| g == 0 || g == group;
    match &sub.parts[..] {
        [Part::Group(g)] if is_match(*g) => Some([b"", b""]),
        [Part::Literal(a), Part::Group(g)] if is_match(*g) => Some([a, b""]),
        [Part::Group(g), Part::Literal(b)] if is_match(*g) => Some([b"", b]),
        [Part::Literal(a), Part::Group(g), Part::Literal(b)] if is_match(*g) => Some([a, b]),
        _ => None,
    }
}

/// `s/[set]+/text/g`, or a replacement that keeps the match. A match cannot cross a line.
fn runs(sub: &Subst, set: &ByteSet, group: usize, data: &[u8], bufs: &mut Buffers) -> Option<Text> {
    let table = set.table();
    let is_in = |b: u8| table[usize::from(b)];
    let (before, after, keep) = match sub.plain() {
        Some(text) => (text, &b""[..], false),
        None => {
            let [a, b] = affixes(sub, group)?;
            (a, b, true)
        }
    };
    let range = set.as_range();
    let ascii = AsciiClass::new(&table);
    let mask = |b: &[u8; 64]| match (range, &ascii) {
        (Some((lo, span)), _) => simd::range(b, lo, span),
        (_, Some(c)) => simd::class(b, c),
        _ => (b.iter().enumerate()).fold(0, |m, (i, b)| m | (u64::from(is_in(*b)) << i)),
    };
    let mut first = 0;
    while block(data, first).is_some_and(|b| mask(b) == 0) {
        first += 64;
    }
    if !data[first..].iter().any(|b| is_in(*b)) {
        return pass(data, bufs);
    }
    let extra = before.len() + after.len();
    let extra = if keep { extra } else { extra.saturating_sub(1) };
    let size = spare(data.len(), data.len().div_ceil(2), extra);
    let Some(size) = size.filter(|_| bufs.stage.is_empty()) else {
        let mut kept = 0;
        let mut at = first;
        while let Some(p) = data[at..].iter().position(|b| is_in(*b)) {
            let start = at + p;
            let len = data[start..].iter().take_while(|b| is_in(**b)).count();
            bufs.stage.extend_from_slice(&data[kept..start]);
            bufs.stage.extend_from_slice(before);
            if keep {
                bufs.stage.extend_from_slice(&data[start..start + len]);
                bufs.stage.extend_from_slice(after);
            }
            at = start + len;
            kept = at;
        }
        bufs.stage.extend_from_slice(&data[kept..]);
        return Some(Text::Stage);
    };
    let dst = slab(&mut bufs.slab, size);
    let (before, after) = (Padded::new(before), Padded::new(after));
    // One loop per kind of mask and replacement, so that neither is decided for each match.
    macro_rules! replace {
        ($mask:expr) => {
            if keep {
                replace_runs(data, first, dst, $mask, |d, op, start, end| {
                    let op = before.emit(d, op);
                    let op = copy_wild(d, op, data, start, end - start);
                    after.emit(d, op)
                })
            } else {
                replace_runs(data, first, dst, $mask, |d, op, _, _| before.emit(d, op))
            }
        };
    }
    Some(Text::Slab(match (range, &ascii) {
        (Some((lo, span)), _) => replace!(|b| simd::range(b, lo, span)),
        (_, Some(c)) => replace!(|b| simd::class(b, c)),
        _ => replace!(mask),
    }))
}

// ---- [set]+c[set]+ ----

/// The size of the output of `pairs`, when it is worth reserving.
fn pair_spare(sub: &Subst, n: usize, groups: [usize; 2]) -> Option<usize> {
    let (mut whole, mut sides, mut text) = (0, [0; 2], 0);
    for p in &sub.parts {
        match p {
            Part::Case(_) => return None,
            Part::Literal(l) => text += l.len(),
            Part::Group(0) => whole += 1,
            Part::Group(g) => {
                for (side, group) in sides.iter_mut().zip(groups) {
                    *side += usize::from(*g == group);
                }
            }
        }
    }
    if whole == 0 && sides.iter().all(|s| *s <= 1) && text <= 1 {
        return (n <= SPARE_LIMIT).then_some(n);
    }
    let copies = (whole + sides[0].max(sides[1])).max(1);
    let size = n
        .checked_mul(copies)?
        .checked_add((n / 3).checked_mul(text)?)?;
    (size <= super::spare_limit(n)).then_some(size)
}

/// How to write one replaced pair.
enum PairText<'a> {
    /// `\2c\1` or `\1c\2`.
    Sides {
        swapped: bool,
        between: u8,
    },
    Parts(&'a [Part]),
}

impl<'a> PairText<'a> {
    fn new(sub: &'a Subst, groups: [usize; 2]) -> Self {
        if let [Part::Group(a), Part::Literal(l), Part::Group(b)] = &sub.parts[..]
            && let [between] = l[..]
            && !groups.contains(&0)
        {
            for (swapped, order) in [(false, [*a, *b]), (true, [*b, *a])] {
                if order == groups {
                    return Self::Sides { swapped, between };
                }
            }
        }
        Self::Parts(&sub.parts)
    }

    /// Writes the pair `data[lo..hi]` whose separator is at `at`.
    #[inline(always)]
    fn emit(
        &self,
        dst: &mut [u8],
        op: usize,
        data: &[u8],
        (lo, at, hi): (usize, usize, usize),
        groups: [usize; 2],
    ) -> usize {
        let left = (lo, at - lo);
        let right = (at + 1, hi - at - 1);
        match self {
            Self::Sides { swapped, between } => {
                let (a, b) = if *swapped {
                    (right, left)
                } else {
                    (left, right)
                };
                let op = copy_wild(dst, op, data, a.0, a.1);
                dst[op] = *between;
                copy_wild(dst, op + 1, data, b.0, b.1)
            }
            Self::Parts(parts) => parts.iter().fold(op, |op, p| match p {
                Part::Literal(l) => copy_wild(dst, op, l, 0, l.len()),
                Part::Group(0) => copy_wild(dst, op, data, lo, hi - lo),
                Part::Group(g) if *g == groups[0] => copy_wild(dst, op, data, left.0, left.1),
                Part::Group(g) if *g == groups[1] => copy_wild(dst, op, data, right.0, right.1),
                Part::Group(_) | Part::Case(_) => op,
            }),
        }
    }
}

/// Where the run of members that ends just before `end` starts, but not before `floor`.
#[inline(always)]
fn run_start(data: &[u8], floor: usize, end: usize, side: &Side) -> usize {
    if let Some((lo, span)) = side.range
        && let Some(b) = data[..end].last_chunk::<32>()
    {
        // Counting the bytes of a whole block avoids a branch per byte for short runs.
        let m = simd::range32(b, lo, span);
        if m != !0 {
            return (end - (!m).leading_zeros() as usize).max(floor);
        }
    }
    let n = data[floor..end].iter().rev();
    end - n.take_while(|b| side.table[usize::from(**b)]).count()
}

#[inline(always)]
fn run_end(data: &[u8], start: usize, side: &Side) -> usize {
    if let Some((lo, span)) = side.range
        && let Some(b) = data[start..].first_chunk::<32>()
    {
        let m = simd::range32(b, lo, span);
        if m != !0 {
            return start + (!m).trailing_zeros() as usize;
        }
    }
    let n = data[start..].iter();
    start + n.take_while(|b| side.table[usize::from(**b)]).count()
}

struct Side {
    table: [bool; 256],
    range: Option<(u8, u8)>,
}

impl Side {
    fn new(set: &ByteSet) -> Self {
        Self {
            table: set.table(),
            range: set.as_range(),
        }
    }
}

/// Calls `f(kept, start, separator, end)` for every match from the separator `first` on, where
/// `kept` is the end of the match before it: a match cannot reach back over that. Returns the end
/// of the last match.
#[inline(always)]
fn each_pair(
    data: &[u8],
    first: usize,
    byte: u8,
    sides: &[Side; 2],
    mut f: impl FnMut(usize, usize, usize, usize),
) -> usize {
    let mut kept = 0;
    let is_in = |i: usize, s: &Side| data.get(i).is_some_and(|b| s.table[usize::from(*b)]);
    super::each_byte(data, first, byte, |at| {
        if at > kept && is_in(at - 1, &sides[0]) && is_in(at + 1, &sides[1]) {
            let lo = run_start(data, kept, at, &sides[0]);
            let hi = run_end(data, at + 1, &sides[1]);
            f(kept, lo, at, hi);
            kept = hi;
        }
    });
    kept
}

/// `s/[set]+c[set]+/../g`. The sets hold neither `c` nor the separator, so every match has one
/// `c` with a run on each side, and stays within its line.
fn pairs(sub: &Subst, pair: &Pair, data: &[u8], bufs: &mut Buffers) -> Text {
    let Some(first) = memchr(pair.byte, data) else {
        return pass(data, bufs).unwrap();
    };
    let sides = [Side::new(&pair.left), Side::new(&pair.right)];
    let size = pair_spare(sub, data.len(), pair.groups);
    if let Some(size) = size.filter(|_| bufs.stage.is_empty()) {
        let dst = slab(&mut bufs.slab, size);
        let text = PairText::new(sub, pair.groups);
        let mut op = 0;
        let kept = each_pair(data, first, pair.byte, &sides, |kept, lo, at, hi| {
            op = copy_wild(dst, op, data, kept, lo - kept);
            op = text.emit(dst, op, data, (lo, at, hi), pair.groups);
        });
        return Text::Slab(copy_wild(dst, op, data, kept, data.len() - kept));
    }
    let stage = &mut bufs.stage;
    let kept = each_pair(data, first, pair.byte, &sides, |kept, lo, at, hi| {
        let mut caps = crate::regex::Caps::default();
        caps[pair.groups[0]] = Some(Span { lo, hi: at });
        caps[pair.groups[1]] = Some(Span { lo: at + 1, hi });
        caps[0] = Some(Span { lo, hi });
        stage.extend_from_slice(&data[kept..lo]);
        subst::expand(&sub.parts, data, &caps, stage);
    });
    stage.extend_from_slice(&data[kept..]);
    Text::Stage
}

// ---- Everything else ----

/// Rewrites the lines that match and copies the text between them.
fn general(sub: &Subst, re: &mut Regex, data: &[u8], sep: u8, bufs: &mut Buffers) -> Res<Text> {
    let stage = &mut bufs.stage;
    if re.has_block_form() && sub.global && !re.can_be_empty {
        // No match crosses a line, so the lines need not be told apart at all.
        let fresh = stage.is_empty();
        let changed = subst::apply(sub, re.block_form()?, data, stage)?;
        if !changed && !fresh {
            stage.extend_from_slice(data);
        }
        return Ok(if changed || !fresh {
            Text::Stage
        } else {
            Text::Same
        });
    }
    let (mut from, mut kept) = (0, 0);
    while let Some(Candidate { start, end, .. }) = next_candidate(re, data, from, sep)? {
        let before = stage.len();
        stage.extend_from_slice(&data[kept..start]);
        if subst::apply(sub, re, &data[start..end], stage)? {
            kept = end;
        } else {
            stage.truncate(before);
        }
        from = end + 1;
    }
    if kept == 0 && stage.is_empty() {
        return Ok(Text::Same);
    }
    stage.extend_from_slice(&data[kept..]);
    Ok(Text::Stage)
}

/// `/re/s/../../` and `/re/!s/../../`.
pub fn addressed(
    s: &mut Script,
    x: usize,
    addr: usize,
    negated: bool,
    data: &[u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Res<Text> {
    let sep = st.sep;
    st.begin(&mut bufs.stage);
    st.end(data);
    let Buffers { stage, b, .. } = bufs;
    let r = s.substs[x].re.unwrap();
    let (mut from, mut kept) = (0, 0);
    while from < data.len() {
        // Jump by the address, or by the command when every other line passes the address.
        let jump = if negated { r } else { addr };
        let Some((start, end)) = next_line(&mut s.regexes[jump], data, from, sep)? else {
            break;
        };
        from = end + 1;
        let line = &data[start..end];
        if negated && s.regexes[addr].is_match(line)? {
            continue;
        }
        b.clear();
        let changed = match Literal::of(s, x).filter(|l| !l.folded && s.substs[x].global) {
            Some(lit) if s.substs[x].nth <= 1 => lit.append(line, b),
            _ => subst::apply(&s.substs[x], &mut s.regexes[r], line, b)?,
        };
        if changed {
            stage.extend_from_slice(&data[kept..start]);
            stage.extend_from_slice(b);
            kept = end;
        }
    }
    if kept == 0 && stage.is_empty() {
        return Ok(Text::Same);
    }
    stage.extend_from_slice(&data[kept..]);
    Ok(Text::Stage)
}
