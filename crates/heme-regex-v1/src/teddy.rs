//! Multi-literal SIMD prefilter (`SlimTeddy` 2..8 buckets + `FatTeddy` 9..64 buckets) using
//! portable `std.simd.u8x32` / `std.simd.u8x16` nybble-mask `swizzle` lookups (`vpshufb` on
//! x86-64, `tbl` on ARM64, exact in the BIR VM) with zero `unsafe`.
//!
//! Publicly reusable (`Teddy`) for standalone multi-literal search (e.g. `bgrep`)
//! and wired automatically into `Matcher` and `Pike` whenever a regex has `2..=64` non-empty
//! leading literals.
use crate::*;

mod batch;
mod build;
mod extract;
mod prefilter;
mod scan;

pub(crate) use batch::*;
pub(crate) use build::*;
pub(crate) use extract::*;
pub(crate) use prefilter::*;
pub(crate) use scan::*;

pub(crate) const TEDDY_MIN_LITERALS: usize = 2;

pub(crate) const TEDDY_MAX_LITERALS: usize = 64;

pub(crate) const TEDDY_MAX_AST_LIT_LEN: usize = 64;

pub(crate) const TEDDY_MAX_REPEAT_UNROLL: usize = 8;

/// Tie-breaking semantics when multiple literals match at the same earliest start offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    /// Return the matching pattern with the smallest 0-based index (standard NFA / `bgrep` / `Pike`).
    LeftmostFirst,
    /// Return the longest matching pattern, breaking ties by smallest 0-based index (`Matcher`).
    LeftmostLongest,
}

/// One multi-literal match: 0-based `pattern` index plus half-open byte span `[lo, hi)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiMatch {
    pub pattern: usize,
    pub lo: usize,
    pub hi: usize,
}

/// Nybble-mask `std.simd.u8x32.swizzle` / `u8x16.swizzle` lookup tables stored directly inside
/// `Teddy` (borrowed in place on every scan call with zero enum-payload copy):
/// - 8-bucket Slim (`2..=8` literals): bank A (`lo0a..hi2a`, `c0..c2`, `two_byte`, `has_c2`).
/// - 16-bucket dual-bank Fat (`9..=64` literals): bank A (`0..7`) + bank B (`8..15`) across
///   columns `c0..c3` (`lo0a..hi3b`, `two_byte`, `has_c2`, `inline_c2`, `has_c3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TeddyTables {
    pub(crate) c0: usize,
    pub(crate) c1: usize,
    pub(crate) c2: usize,
    pub(crate) c3: usize,
    pub(crate) two_byte: bool,
    pub(crate) has_c2: bool,
    pub(crate) inline_c2: bool,
    pub(crate) has_c3: bool,
    pub(crate) lo0a: [u8; 32],
    pub(crate) hi0a: [u8; 32],
    pub(crate) lo1a: [u8; 32],
    pub(crate) hi1a: [u8; 32],
    pub(crate) lo2a: [u8; 32],
    pub(crate) hi2a: [u8; 32],
    pub(crate) lo0b: [u8; 32],
    pub(crate) hi0b: [u8; 32],
    pub(crate) lo1b: [u8; 32],
    pub(crate) hi1b: [u8; 32],
    pub(crate) lo2b: [u8; 32],
    pub(crate) hi2b: [u8; 32],
    pub(crate) lo3a: [u8; 32],
    pub(crate) hi3a: [u8; 32],
    pub(crate) lo3b: [u8; 32],
    pub(crate) hi3b: [u8; 32],
}

/// Compiled portable SIMD multi-literal matcher (`2..=64` non-empty byte literals).
/// Uses 8-bucket Slim tables for `2..=8` literals and 16-bucket dual-bank Fat tables for `9..=64`
/// literals, backed by a flat byte slab and first-byte CSR verification table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teddy {
    pub(crate) tbl: TeddyTables,
    pub(crate) fat: bool,
    pub(crate) fold: bool,
    pub(crate) count: usize,
    pub(crate) min_len: usize,
    pub(crate) blob: Vec<u8>,
    pub(crate) off: Vec<u32>,
    pub(crate) len: Vec<u32>,
    pub(crate) first_off: [u32; 257],
    pub(crate) first_idx: Vec<u32>,
    pub(crate) first_mask: [u8; 256],
}

/// Whether appending `needle_len` bytes at `cur` stays non-empty and within `u32` bounds.
pub(crate) fn teddy_fits_u32(cur: usize, needle_len: usize) -> bool {
    let max_u32 = u32::MAX as usize;
    needle_len > 0 && needle_len <= max_u32 && cur <= max_u32 - needle_len
}

/// Validate one non-empty needle against the `u32` slab cap and append its bytes.
pub(crate) fn teddy_push_needle(
    s: &[u8],
    ascii_case_insensitive: bool,
    blob: &mut Vec<u8>,
    off: &mut Vec<u32>,
    len: &mut Vec<u32>,
    min_len: &mut usize,
) -> bool {
    let cur = blob.len();
    if !teddy_fits_u32(cur, s.len()) {
        return false;
    }
    if s.len() < *min_len {
        *min_len = s.len();
    }
    off.push(cur as u32);
    len.push(s.len() as u32);
    for k in 0..s.len() {
        blob.push(if ascii_case_insensitive {
            ascii_lower(s[k])
        } else {
            s[k]
        });
    }
    true
}

impl Teddy {
    /// Build a `Teddy` multi-literal matcher from `2..=64` non-empty UTF-8 strings.
    /// Returns `None` if `needles.len` is outside `2..=64`, any needle is empty, or total bytes exceed `u32.MAX`.
    pub fn from_strs(needles: &[String], ascii_case_insensitive: bool) -> Option<Teddy> {
        let n = needles.len();
        if !(TEDDY_MIN_LITERALS..=TEDDY_MAX_LITERALS).contains(&n) {
            return None;
        }
        let mut blob: Vec<u8> = Vec::new();
        let mut off: Vec<u32> = Vec::new();
        let mut len: Vec<u32> = Vec::new();
        let mut min_len = usize::MAX;
        for i in 0..n {
            if !teddy_push_needle(
                needles[i].as_bytes(),
                ascii_case_insensitive,
                &mut blob,
                &mut off,
                &mut len,
                &mut min_len,
            ) {
                return None;
            }
        }
        teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
    }
}

impl Teddy {
    /// Build a `Teddy` multi-literal matcher from `2..=64` non-empty raw byte buffers (`0x00..0xFF`).
    pub fn from_bytes(needles: &[Vec<u8>], ascii_case_insensitive: bool) -> Option<Teddy> {
        let n = needles.len();
        if !(TEDDY_MIN_LITERALS..=TEDDY_MAX_LITERALS).contains(&n) {
            return None;
        }
        let mut blob: Vec<u8> = Vec::new();
        let mut off: Vec<u32> = Vec::new();
        let mut len: Vec<u32> = Vec::new();
        let mut min_len = usize::MAX;
        for i in 0..n {
            if !teddy_push_needle(
                &needles[i][..],
                ascii_case_insensitive,
                &mut blob,
                &mut off,
                &mut len,
                &mut min_len,
            ) {
                return None;
            }
        }
        teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
    }
}

impl Teddy {
    /// Build a `Teddy` multi-literal matcher from `2..=64` non-empty byte vectors (matches `bgrep`).
    pub fn from_vecs(needles: &[Vec<u8>], ascii_case_insensitive: bool) -> Option<Teddy> {
        let n = needles.len();
        if !(TEDDY_MIN_LITERALS..=TEDDY_MAX_LITERALS).contains(&n) {
            return None;
        }
        let mut blob: Vec<u8> = Vec::new();
        let mut off: Vec<u32> = Vec::new();
        let mut len: Vec<u32> = Vec::new();
        let mut min_len = usize::MAX;
        for i in 0..n {
            if !teddy_push_needle(
                &needles[i][..],
                ascii_case_insensitive,
                &mut blob,
                &mut off,
                &mut len,
                &mut min_len,
            ) {
                return None;
            }
        }
        teddy_build_flat(n, min_len, ascii_case_insensitive, blob, off, len)
    }
}

impl Teddy {
    /// Number of literals stored in `t` (`2..=64`).
    pub fn len(&self) -> usize {
        self.count
    }
}

impl Teddy {
    /// Minimum literal byte length (`>= 1`).
    pub fn min_len(&self) -> usize {
        self.min_len
    }
}

impl Teddy {
    /// Whether `t` uses 16-bucket dual-bank `FatTeddy` (`true` for `9..=64` literals) vs `SlimTeddy`.
    pub fn is_fat(&self) -> bool {
        self.fat
    }
}

impl Teddy {
    /// Whether `t` matches ASCII letters case-insensitively.
    pub fn is_folded(&self) -> bool {
        self.fold
    }
}

impl Teddy {
    /// Whether any literal in `t` equals the entire `haystack`.
    pub fn matches_whole(&self, haystack: &[u8]) -> bool {
        if haystack.len() < self.min_len {
            return false;
        }
        let b0 = haystack[0] as usize;
        let lo_i = self.first_off[b0] as usize;
        let hi_i = self.first_off[b0.wrapping_add(1)] as usize;
        if lo_i >= hi_i {
            return false;
        }
        let blob = &self.blob[..];
        let offs = &self.off[..];
        let lens = &self.len[..];
        let idxs = &self.first_idx[..];
        let mut j = lo_i;
        while j < hi_i {
            let pat = idxs[j] as usize;
            let nlen = lens[pat] as usize;
            if nlen == haystack.len()
                && teddy_eq_at(haystack, 0, blob, offs[pat] as usize, nlen, self.fold)
            {
                return true;
            }
            j = j.wrapping_add(1);
        }
        false
    }
}

impl Teddy {
    /// Whether any literal in `t` appears anywhere in `haystack`.
    pub fn is_match(&self, haystack: &[u8]) -> bool {
        teddy_scan(self, haystack, 0, false).is_some()
    }
}

impl Teddy {
    /// Earliest leftmost-first match in `haystack`.
    pub fn find(&self, haystack: &[u8]) -> Option<MultiMatch> {
        teddy_scan(self, haystack, 0, false)
    }
}

impl Teddy {
    /// Earliest leftmost-first match in `haystack` starting at or after byte `from`.
    pub fn find_at(&self, haystack: &[u8], from: usize) -> Option<MultiMatch> {
        teddy_scan(self, haystack, from, false)
    }
}

impl Teddy {
    /// Earliest leftmost-longest match in `haystack` starting at or after byte `from`.
    pub fn find_longest_at(&self, haystack: &[u8], from: usize) -> Option<MultiMatch> {
        teddy_scan(self, haystack, from, true)
    }
}

impl Teddy {
    /// Earliest match in `haystack` starting at or after byte `from` using `kind` tie-breaking.
    pub fn find_with_kind(
        &self,
        haystack: &[u8],
        from: usize,
        kind: MatchKind,
    ) -> Option<MultiMatch> {
        let longest = matches!(kind, MatchKind::LeftmostLongest);
        teddy_scan(self, haystack, from, longest)
    }
}

impl Teddy {
    /// Earliest byte offset `>= from` in `haystack` where any literal in `t` starts, or `haystack.len`.
    pub fn find_candidate_at(&self, haystack: &[u8], from: usize) -> usize {
        match teddy_scan(self, haystack, from, false) {
            Some(mm) => mm.lo,
            None => haystack.len(),
        }
    }
}

impl Teddy {
    /// Every non-overlapping leftmost-first match of `t` in `haystack`, in order.
    pub fn find_all(&self, haystack: &[u8]) -> Vec<MultiMatch> {
        let mut out: Vec<MultiMatch> = Vec::new();
        let mut at: usize = 0;
        while at < haystack.len() {
            match teddy_scan(self, haystack, at, false) {
                Some(mm) => {
                    out.push(mm);
                    at = mm.hi;
                }
                None => {
                    break;
                }
            }
        }
        out
    }
}

impl Teddy {
    /// Every non-overlapping leftmost-longest match of `t` in `haystack`, in order.
    pub fn find_all_longest(&self, haystack: &[u8]) -> Vec<MultiMatch> {
        let mut out: Vec<MultiMatch> = Vec::new();
        let mut at: usize = 0;
        while at < haystack.len() {
            match teddy_scan(self, haystack, at, true) {
                Some(mm) => {
                    out.push(mm);
                    at = mm.hi;
                }
                None => {
                    break;
                }
            }
        }
        out
    }
}
