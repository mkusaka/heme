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

#[cfg(test)]
#[allow(unused_imports)]
pub use crate::made::tape::*;
