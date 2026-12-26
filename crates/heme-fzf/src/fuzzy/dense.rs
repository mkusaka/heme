//! The alignment of a wide window by whole rows of 16-bit lanes. Without the bytes that match.
use super::{ADJACENT, GAP, MATCH, Needle};
use crate::simd::{I16, V32, load, store};
use crate::units::{bonus, bonus_after};

/// The part of a line that every match is in: the first byte is at `first` or up to `start`, and
/// the last one between `end - 1` and `last`.
pub struct Window {
    pub first: usize,
    pub start: usize,
    pub end: usize,
    pub last: usize,
}

/// Far below every score, with room for gaps.
const NEVER: i16 = -24000;
/// A match after a gap, before the bonus of its place.
const JUMP: i16 = (MATCH - GAP) as i16;
const STEP: i16 = (MATCH + ADJACENT) as i16;

#[derive(Default)]
pub struct Rows {
    /// The best score of an alignment that ends at each byte of the window.
    rows: [Vec<i16>; 2],
    /// The bonus of each byte, plus `JUMP`.
    jump: Vec<u8>,
}

#[inline(always)]
fn row(d: &[i16], at: usize) -> I16 {
    I16::load(d[at..at + 8].try_into().expect("a slice of 8"))
}

#[inline(always)]
fn wide(d: &[u8], at: usize) -> I16 {
    I16::widen(d[at..at + 8].try_into().expect("a slice of 8"))
}

impl Rows {
    pub fn score(&mut self, needle: &Needle, line: &[u8], w: &Window) -> Option<i64> {
        let window = &line[w.first..=w.last];
        let width = window.len();
        self.jump.resize(width, 0);
        self.bonuses(line, w.first, window);
        for r in &mut self.rows {
            r.clear();
            r.resize(width, NEVER);
        }
        let [a, b] = &mut self.rows;
        for at in 0..=w.start - w.first {
            if needle.keys[0].hits(window[at]) {
                let place = i16::from(self.jump[at]) - JUMP;
                a[at] = MATCH as i16 + place - needle.case(0, window[at]) as i16;
            }
        }
        let n = needle.len();
        for k in 1..n {
            let (previous, current) = if k % 2 == 1 {
                (&*a, &mut *b)
            } else {
                (&*b, &mut *a)
            };
            let end = width - (n - 1 - k);
            advance(needle, k, previous, current, &self.jump, window, end);
        }
        let ends = if n % 2 == 1 { a } else { b };
        let best = ends[w.end - 1 - w.first..].iter().copied().max()?;
        (best > NEVER / 3).then_some(i64::from(best))
    }

    /// 32 places at a time where the text is ASCII.
    fn bonuses(&mut self, line: &[u8], first: usize, window: &[u8]) {
        let base = JUMP as u8;
        let jump = &mut self.jump[..window.len()];
        jump[0] = base + bonus(line, first) as u8;
        let each = |v: u8| V32::splat(v);
        let mut at = 1;
        while window.len() - at >= 32 {
            let (before, here) = (load(window, at - 1), load(window, at));
            if before.or(here).range(0x80, 0xff).any() {
                for (i, j) in (at..).zip(&mut jump[at..at + 32]) {
                    *j = base + bonus(line, first + i) as u8;
                }
            } else {
                let is = |b: u8| before.eq(each(b));
                let path = is(b'/').or(is(b'\\'));
                let word = is(b'_').or(is(b'-')).or(is(b'.'));
                let word = word.or(is(b':')).or(is(b' ')).or(is(b'\t'));
                let camel = before.range(b'a', b'z').and(here.range(b'A', b'Z'));
                // No byte is in two of these classes.
                let add = path.and(each(10)).or(word.and(each(8)));
                store(jump, at, each(base).add(add.or(camel.and(each(9)))));
            }
            at += 32;
        }
        for i in at..window.len() {
            let (b, c) = (window[i - 1], window[i]);
            let more = if (b | c) < 0x80 {
                bonus_after(b, c)
            } else {
                bonus(line, first + i) as u8
            };
            jump[i] = base + more;
        }
    }
}

/// Places needle byte `k` at every byte before `end`.
fn advance(
    needle: &Needle,
    k: usize,
    previous: &[i16],
    current: &mut [i16],
    jump: &[u8],
    window: &[u8],
    end: usize,
) {
    let (previous, current) = (&previous[..end], &mut current[..end]);
    let (jump, window) = (&jump[..end], &window[..end]);
    let (key, raw) = (needle.keys[k], needle.text[k]);
    let hit = |at: usize, best: i16| {
        let case = i16::from(raw != window[at]);
        if key.hits(window[at]) {
            best - case
        } else {
            NEVER
        }
    };
    current[k] = hit(k, previous[k - 1] + STEP);
    let ramp = I16::load(&[0, 1, 2, 3, 4, 5, 6, 7]);
    let next = I16::load(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let never = I16::splat(NEVER);
    let floor = I16::splat(NEVER - 4000);
    let each = |b: u8| I16::splat(i16::from(b));
    let (want, same) = (each(key.byte), each(raw));
    let bit = I16::splat(if key.alpha { 0x20 } else { 0 });
    // The best place to come from over a gap, minus the length of the gap so far.
    let mut run = never;
    let mut at = k + 1;
    while end - at.min(end) >= 8 {
        // The maximum over all lanes below, in three steps, with one point less for each step up.
        let x = row(previous, at - 2).add(ramp);
        let x = x.max(x.up1(floor));
        let x = x.max(x.up2(floor));
        let x = x.max(x.up4(floor)).sub(ramp);
        let from = x.max(run.sub(next));
        run = run.sub(I16::splat(8)).max(x.last()).max(never);
        let gap = from.add(wide(jump, at));
        let best = gap.max(row(previous, at - 1).add(I16::splat(STEP)));
        let text = wide(window, at);
        // The case costs one point, which is what an all-ones lane adds when it is not equal.
        let case = I16::splat(1).add(text.eq(same));
        let hits = text.or(bit).eq(want);
        let out = hits.pick(best.sub(case), never);
        out.store((&mut current[at..at + 8]).try_into().expect("a slice of 8"));
        at += 8;
    }
    let mut lanes = [0; 8];
    run.store(&mut lanes);
    let mut run = lanes[0];
    for at in at..end {
        run = previous[at - 2].max(run - 1);
        let best = (run + i16::from(jump[at])).max(previous[at - 1] + STEP);
        current[at] = hit(at, best);
    }
}
