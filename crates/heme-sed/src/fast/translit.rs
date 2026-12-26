//! `y` over a whole block.
use super::{Buffers, State, Text};
use crate::simd;

/// Bytes `lo..=lo + span` move by `delta`; everything else stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub lo: u8,
    pub span: u8,
    pub delta: u8,
}

/// The runs of neighbouring bytes that move by the same distance.
fn shifts(lut: &[u8; 256]) -> Vec<Shift> {
    let mut runs: Vec<Shift> = vec![];
    for (b, to) in (0..=255u8).zip(lut) {
        let delta = to.wrapping_sub(b);
        match runs.last_mut() {
            _ if delta == 0 => {}
            Some(r) if r.delta == delta && b - r.lo == r.span + 1 => r.span += 1,
            _ => runs.push(Shift {
                lo: b,
                span: 0,
                delta,
            }),
        }
    }
    runs
}

/// The separator is never part of a line, so its translation does not apply here.
pub fn effective(lut: &[u8; 256], sep: u8) -> [u8; 256] {
    let mut lut = *lut;
    lut[usize::from(sep)] = sep;
    lut
}

impl Shift {
    pub fn new(lut: &[u8; 256], sep: u8) -> Option<Self> {
        Self::detect(&effective(lut, sep))
    }

    /// `None` unless exactly one run of bytes moves.
    pub fn detect(lut: &[u8; 256]) -> Option<Self> {
        let moved = |i: &usize| usize::from(lut[*i]) != *i;
        let lo = (0..256).find(moved)?;
        let hi = (0..256).rfind(moved)?;
        let delta = lut[lo].wrapping_sub(lo as u8);
        let one_run = (lo..=hi).all(|i| lut[i] == (i as u8).wrapping_add(delta));
        one_run.then_some(Shift {
            lo: lo as u8,
            span: (hi - lo) as u8,
            delta,
        })
    }
}

/// Up to this many runs, shifting them is faster than `simd::translate`.
const MAX_SHIFTS: usize = if cfg!(target_arch = "aarch64") { 1 } else { 6 };

/// Applies `N` shifts to every byte. With `N` fixed the compiler turns this into vector code.
fn shift_by<const N: usize>(data: &mut [u8], runs: &[Shift]) {
    let runs: [Shift; N] = std::array::from_fn(|i| runs[i]);
    let step = |old: u8, new: u8, r: Shift| {
        if old.wrapping_sub(r.lo) <= r.span {
            old.wrapping_add(r.delta)
        } else {
            new
        }
    };
    let (blocks, rest) = data.as_chunks_mut::<64>();
    for b in blocks {
        let old = *b;
        let mut new = old;
        for r in runs {
            for i in 0..64 {
                new[i] = step(old[i], new[i], r);
            }
        }
        *b = new;
    }
    for b in rest {
        *b = runs.iter().fold(*b, |new, r| step(*b, new, *r));
    }
}

fn shift_all(data: &mut [u8], runs: &[Shift]) {
    match runs.len() {
        0 => {}
        1 => shift_by::<1>(data, runs),
        2 => shift_by::<2>(data, runs),
        3 => shift_by::<3>(data, runs),
        4 => shift_by::<4>(data, runs),
        5 => shift_by::<5>(data, runs),
        _ => shift_by::<6>(data, runs),
    }
}

/// Translates in place: by shifts when there are few of them, else through the table.
pub fn apply(data: &mut [u8], lut: &[u8; 256]) {
    if data.len() >= 512 {
        let runs = shifts(lut);
        if runs.len() <= MAX_SHIFTS {
            return shift_all(data, &runs);
        }
    }
    let (blocks, rest) = data.as_chunks_mut::<64>();
    blocks.iter_mut().for_each(|b| simd::translate(b, lut));
    for b in rest {
        *b = lut[usize::from(*b)];
    }
}

pub fn run(
    lut: &[u8; 256],
    shift: Option<Shift>,
    data: &mut [u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Text {
    let translate = |data: &mut [u8]| match shift {
        Some(s) => shift_all(data, &[s]),
        None => apply(data, &effective(lut, st.sep)),
    };
    let owed = data.last() != Some(&st.sep);
    let text = if st.owed {
        bufs.stage.push(st.sep);
        let start = bufs.stage.len();
        bufs.stage.extend_from_slice(data);
        translate(&mut bufs.stage[start..]);
        Text::Stage
    } else {
        translate(data);
        Text::Same
    };
    st.owed = owed;
    text
}
