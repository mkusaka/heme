//! Kernel: teddy_find_all_pf_into fuses SIMD Teddy candidate scanning with forward DFA checks.
//! Reference: pkg/regex/regex_teddy_tests.blood#ref_teddy_prefilter_find_all
//! Test: pkg/regex/regex_teddy_tests.blood#teddy prefilter scanners match scalar reference
//! Fused `Matcher` prefilter `find_all` verification for `pkg/regex/teddy.blood`.
//!
//! Implements the private `CandidateSink` trait directly for `Matcher` (borrowed in place, zero
//! clone, since Blood structs cannot hold borrowed references to owned structs) so every batch and
//! fused-prefilter SIMD scan loop is shared with `batch.blood` (single-match SIMD loops remain in
//! `teddy/scan.blood`).
use crate::*;

impl CandidateSink for Matcher {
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
        drain_prefilter_cold(self, teddy, data, literals, base, mask, min_start, out)
    }
    #[inline(always)]
    fn tail(&self, teddy: &Teddy, data: &[u8], from: usize, out: &mut Vec<Span>) -> Option<usize> {
        scan_prefilter_tail(self, teddy, data, from, out)
    }
    #[inline(always)]
    fn should_escalate(&self, false_positives: usize, next_at: usize, remaining: usize) -> bool {
        false_positives >= 16 && false_positives * 1_024 >= next_at && remaining >= 64
    }
}

/// Fast-rejects an ASCII candidate preceded by a word byte when the word-start DFA row is dead.
#[inline(always)]
pub(crate) fn is_dead_word_start(
    matcher: &Matcher,
    data: &[u8],
    candidate: usize,
    lead: usize,
) -> bool {
    matcher.word_start == 2
        && candidate > 0
        && lead < 128
        && matcher.fwd.direct.len() >= 1_024
        && matcher.fwd.direct[lead.wrapping_add(512)] == DDEAD_ENTRY
        && match_prev_word_bytes(matcher, data, candidate)
}

/// Cold candidate drain for fused Teddy-prefilter `find_all`: confirms at least one literal in
/// `teddy` matches at each candidate, then verifies the full pattern via `teddy_pf_verify_fwd`.
/// Returns `.None` when all candidates were processed, or `.Some(candidate)` to bail out to the
/// general DFA loop.
#[cold]
pub(crate) fn drain_prefilter_cold(
    matcher: &Matcher,
    teddy: &Teddy,
    data: &[u8],
    literals: LiteralTable<'_>,
    base: usize,
    mask_in: usize,
    min_start: &mut usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    assert_eq!(literals.offsets.len(), literals.lengths.len());
    let mut mask = mask_in;
    let mut next_min = *min_start;
    while mask != 0 {
        let candidate = base.wrapping_add(mask.trailing_zeros() as usize);
        mask = mask & mask.wrapping_sub(1);
        if candidate < next_min || candidate >= data.len() {
            continue;
        }
        let lead = data[candidate] as usize;
        let first = teddy.first_off[lead] as usize;
        let last = teddy.first_off[lead.wrapping_add(1)] as usize;
        if first >= last || is_dead_word_start(matcher, data, candidate, lead) {
            continue;
        }
        if match_literal_len(
            teddy,
            data,
            candidate,
            literals,
            first,
            last,
            MatchKind::LeftmostFirst,
        ) == 0
        {
            continue;
        }
        match teddy_pf_verify_fwd(matcher, data, candidate) {
            FwdStep::Overflow => {
                *min_start = next_min;
                return Some(candidate);
            }
            FwdStep::Match(hi) => {
                out.push(Span { lo: candidate, hi });
                next_min = hi;
            }
            FwdStep::NoMatch => {}
        }
    }
    *min_start = next_min;
    None
}

#[cold]
pub(crate) fn scan_prefilter_tail(
    matcher: &Matcher,
    teddy: &Teddy,
    data: &[u8],
    from: usize,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let mut at = from;
    while at < data.len() {
        let Some(found) = teddy_scan(teddy, data, at, false) else {
            break;
        };
        match teddy_pf_verify_fwd(matcher, data, found.lo) {
            FwdStep::Overflow => {
                return Some(found.lo);
            }
            FwdStep::Match(hi) => {
                out.push(Span { lo: found.lo, hi });
                at = hi;
            }
            FwdStep::NoMatch => {
                let width = match_utf8(data, found.lo);
                at = found.lo.wrapping_add(if width == 0 { 1 } else { width });
            }
        }
    }
    None
}

/// Fused single-pass `find_all` for an unanchored flat-DFA `Matcher` backed by a non-full `Teddy`
/// prefilter (such as `\b(a|b|c)\b` or `(foo|bar)[0-9]+`). Hoists SIMD lookup tables across the
/// whole buffer and verifies each matching candidate directly through `m.fwd` without re-entering
/// `search_at`. Returns `data.len() + 1` on completion, or a candidate offset to resume in the
/// general DFA loop.
pub(crate) fn teddy_find_all_pf_into(
    m: &Matcher,
    t: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> usize {
    if data.len() < t.min_len {
        return data.len() + 1;
    }
    if m.fwd.accepts.len() < 2 || m.fwd.accepts[1] != 0 {
        return 0;
    }
    if m.word_start != 1 && (m.word_start != 2 || m.fwd.accepts.len() < 3 || m.fwd.accepts[2] != 0)
    {
        return 0;
    }
    let starts = data.len() - t.min_len + 1;
    // Branch directly on `std.os.target()` so `prune_target_blocks` drops the unused `FatTeddy`
    // width (macOS selects `u8x16`; non-macOS selects `u8x32`).
    let bail = if cfg!(target_os = "macos") {
        run_narrow_scan(m, t, data, starts, out)
    } else {
        run_wide_scan(m, t, data, starts, out)
    };
    match bail {
        Some(offset) => offset,
        None => data.len() + 1,
    }
}
