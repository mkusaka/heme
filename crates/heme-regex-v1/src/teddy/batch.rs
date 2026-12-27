//! Kernel: teddy_find_all_spans_into scans multi-literal sets via SIMD nibble-table swizzles.
//! Reference: pkg/regex/regex_teddy_tests.blood#ref_teddy_find_all
//! Test: pkg/regex/regex_teddy_tests.blood#teddy batch scanners match ref_teddy_find_all
//! Batch `find_all` SIMD scanning for `pkg/regex/teddy.blood`.
//!
//! Every batch and fused-prefilter SIMD scan loop lives here once (single-match SIMD loops remain
//! in `teddy/scan.blood`) and is statically monomorphized over `CandidateSink` for full-match
//! batch scanning (cold drain on non-macOS, inline drain on macOS, except
//! `teddy_find_all_spans_into_pure`, which pairs inline `u8x16` `.Fat2`/`.Fat3Merged` with cold
//! `run_wide_plan` for `.Slim2`, `.Fat3Inline`, and `.Tail` on every target) and fused `Matcher`
//! prefilter scanning in `prefilter.blood`, with zero indirect calls.
use crate::*;

/// Borrowed views of `Teddy`'s flat literal slab and first-byte CSR verification arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LiteralTable<'a> {
    pub(crate) blob: &'a [u8],
    pub(crate) offsets: &'a [u32],
    pub(crate) lengths: &'a [u32],
    pub(crate) indices: &'a [u32],
}

#[inline(always)]
pub(crate) fn literal_table(teddy: &Teddy) -> LiteralTable<'_> {
    LiteralTable {
        blob: &teddy.blob[..],
        offsets: &teddy.off[..],
        lengths: &teddy.len[..],
        indices: &teddy.first_idx[..],
    }
}

/// Statically monomorphized consumer for candidate bitmasks produced by the shared SIMD loops.
pub(crate) trait CandidateSink {
    /// Verifies and records candidate bits in `mask` starting at `base`. Returns `.Some(offset)`
    /// to bail out to a caller's fallback loop, or `.None` to continue scanning.
    fn drain(
        &self,
        teddy: &Teddy,
        data: &[u8],
        literals: LiteralTable<'_>,
        base: usize,
        mask: usize,
        min_start: &mut usize,
        out: &mut Vec<Span>,
    ) -> Option<usize>;
    /// Finishes scanning `[from, data.len())` after the SIMD loop exits. Returns `.None` on
    /// completion, or `.Some(offset)` to bail out to a caller's fallback loop.
    fn tail(&self, teddy: &Teddy, data: &[u8], from: usize, out: &mut Vec<Span>) -> Option<usize>;
    /// Whether 2-column `SlimTeddy` should escalate to 3- or 4-column scanning after seeing
    /// `false_positives` misses by `next_at` with `remaining` candidate start positions left.
    fn should_escalate(&self, false_positives: usize, next_at: usize, remaining: usize) -> bool;
}

/// Full-match batch sink used on non-macOS targets (and the `.Slim2`, `.Fat3Inline`, and `.Tail`
/// arms of `teddy_find_all_spans_into_pure` on every target), using an out-of-line `@cold` drain so
/// caller-saved YMM lookup tables stay in hardware registers across non-matching chunks on x86-64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BatchColdSink {
    pub(crate) kind: MatchKind,
}

/// Full-match batch sink used on macOS (and the `u8x16` arms of `teddy_find_all_spans_into_pure`),
/// keeping candidate verification inline where 32 128-bit NEON registers avoid caller-saved YMM
/// reloads on frequent-hit haystacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BatchInlineSink {
    pub(crate) kind: MatchKind,
}

impl CandidateSink for BatchColdSink {
    #[inline(always)]
    fn drain(
        &self,
        teddy: &Teddy,
        data: &[u8],
        literals: LiteralTable<'_>,
        base: usize,
        mask: usize,
        min_start: &mut usize,
        out: &mut Vec<Span>,
    ) -> Option<usize> {
        *min_start = drain_batch_cold(
            teddy, data, literals, base, mask, self.kind, *min_start, out,
        );
        None
    }
    #[inline(always)]
    fn tail(&self, teddy: &Teddy, data: &[u8], from: usize, out: &mut Vec<Span>) -> Option<usize> {
        scan_batch_tail(teddy, data, from, self.kind, out);
        None
    }
    #[inline(always)]
    fn should_escalate(&self, false_positives: usize, next_at: usize, remaining: usize) -> bool {
        false_positives >= 16 && false_positives * 2_048 >= next_at && remaining >= 128
    }
}

impl CandidateSink for BatchInlineSink {
    #[inline(always)]
    fn drain(
        &self,
        teddy: &Teddy,
        data: &[u8],
        literals: LiteralTable<'_>,
        base: usize,
        mask: usize,
        min_start: &mut usize,
        out: &mut Vec<Span>,
    ) -> Option<usize> {
        *min_start = drain_batch_inline(
            teddy, data, literals, base, mask, self.kind, *min_start, out,
        );
        None
    }
    #[inline(always)]
    fn tail(&self, teddy: &Teddy, data: &[u8], from: usize, out: &mut Vec<Span>) -> Option<usize> {
        scan_batch_tail(teddy, data, from, self.kind, out);
        None
    }
    // macOS stays on 2-column SlimTeddy with inline drain rather than escalating into the wider
    // 32-byte-vector continuation, which doubles 128-bit NEON register pressure.
    #[inline(always)]
    fn should_escalate(&self, _false_positives: usize, _next_at: usize, _remaining: usize) -> bool {
        false
    }
}

/// Returns the matching literal length at `candidate` within non-empty CSR bucket `[first, last)`
/// under `kind`, or `0` when no literal matches. Every `Teddy` literal is non-empty.
#[inline(always)]
pub(crate) fn match_literal_len(
    teddy: &Teddy,
    data: &[u8],
    candidate: usize,
    literals: LiteralTable<'_>,
    first: usize,
    last: usize,
    kind: MatchKind,
) -> usize {
    assert!(candidate < data.len() && first < last);
    assert!(last <= literals.indices.len());
    let remaining = data.len().wrapping_sub(candidate);
    let mut best_len = 0;
    let mut slot = first;
    while slot < last {
        let pattern = literals.indices[slot] as usize;
        let needle_len = literals.lengths[pattern] as usize;
        if needle_len <= remaining && needle_len > best_len {
            let offset = literals.offsets[pattern] as usize;
            if teddy_eq_at(
                data,
                candidate,
                literals.blob,
                offset,
                needle_len,
                teddy.fold,
            ) {
                if matches!(kind, MatchKind::LeftmostFirst) {
                    return needle_len;
                }
                best_len = needle_len;
            }
        }
        slot = slot.wrapping_add(1);
    }
    best_len
}

/// Drains every candidate bit in `mask_in` (ascending) starting at `base`, skipping offsets below
/// `min_start`, and returns the updated `min_start`. Uses caller-hoisted literal slices to avoid
/// reloading table views on every candidate chunk.
#[inline(always)]
pub(crate) fn drain_batch_inline(
    teddy: &Teddy,
    data: &[u8],
    literals: LiteralTable<'_>,
    base: usize,
    mask_in: usize,
    kind: MatchKind,
    min_start: usize,
    out: &mut Vec<Span>,
) -> usize {
    assert_eq!(literals.offsets.len(), literals.lengths.len());
    let mut mask = mask_in;
    let mut next_min = min_start;
    while mask != 0 {
        let candidate = base.wrapping_add(mask.trailing_zeros() as usize);
        mask = mask & mask.wrapping_sub(1);
        if candidate < next_min || candidate >= data.len() {
            continue;
        }
        let lead = data[candidate] as usize;
        let first = teddy.first_off[lead] as usize;
        let last = teddy.first_off[lead.wrapping_add(1)] as usize;
        if first >= last {
            continue;
        }
        let matched = match_literal_len(teddy, data, candidate, literals, first, last, kind);
        if matched > 0 {
            let end = candidate.wrapping_add(matched);
            out.push(Span {
                lo: candidate,
                hi: end,
            });
            next_min = end;
        }
    }
    next_min
}

/// Out-of-line cold drain for non-macOS targets: accepts caller-hoisted `literals` so SIMD loops
/// keep caller-saved YMM lookup tables pinned across non-matching chunks on x86-64 without
/// re-slicing `teddy`.
#[cold]
pub(crate) fn drain_batch_cold(
    teddy: &Teddy,
    data: &[u8],
    literals: LiteralTable<'_>,
    base: usize,
    mask_in: usize,
    kind: MatchKind,
    min_start: usize,
    out: &mut Vec<Span>,
) -> usize {
    drain_batch_inline(teddy, data, literals, base, mask_in, kind, min_start, out)
}

#[cold]
pub(crate) fn teddy_drain_mask_cold(
    t: &Teddy,
    data: &[u8],
    base: usize,
    mask_in: usize,
    longest: bool,
) -> Option<MultiMatch> {
    teddy_drain_mask(t, data, base, mask_in, longest)
}

#[cold]
pub(crate) fn scan_batch_tail(
    teddy: &Teddy,
    data: &[u8],
    from: usize,
    kind: MatchKind,
    out: &mut Vec<Span>,
) {
    let longest = matches!(kind, MatchKind::LeftmostLongest);
    let mut at = from;
    while at < data.len() {
        let Some(found) = teddy_scan(teddy, data, at, longest) else {
            break;
        };
        out.push(Span {
            lo: found.lo,
            hi: found.hi,
        });
        at = found.hi;
    }
}

#[inline(always)]
pub(crate) fn finish_tail<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    at: usize,
    min_start: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let tail = if min_start > at { min_start } else { at };
    if tail < data.len() {
        sink.tail(teddy, data, tail, out)
    } else {
        None
    }
}

#[inline(always)]
pub(crate) fn advance_past(at: usize, stride: usize, min_start: usize) -> usize {
    let next = at.wrapping_add(stride);
    if min_start > next { min_start } else { next }
}

#[inline(always)]
pub(crate) fn update_false_positives(current: usize, mask: usize, added: usize) -> usize {
    let candidates = mask.count_ones() as usize;
    if candidates > added {
        current.wrapping_add(candidates.wrapping_sub(added))
    } else if current > 0 {
        current.wrapping_sub(1)
    } else {
        0
    }
}

/// 16-byte (128-bit) low/high nibble lookup pair for one 8-bucket Teddy column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NibbleTable16 {
    pub(crate) lo: U8x16,
    pub(crate) hi: U8x16,
}

/// 32-byte (256-bit) low/high nibble lookup pair for one 8-bucket Teddy column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NibbleTable32 {
    pub(crate) lo: U8x32,
    pub(crate) hi: U8x32,
}

/// Dual-bank 16-bucket `FatTeddy` column in 16-byte vectors.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FatColumn16 {
    pub(crate) bank_a: NibbleTable16,
    pub(crate) bank_b: NibbleTable16,
}

/// Dual-bank 16-bucket `FatTeddy` column in 32-byte vectors (borrowed in place).
#[derive(Clone, Debug)]
pub(crate) struct FatColumn32 {
    pub(crate) bank_a: NibbleTable32,
    pub(crate) bank_b: NibbleTable32,
}

/// Per-lane bucket bitmasks for both `FatTeddy` banks across 16 bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BankPair16 {
    pub(crate) a: U8x16,
    pub(crate) b: U8x16,
}

/// Per-lane bucket bitmasks for both `FatTeddy` banks across 32 bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BankPair32 {
    pub(crate) a: U8x32,
    pub(crate) b: U8x32,
}

/// Three 8-bucket 16-byte nibble tables (borrowed in place).
#[derive(Clone, Debug)]
pub(crate) struct TripleTable16 {
    pub(crate) col0: NibbleTable16,
    pub(crate) col1: NibbleTable16,
    pub(crate) col2: NibbleTable16,
}

/// Three 8-bucket 32-byte nibble tables (borrowed in place).
#[derive(Clone, Debug)]
pub(crate) struct TripleTable32 {
    pub(crate) col0: NibbleTable32,
    pub(crate) col1: NibbleTable32,
    pub(crate) col2: NibbleTable32,
}

impl NibbleTable16 {
    #[inline(always)]
    pub(crate) fn from_arrays(lo: &[u8; 32], hi: &[u8; 32]) -> NibbleTable16 {
        NibbleTable16 {
            lo: lo16(lo),
            hi: lo16(hi),
        }
    }
}

impl NibbleTable16 {
    #[inline(always)]
    pub(crate) fn merged(
        lo_a: &[u8; 32],
        hi_a: &[u8; 32],
        lo_b: &[u8; 32],
        hi_b: &[u8; 32],
    ) -> NibbleTable16 {
        NibbleTable16 {
            lo: lo16(lo_a) | lo16(lo_b),
            hi: lo16(hi_a) | lo16(hi_b),
        }
    }
}

impl NibbleTable16 {
    #[inline(always)]
    pub(crate) fn lookup(self, bytes: U8x16) -> U8x16 {
        let lo_nibbles = bytes & U8x16::splat(15);
        let hi_nibbles = bytes >> U8x16::splat(4);
        self.lo.swizzle(lo_nibbles) & self.hi.swizzle(hi_nibbles)
    }
}

impl NibbleTable32 {
    #[inline(always)]
    pub(crate) fn from_arrays(lo: &[u8; 32], hi: &[u8; 32]) -> NibbleTable32 {
        NibbleTable32 {
            lo: U8x32::from_array(*lo),
            hi: U8x32::from_array(*hi),
        }
    }
}

impl NibbleTable32 {
    #[inline(always)]
    pub(crate) fn merged(
        lo_a: &[u8; 32],
        hi_a: &[u8; 32],
        lo_b: &[u8; 32],
        hi_b: &[u8; 32],
    ) -> NibbleTable32 {
        NibbleTable32 {
            lo: U8x32::from_array(*lo_a) | U8x32::from_array(*lo_b),
            hi: U8x32::from_array(*hi_a) | U8x32::from_array(*hi_b),
        }
    }
}

impl NibbleTable32 {
    #[inline(always)]
    pub(crate) fn lookup(self, bytes: U8x32) -> U8x32 {
        let lo_nibbles = bytes & U8x32::splat(15);
        let hi_nibbles = bytes >> U8x32::splat(4);
        self.lo.swizzle(lo_nibbles) & self.hi.swizzle(hi_nibbles)
    }
}

impl FatColumn16 {
    #[inline(always)]
    pub(crate) fn from_arrays(
        lo_a: &[u8; 32],
        hi_a: &[u8; 32],
        lo_b: &[u8; 32],
        hi_b: &[u8; 32],
    ) -> FatColumn16 {
        FatColumn16 {
            bank_a: NibbleTable16::from_arrays(lo_a, hi_a),
            bank_b: NibbleTable16::from_arrays(lo_b, hi_b),
        }
    }
}

impl FatColumn16 {
    #[inline(always)]
    pub(crate) fn probe(self, bytes: U8x16) -> BankPair16 {
        let lo_nibbles = bytes & U8x16::splat(15);
        let hi_nibbles = bytes >> U8x16::splat(4);
        BankPair16 {
            a: self.bank_a.lo.swizzle(lo_nibbles) & self.bank_a.hi.swizzle(hi_nibbles),
            b: self.bank_b.lo.swizzle(lo_nibbles) & self.bank_b.hi.swizzle(hi_nibbles),
        }
    }
}

impl FatColumn32 {
    #[inline(always)]
    pub(crate) fn from_arrays(
        lo_a: &[u8; 32],
        hi_a: &[u8; 32],
        lo_b: &[u8; 32],
        hi_b: &[u8; 32],
    ) -> FatColumn32 {
        FatColumn32 {
            bank_a: NibbleTable32::from_arrays(lo_a, hi_a),
            bank_b: NibbleTable32::from_arrays(lo_b, hi_b),
        }
    }
}

impl FatColumn32 {
    #[inline(always)]
    pub(crate) fn probe(&self, bytes: U8x32) -> BankPair32 {
        let lo_nibbles = bytes & U8x32::splat(15);
        let hi_nibbles = bytes >> U8x32::splat(4);
        BankPair32 {
            a: self.bank_a.lo.swizzle(lo_nibbles) & self.bank_a.hi.swizzle(hi_nibbles),
            b: self.bank_b.lo.swizzle(lo_nibbles) & self.bank_b.hi.swizzle(hi_nibbles),
        }
    }
}

impl BankPair16 {
    #[inline(always)]
    pub(crate) fn intersect(self, right: BankPair16) -> BankPair16 {
        BankPair16 {
            a: self.a & right.a,
            b: self.b & right.b,
        }
    }
}

impl BankPair16 {
    #[inline(always)]
    pub(crate) fn combined(self) -> U8x16 {
        self.a | self.b
    }
}

impl BankPair32 {
    #[inline(always)]
    pub(crate) fn intersect(self, right: BankPair32) -> BankPair32 {
        BankPair32 {
            a: self.a & right.a,
            b: self.b & right.b,
        }
    }
}

#[inline(always)]
pub(crate) fn has_nonzero16(lanes: U8x16) -> bool {
    (!lanes.eq(U8x16::splat(0))).any()
}

#[inline(always)]
pub(crate) fn has_nonzero32(lanes: U8x32) -> bool {
    (!lanes.eq(U8x32::splat(0))).any()
}

#[inline(always)]
pub(crate) fn nonzero_mask16(lanes: U8x16) -> usize {
    (!lanes.eq(U8x16::splat(0))).bitmask() as usize
}

#[inline(always)]
pub(crate) fn nonzero_mask32(lanes: U8x32) -> usize {
    (!lanes.eq(U8x32::splat(0))).bitmask() as usize
}

#[inline(always)]
pub(crate) fn pack_mask16x2(first: U8x16, second: U8x16) -> usize {
    nonzero_mask16(first) | (nonzero_mask16(second) << 16)
}

#[inline(always)]
pub(crate) fn pack_mask16x4(chunk0: U8x16, chunk1: U8x16, chunk2: U8x16, chunk3: U8x16) -> usize {
    nonzero_mask16(chunk0)
        | (nonzero_mask16(chunk1) << 16)
        | (nonzero_mask16(chunk2) << 32)
        | (nonzero_mask16(chunk3) << 48)
}

#[inline(always)]
pub(crate) fn pack_mask32x2(first: U8x32, second: U8x32) -> usize {
    nonzero_mask32(first) | (nonzero_mask32(second) << 32)
}

impl TripleTable16 {
    #[inline(always)]
    pub(crate) fn probe(&self, v0: U8x16, v1: U8x16, v2: U8x16) -> U8x16 {
        self.col0.lookup(v0) & self.col1.lookup(v1) & self.col2.lookup(v2)
    }
}

impl TripleTable32 {
    #[inline(always)]
    pub(crate) fn probe_at(&self, slice0: &[u8], slice1: &[u8], slice2: &[u8], at: usize) -> U8x32 {
        assert!(
            at <= slice0.len()
                && slice0.len() - at >= 32
                && at <= slice1.len()
                && slice1.len() - at >= 32
                && at <= slice2.len()
                && slice2.len() - at >= 32
        );
        self.col0.lookup(U8x32::load(slice0, at))
            & self.col1.lookup(U8x32::load(slice1, at))
            & self.col2.lookup(U8x32::load(slice2, at))
    }
}

/// Refines a non-zero 32-lane `FatTeddy` hit pair against an extra discriminating column loaded
/// lazily so its four lookup tables stay out of the hot loop's YMM registers.
#[inline(always)]
pub(crate) fn refine_fat_column_u32(
    hits: BankPair32,
    data: &[u8],
    at: usize,
    lo_a: &[u8; 32],
    hi_a: &[u8; 32],
    lo_b: &[u8; 32],
    hi_b: &[u8; 32],
) -> usize {
    assert!(at <= data.len() && data.len().wrapping_sub(at) >= 32);
    let extra = FatColumn32::from_arrays(lo_a, hi_a, lo_b, hi_b);
    let narrowed = hits.intersect(extra.probe(U8x32::load(data, at)));
    nonzero_mask32(narrowed.a | narrowed.b)
}

/// Two aligned column windows of equal length `starts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColumnPair<'a> {
    pub(crate) s0: &'a [u8],
    pub(crate) s1: &'a [u8],
}

/// Three aligned column windows of equal length `starts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColumnTriple<'a> {
    pub(crate) s0: &'a [u8],
    pub(crate) s1: &'a [u8],
    pub(crate) s2: &'a [u8],
}

/// Returns `data[column..column + starts]` when in bounds, proving the subslice without a trap.
#[inline(always)]
pub(crate) fn column_slice(data: &[u8], column: usize, starts: usize) -> Option<&[u8]> {
    if column > data.len() || starts > data.len().wrapping_sub(column) {
        return None;
    }
    Some(&data[column..column.wrapping_add(starts)])
}

#[inline(always)]
pub(crate) fn column_pair(
    data: &[u8],
    c0: usize,
    c1: usize,
    starts: usize,
) -> Option<ColumnPair<'_>> {
    let s0 = column_slice(data, c0, starts)?;
    let s1 = column_slice(data, c1, starts)?;
    Some(ColumnPair { s0, s1 })
}

#[inline(always)]
pub(crate) fn column_triple(
    data: &[u8],
    c0: usize,
    c1: usize,
    c2: usize,
    starts: usize,
) -> Option<ColumnTriple<'_>> {
    let s0 = column_slice(data, c0, starts)?;
    let s1 = column_slice(data, c1, starts)?;
    let s2 = column_slice(data, c2, starts)?;
    Some(ColumnTriple { s0, s1, s2 })
}

/// Extra column chosen lazily when 2-column `SlimTeddy` escalates (borrowed in place).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExtraColumn {
    pub(crate) index: usize,
    pub(crate) lo: [u8; 32],
    pub(crate) hi: [u8; 32],
}

/// Picks the lowest-frequency column in `0..cap` distinct from `skip0`, `skip1`, and optional
/// `skip2`, returning its index and 8-bucket `SlimTeddy` nibble lookup tables.
#[cold]
pub(crate) fn pick_extra_column(
    teddy: &Teddy,
    blob: &[u8],
    offsets: &[u32],
    cap: usize,
    skip0: usize,
    skip1: usize,
    skip2: Option<usize>,
) -> ExtraColumn {
    assert!(teddy.count <= offsets.len());
    let mut best = ExtraColumn {
        index: 0,
        lo: [0; 32],
        hi: [0; 32],
    };
    let mut best_sum = usize::MAX;
    for column in 0..cap {
        if column == skip0 || column == skip1 {
            continue;
        }
        if let Some(third) = skip2
            && column == third
        {
            continue;
        }
        let mut lo = [0; 32];
        let mut hi = [0; 32];
        for i in 0..teddy.count {
            let bit = 1usize.wrapping_shl((i & 7) as u32) as u8;
            teddy_add_byte(
                &mut lo,
                &mut hi,
                blob[(offsets[i] as usize).wrapping_add(column)],
                bit,
                teddy.fold,
            );
        }
        let weights = teddy_col_weights(&lo, &hi);
        let mut sum: usize = 0;
        for weight in &weights {
            sum = sum.wrapping_add(*weight);
        }
        if sum < best_sum {
            best_sum = sum;
            best = ExtraColumn {
                index: column,
                lo,
                hi,
            };
        }
    }
    best
}

/// Shared 3-column 8-bucket `u8x32` scanner (64 B/iter + 32 B remainder) used by both merged-bank
/// `FatTeddy` and escalated 3-column `SlimTeddy`.
pub(crate) fn scan_triple_u32<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    columns: ColumnTriple<'_>,
    tables: &TripleTable32,
    start_at: usize,
    start_min: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let s0 = columns.s0;
    let s1 = columns.s1;
    let s2 = columns.s2;
    let starts = s0.len();
    let mut at = start_at;
    let mut min_start = start_min;
    let literals = literal_table(teddy);
    if s1.len() == starts && s2.len() == starts && starts >= 32 {
        if starts >= 64 {
            let limit = starts.wrapping_sub(64);
            while at <= limit {
                let first = tables.probe_at(s0, s1, s2, at);
                let second = tables.probe_at(s0, s1, s2, at.wrapping_add(32));
                if has_nonzero32(first | second) {
                    let mask = pack_mask32x2(first, second);
                    let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                    if step.is_some() {
                        return step;
                    }
                    at = advance_past(at, 64, min_start);
                } else {
                    at = at.wrapping_add(64);
                }
            }
        }
        if at <= starts.wrapping_sub(32) {
            let mask = nonzero_mask32(tables.probe_at(s0, s1, s2, at));
            if mask != 0 {
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
            }
            at = at.wrapping_add(32);
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Shared 4-column 8-bucket `u8x32` scanner (32 B/iter, 8 hoisted nibble tables) for escalated
/// `SlimTeddy` when `min_len >= 4`.
pub(crate) fn scan_quad_u32<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    columns: ColumnTriple<'_>,
    s3: &[u8],
    triple: &TripleTable32,
    col3: NibbleTable32,
    start_at: usize,
    start_min: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let s0 = columns.s0;
    let s1 = columns.s1;
    let s2 = columns.s2;
    let starts = s0.len();
    let mut at = start_at;
    let mut min_start = start_min;
    let literals = literal_table(teddy);
    if s1.len() == starts && s2.len() == starts && s3.len() == starts && starts >= 32 {
        let limit = starts.wrapping_sub(32);
        while at <= limit {
            let lanes = triple.probe_at(s0, s1, s2, at) & col3.lookup(U8x32::load(s3, at));
            let mask = nonzero_mask32(lanes);
            if mask != 0 {
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
                at = advance_past(at, 32, min_start);
            } else {
                at = at.wrapping_add(32);
            }
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Adaptive 3- or 4-column `SlimTeddy` continuation entered after `scan_slim2` sees sustained false
/// positives (such as 4-letter DNA or short case-folded words). Marked `@inline(never)` rather than
/// `@cold` because once entered it scans the entire remaining haystack.
#[inline(never)]
pub(crate) fn scan_slim_wide<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    start_at: usize,
    start_min: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    if starts < 32 || start_at > starts.wrapping_sub(32) {
        return finish_tail(sink, teddy, data, start_at, start_min, out);
    }
    let blob = &teddy.blob[..];
    let offsets = &teddy.off[..];
    let cap = if teddy.min_len < 8 { teddy.min_len } else { 8 };
    let third = if teddy.tbl.has_c2 {
        ExtraColumn {
            index: teddy.tbl.c2,
            lo: teddy.tbl.lo2a,
            hi: teddy.tbl.hi2a,
        }
    } else {
        pick_extra_column(teddy, blob, offsets, cap, teddy.tbl.c0, teddy.tbl.c1, None)
    };
    let Some(columns) = column_triple(data, teddy.tbl.c0, teddy.tbl.c1, third.index, starts) else {
        return finish_tail(sink, teddy, data, start_at, start_min, out);
    };
    let triple = TripleTable32 {
        col0: NibbleTable32::from_arrays(&teddy.tbl.lo0a, &teddy.tbl.hi0a),
        col1: NibbleTable32::from_arrays(&teddy.tbl.lo1a, &teddy.tbl.hi1a),
        col2: NibbleTable32::from_arrays(&third.lo, &third.hi),
    };
    if cap >= 4 {
        let fourth = pick_extra_column(
            teddy,
            blob,
            offsets,
            cap,
            teddy.tbl.c0,
            teddy.tbl.c1,
            Some(third.index),
        );
        if let Some(s3) = column_slice(data, fourth.index, starts) {
            let col3 = NibbleTable32::from_arrays(&fourth.lo, &fourth.hi);
            return scan_quad_u32(
                sink, teddy, data, columns, s3, &triple, col3, start_at, start_min, out,
            );
        }
    }
    scan_triple_u32(
        sink, teddy, data, columns, &triple, start_at, start_min, out,
    )
}

/// Single-pass 2-column `SlimTeddy` scanner (64 B/iter, 4 hoisted nibble tables) with adaptive
/// escalation to `scan_slim_wide` when `sink.should_escalate` triggers.
pub(crate) fn scan_slim2<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_pair(data, teddy.tbl.c0, teddy.tbl.c1, starts) else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let s0 = columns.s0;
    let s1 = columns.s1;
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s0.len() == starts && s1.len() == starts && starts >= 64 {
        let limit = starts.wrapping_sub(64);
        let col0 = NibbleTable32::from_arrays(&teddy.tbl.lo0a, &teddy.tbl.hi0a);
        let col1 = NibbleTable32::from_arrays(&teddy.tbl.lo1a, &teddy.tbl.hi1a);
        let mut false_positives = 0;
        while at <= limit {
            let first = col0.lookup(U8x32::load(s0, at)) & col1.lookup(U8x32::load(s1, at));
            let second = col0.lookup(U8x32::load(s0, at.wrapping_add(32)))
                & col1.lookup(U8x32::load(s1, at.wrapping_add(32)));
            if has_nonzero32(first | second) {
                let mask = pack_mask32x2(first, second);
                let before = out.len();
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
                false_positives =
                    update_false_positives(false_positives, mask, out.len().wrapping_sub(before));
                let next_at = advance_past(at, 64, min_start);
                if teddy.min_len >= 3
                    && starts > next_at
                    && sink.should_escalate(false_positives, next_at, starts.wrapping_sub(next_at))
                {
                    return scan_slim_wide(sink, teddy, data, next_at, min_start, out);
                }
                at = next_at;
            } else {
                at = at.wrapping_add(64);
            }
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Single-pass 3-column merged-bank `FatTeddy` scanner using 32-byte vectors (64 B/iter): OR-merges
/// banks A and B into 8 buckets (6 lookup tables) for `9..=12` case-sensitive literals with `c2`.
pub(crate) fn scan_fat3_merged_u32<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_triple(data, teddy.tbl.c0, teddy.tbl.c1, teddy.tbl.c2, starts)
    else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let tables = TripleTable32 {
        col0: NibbleTable32::merged(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        ),
        col1: NibbleTable32::merged(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        ),
        col2: NibbleTable32::merged(
            &teddy.tbl.lo2a,
            &teddy.tbl.hi2a,
            &teddy.tbl.lo2b,
            &teddy.tbl.hi2b,
        ),
    };
    scan_triple_u32(sink, teddy, data, columns, &tables, 0, 0, out)
}

/// Shared 3-column 8-bucket `u8x16` scanner (128 -> 64 -> 32 B cascade). Loads stay directly in
/// the loop so each monomorphized instantiation sees the `at <= limit` bound without runtime
/// `requires` checks.
pub(crate) fn scan_triple_u16<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    columns: ColumnTriple<'_>,
    tables: &TripleTable16,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let s0 = columns.s0;
    let s1 = columns.s1;
    let s2 = columns.s2;
    let starts = s0.len();
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s1.len() == starts && s2.len() == starts && starts >= 32 {
        if starts >= 128 {
            let limit = starts.wrapping_sub(128);
            while at <= limit {
                let chunk0 = tables.probe(
                    U8x16::load(s0, at),
                    U8x16::load(s1, at),
                    U8x16::load(s2, at),
                );
                let chunk1 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(16)),
                    U8x16::load(s1, at.wrapping_add(16)),
                    U8x16::load(s2, at.wrapping_add(16)),
                );
                let chunk2 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(32)),
                    U8x16::load(s1, at.wrapping_add(32)),
                    U8x16::load(s2, at.wrapping_add(32)),
                );
                let chunk3 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(48)),
                    U8x16::load(s1, at.wrapping_add(48)),
                    U8x16::load(s2, at.wrapping_add(48)),
                );
                let chunk4 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(64)),
                    U8x16::load(s1, at.wrapping_add(64)),
                    U8x16::load(s2, at.wrapping_add(64)),
                );
                let chunk5 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(80)),
                    U8x16::load(s1, at.wrapping_add(80)),
                    U8x16::load(s2, at.wrapping_add(80)),
                );
                let chunk6 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(96)),
                    U8x16::load(s1, at.wrapping_add(96)),
                    U8x16::load(s2, at.wrapping_add(96)),
                );
                let chunk7 = tables.probe(
                    U8x16::load(s0, at.wrapping_add(112)),
                    U8x16::load(s1, at.wrapping_add(112)),
                    U8x16::load(s2, at.wrapping_add(112)),
                );
                let combined = ((chunk0 | chunk1) | (chunk2 | chunk3))
                    | ((chunk4 | chunk5) | (chunk6 | chunk7));
                if has_nonzero16(combined) {
                    let first_half = pack_mask16x4(chunk0, chunk1, chunk2, chunk3);
                    if first_half != 0 {
                        let step =
                            sink.drain(teddy, data, literals, at, first_half, &mut min_start, out);
                        if step.is_some() {
                            return step;
                        }
                    }
                    if min_start < at.wrapping_add(128) {
                        let second_half = pack_mask16x4(chunk4, chunk5, chunk6, chunk7);
                        if second_half != 0 {
                            let step = sink.drain(
                                teddy,
                                data,
                                literals,
                                at.wrapping_add(64),
                                second_half,
                                &mut min_start,
                                out,
                            );
                            if step.is_some() {
                                return step;
                            }
                        }
                    }
                    at = advance_past(at, 128, min_start);
                } else {
                    at = at.wrapping_add(128);
                }
            }
        }
        if starts >= 64 && at <= starts.wrapping_sub(64) {
            let chunk0 = tables.probe(
                U8x16::load(s0, at),
                U8x16::load(s1, at),
                U8x16::load(s2, at),
            );
            let chunk1 = tables.probe(
                U8x16::load(s0, at.wrapping_add(16)),
                U8x16::load(s1, at.wrapping_add(16)),
                U8x16::load(s2, at.wrapping_add(16)),
            );
            let chunk2 = tables.probe(
                U8x16::load(s0, at.wrapping_add(32)),
                U8x16::load(s1, at.wrapping_add(32)),
                U8x16::load(s2, at.wrapping_add(32)),
            );
            let chunk3 = tables.probe(
                U8x16::load(s0, at.wrapping_add(48)),
                U8x16::load(s1, at.wrapping_add(48)),
                U8x16::load(s2, at.wrapping_add(48)),
            );
            if has_nonzero16((chunk0 | chunk1) | (chunk2 | chunk3)) {
                let mask = pack_mask16x4(chunk0, chunk1, chunk2, chunk3);
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
                at = advance_past(at, 64, min_start);
            } else {
                at = at.wrapping_add(64);
            }
        }
        if at <= starts.wrapping_sub(32) {
            let first = tables.probe(
                U8x16::load(s0, at),
                U8x16::load(s1, at),
                U8x16::load(s2, at),
            );
            let second = tables.probe(
                U8x16::load(s0, at.wrapping_add(16)),
                U8x16::load(s1, at.wrapping_add(16)),
                U8x16::load(s2, at.wrapping_add(16)),
            );
            if has_nonzero16(first | second) {
                let mask = pack_mask16x2(first, second);
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
            }
            at = at.wrapping_add(32);
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Single-pass 3-column merged-bank `FatTeddy` scanner using 16-byte vectors (128 -> 64 -> 32 B
/// cascade): merges banks A and B into 6 lookup tables (12 swizzles per 32 B instead of 16) while
/// cutting 2-column false positives. `Teddy.is_fat()` is unchanged.
pub(crate) fn scan_fat3_merged_u16<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_triple(data, teddy.tbl.c0, teddy.tbl.c1, teddy.tbl.c2, starts)
    else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let tables = TripleTable16 {
        col0: NibbleTable16::merged(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        ),
        col1: NibbleTable16::merged(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        ),
        col2: NibbleTable16::merged(
            &teddy.tbl.lo2a,
            &teddy.tbl.hi2a,
            &teddy.tbl.lo2b,
            &teddy.tbl.hi2b,
        ),
    };
    scan_triple_u16(sink, teddy, data, columns, &tables, out)
}

/// Single-pass 2-column `FatTeddy` scanner using 32-byte vectors (32 B/iter, 8 hoisted tables),
/// lazily refining hits against `c2` before draining.
pub(crate) fn scan_fat2_u32<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_pair(data, teddy.tbl.c0, teddy.tbl.c1, starts) else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let s0 = columns.s0;
    let s1 = columns.s1;
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s0.len() == starts && s1.len() == starts && starts >= 32 {
        let limit = starts.wrapping_sub(32);
        let col0 = FatColumn32::from_arrays(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        );
        let col1 = FatColumn32::from_arrays(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        );
        while at <= limit {
            let hits = col0
                .probe(U8x32::load(s0, at))
                .intersect(col1.probe(U8x32::load(s1, at)));
            let mut mask = nonzero_mask32(hits.a | hits.b);
            if mask != 0 {
                if teddy.tbl.has_c2
                    && teddy.tbl.c2 < data.len()
                    && at.wrapping_add(32) <= data.len().wrapping_sub(teddy.tbl.c2)
                {
                    mask = refine_fat_column_u32(
                        hits,
                        data,
                        at.wrapping_add(teddy.tbl.c2),
                        &teddy.tbl.lo2a,
                        &teddy.tbl.hi2a,
                        &teddy.tbl.lo2b,
                        &teddy.tbl.hi2b,
                    );
                }
                if mask != 0 {
                    let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                    if step.is_some() {
                        return step;
                    }
                    at = advance_past(at, 32, min_start);
                    continue;
                }
            }
            at = at.wrapping_add(32);
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Single-pass 2-column `FatTeddy` scanner using 16-byte vectors (2x unrolled = 32 B/iter),
/// keeping all 8 unique 16-byte nibble tables in registers on ARM64.
pub(crate) fn scan_fat2_u16<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_pair(data, teddy.tbl.c0, teddy.tbl.c1, starts) else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let s0 = columns.s0;
    let s1 = columns.s1;
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s0.len() == starts && s1.len() == starts && starts >= 32 {
        let limit = starts.wrapping_sub(32);
        let col0 = FatColumn16::from_arrays(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        );
        let col1 = FatColumn16::from_arrays(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        );
        while at <= limit {
            let first = col0
                .probe(U8x16::load(s0, at))
                .intersect(col1.probe(U8x16::load(s1, at)))
                .combined();
            let second = col0
                .probe(U8x16::load(s0, at.wrapping_add(16)))
                .intersect(col1.probe(U8x16::load(s1, at.wrapping_add(16))))
                .combined();
            if has_nonzero16(first | second) {
                let mask = pack_mask16x2(first, second);
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
                at = advance_past(at, 32, min_start);
            } else {
                at = at.wrapping_add(32);
            }
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Single-pass 3-column inline `FatTeddy` scanner using 32-byte vectors (AVX2) for `inline_c2`
/// literal sets (`count >= 24 || best_score > 600_000`), lazily refining hits
/// against `c3` before draining.
pub(crate) fn scan_fat3_inline_u32<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_triple(data, teddy.tbl.c0, teddy.tbl.c1, teddy.tbl.c2, starts)
    else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let s0 = columns.s0;
    let s1 = columns.s1;
    let s2 = columns.s2;
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s0.len() == starts && s1.len() == starts && s2.len() == starts && starts >= 32 {
        let limit = starts.wrapping_sub(32);
        let col0 = FatColumn32::from_arrays(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        );
        let col1 = FatColumn32::from_arrays(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        );
        let col2 = FatColumn32::from_arrays(
            &teddy.tbl.lo2a,
            &teddy.tbl.hi2a,
            &teddy.tbl.lo2b,
            &teddy.tbl.hi2b,
        );
        while at <= limit {
            let hits = col0
                .probe(U8x32::load(s0, at))
                .intersect(col1.probe(U8x32::load(s1, at)))
                .intersect(col2.probe(U8x32::load(s2, at)));
            let mut mask = nonzero_mask32(hits.a | hits.b);
            if mask != 0 {
                if teddy.tbl.has_c3
                    && teddy.tbl.c3 < data.len()
                    && at.wrapping_add(32) <= data.len().wrapping_sub(teddy.tbl.c3)
                {
                    mask = refine_fat_column_u32(
                        hits,
                        data,
                        at.wrapping_add(teddy.tbl.c3),
                        &teddy.tbl.lo3a,
                        &teddy.tbl.hi3a,
                        &teddy.tbl.lo3b,
                        &teddy.tbl.hi3b,
                    );
                }
                if mask != 0 {
                    let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                    if step.is_some() {
                        return step;
                    }
                    at = advance_past(at, 32, min_start);
                    continue;
                }
            }
            at = at.wrapping_add(32);
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Single-pass 3-column inline `FatTeddy` scanner using 16-byte vectors (2x unrolled = 32 B/iter),
/// packing all 12 16-byte nibble tables for `inline_c2` literal sets into ARM64 registers.
pub(crate) fn scan_fat3_inline_u16<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let starts = data.len().wrapping_sub(teddy.min_len).wrapping_add(1);
    let Some(columns) = column_triple(data, teddy.tbl.c0, teddy.tbl.c1, teddy.tbl.c2, starts)
    else {
        return finish_tail(sink, teddy, data, 0, 0, out);
    };
    let s0 = columns.s0;
    let s1 = columns.s1;
    let s2 = columns.s2;
    let mut at = 0;
    let mut min_start = 0;
    let literals = literal_table(teddy);
    if s0.len() == starts && s1.len() == starts && s2.len() == starts && starts >= 32 {
        let limit = starts.wrapping_sub(32);
        let col0 = FatColumn16::from_arrays(
            &teddy.tbl.lo0a,
            &teddy.tbl.hi0a,
            &teddy.tbl.lo0b,
            &teddy.tbl.hi0b,
        );
        let col1 = FatColumn16::from_arrays(
            &teddy.tbl.lo1a,
            &teddy.tbl.hi1a,
            &teddy.tbl.lo1b,
            &teddy.tbl.hi1b,
        );
        let col2 = FatColumn16::from_arrays(
            &teddy.tbl.lo2a,
            &teddy.tbl.hi2a,
            &teddy.tbl.lo2b,
            &teddy.tbl.hi2b,
        );
        while at <= limit {
            let first = col0
                .probe(U8x16::load(s0, at))
                .intersect(col1.probe(U8x16::load(s1, at)))
                .intersect(col2.probe(U8x16::load(s2, at)))
                .combined();
            let second = col0
                .probe(U8x16::load(s0, at.wrapping_add(16)))
                .intersect(col1.probe(U8x16::load(s1, at.wrapping_add(16))))
                .intersect(col2.probe(U8x16::load(s2, at.wrapping_add(16))))
                .combined();
            if has_nonzero16(first | second) {
                let mask = pack_mask16x2(first, second);
                let step = sink.drain(teddy, data, literals, at, mask, &mut min_start, out);
                if step.is_some() {
                    return step;
                }
                at = advance_past(at, 32, min_start);
            } else {
                at = at.wrapping_add(32);
            }
        }
    }
    finish_tail(sink, teddy, data, at, min_start, out)
}

/// Whether `inline_c2` sets with `<= 12` exact literals may widen into merged 3-column banks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MergePolicy {
    /// Merge `inline_c2` banks when eligible (macOS `u8x16` path).
    AllowInlineMerge,
    /// Keep `inline_c2` dual-bank (non-macOS `u8x32` and `TestTier.Pure` paths).
    KeepInlineDual,
}

/// Width-independent scanner strategy chosen for one `(Teddy, starts, MergePolicy)` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScanPlan {
    Slim2,
    Fat2,
    Fat3Merged,
    Fat3Inline,
    Tail,
}

#[inline(always)]
pub(crate) fn select_scan_plan(teddy: &Teddy, starts: usize, policy: MergePolicy) -> ScanPlan {
    if !teddy.tbl.two_byte {
        return ScanPlan::Tail;
    }
    if !teddy.fat {
        return if !teddy.tbl.inline_c2 && starts >= 64 {
            ScanPlan::Slim2
        } else {
            ScanPlan::Tail
        };
    }
    if starts < 32 {
        return ScanPlan::Tail;
    }
    let can_merge = teddy.count <= 12 && teddy.tbl.has_c2 && !teddy.fold;
    if teddy.tbl.inline_c2 {
        // OR-merged banks only widen inline-c2 candidates (a superset), and every candidate is
        // verified against `first_idx`.
        return if matches!(policy, MergePolicy::AllowInlineMerge) && can_merge {
            ScanPlan::Fat3Merged
        } else {
            ScanPlan::Fat3Inline
        };
    }
    if can_merge {
        ScanPlan::Fat3Merged
    } else {
        ScanPlan::Fat2
    }
}

/// Dispatches `plan` onto the 128-bit `u8x16` `FatTeddy` scanners (narrow `.Slim2` still calls the
/// `u8x32` `scan_slim2`). Host-aware entry points select one `FatTeddy` vector width via
/// `std.os.target() is .MacOs` (`u8x16` on macOS, `u8x32` on non-macOS, including Linux ARM64),
/// while `teddy_find_all_spans_into_pure` deliberately mixes `u8x16` (`Fat2`, `Fat3Merged`) and
/// `u8x32` (`Slim2`, `Fat3Inline`).
#[inline(always)]
pub(crate) fn run_narrow_plan<S: CandidateSink>(
    plan: ScanPlan,
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    match plan {
        ScanPlan::Slim2 => scan_slim2(sink, teddy, data, out),
        ScanPlan::Fat2 => scan_fat2_u16(sink, teddy, data, out),
        ScanPlan::Fat3Merged => scan_fat3_merged_u16(sink, teddy, data, out),
        ScanPlan::Fat3Inline => scan_fat3_inline_u16(sink, teddy, data, out),
        ScanPlan::Tail => sink.tail(teddy, data, 0, out),
    }
}

/// Dispatches `plan` onto the 256-bit `u8x32` fat scanners.
#[inline(always)]
pub(crate) fn run_wide_plan<S: CandidateSink>(
    plan: ScanPlan,
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    match plan {
        ScanPlan::Slim2 => scan_slim2(sink, teddy, data, out),
        ScanPlan::Fat2 => scan_fat2_u32(sink, teddy, data, out),
        ScanPlan::Fat3Merged => scan_fat3_merged_u32(sink, teddy, data, out),
        ScanPlan::Fat3Inline => scan_fat3_inline_u32(sink, teddy, data, out),
        ScanPlan::Tail => sink.tail(teddy, data, 0, out),
    }
}

#[inline(always)]
pub(crate) fn run_narrow_scan<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    starts: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    run_narrow_plan(
        select_scan_plan(teddy, starts, MergePolicy::AllowInlineMerge),
        sink,
        teddy,
        data,
        out,
    )
}

#[inline(always)]
pub(crate) fn run_wide_scan<S: CandidateSink>(
    sink: &S,
    teddy: &Teddy,
    data: &[u8],
    starts: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    run_wide_plan(
        select_scan_plan(teddy, starts, MergePolicy::KeepInlineDual),
        sink,
        teddy,
        data,
        out,
    )
}

/// Appends every non-overlapping match span of `t` in `data` into `out` without reloading SIMD
/// lookup tables on every match.
pub(crate) fn teddy_find_all_spans_into(
    t: &Teddy,
    data: &[u8],
    longest: bool,
    out: &mut Vec<Span>,
) {
    if data.len() < t.min_len {
        return;
    }
    let kind = if longest {
        MatchKind::LeftmostLongest
    } else {
        MatchKind::LeftmostFirst
    };
    let starts = data.len() - t.min_len + 1;
    // Branch directly on `std.os.target()` so `prune_target_blocks` drops the unused `FatTeddy`
    // width (macOS selects `u8x16`; non-macOS selects `u8x32`).
    let _ = if cfg!(target_os = "macos") {
        run_narrow_scan(&BatchInlineSink { kind }, t, data, starts, out)
    } else {
        run_wide_scan(&BatchColdSink { kind }, t, data, starts, out)
    };
}

/// Target-independent single-pass `Teddy` `find_all` preserving `TestTier.Pure` in callers.
pub(crate) fn teddy_find_all_spans_into_pure(
    t: &Teddy,
    data: &[u8],
    longest: bool,
    out: &mut Vec<Span>,
) {
    if data.len() < t.min_len {
        return;
    }
    let kind = if longest {
        MatchKind::LeftmostLongest
    } else {
        MatchKind::LeftmostFirst
    };
    let plan = select_scan_plan(t, data.len() - t.min_len + 1, MergePolicy::KeepInlineDual);
    let _ = match plan {
        // Call the two u8x16 scanners directly so unused narrow arms are not emitted on non-macOS.
        ScanPlan::Fat2 => scan_fat2_u16(&BatchInlineSink { kind }, t, data, out),
        ScanPlan::Fat3Merged => scan_fat3_merged_u16(&BatchInlineSink { kind }, t, data, out),
        ScanPlan::Slim2 | ScanPlan::Fat3Inline | ScanPlan::Tail => {
            run_wide_plan(plan, &BatchColdSink { kind }, t, data, out)
        }
    };
}
