//! `pkg/regex/teddy/prefilter.blood`.
use crate::*;

impl CandidateSink for Matcher {
#[inline(always)]
fn drain(&self, teddy: &Teddy, data: &[u8], literals: LiteralTable<'_>, base: u64, mask: u64, min_start: &mut u64, out: &mut Vec<Span>) -> Option<u64> {
drain_prefilter_cold(self, teddy, data, literals, base, mask, min_start, out)
}
#[inline(always)]
fn tail(&self, teddy: &Teddy, data: &[u8], from: u64, out: &mut Vec<Span>) -> Option<u64> {
scan_prefilter_tail(self, teddy, data, from, out)
}
#[inline(always)]
fn should_escalate(&self, false_positives: u64, next_at: u64, remaining: u64) -> bool {
false_positives >= 16 && false_positives.wrapping_mul(1_024) >= next_at && remaining >= 64
}
}

/// Fast-rejects an ASCII candidate preceded by a word byte when the word-start DFA row is dead.
#[inline(always)]
pub(crate) fn is_dead_word_start(matcher: &Matcher, data: &[u8], candidate: u64, lead: u64) -> bool {
matcher.word_start == 2 && candidate > 0 && lead < 128 && matcher.fwd.direct.len() >= 1_024 && matcher.fwd.direct[512u64.wrapping_add(lead) as usize] == DDEAD_ENTRY && match_prev_word_bytes(matcher, data, candidate)
}

/// Cold candidate drain for fused Teddy-prefilter `find_all`: confirms at least one literal in
/// `teddy` matches at each candidate, then verifies the full pattern via `teddy_pf_verify_fwd`.
/// Returns `.None` when all candidates were processed, or `.Some(candidate)` to bail out to the
/// general DFA loop.
#[cold]
pub(crate) fn drain_prefilter_cold(matcher: &Matcher, teddy: &Teddy, data: &[u8], literals: LiteralTable<'_>, base: u64, mask_in: u64, min_start: &mut u64, out: &mut Vec<Span>) -> Option<u64> {
assert_eq!(literals.offsets.len() as u64, literals.lengths.len() as u64);
let mut mask = mask_in;
let mut next_min = *min_start;
while mask != 0 {
let candidate = base.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if candidate < next_min || candidate >= data.len() as u64 {
continue;
}
let lead = data[candidate as usize] as u64;
let first = teddy.first_off[lead as usize] as u64;
let last = teddy.first_off[lead.wrapping_add(1) as usize] as u64;
if first >= last || is_dead_word_start(matcher, data, candidate, lead) {
continue;
}
if match_literal_len(teddy, data, candidate, literals, first, last, MatchKind::LeftmostFirst) == 0 {
continue;
}
match teddy_pf_verify_fwd(matcher, data, candidate) {
FwdStep::Overflow | FwdStep::Bail(_) => {
*min_start = next_min;
return Some(candidate);
},
FwdStep::Match(hi) => {
out.push(Span { lo: candidate, hi });
next_min = hi;
},
FwdStep::NoMatch => {},
}
}
*min_start = next_min;
None
}

#[cold]
pub(crate) fn scan_prefilter_tail(matcher: &Matcher, teddy: &Teddy, data: &[u8], from: u64, out: &mut Vec<Span>) -> Option<u64> {
let mut at = from;
while at < data.len() as u64 {
let Some(found) = teddy_scan(teddy, data, at, false) else {
break;
};
match teddy_pf_verify_fwd(matcher, data, found.lo) {
FwdStep::Overflow | FwdStep::Bail(_) => return Some(found.lo),
FwdStep::Match(hi) => {
out.push(Span { lo: found.lo, hi });
at = hi;
},
FwdStep::NoMatch => {
let width = match_utf8(data, found.lo);
at = found.lo.wrapping_add((if width == 0 {
1
} else {
width
}));
},
}
}
None
}

/// Fused single-pass `find_all` for an unanchored flat-DFA `Matcher` backed by a non-full `Teddy`
/// prefilter (such as `\b(a|b|c)\b` or `(foo|bar)[0-9]+`). Hoists SIMD lookup tables across the
/// whole buffer and verifies each matching candidate directly through `m.fwd` without re-entering
/// `search_at`. Returns `data.len() + 1` on completion, or a candidate offset to resume in the
/// general DFA loop.
pub(crate) fn teddy_find_all_pf_into(m: &Matcher, t: &Teddy, data: &[u8], out: &mut Vec<Span>) -> u64 {
if (data.len() as u64) < t.min_len {
return data.len() as u64 + 1;
}
if m.fwd.accepts.len() < 2 || m.fwd.accepts[1] != 0 {
return 0;
}
if m.word_start != 1 && (m.word_start != 2 || m.fwd.accepts.len() < 3 || m.fwd.accepts[2] != 0) {
return 0;
}
let starts = data.len() as u64 - t.min_len + 1;
// Branch directly on `std.os.target()` so `prune_target_blocks` drops the unused `FatTeddy`
// width (macOS selects `u8x16`; non-macOS selects `u8x32`).
let bail = if cfg!(target_os = "macos") {
run_narrow_scan(m, t, data, starts, out)
} else {
run_wide_scan(m, t, data, starts, out)
};
match bail {
Some(offset) => offset,
None => data.len() as u64 + 1,
}
}
