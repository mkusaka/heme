//! `pkg/deflate/deflate/inflate/tables.blood`.
use super::*;

/// Zero-padded EOF refill kept out of line so every inline refill site stays compact.
#[cold]
pub(crate) fn refill_tail(input: &[u8], bits: &mut Bits) {
    if bits.count >= 56 {
        return;
    }
    let rem = (input.len() as u64).wrapping_sub(bits.at);
    let want = 63u64.wrapping_sub(bits.count) >> 3;
    let take = if rem < want { rem } else { want };
    if take == 0 {
        return;
    }
    let mut pad = [0u8; 8];
    for i in 0..take {
        pad[i as usize] = input[bits.at.wrapping_add(i) as usize];
    }
    bits.buffer |= load_u64_le(&pad, 0) << (bits.count & 63);
    bits.at = bits.at.wrapping_add(take);
    bits.count = bits.count.wrapping_add(take << 3);
}

/// The low `count` bits are live. A word load can also see part of the next
/// byte; advance only by whole bytes so the next refill ORs the same bits.
/// At EOF the unused high bits are zero, never credited as input.
#[inline]
pub(crate) fn refill(input: &[u8], bits: &mut Bits) {
    if (input.len() as u64).wrapping_sub(bits.at) >= 8 {
        bits.buffer |= load_u64_le(input, bits.at) << (bits.count & 63);
        bits.at = bits.at.wrapping_add((63 ^ (bits.count & 63)) >> 3);
        bits.count |= 56;
    } else {
        refill_tail(input, bits);
    }
}

#[inline]
pub(crate) fn read_bits(input: &[u8], bits: &mut Bits, count: u64) -> Result<u64, Error> {
    if bits.count < count {
        refill(input, bits);
        if bits.count < count {
            return Err(Error::Truncated);
        }
    }
    let value = bits.buffer & 1u64.wrapping_shl(count as u32).wrapping_sub(1);
    bits.buffer = bits.buffer.wrapping_shr(count as u32);
    bits.count = bits.count.wrapping_sub(count);
    Ok(value)
}

/// Discard padding, not whole bytes prefetched from the next block or member.
pub(crate) fn byte_position(bits: Bits) -> u64 {
    bits.at - (bits.count >> 3)
}

// Maximum root table width for whole-stream decoding (4096 main, 1024 back entries).
pub(crate) const MAX_MOST: u64 = 12;

pub(crate) const MAX_MAIN_SIZE: u64 = 1u64 << MAX_MOST;

pub(crate) const MAX_BACK_SIZE: u64 = 1u64 << (MAX_MOST - 2);

pub(crate) const MAX_COMBINED_SIZE: u64 = MAX_MAIN_SIZE + MAX_BACK_SIZE;

// Sentinel value in `totals` indicating EOB, reserved symbol, unassigned slot, or code wider than root.
pub(crate) const NUMBER_TAG: u64 = 128;

// Return codes from `decode_span_soa` signaling lazy tail population of `lit_code` or `dist_code`.
pub(crate) const NEED_LIT_TAIL: u64 = 1_000;

pub(crate) const NEED_DIST_TAIL: u64 = 1_001;

// Dummy back-copy distance for literal steps. With `before = 63`, `(word >> 63) & low`
// adds 0 or 1, giving a distance of 64 or 65; since every literal step has `count >= 1`
// and the fast loop requires `used >= STEP_AWAY`, `pos + count - dist >= 0` always holds,
// and the 32-byte load stays one full cache line behind the preceding step's store.
pub(crate) const STEP_AWAY: u64 = 64;

// Wider dummy back-copy distance for 12-bit tables to stay clear of the store queue on long streams.
pub(crate) const STEP_AWAY_12: u64 = 128;

pub(crate) const FAST_IN_SLACK: u64 = 8;

pub(crate) const FAST_OUT_SLACK: u64 = 328;

pub(crate) const COPY_SLACK: u64 = 64;

// Minimum output offset for steady-state decoding without per-match distance-vs-pos checks.
// Since Step.base and Step.low are u16, base + (word & low) <= 131_070 < 131_072.
pub(crate) const FAST_STEADY_POS: u64 = 131_072;

// Incremental Adler-32 stride for zlib streams so checksummed bytes stay L2-resident on large outputs.
pub(crate) const ADLER_SLICE: u64 = 65_536;

// 8-byte step entry paired with a 1-byte `totals` lane:
// - `totals[i] < 128`:  in `main`, unified 1-literal (`count = 1, run = 0`), 2-literal
//   (`count = 2, run = 0`), or fused non-overlapping short match (`count = 0, run = 3..=32`).
//   In `back` / code-length tables, `totals[i] = width + extra` and `count = symbol`.
// - `totals[i] == 128`: sentinel (EOB, reserved/unassigned, or code longer than table width).
// - `totals[i] > 128`:  in `main`, split match (`totals[i] - 128 = len_bits + len_extra`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub(crate) low: u16,
    pub(crate) base: u16,
    pub(crate) before: u8,
    pub(crate) count: u8,
    pub(crate) run: u8,
    pub(crate) pad: u8,
}

#[inline]
pub(crate) const fn make_step(low: u64, base: u64, before: u64, count: u64, run: u64) -> Step {
    Step {
        low: low as u16,
        base: base as u16,
        before: before as u8,
        count: count as u8,
        run: run as u8,
        pad: 0,
    }
}

pub(crate) fn deflate_grow_u8(b: &mut Vec<u8>, used: u64, new_cap: u64) {
    rt::grow_u8(b, used, new_cap)
}

#[derive(Clone, Copy, Debug)]
pub enum Alphabet {
    CodeLengths,
    Literals,
    Distances,
}

/// True when a non-oversubscribed 15-bit Kraft sum `acc_used` is valid for `alphabet`: complete,
/// a lone 1-bit code for literals/distances, or empty for distances.
#[inline]
pub(crate) fn kraft_is_valid(acc_used: u32, count1: u32, alphabet: Alphabet) -> bool {
    acc_used == 32_768
        || (!matches!(alphabet, Alphabet::CodeLengths) && acc_used == 16_384 && count1 == 1)
        || (matches!(alphabet, Alphabet::Distances) && acc_used == 0)
}

/// Count non-zero code lengths (`0..=15`) and validate canonical 15-bit Kraft balance for
/// `alphabet`. Shared by streaming gzip decoding in `gzip`; fails with
/// `Error.Malformed` when `lengths` exceeds 288 symbols, contains a length above 15,
/// oversubscribes the 15-bit space, or violates `alphabet`'s completeness rule.
#[inline]
pub fn kraft_counts(lengths: &[u8], alphabet: Alphabet) -> Result<([u16; 16], u32, u64), Error> {
    if lengths.len() > 288 {
        return Err(Error::Malformed);
    }
    let mut counts: [u16; 16] = [0u16; 16];
    for &len in lengths.iter() {
        if len > 15 {
            return Err(Error::Malformed);
        }
        counts[len as u64 as usize] += 1;
    }
    counts[0] = 0;
    let mut used: u32 = 0;
    let mut max_len: u64 = 0;
    let mut acc_used: u32 = 0;
    for i in 1..16u64 {
        let c: u32 = counts[i as usize] as u32;
        if c != 0 {
            used += c;
            max_len = i;
            acc_used += c << (15 - i) as u32;
            if acc_used > 32_768 {
                return Err(Error::Malformed);
            }
        }
    }
    if !kraft_is_valid(acc_used, counts[1] as u32, alphabet) {
        return Err(Error::Malformed);
    }
    Ok((counts, used, max_len))
}

/// Canonical Huffman description with cumulative 15-bit code-space thresholds and pre-reversed
/// codewords, used both for doubling table fill and for the out-of-line slow fallback `code_find`.
#[derive(Clone, Debug)]
pub(crate) struct Code {
    pub(crate) used: [u32; 16],
    pub(crate) first: [u16; 17],
    pub(crate) sorted: [u16; 1024],
    pub(crate) words: [u16; 288],
    pub(crate) max_len: u8,
}

pub(crate) const fn code_empty() -> Code {
    Code {
        used: [0u32; 16],
        first: [0u16; 17],
        sorted: [0u16; 1024],
        words: [0u16; 288],
        max_len: 0,
    }
}

#[inline]
pub(crate) fn code_is_lone(code: &Code) -> bool {
    code.used[15] == 16_384 && code.used[1] == 16_384
}

#[inline]
pub(crate) fn code_is_empty(code: &Code) -> bool {
    code.used[15] == 0
}

/// Populate `code` from `lengths` (at most 288 symbols, each `0..=15`). Returns `false` if any
/// length exceeds 15 or the Kraft sum oversubscribes the 15-bit code space.
pub(crate) const fn code_set(lengths: &[u8], code: &mut Code) -> bool {
    let n = lengths.len() as u64;
    if n > 288 {
        return false;
    }
    let mut counts = [0u32; 16];
    let mut max_len: u64 = 0;
    let mut s_next__: u64 = 0;
    while s_next__ < n {
        let s = s_next__;
        s_next__ += 1;

        let w = lengths[s as usize] as u64;
        if w > 15 {
            return false;
        }
        if w != 0 {
            counts[w as usize] = counts[w as usize].wrapping_add(1);
            if w > max_len {
                max_len = w;
            }
        }
    }
    code.used[0] = 0;
    code.first[0] = 0;
    code.first[1] = 0;
    let mut offsets = [0u32; 16];
    let mut acc_used: u32 = 0;
    let mut acc_sym: u32 = 0;
    let mut len_next__: u64 = 1;
    while len_next__ < 16u64 {
        let len = len_next__;
        len_next__ += 1;

        let c = counts[len as usize];
        acc_used = acc_used.wrapping_add(c.wrapping_shl(15u64.wrapping_sub(len) as u32));
        if acc_used > 32_768 {
            return false;
        }
        code.used[len as usize] = acc_used;
        offsets[len as usize] = acc_sym;
        acc_sym = acc_sym.wrapping_add(c);
        code.first[len.wrapping_add(1) as usize] = acc_sym as u16;
    }
    let mut s_next__: u64 = 0;
    while s_next__ < n {
        let s = s_next__;
        s_next__ += 1;

        let w = lengths[s as usize] as u64 & 15;
        if w != 0 {
            let idx = offsets[w as usize] as u64;
            if idx < 288 {
                code.sorted[idx as usize] = s as u16;
                offsets[w as usize] = idx.wrapping_add(1) as u32;
            }
        }
    }
    let ml_cap = if max_len > 15 { 15u64 } else { max_len };
    let mut len_next__: u64 = 1;
    while len_next__ < ml_cap.wrapping_add(1) {
        let len = len_next__;
        len_next__ += 1;

        let lo = code.first[len as usize] as u64;
        let hi = code.first[len.wrapping_add(1) as usize] as u64;
        if lo < hi && hi <= 288 {
            let mut fwd: u32 = code.used[(len.wrapping_sub(1) & 15) as usize]
                .wrapping_shr(15u64.wrapping_sub(len) as u32);
            let mut k_next__: u64 = lo;
            while k_next__ < hi {
                let k = k_next__;
                k_next__ += 1;

                code.words[k as usize] = reverse_bits(fwd, len) as u16;
                fwd = fwd.wrapping_add(1);
            }
        }
    }
    code.max_len = max_len as u8;
    true
}

/// Out-of-line canonical decode for codes wider than the root table, EOB, and unassigned slots.
/// Returns `len | (symbol << 8)` on a hit, or `0` if the low 15 bits fall outside the assigned space.
#[cold]
pub(crate) fn code_find(code: &Code, word: u64) -> u64 {
    let c: u32 = reverse_bits(word as u32, 15);
    if c >= code.used[15] {
        return 0;
    }
    let mut len: u64 = 15;
    while len > 1 && c < code.used[len.wrapping_sub(1) as usize] {
        len = len.wrapping_sub(1);
    }
    let rank: u64 = c
        .wrapping_sub(code.used[len.wrapping_sub(1) as usize])
        .wrapping_shr(15u64.wrapping_sub(len) as u32) as u64;
    let sym: u64 =
        code.sorted[(code.first[len as usize] as u64).wrapping_add(rank) as usize] as u64;
    len | (sym << 8)
}

/// Validate canonical Kraft balance and populate `code.used`, `code.first`, `code.sorted`, and
/// `code.words` only for lengths `1..=min(max_len, root_bits)`. Callers populate lengths strictly
/// above `root_bits` lazily via `code_fill_tail` only if a slow fallback lookup actually needs one.
/// Returns `0` if malformed (oversubscribed, incomplete, or disallowed empty), `1` if complete
/// (all symbols have length `<= root_bits`), or `2` if valid with tail symbols `> root_bits`.
pub(crate) fn code_set_root(
    lengths: &[u8],
    root_bits: u64,
    allow_empty: bool,
    code: &mut Code,
) -> u8 {
    let n = lengths.len() as u64;
    if n > 288 || root_bits > 15 {
        return 0;
    }
    let mut counts = [0u32; 16];
    if n < 8 {
        for s in 0..n {
            counts[(lengths[s as usize] as u64 & 15) as usize] =
                counts[(lengths[s as usize] as u64 & 15) as usize].wrapping_add(1);
        }
    } else {
        let mut s: u64 = 0;
        let n8 = n.wrapping_sub(8);
        while s <= n8 {
            let w64 = load_u64_le(lengths, s);
            if w64 != 0 {
                counts[(w64 & 15) as usize] = counts[(w64 & 15) as usize].wrapping_add(1);
                counts[((w64 >> 8u64) & 15) as usize] =
                    counts[((w64 >> 8u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 16u64) & 15) as usize] =
                    counts[((w64 >> 16u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 24u64) & 15) as usize] =
                    counts[((w64 >> 24u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 32u64) & 15) as usize] =
                    counts[((w64 >> 32u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 40u64) & 15) as usize] =
                    counts[((w64 >> 40u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 48u64) & 15) as usize] =
                    counts[((w64 >> 48u64) & 15) as usize].wrapping_add(1);
                counts[((w64 >> 56u64) & 15) as usize] =
                    counts[((w64 >> 56u64) & 15) as usize].wrapping_add(1);
            }
            s = s.wrapping_add(8);
        }
        while s < n {
            counts[(lengths[s as usize] as u64 & 15) as usize] =
                counts[(lengths[s as usize] as u64 & 15) as usize].wrapping_add(1);
            s = s.wrapping_add(1);
        }
    }
    code.used[0] = 0;
    code.first[0] = 0;
    code.first[1] = 0;
    // Route unused (w == 0) and tail (w > root_bits) symbols into the scratch half [512..800)
    // upfront so the scatter loop stays branchless without a masked backfill loop.
    let mut offsets = [512u32; 16];
    let mut acc_used: u32 = 0;
    let mut acc_sym: u32 = 0;
    let mut max_len: u64 = 0;
    for len in 1..16u64 {
        let c = counts[len as usize];
        if c != 0 {
            max_len = len;
        }
        acc_used = acc_used.wrapping_add(c.wrapping_shl(15u64.wrapping_sub(len) as u32));
        if acc_used > 32_768 {
            return 0;
        }
        code.used[len as usize] = acc_used;
        if len <= root_bits {
            offsets[len as usize] = acc_sym;
        }
        acc_sym = acc_sym.wrapping_add(c);
        code.first[len.wrapping_add(1) as usize] = acc_sym as u16;
    }
    if !kraft_is_valid(
        acc_used,
        counts[1],
        if allow_empty {
            Alphabet::Distances
        } else {
            Alphabet::Literals
        },
    ) {
        return 0;
    }
    code.max_len = max_len as u8;
    let cap = if max_len < root_bits {
        max_len
    } else {
        root_bits
    };
    if cap > 0 {
        let mut sym: u64 = 0;
        if n > 32 {
            let n8 = n.wrapping_sub(8);
            while sym <= n8 {
                let w64 = load_u64_le(lengths, sym);
                if w64 != 0 {
                    let w0 = w64 & 15;
                    let i0 = offsets[w0 as usize] as u64 & 1023;
                    code.sorted[i0 as usize] = sym as u16;
                    offsets[w0 as usize] = i0.wrapping_add(1) as u32;
                    let w1 = (w64 >> 8u64) & 15;
                    let i1 = offsets[w1 as usize] as u64 & 1023;
                    code.sorted[i1 as usize] = sym.wrapping_add(1) as u16;
                    offsets[w1 as usize] = i1.wrapping_add(1) as u32;
                    let w2 = (w64 >> 16u64) & 15;
                    let i2 = offsets[w2 as usize] as u64 & 1023;
                    code.sorted[i2 as usize] = sym.wrapping_add(2) as u16;
                    offsets[w2 as usize] = i2.wrapping_add(1) as u32;
                    let w3 = (w64 >> 24u64) & 15;
                    let i3 = offsets[w3 as usize] as u64 & 1023;
                    code.sorted[i3 as usize] = sym.wrapping_add(3) as u16;
                    offsets[w3 as usize] = i3.wrapping_add(1) as u32;
                    let w4 = (w64 >> 32u64) & 15;
                    let i4 = offsets[w4 as usize] as u64 & 1023;
                    code.sorted[i4 as usize] = sym.wrapping_add(4) as u16;
                    offsets[w4 as usize] = i4.wrapping_add(1) as u32;
                    let w5 = (w64 >> 40u64) & 15;
                    let i5 = offsets[w5 as usize] as u64 & 1023;
                    code.sorted[i5 as usize] = sym.wrapping_add(5) as u16;
                    offsets[w5 as usize] = i5.wrapping_add(1) as u32;
                    let w6 = (w64 >> 48u64) & 15;
                    let i6 = offsets[w6 as usize] as u64 & 1023;
                    code.sorted[i6 as usize] = sym.wrapping_add(6) as u16;
                    offsets[w6 as usize] = i6.wrapping_add(1) as u32;
                    let w7 = (w64 >> 56u64) & 15;
                    let i7 = offsets[w7 as usize] as u64 & 1023;
                    code.sorted[i7 as usize] = sym.wrapping_add(7) as u16;
                    offsets[w7 as usize] = i7.wrapping_add(1) as u32;
                }
                sym = sym.wrapping_add(8);
            }
        }
        while sym < n {
            let w = lengths[sym as usize] as u64 & 15;
            let idx = offsets[w as usize] as u64 & 1023;
            code.sorted[idx as usize] = sym as u16;
            offsets[w as usize] = idx.wrapping_add(1) as u32;
            sym = sym.wrapping_add(1);
        }
        for len in 1..cap.wrapping_add(1) {
            let lo = code.first[len as usize] as u64;
            let hi = code.first[len.wrapping_add(1) as usize] as u64;
            if lo < hi && hi <= 288 {
                let mut fwd: u32 = code.used[(len.wrapping_sub(1) & 15) as usize]
                    .wrapping_shr(15u64.wrapping_sub(len) as u32);
                if len <= 8 {
                    let sh = 8u64.wrapping_sub(len) as u32;
                    for k in lo..hi {
                        code.words[k as usize] =
                            (REV8[(fwd & 255) as u64 as usize] as u32).wrapping_shr(sh) as u16;
                        fwd = fwd.wrapping_add(1);
                    }
                } else {
                    for k in lo..hi {
                        code.words[k as usize] = reverse_bits(fwd, len) as u16;
                        fwd = fwd.wrapping_add(1);
                    }
                }
            }
        }
    }
    if max_len <= root_bits { 1 } else { 2 }
}

/// Populates `code.sorted` only (not `code.words`, which `code_find` never reads) for symbols
/// with length strictly greater than `root_bits`.
#[cold]
pub(crate) fn code_fill_tail(lengths: &[u8], root_bits: u64, code: &mut Code) {
    let n = lengths.len() as u64;
    let ml = code.max_len as u64;
    if n > 288 || ml <= root_bits || ml > 15 {
        return;
    }
    let mut offsets = [0u32; 16];
    for len in root_bits.wrapping_add(1)..ml.wrapping_add(1) {
        offsets[len as usize] = code.first[len as usize] as u32;
    }
    for s in 0..n {
        let w = lengths[s as usize] as u64 & 15;
        if w > root_bits && w <= ml {
            let idx = offsets[w as usize] as u64;
            if idx < 288 {
                code.sorted[idx as usize] = s as u16;
                offsets[w as usize] = idx.wrapping_add(1) as u32;
            }
        }
    }
}

/// Fill a single-alphabet `(totals, steps)` table of width `bits` (`0..=10`) by doubling copy.
/// Only `totals[0]` is initialized to `NUMBER_TAG`; unassigned and reserved (`>= max_sym`) slots
/// inherit `NUMBER_TAG` through inline doubling without clearing the whole array.
pub(crate) fn fill_number_table(
    code: &Code,
    bits: u64,
    max_sym: u64,
    bases: &[u16],
    extras: &[u8],
    totals: &mut [u8],
    steps: &mut [Step],
) {
    if bits > 10 || (bases.len() as u64) < max_sym || (extras.len() as u64) < max_sym {
        return;
    }
    let tmask: u64 = (1u64 << bits) - 1;
    if tmask >= 4096
        || totals.len() as u64 > (1u64 << 60)
        || steps.len() as u64 > (1u64 << 60)
        || (totals.len() as u64) <= tmask
        || (steps.len() as u64) <= tmask
    {
        return;
    }
    totals[0] = NUMBER_TAG as u8;
    let mut size: u64 = 1;
    let ml = code.max_len as u64;
    for len in 1..(bits + 1) {
        // Keep the doubling ladder inline so `prove` preserves slice lengths and avoids a call.
        if size == 0
            || size > 2_048
            || (totals.len() as u64) < size * 2
            || (steps.len() as u64) < size * 2
        {
            return;
        }
        if size == 1 {
            totals[1] = totals[0];
            steps[1] = steps[0];
        } else if size == 2 {
            store_u16_le(totals, 2, load_u16_le(totals, 0));
            steps[2] = steps[0];
            steps[3] = steps[1];
        } else if size == 4 {
            store_u32_le(totals, 4, load_u32_le(totals, 0));
            steps[4] = steps[0];
            steps[5] = steps[1];
            steps[6] = steps[2];
            steps[7] = steps[3];
        } else if size == 8 {
            store_u64_le(totals, 8, load_u64_le(totals, 0));
            steps[8] = steps[0];
            steps[9] = steps[1];
            steps[10] = steps[2];
            steps[11] = steps[3];
            steps[12] = steps[4];
            steps[13] = steps[5];
            steps[14] = steps[6];
            steps[15] = steps[7];
        } else if size == 16 {
            U8x16::load(totals, 0).store(totals, 16);
            let mut wi: u64 = 0;
            while wi < 16 {
                steps[(16 + wi) as usize] = steps[wi as usize];
                steps[(17 + wi) as usize] = steps[(wi + 1) as usize];
                steps[(18 + wi) as usize] = steps[(wi + 2) as usize];
                steps[(19 + wi) as usize] = steps[(wi + 3) as usize];
                wi += 4;
            }
        } else if size >= 32 {
            let mut wi: u64 = 0;
            let lim_t = size - 32;
            while wi <= lim_t {
                let q0 = load_u64_le(totals, wi);
                let q1 = load_u64_le(totals, wi + 8);
                let q2 = load_u64_le(totals, wi + 16);
                let q3 = load_u64_le(totals, wi + 24);
                store_u64_le(totals, size + wi, q0);
                store_u64_le(totals, size + wi + 8, q1);
                store_u64_le(totals, size + wi + 16, q2);
                store_u64_le(totals, size + wi + 24, q3);
                wi += 32;
            }
            let lim_s = size - 16;
            let mut wj: u64 = 0;
            while wj <= lim_s {
                let a0 = steps[wj as usize];
                let a1 = steps[(wj + 1) as usize];
                let a2 = steps[(wj + 2) as usize];
                let a3 = steps[(wj + 3) as usize];
                let a4 = steps[(wj + 4) as usize];
                let a5 = steps[(wj + 5) as usize];
                let a6 = steps[(wj + 6) as usize];
                let a7 = steps[(wj + 7) as usize];
                let b0 = steps[(wj + 8) as usize];
                let b1 = steps[(wj + 9) as usize];
                let b2 = steps[(wj + 10) as usize];
                let b3 = steps[(wj + 11) as usize];
                let b4 = steps[(wj + 12) as usize];
                let b5 = steps[(wj + 13) as usize];
                let b6 = steps[(wj + 14) as usize];
                let b7 = steps[(wj + 15) as usize];
                steps[(size + wj) as usize] = a0;
                steps[(size + wj + 1) as usize] = a1;
                steps[(size + wj + 2) as usize] = a2;
                steps[(size + wj + 3) as usize] = a3;
                steps[(size + wj + 4) as usize] = a4;
                steps[(size + wj + 5) as usize] = a5;
                steps[(size + wj + 6) as usize] = a6;
                steps[(size + wj + 7) as usize] = a7;
                steps[(size + wj + 8) as usize] = b0;
                steps[(size + wj + 9) as usize] = b1;
                steps[(size + wj + 10) as usize] = b2;
                steps[(size + wj + 11) as usize] = b3;
                steps[(size + wj + 12) as usize] = b4;
                steps[(size + wj + 13) as usize] = b5;
                steps[(size + wj + 14) as usize] = b6;
                steps[(size + wj + 15) as usize] = b7;
                wj += 16;
            }
        }
        size <<= 1u64;
        if len <= ml {
            let lo = code.first[len as usize] as u64;
            let hi = code.first[(len + 1) as usize] as u64;
            if lo < hi && hi <= 288 {
                for k in lo..hi {
                    let sym = code.sorted[k as usize] as u64;
                    if sym < max_sym {
                        let at = code.words[k as usize] as u64 & tmask;
                        let ex = extras[sym as usize] as u64 & 15;
                        totals[at as usize] = (len + ex) as u8;
                        steps[at as usize] =
                            make_step((1u64 << ex) - 1, bases[sym as usize] as u64, len, sym, 0);
                    }
                }
            }
        }
    }
}

/// Fill the `main` SoA-split `(totals, steps)` table of width `bits` (`2..=12`) via doubling copy,
/// fusing pairs of short literals (`w1 + w2 <= bits`) and non-overlapping short matches
/// (`lw + lex + dw <= bits`, `run <= 32`, `dbase >= run`, max distance `<= max_window`).
/// EOB (256), reserved symbols (286/287), unassigned slots, and codes wider than `bits` retain
/// `NUMBER_TAG` and dispatch to `code_find`.
pub(crate) fn fill_main_table(
    lit_code: &Code,
    dist_code: &Code,
    bits: u64,
    max_window: u64,
    totals: &mut [u8],
    steps: &mut [Step],
) {
    if bits > 12 {
        return;
    }
    let tmask: u64 = 1u64.wrapping_shl(bits as u32).wrapping_sub(1);
    if tmask >= 4096
        || totals.len() as u64 > (1u64 << 60)
        || steps.len() as u64 > (1u64 << 60)
        || (totals.len() as u64) <= tmask
        || (steps.len() as u64) <= tmask
    {
        return;
    }
    totals[0] = NUMBER_TAG as u8;
    // Collect valid window-bounded distance symbols grouped by codeword width `1..=bits`.
    let mut sd_first = [0u8; 16];
    let mut sd_rev = [0u16; 32];
    let mut sd_ex = [0u8; 32];
    let mut sd_mask = [0u16; 32];
    let mut sd_base = [0u16; 32];
    let mut sd_n: u64 = 0;
    let dml = dist_code.max_len as u64;
    if !code_is_empty(dist_code) {
        let dcap = if dml < bits { dml } else { bits };
        for dw in 1..dcap.wrapping_add(1) {
            sd_first[dw as usize] = sd_n as u8;
            let lo = dist_code.first[dw as usize] as u64;
            let hi = dist_code.first[dw.wrapping_add(1) as usize] as u64;
            if hi > 288 {
                continue;
            }
            for k in lo..hi {
                let sym = dist_code.sorted[k as usize] as u64;
                if sym <= 29 {
                    let dbase = DIST_BASE[sym as usize] as u64;
                    let dex = DIST_EXTRA[sym as usize] as u64;
                    if dbase.wrapping_add(1u64.wrapping_shl(dex as u32).wrapping_sub(1))
                        <= max_window
                        && sd_n < 32
                    {
                        sd_rev[sd_n as usize] = dist_code.words[k as usize];
                        sd_ex[sd_n as usize] = dex as u8;
                        sd_mask[sd_n as usize] =
                            1u64.wrapping_shl(dex as u32).wrapping_sub(1) as u16;
                        sd_base[sd_n as usize] = dbase as u16;
                        sd_n = sd_n.wrapping_add(1);
                    }
                }
            }
            sd_first[dw.wrapping_add(1) as usize] = sd_n as u8;
        }
        let sdn_b = sd_n as u8;
        for dw in 1..14u64 {
            if dw > dcap {
                sd_first[dw as usize] = sdn_b;
            }
        }
    }
    // Track short literals by width `sl_first[w]..sl_first[w+1]` and short match length symbols (`<= 32`).
    let mut sl_first = [0u16; 16];
    let mut sl_rev = [0u16; 256];
    let mut sl_b = [0u8; 256];
    let mut sl_n: u64 = 0;
    let mut min_lit: u64 = bits.wrapping_add(1);
    let mut sm_rev = [0u16; 16];
    let mut sm_lw = [0u8; 16];
    let mut sm_lex = [0u8; 16];
    let mut sm_lbase = [0u8; 16];
    let mut sm_n: u64 = 0;
    let lml = lit_code.max_len as u64;
    let away: u64 = if bits == 12 { STEP_AWAY_12 } else { STEP_AWAY };
    let mut size: u64 = 1;
    for len in 1..bits.wrapping_add(1) {
        // Keep the doubling ladder inline so `prove` preserves slice lengths and avoids a call.
        if size == 0
            || size > 2_048
            || (totals.len() as u64) < size.wrapping_mul(2)
            || (steps.len() as u64) < size.wrapping_mul(2)
        {
            return;
        }
        if size == 1 {
            totals[1] = totals[0];
            steps[1] = steps[0];
        } else if size == 2 {
            store_u16_le(totals, 2, load_u16_le(totals, 0));
            steps[2] = steps[0];
            steps[3] = steps[1];
        } else if size == 4 {
            store_u32_le(totals, 4, load_u32_le(totals, 0));
            steps[4] = steps[0];
            steps[5] = steps[1];
            steps[6] = steps[2];
            steps[7] = steps[3];
        } else if size == 8 {
            store_u64_le(totals, 8, load_u64_le(totals, 0));
            steps[8] = steps[0];
            steps[9] = steps[1];
            steps[10] = steps[2];
            steps[11] = steps[3];
            steps[12] = steps[4];
            steps[13] = steps[5];
            steps[14] = steps[6];
            steps[15] = steps[7];
        } else if size == 16 {
            U8x16::load(totals, 0).store(totals, 16);
            let mut wi: u64 = 0;
            while wi < 16 {
                steps[16u64.wrapping_add(wi) as usize] = steps[wi as usize];
                steps[17u64.wrapping_add(wi) as usize] = steps[wi.wrapping_add(1) as usize];
                steps[18u64.wrapping_add(wi) as usize] = steps[wi.wrapping_add(2) as usize];
                steps[19u64.wrapping_add(wi) as usize] = steps[wi.wrapping_add(3) as usize];
                wi = wi.wrapping_add(4);
            }
        } else if size >= 32 {
            let mut wi: u64 = 0;
            let lim_t = size.wrapping_sub(32);
            while wi <= lim_t {
                let q0 = load_u64_le(totals, wi);
                let q1 = load_u64_le(totals, wi.wrapping_add(8));
                let q2 = load_u64_le(totals, wi.wrapping_add(16));
                let q3 = load_u64_le(totals, wi.wrapping_add(24));
                store_u64_le(totals, size.wrapping_add(wi), q0);
                store_u64_le(totals, size.wrapping_add(wi).wrapping_add(8), q1);
                store_u64_le(totals, size.wrapping_add(wi).wrapping_add(16), q2);
                store_u64_le(totals, size.wrapping_add(wi).wrapping_add(24), q3);
                wi = wi.wrapping_add(32);
            }
            let lim_s = size.wrapping_sub(8);
            let mut wj: u64 = 0;
            while wj <= lim_s {
                let a0 = steps[wj as usize];
                let a1 = steps[wj.wrapping_add(1) as usize];
                let a2 = steps[wj.wrapping_add(2) as usize];
                let a3 = steps[wj.wrapping_add(3) as usize];
                let a4 = steps[wj.wrapping_add(4) as usize];
                let a5 = steps[wj.wrapping_add(5) as usize];
                let a6 = steps[wj.wrapping_add(6) as usize];
                let a7 = steps[wj.wrapping_add(7) as usize];
                steps[size.wrapping_add(wj) as usize] = a0;
                steps[size.wrapping_add(wj).wrapping_add(1) as usize] = a1;
                steps[size.wrapping_add(wj).wrapping_add(2) as usize] = a2;
                steps[size.wrapping_add(wj).wrapping_add(3) as usize] = a3;
                steps[size.wrapping_add(wj).wrapping_add(4) as usize] = a4;
                steps[size.wrapping_add(wj).wrapping_add(5) as usize] = a5;
                steps[size.wrapping_add(wj).wrapping_add(6) as usize] = a6;
                steps[size.wrapping_add(wj).wrapping_add(7) as usize] = a7;
                wj = wj.wrapping_add(8);
            }
        }
        size <<= 1;
        // 1. Place single symbols of exact length `len`.
        sl_first[len as usize] = sl_n as u16;
        if len <= lml {
            let lo = lit_code.first[len as usize] as u64;
            let hi = lit_code.first[len.wrapping_add(1) as usize] as u64;
            if lo < hi && hi <= 288 {
                let mut k: u64 = lo;
                let tv1: u8 = len as u8;
                // `lit_code.sorted[lo..hi]` is ascending, so all literals (`< 256`) precede EOB/lengths.
                if (lit_code.sorted[k as usize] as u64) < 256 {
                    if len < min_lit {
                        min_lit = len;
                    }
                    if len.wrapping_add(min_lit) <= bits {
                        while k < hi {
                            let sym = lit_code.sorted[k as usize] as u64;
                            if sym >= 256 {
                                break;
                            }
                            let rev = lit_code.words[k as usize] as u64;
                            if sl_n < 256 {
                                sl_rev[sl_n as usize] = rev as u16;
                                sl_b[sl_n as usize] = sym as u8;
                                sl_n = sl_n.wrapping_add(1);
                            }
                            let ra = rev & tmask;
                            totals[ra as usize] = tv1;
                            steps[ra as usize] = make_step(sym, away, 63, 1, 0);
                            k = k.wrapping_add(1);
                        }
                    } else {
                        while k < hi {
                            let sym = lit_code.sorted[k as usize] as u64;
                            if sym >= 256 {
                                break;
                            }
                            let ra = lit_code.words[k as usize] as u64 & tmask;
                            totals[ra as usize] = tv1;
                            steps[ra as usize] = make_step(sym, away, 63, 1, 0);
                            k = k.wrapping_add(1);
                        }
                    }
                }
                while k < hi {
                    let sym = lit_code.sorted[k as usize] as u64;
                    if sym >= 257 && sym <= 285 {
                        let rev = lit_code.words[k as usize] as u64;
                        let li = sym.wrapping_sub(257);
                        let lbase = LENGTH_BASE[li as usize] as u64;
                        let lex = LENGTH_EXTRA[li as usize] as u64;
                        let ra = rev & tmask;
                        totals[ra as usize] = NUMBER_TAG.wrapping_add(len).wrapping_add(lex) as u8;
                        steps[ra as usize] = make_step(
                            1u64.wrapping_shl(lex as u32).wrapping_sub(1),
                            lbase,
                            len,
                            0,
                            0,
                        );
                        if sd_n > 0 && lbase <= 32 && len.wrapping_add(lex) < bits && sm_n < 16 {
                            sm_rev[sm_n as usize] = rev as u16;
                            sm_lw[sm_n as usize] = len as u8;
                            sm_lex[sm_n as usize] = lex as u8;
                            sm_lbase[sm_n as usize] = lbase as u8;
                            sm_n = sm_n.wrapping_add(1);
                        }
                    }
                    k = k.wrapping_add(1);
                }
            }
        }
        sl_first[len.wrapping_add(1) as usize] = sl_n as u16;
        // 2. Place fused 2-literal entries with `w1 + w2 == len`.
        if min_lit.wrapping_mul(2) <= len {
            let hi_w = len.wrapping_sub(min_lit);
            for w1 in min_lit..hi_w.wrapping_add(1) {
                let w2 = len.wrapping_sub(w1);
                let a0 = sl_first[(w1 & 15) as usize] as u64;
                let a1 = sl_first[(w1.wrapping_add(1) & 15) as usize] as u64;
                let b0 = sl_first[(w2 & 15) as usize] as u64;
                let b1 = sl_first[(w2.wrapping_add(1) & 15) as usize] as u64;
                if a0 >= a1 || b0 >= b1 || a1 > 256 || b1 > 256 {
                    continue;
                }
                let tv = len as u8;
                let sh = w1 & 15;
                for j in b0..b1 {
                    let r2 = (sl_rev[j as usize] as u64).wrapping_shl(sh as u32);
                    let c2 = (sl_b[j as usize] as u64) << 8u64;
                    for i in a0..a1 {
                        let at = (r2 | sl_rev[i as usize] as u64) & tmask;
                        totals[at as usize] = tv;
                        steps[at as usize] =
                            make_step(sl_b[i as usize] as u64 | c2, away, 63, 2, 0);
                    }
                }
            }
        }
        // 3. Place fused non-overlapping short matches with `lw + lex + dw == len`.
        if sm_n > 0 && sm_n <= 16 {
            for mi in 0..sm_n {
                let lw = sm_lw[mi as usize] as u64;
                let lex = sm_lex[mi as usize] as u64;
                let after_len = lw.wrapping_add(lex);
                if after_len >= len {
                    continue;
                }
                let dw = len.wrapping_sub(after_len);
                let d0 = sd_first[(dw & 15) as usize] as u64;
                let d1 = sd_first[(dw.wrapping_add(1) & 15) as usize] as u64;
                if d0 >= d1 || d1 > 32 {
                    continue;
                }
                let lrev = sm_rev[mi as usize] as u64;
                let lbase = sm_lbase[mi as usize] as u64;
                let mut d_lo = d0;
                while d_lo < d1 && (sd_base[d_lo as usize] as u64) < lbase {
                    d_lo = d_lo.wrapping_add(1);
                }
                if d_lo >= d1 {
                    continue;
                }
                if lex == 0 {
                    for di in d_lo..d1 {
                        let dbase = sd_base[di as usize] as u64;
                        let at = (lrev
                            | (sd_rev[di as usize] as u64).wrapping_shl(after_len as u32))
                            & tmask;
                        totals[at as usize] = len.wrapping_add(sd_ex[di as usize] as u64) as u8;
                        steps[at as usize] =
                            make_step(sd_mask[di as usize] as u64, dbase, len, 0, lbase);
                    }
                } else {
                    for e in 0..1u64.wrapping_shl(lex as u32) {
                        let mlen = lbase.wrapping_add(e);
                        if mlen > 32 {
                            break;
                        }
                        while d_lo < d1 && (sd_base[d_lo as usize] as u64) < mlen {
                            d_lo = d_lo.wrapping_add(1);
                        }
                        if d_lo >= d1 {
                            break;
                        }
                        let base_rev = lrev | e.wrapping_shl(lw as u32);
                        for di in d_lo..d1 {
                            let dbase = sd_base[di as usize] as u64;
                            let at = (base_rev
                                | (sd_rev[di as usize] as u64).wrapping_shl(after_len as u32))
                                & tmask;
                            totals[at as usize] = len.wrapping_add(sd_ex[di as usize] as u64) as u8;
                            steps[at as usize] =
                                make_step(sd_mask[di as usize] as u64, dbase, len, 0, mlen);
                        }
                    }
                }
            }
        }
    }
}

pub(crate) const fn fixed_lit_lengths() -> [u8; 288] {
    let mut lit = [8u8; 288];
    let mut i_next__: u64 = 144u64;
    while i_next__ < 256 {
        let i = i_next__;
        i_next__ += 1;

        lit[i as usize] = 9;
    }
    let mut i_next__: u64 = 256u64;
    while i_next__ < 280 {
        let i = i_next__;
        i_next__ += 1;

        lit[i as usize] = 7;
    }
    lit
}

pub(crate) const fn build_fixed_totals_9() -> [u8; 544] {
    let lit = fixed_lit_lengths();
    let mut totals = [128u8; 544];
    let mut next = code_starts(code_counts(&lit));
    let mut sym_next__: u64 = 0;
    while sym_next__ < 288u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let w = lit[sym as usize] as u64;
        let c = next[w as usize];
        next[w as usize] += 1;
        let tv: u8 = if sym < 256 {
            w as u8
        } else if sym == 256 || sym >= 286 {
            128
        } else {
            (128 + w + LENGTH_EXTRA[(sym - 257) as usize] as u64) as u8
        };
        let mut at = reverse_bits(c, w) as u64;
        let step = 1u64 << w;
        while at < 512 {
            totals[at as usize] = tv;
            at += step;
        }
    }
    let mut sym_next__: u64 = 0;
    while sym_next__ < 30u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let at = reverse_bits(sym as u32, 5) as u64;
        totals[(512 + at) as usize] = (5 + DIST_EXTRA[sym as usize] as u64) as u8;
    }
    totals
}

pub(crate) const fn build_fixed_steps_9() -> [Step; 544] {
    let lit = fixed_lit_lengths();
    let mut steps = [make_step(0, 0, 0, 0, 0); 544];
    let mut next = code_starts(code_counts(&lit));
    let mut sym_next__: u64 = 0;
    while sym_next__ < 288u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let w = lit[sym as usize] as u64;
        let c = next[w as usize];
        next[w as usize] += 1;
        let sv = if sym < 256 {
            make_step(sym, STEP_AWAY, 63, 1, 0)
        } else if sym == 256 || sym >= 286 {
            make_step(0, 0, 0, 0, 0)
        } else {
            let i = sym - 257;
            make_step(
                (1u64 << LENGTH_EXTRA[i as usize] as u64) - 1,
                LENGTH_BASE[i as usize] as u64,
                w,
                0,
                0,
            )
        };
        let mut at = reverse_bits(c, w) as u64;
        let step = 1u64 << w;
        while at < 512 {
            steps[at as usize] = sv;
            at += step;
        }
    }
    let mut sym_next__: u64 = 0;
    while sym_next__ < 30u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let at = reverse_bits(sym as u32, 5) as u64;
        let ex = DIST_EXTRA[sym as usize] as u64;
        steps[(512 + at) as usize] =
            make_step((1u64 << ex) - 1, DIST_BASE[sym as usize] as u64, 5, sym, 0);
    }
    steps
}

pub(crate) const fn build_fixed_lit_code() -> Code {
    let mut c = code_empty();
    let _ = code_set(&fixed_lit_lengths(), &mut c);
    c
}

pub(crate) const fn build_fixed_dist_code() -> Code {
    let mut c = code_empty();
    let d = [5u8; 32];
    let _ = code_set(&d, &mut c);
    c
}

// Sentinel entry for unassigned or longer-than-root codes in compact tiny-stream lookup tables.
pub(crate) const COMPACT_NONE: u16 = 0xffff;

// Maximum root table widths for compact unfused tiny-stream dynamic decode (512 B lit + 128 B dist).
pub(crate) const COMPACT_LIT_BITS: u64 = 8;

pub(crate) const COMPACT_DIST_BITS: u64 = 6;

// Streams whose `min(input.len(), options.max_out)` is at most this threshold use the compact
// unfused `u16` tables instead of building the fused `Step` LUTs.
pub(crate) const TINY_INFLATE_MAX: u64 = 384;

#[derive(Clone, Debug)]
pub(crate) struct CompactMeta {
    pub(crate) used: [u32; 16],
    pub(crate) first: [u16; 17],
    pub(crate) max_len: u8,
    pub(crate) tail_ready: bool,
}

pub(crate) fn compact_meta_empty() -> CompactMeta {
    CompactMeta {
        used: [0u32; 16],
        first: [0u16; 17],
        max_len: 0,
        tail_ready: false,
    }
}

#[inline]
pub(crate) fn compact_is_lone(m: &CompactMeta) -> bool {
    m.used[15] == 16_384 && m.used[1] == 16_384
}

pub(crate) const fn build_fixed_lit_9() -> [u16; 512] {
    let lit = fixed_lit_lengths();
    let mut tbl = [COMPACT_NONE; 512];
    let mut next = code_starts(code_counts(&lit));
    let mut sym_next__: u64 = 0;
    while sym_next__ < 288u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let w = lit[sym as usize] as u64;
        let c = next[w as usize];
        next[w as usize] += 1;
        let entry = ((sym << 4u64) | w) as u16;
        let mut at = reverse_bits(c, w) as u64;
        let step = 1u64 << w;
        while at < 512 {
            tbl[at as usize] = entry;
            at += step;
        }
    }
    tbl
}

pub(crate) const fn build_fixed_dist_5() -> [u16; 32] {
    let mut tbl = [COMPACT_NONE; 32];
    let mut sym_next__: u64 = 0;
    while sym_next__ < 32u64 {
        let sym = sym_next__;
        sym_next__ += 1;

        let at = reverse_bits(sym as u32, 5) as u64;
        tbl[at as usize] = ((sym << 4u64) | 5) as u16;
    }
    tbl
}

pub(crate) const FIXED_TOTALS_9: [u8; 544] = build_fixed_totals_9();

pub(crate) const FIXED_STEPS_9: [Step; 544] = build_fixed_steps_9();

pub(crate) const FIXED_LIT_9: [u16; 512] = build_fixed_lit_9();

pub(crate) const FIXED_DIST_5: [u16; 32] = build_fixed_dist_5();

pub(crate) const FIXED_LIT_CODE: Code = build_fixed_lit_code();

pub(crate) const FIXED_DIST_CODE: Code = build_fixed_dist_code();

// Run-length descriptor tables for dynamic block code-length decoding (symbols 0..=18).
pub(crate) const RUN_EXTRAS: [u8; 19] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];

/// Choose maximum root table width from the whole-stream compressed input length.
#[inline]
pub(crate) fn pick_most(stream_len: u64) -> u64 {
    if stream_len < 500 {
        9
    } else if stream_len < 1_500 {
        10
    } else if stream_len < 4_000 {
        11
    } else {
        MAX_MOST
    }
}

/// Clamp per-block `(main_bits, back_bits)` using the EOB codeword length so short dynamic
/// blocks avoid filling a full 4096-entry table. `eob_len` must be `>= 1`.
#[inline]
pub(crate) fn block_bits(eob_len: u64, most: u64) -> (u64, u64) {
    let raw = if eob_len > 1 {
        eob_len.wrapping_sub(1)
    } else {
        0
    };
    let cap = if most > 2 { most.wrapping_sub(2) } else { 0 };
    let back_bits = if raw < cap { raw } else { cap };
    (back_bits.wrapping_add(2), back_bits)
}

/// Reads one dynamic Huffman block's 14-bit header and code lengths using a direct 128-entry
/// stack precode table (`w | (tb << 3) | (ex << 7) | (sym << 10)`), bypassing `code_set`.
pub(crate) fn read_dynamic_lengths(
    input: &[u8],
    bits: &mut Bits,
    lengths: &mut [u8],
) -> Result<(u64, u64), Error> {
    if lengths.len() < 328 {
        return Err(Error::Malformed);
    }
    if bits.count < 14 {
        refill(input, bits);
        if bits.count < 14 {
            return Err(Error::Truncated);
        }
    }
    let w = bits.buffer;
    let hlit = (w & 31).wrapping_add(257);
    let hdist = ((w >> 5u64) & 31).wrapping_add(1);
    if hlit > 286 || hdist > 30 {
        return Err(Error::Malformed);
    }
    let hclen = ((w >> 10u64) & 15).wrapping_add(4);
    bits.buffer = w >> 14u64;
    bits.count = bits.count.wrapping_sub(14);
    let mut code_lengths = [0u8; 32];
    let mut cl_counts = [0u32; 8];
    let need_cl = hclen.wrapping_mul(3);
    if bits.count < 54 {
        refill(input, bits);
    }
    if bits.count >= need_cl {
        let mut bw = bits.buffer;
        for i in 0..hclen {
            let cw = bw & 7;
            code_lengths[(CL_ORDER[i as usize] as u64 & 31) as usize] = cw as u8;
            cl_counts[cw as usize] = cl_counts[cw as usize].wrapping_add(1);
            bw >>= 3u64;
        }
        bits.buffer = bw;
        bits.count = bits.count.wrapping_sub(need_cl);
    } else if bits.count >= 54 && hclen == 19 {
        let mut bw = bits.buffer;
        for i in 0..18u64 {
            let cw = bw & 7;
            code_lengths[(CL_ORDER[i as usize] as u64 & 31) as usize] = cw as u8;
            cl_counts[cw as usize] = cl_counts[cw as usize].wrapping_add(1);
            bw >>= 3u64;
        }
        bits.buffer = bw;
        bits.count = bits.count.wrapping_sub(54);
        if bits.count < 3 {
            refill(input, bits);
            if bits.count < 3 {
                return Err(Error::Truncated);
            }
        }
        let cw = bits.buffer & 7;
        code_lengths[(CL_ORDER[18] as u64 & 31) as usize] = cw as u8;
        cl_counts[cw as usize] = cl_counts[cw as usize].wrapping_add(1);
        bits.buffer >>= 3u64;
        bits.count = bits.count.wrapping_sub(3);
    } else {
        for i in 0..hclen {
            if bits.count < 3 {
                refill(input, bits);
                if bits.count < 3 {
                    return Err(Error::Truncated);
                }
            }
            let cw = bits.buffer & 7;
            code_lengths[(CL_ORDER[i as usize] as u64 & 31) as usize] = cw as u8;
            cl_counts[cw as usize] = cl_counts[cw as usize].wrapping_add(1);
            bits.buffer >>= 3u64;
            bits.count = bits.count.wrapping_sub(3);
        }
    }
    let mut next = [0u32; 8];
    let mut left: i32 = 1;
    let mut code_acc: u32 = 0;
    let mut max_cl: u64 = 1;
    for len in 1..8u64 {
        next[len as usize] = code_acc;
        let c = cl_counts[len as usize];
        if c != 0 {
            max_cl = len;
        }
        left = left.wrapping_mul(2).wrapping_sub(c as i32);
        if left < 0 {
            return Err(Error::Malformed);
        }
        code_acc = code_acc.wrapping_add(c) << 1u32;
    }
    if left != 0 {
        return Err(Error::Malformed);
    }
    let cl_size: u64 = 1u64.wrapping_shl(max_cl as u32);
    let cl_mask: u64 = cl_size.wrapping_sub(1);
    let mut cl_tbl = [0u16; 128];
    for sym in 0..19u64 {
        let cw = code_lengths[sym as usize] as u64 & 7;
        if cw == 0 {
            continue;
        }
        let c = next[cw as usize];
        next[cw as usize] = c.wrapping_add(1);
        let ex = RUN_EXTRAS[sym as usize] as u64;
        let tb = cw.wrapping_add(ex);
        let entry = (tb | (cw << 4u64) | (ex << 7u64) | (sym << 10u64)) as u16;
        let mut at =
            (REV8[(c & 127) as u64 as usize] as u64).wrapping_shr(8u64.wrapping_sub(cw) as u32);
        let step = 1u64.wrapping_shl(cw as u32);
        while at < cl_size {
            cl_tbl[at as usize] = entry;
            at = at.wrapping_add(step);
        }
    }
    let zv = U8x32::splat(0);
    let mut z: u64 = 0;
    while z <= 288 {
        zv.store(lengths, z as usize);
        z = z.wrapping_add(32);
    }
    store_u64_le(lengths, 320, 0);
    let total = hlit.wrapping_add(hdist);
    let mut n: u64 = 0;
    let mut last: u64 = 0;
    let in_len = input.len() as u64;
    if in_len >= 8 {
        let in_safe = in_len.wrapping_sub(8);
        let mut at = bits.at;
        let mut buffer = bits.buffer;
        let mut count = bits.count;
        while n < total && at <= in_safe {
            if count < 35 {
                buffer |= load_u64_le(input, at) << (count & 63);
                at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
                count |= 56;
            }
            let entry = cl_tbl[(buffer & cl_mask) as usize] as u64;
            let tb = entry & 15;
            let sym = entry >> 10u64;
            if sym <= 15 {
                buffer = buffer.wrapping_shr(tb as u32);
                count = count.wrapping_sub(tb);
                lengths[n as usize] = sym as u8;
                last = sym;
                n = n.wrapping_add(1);
                if n < total {
                    let e2 = cl_tbl[(buffer & cl_mask) as usize] as u64;
                    let s2 = e2 >> 10u64;
                    if s2 <= 15 {
                        let tb2 = e2 & 15;
                        buffer = buffer.wrapping_shr(tb2 as u32);
                        count = count.wrapping_sub(tb2);
                        lengths[n as usize] = s2 as u8;
                        last = s2;
                        n = n.wrapping_add(1);
                        if n < total {
                            let e3 = cl_tbl[(buffer & cl_mask) as usize] as u64;
                            let s3 = e3 >> 10u64;
                            if s3 <= 15 {
                                let tb3 = e3 & 15;
                                buffer = buffer.wrapping_shr(tb3 as u32);
                                count = count.wrapping_sub(tb3);
                                lengths[n as usize] = s3 as u8;
                                last = s3;
                                n = n.wrapping_add(1);
                                if n < total {
                                    let e4 = cl_tbl[(buffer & cl_mask) as usize] as u64;
                                    let s4 = e4 >> 10u64;
                                    if s4 <= 15 {
                                        let tb4 = e4 & 15;
                                        buffer = buffer.wrapping_shr(tb4 as u32);
                                        count = count.wrapping_sub(tb4);
                                        lengths[n as usize] = s4 as u8;
                                        last = s4;
                                        n = n.wrapping_add(1);
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                let cw = (entry >> 4u64) & 7;
                let ex = (entry >> 7u64) & 7;
                let base: u64 = if sym == 18 { 11 } else { 3 };
                let rep = base.wrapping_add(
                    (buffer.wrapping_shr(cw as u32) & 1u64.wrapping_shl(ex as u32).wrapping_sub(1)),
                );
                buffer = buffer.wrapping_shr(tb as u32);
                count = count.wrapping_sub(tb);
                if rep > total.wrapping_sub(n) {
                    return Err(Error::Malformed);
                }
                if sym == 16 {
                    if n == 0 {
                        return Err(Error::Malformed);
                    }
                    store_u64_le(lengths, n, last.wrapping_mul(0x0101_0101_0101_0101));
                } else {
                    store_u64_le(lengths, n, 0);
                    last = 0;
                }
                n = n.wrapping_add(rep);
            }
        }
        *bits = Bits { at, buffer, count };
    }
    while n < total {
        if bits.count < 14 {
            refill(input, bits);
        }
        let entry = cl_tbl[(bits.buffer & cl_mask) as usize] as u64;
        let tb = entry & 15;
        if tb > bits.count {
            return Err(Error::Truncated);
        }
        let sym = entry >> 10u64;
        if sym <= 15 {
            bits.buffer = bits.buffer.wrapping_shr(tb as u32);
            bits.count = bits.count.wrapping_sub(tb);
            lengths[n as usize] = sym as u8;
            last = sym;
            n = n.wrapping_add(1);
        } else {
            let cw = (entry >> 4u64) & 7;
            let ex = (entry >> 7u64) & 7;
            let base: u64 = if sym == 18 { 11 } else { 3 };
            let rep = base.wrapping_add(
                (bits.buffer.wrapping_shr(cw as u32)
                    & 1u64.wrapping_shl(ex as u32).wrapping_sub(1)),
            );
            bits.buffer = bits.buffer.wrapping_shr(tb as u32);
            bits.count = bits.count.wrapping_sub(tb);
            if rep > total.wrapping_sub(n) {
                return Err(Error::Malformed);
            }
            if sym == 16 {
                if n == 0 {
                    return Err(Error::Malformed);
                }
                store_u64_le(lengths, n, last.wrapping_mul(0x0101_0101_0101_0101));
            } else {
                store_u64_le(lengths, n, 0);
                last = 0;
            }
            n = n.wrapping_add(rep);
        }
    }
    if lengths[256] == 0 {
        return Err(Error::Malformed);
    }
    Ok((hlit, total))
}

pub const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

pub const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

pub const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

pub const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
