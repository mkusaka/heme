//! The recorded choice stream behind the property tests (`std.Tape`).

use crate::tape_rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Draws past the record come from the seeded stream.
    Explore,
    /// Draws past the record answer 0, the simplest choice.
    Strict,
}

/// Every choice a run made, so a failing run can be replayed.
#[derive(Debug)]
pub struct Tape {
    pub draws: Vec<u64>,
    pub(crate) at: usize,
    /// The first draw that a strict replay could not honor: its slot and its width, which is 0
    /// when the record had ended.
    bad: Option<(usize, u64)>,
    rng: Rng,
    mode: Mode,
    /// Whether a span answers one of its edges one time in eight.
    bias_edges: bool,
    shown: Vec<String>,
}

/// Where a biased span likes to land, in ascending order.
const EDGES: [u64; 20] = [
    0,
    1,
    2,
    127,
    128,
    255,
    256,
    32767,
    32768,
    65535,
    65536,
    0x7FFF_FFFF,
    0x8000_0000,
    0xFFFF_FFFF,
    0x7FFF_FFFF_FFFF_FFFE,
    0x7FFF_FFFF_FFFF_FFFF,
    0x8000_0000_0000_0000,
    0xFFFF_FFFF_FFFF_FFFD,
    0xFFFF_FFFF_FFFF_FFFE,
    0xFFFF_FFFF_FFFF_FFFF,
];

impl Tape {
    fn new(draws: &[u64], seed: u64, mode: Mode) -> Self {
        Self {
            draws: draws.to_vec(),
            at: 0,
            bad: None,
            rng: Rng::seeded(seed),
            mode,
            bias_edges: false,
            shown: Vec::new(),
        }
    }
    pub fn fresh(seed: u64) -> Self {
        Self::new(&[], seed, Mode::Explore)
    }
    pub fn fresh_biased(seed: u64) -> Self {
        Self {
            bias_edges: true,
            ..Self::fresh(seed)
        }
    }
    pub fn replaying(draws: &[u64]) -> Self {
        Self::new(draws, 0, Mode::Explore)
    }
    pub fn replaying_strict(draws: &[u64]) -> Self {
        Self::new(draws, 0, Mode::Strict)
    }

    /// Notes the first draw that a strict replay could not honor.
    fn drift(&mut self, width: u64) {
        if self.mode == Mode::Strict && self.bad.is_none() {
            self.bad = Some((self.at, width));
        }
    }

    /// One choice among `0..n`. A recorded draw past its width reads as 0.
    pub fn pick(&mut self, n: u64) -> u64 {
        assert!(n >= 1);
        let v = match self.draws.get(self.at) {
            Some(&old) => {
                if old < n {
                    old
                } else {
                    self.drift(n);
                    0
                }
            }
            None => {
                self.drift(0);
                let x = if self.mode == Mode::Strict {
                    0
                } else {
                    self.rng.below(n)
                };
                self.draws.push(x);
                x
            }
        };
        self.at += 1;
        v
    }

    /// One choice among every `u64`.
    pub fn pick_any(&mut self) -> u64 {
        let v = match self.draws.get(self.at) {
            Some(&old) => old,
            None => {
                self.drift(0);
                let x = if self.mode == Mode::Strict {
                    0
                } else {
                    self.rng.next_u64()
                };
                self.draws.push(x);
                x
            }
        };
        self.at += 1;
        v
    }

    /// A choice in `lo..=hi`.
    pub fn uint_span(&mut self, lo: u64, hi: u64) -> u64 {
        assert!(lo <= hi);
        lo + self.pick_span_off(hi - lo, None)
    }

    /// A choice in `lo..=hi`. The draw 0 is the value closest to 0.
    pub fn int_span(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(lo <= hi);
        let span = hi.cast_unsigned().wrapping_sub(lo.cast_unsigned());
        if lo >= 0 {
            let off = self.pick_span_off(span, None);
            return lo.cast_unsigned().wrapping_add(off).cast_signed();
        }
        if hi <= 0 {
            let off = self.pick_span_off(span, None);
            return hi.cast_unsigned().wrapping_sub(off).cast_signed();
        }
        let (pos, neg) = (hi.unsigned_abs(), lo.unsigned_abs());
        let m = pos.min(neg);
        let both = m << 1;
        let nearer = if pos > neg { both } else { both - 1 };
        let off = self.pick_span_off(span, Some(nearer));
        let below = |x: u64| 0u64.wrapping_sub(x).cast_signed();
        if off > both {
            let mag = m.wrapping_add(off - both);
            return if pos > neg {
                mag.cast_signed()
            } else {
                below(mag)
            };
        }
        if off & 1 != 0 {
            ((off >> 1) + 1).cast_signed()
        } else {
            below(off >> 1)
        }
    }

    fn pick_span_off(&mut self, span: u64, extra_edge: Option<u64>) -> u64 {
        let fresh = self.at >= self.draws.len() && self.mode == Mode::Explore;
        if fresh && self.bias_edges && span >= 2 && self.rng.next_u64() & 7 == 0 {
            let x = if span == u64::MAX {
                EDGES[self.rng.below(EDGES.len() as u64) as usize]
            } else {
                self.boundary_below(span + 1, extra_edge)
            };
            self.draws.push(x);
            self.at += 1;
            x
        } else if span == u64::MAX {
            self.pick_any()
        } else {
            self.pick(span + 1)
        }
    }

    /// An edge below `n`: of all numbers, of `0..n`, or `extra`.
    fn boundary_below(&mut self, n: u64, extra: Option<u64>) -> u64 {
        let mut all: Vec<u64> = EDGES.iter().copied().take_while(|e| *e < n).collect();
        for e in [n / 2, n - 3, n - 2, n - 1].into_iter().chain(extra) {
            if e < n && !all.contains(&e) {
                all.push(e);
            }
        }
        all[self.rng.below(all.len() as u64) as usize]
    }

    pub fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }

    /// Name a value for the failure message.
    pub fn show(&mut self, name: &str, value: impl std::fmt::Debug) {
        self.shown.push(format!("{name}={value:?}"));
    }
}

/// `std.tape.check_exact`: why a strict replay does not match its record. `None` if it read exactly that.
pub fn check_exact(t: &Tape) -> Option<crate::Str> {
    let text = match t.bad {
        Some((at, 0)) => format!("witness ended before draw {at}"),
        Some((at, width)) => format!("witness draw {at} does not fit width {width}"),
        None if t.at == t.draws.len() => return None,
        None => format!(
            "witness holds {} draws, the run read {}",
            t.draws.len(),
            t.at
        ),
    };
    Some(text.as_str().into())
}

/// Run `trial` on `trials` seeded tapes. Blood also shrinks a failing tape;
/// this prints the tape it failed on.
pub fn property(name: &str, seed: u64, trials: u64, mut trial: impl FnMut(&mut Tape) -> bool) {
    let mut run = |mut t: Tape| {
        let ok = trial(&mut t);
        let from = t.shown.len().saturating_sub(20);
        assert!(
            ok,
            "{name}: draws {:?}, last shown {:?}",
            t.draws,
            &t.shown[from..]
        );
    };
    for k in 0..trials {
        run(Tape::fresh(seed.wrapping_add(k)));
    }
}
#[cfg(test)]
#[allow(unused_imports)]
pub use crate::made::tape::*;
