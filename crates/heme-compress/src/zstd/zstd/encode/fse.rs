//! `pkg/zstd/zstd/encode/fse.blood`.
use super::*;

pub(crate) fn put(out: &mut Vec<u8>, value: u64, count: u64) {
    for i in 0u64..count {
        out.push(((value >> (i * 8)) & 255) as u8);
    }
}

#[inline]
pub(crate) fn append_bytes(out: &mut Vec<u8>, src: &[u8], from: u64, count: u64) {
    if count == 0 {
        return;
    }
    out.extend_from_slice(&src[from as usize..(from + count) as usize]);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BitAcc {
    pub(crate) bits: u64,
    pub(crate) used: u64,
    pub(crate) pos: u64,
}

/// Store the word, commit its complete bytes and carry the remaining bits.
#[inline]
pub(crate) fn bits_flush_word(
    dst: &mut [u8],
    wlim: u64,
    bits: &mut u64,
    used: &mut u64,
    pos: &mut u64,
) {
    if *pos <= wlim {
        let nb: u64 = *used >> 3u64;
        store_u64_le(dst, *pos, *bits);
        *pos = (*pos).wrapping_add(nb);
        *bits = (*bits).wrapping_shr((nb << 3u64) as u32);
        *used = *used & 7;
    }
}

#[inline]
pub(crate) fn bits_flush(dst: &mut [u8], acc: &mut BitAcc) {
    if acc.used >= 8 && dst.len() >= 8 {
        let wlim = (dst.len() as u64).wrapping_sub(8);
        bits_flush_word(dst, wlim, &mut acc.bits, &mut acc.used, &mut acc.pos);
    }
}

#[inline]
pub(crate) fn bits_put(dst: &mut [u8], acc: &mut BitAcc, value: u64, count: u64) {
    acc.bits = acc.bits | (value << (acc.used & 63));
    acc.used = acc.used.wrapping_add(count);
    if acc.used >= 32 {
        bits_flush(dst, acc);
    }
}

/// Forward (LSB-first) bit writer for FSE table descriptions, the exact mirror of `forward`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FwdBits {
    pub(crate) bits: u64,
    pub(crate) used: u64,
}

pub(crate) fn fwd_put(dst: &mut Vec<u8>, fb: &mut FwdBits, value: u64, count: u64) {
    if count == 0 {
        return;
    }
    fb.bits = fb.bits | ((value & (1u64 << (count & 63)).wrapping_sub(1)) << (fb.used & 63));
    fb.used = fb.used.wrapping_add(count);
    while fb.used >= 8 {
        dst.push((fb.bits & 255) as u8);
        fb.bits = fb.bits >> 8u64;
        fb.used = fb.used.wrapping_sub(8);
    }
}

pub(crate) fn fwd_flush(dst: &mut Vec<u8>, fb: &mut FwdBits) {
    if fb.used > 0 {
        dst.push((fb.bits & 255) as u8);
    }
}

pub(crate) const FSE_NONE: u64 = 0xffff;

/// Sentinel in `FseTable.delta` marking an absent symbol (valid entries fit below `10 << 16`).
pub(crate) const FSE_EMPTY_DELTA: u64 = 0xffff_ffff_ffff_ffff;

/// One FSE compression table in the encoder's O(1) form. For every symbol `occ[first[s]..]` holds
/// its states biased by `+size` (`[size, 2 * size)`) in the order `fse_spread` places them (a symbol's k-th state is occurrence
/// `count + k`, the numbering `sequence_table` uses). `delta` packs
/// `(delta_nb as u64) | ((delta_find as u64) << 32)` for a single-load branchless inverse of the
/// decoder's `next_state = base + bits`.
#[derive(Clone, Debug)]
pub(crate) struct FseTable {
    pub(crate) log: u64,
    pub(crate) size: u64,
    pub(crate) first: [u16; 64],
    pub(crate) count: [u16; 64],
    pub(crate) delta: [u64; 64],
    pub(crate) occ: [u16; 512],
}

#[derive(Clone, Debug)]
pub(crate) struct FseTriple {
    pub(crate) ll: FseTable,
    pub(crate) of: FseTable,
    pub(crate) ml: FseTable,
}

pub(crate) const fn fse_table_new() -> FseTable {
    FseTable {
        log: 0,
        size: 0,
        first: [0u16; 64],
        count: [0u16; 64],
        delta: [FSE_EMPTY_DELTA; 64],
        occ: [0u16; 512],
    }
}

/// Populates the per-symbol packed branchless transition deltas from `t.count` and `t.first`.
#[inline]
pub(crate) const fn fse_finish_deltas(t: &mut FseTable, log: u64, size: u64) {
    let mut s_next__: u64 = 0u64;
    while s_next__ < 64 {
        let s = s_next__;
        s_next__ += 1;

        let c: u64 = t.count[s as usize] as u64;
        if c == 0 {
            t.delta[s as usize] = FSE_EMPTY_DELTA;
        } else {
            let max_bits_out: u64 = log.wrapping_sub(63u64.wrapping_sub(c.leading_zeros() as u64));
            let dnb: u64 = if max_bits_out == 0 {
                0
            } else {
                (max_bits_out << 16u64).wrapping_sub((c << (max_bits_out & 63)))
            };
            let dfind: u64 = (t.first[s as usize] as u64)
                .wrapping_add(512)
                .wrapping_sub(c)
                & 511;
            t.delta[s as usize] = dnb | (dfind << 32u64);
        }
    }
}

/// The state a symbol starts at (occurrence 1), or `FSE_NONE` when the table has no such symbol.
#[inline]
pub(crate) fn fse_head(t: &FseTable, symbol: u64) -> u64 {
    let s: u64 = symbol & 63;
    if t.count[s as usize] == 0 {
        return FSE_NONE;
    }
    t.occ[(t.first[s as usize] as u64 & 511) as usize] as u64
}

/// One reverse FSE transition: picks the state of `symbol` whose bit range contains `target`,
/// writes `target - base` in that state's bit count and returns the biased state (`state + size`).
#[inline]
pub(crate) fn fse_step(
    t: &FseTable,
    symbol: u64,
    target: u64,
    dst: &mut [u8],
    acc: &mut BitAcc,
) -> u64 {
    let s: u64 = symbol & 63;
    let pk: u64 = t.delta[s as usize];
    if pk == FSE_EMPTY_DELTA {
        return FSE_NONE;
    }
    let nb: u64 = target.wrapping_add((pk & 0xffff_ffff)) >> 16u64;
    let shift: u64 = nb & 63;
    let bits_val: u64 = target & 1u64.wrapping_shl(shift as u32).wrapping_sub(1);
    let st: u64 = t.occ[(target
        .wrapping_shr(shift as u32)
        .wrapping_add((pk >> 32u64))
        & 511) as usize] as u64;
    bits_put(dst, acc, bits_val, nb);
    st
}

/// Builds predefined table `kind` (0 LL, 1 OF, 2 ML) from the packed RFC 8878 constants: each
/// state's symbol is read back out of the same entry the decoder unpacks, so there is no second
/// table to drift from.
pub(crate) const fn fse_table_predef(kind: u64, t: &mut FseTable) -> bool {
    let size: u64 = if kind == 1 { 32 } else { 64 };
    let log: u64 = if kind == 1 { 5 } else { 6 };
    let mut sym_at: [u8; 64] = [0u8; 64];
    let mut s_next__: u64 = 0u64;
    while s_next__ < 64 {
        let s = s_next__;
        s_next__ += 1;

        t.first[s as usize] = 0;
        t.count[s as usize] = 0;
    }
    let mut i_next__: u64 = 0u64;
    while i_next__ < size {
        let i = i_next__;
        i_next__ += 1;

        let e: u64 = if kind == 0 {
            PREDEF_LL[i as usize]
        } else if kind == 1 {
            PREDEF_OF[i as usize]
        } else {
            PREDEF_ML[i as usize]
        };
        let sym: u64 = if kind == 0 {
            ll_code(e & 0xffff_ffff)
        } else if kind == 1 {
            (e >> 32u64) & 0xff
        } else {
            ml_code(e & 0xffff_ffff)
        };
        sym_at[i as usize] = sym as u8;
        t.count[(sym & 63) as usize] = t.count[(sym & 63) as usize].wrapping_add(1);
    }
    let mut at: u64 = 0;
    let mut s_next__: u64 = 0u64;
    while s_next__ < 64 {
        let s = s_next__;
        s_next__ += 1;

        t.first[s as usize] = at as u16;
        at = at.wrapping_add(t.count[s as usize] as u64);
    }
    if at != size {
        return false;
    }
    let mut occ: [u64; 64] = [0u64; 64];
    let mut i_next__: u64 = 0u64;
    while i_next__ < size {
        let i = i_next__;
        i_next__ += 1;

        let sym: u64 = sym_at[i as usize] as u64 & 63;
        let q: u64 = occ[sym as usize];
        occ[sym as usize] = q.wrapping_add(1);
        t.occ[((t.first[sym as usize] as u64).wrapping_add(q) & 511) as usize] =
            i.wrapping_add(size) as u16;
    }
    fse_finish_deltas(t, log, size);
    t.log = log;
    t.size = size;
    true
}

/// Builds a custom table from normalized counts, spreading symbols with the decoder's own
/// `fse_spread`, so the encoder's state assignment *is* the decoder's by construction.
pub(crate) fn fse_table_custom(
    counts: [i64; 64],
    count_len: u64,
    acc: u64,
    t: &mut FseTable,
) -> Result<bool, Error> {
    let mut syms: [u8; 512] = [0u8; 512];
    let mut next: [u64; 64] = [0u64; 64];
    fse_spread(counts, count_len, acc, 9, &mut syms, &mut next)?;
    let size: u64 = 1u64 << (acc & 63);
    for s in 0u64..64 {
        t.first[s as usize] = 0;
        t.count[s as usize] = 0;
    }
    for i in 0u64..size {
        let s: u64 = syms[(i & 511) as usize] as u64 & 63;
        t.count[s as usize] = t.count[s as usize].wrapping_add(1);
    }
    let mut at: u64 = 0;
    for s in 0u64..64 {
        t.first[s as usize] = at as u16;
        at = at.wrapping_add(t.count[s as usize] as u64);
    }
    for s in 0u64..64 {
        next[s as usize] = 0;
    }
    for i in 0u64..size {
        let s: u64 = syms[(i & 511) as usize] as u64 & 63;
        let q: u64 = next[s as usize];
        next[s as usize] = q.wrapping_add(1);
        t.occ[((t.first[s as usize] as u64).wrapping_add(q) & 511) as usize] =
            i.wrapping_add(size) as u16;
    }
    fse_finish_deltas(t, acc, size);
    t.log = acc;
    t.size = size;
    Ok(true)
}

/// Sets `t` to a single-symbol RLE encoder table (`log = 0, size = 1`).
#[inline]
pub(crate) fn fse_table_rle(symbol: u64, t: &mut FseTable) {
    let s: u64 = symbol & 63;
    for i in 0u64..64 {
        t.first[i as usize] = 0;
        t.count[i as usize] = 0;
        t.delta[i as usize] = FSE_EMPTY_DELTA;
    }
    t.count[s as usize] = 1;
    t.occ[0] = 1;
    t.delta[s as usize] = 511u64 << 32u64;
    t.log = 0;
    t.size = 1;
}

/// Rounded `log2(c) * 4096` for `0 <= c <= 512` (<= 1/8192 bit error for FSE cost estimation).
pub(crate) const LOG2_Q12: [u16; 513] = [
    0, 0, 4096, 6492, 8192, 9511, 10588, 11499, 12288, 12984, 13607, 14170, 14684, 15157, 15595,
    16003, 16384, 16742, 17080, 17400, 17703, 17991, 18266, 18529, 18780, 19021, 19253, 19476,
    19691, 19898, 20099, 20292, 20480, 20662, 20838, 21010, 21176, 21338, 21496, 21649, 21799,
    21945, 22087, 22226, 22362, 22495, 22625, 22752, 22876, 22998, 23117, 23234, 23349, 23462,
    23572, 23680, 23787, 23892, 23994, 24095, 24195, 24292, 24388, 24483, 24576, 24668, 24758,
    24847, 24934, 25021, 25106, 25189, 25272, 25354, 25434, 25513, 25592, 25669, 25745, 25820,
    25895, 25968, 26041, 26112, 26183, 26253, 26322, 26390, 26458, 26525, 26591, 26656, 26721,
    26784, 26848, 26910, 26972, 27033, 27094, 27154, 27213, 27272, 27330, 27388, 27445, 27502,
    27558, 27613, 27668, 27722, 27776, 27830, 27883, 27935, 27988, 28039, 28090, 28141, 28191,
    28241, 28291, 28340, 28388, 28437, 28484, 28532, 28579, 28626, 28672, 28718, 28764, 28809,
    28854, 28898, 28943, 28987, 29030, 29074, 29117, 29159, 29202, 29244, 29285, 29327, 29368,
    29409, 29450, 29490, 29530, 29570, 29609, 29649, 29688, 29726, 29765, 29803, 29841, 29879,
    29916, 29954, 29991, 30027, 30064, 30100, 30137, 30172, 30208, 30244, 30279, 30314, 30349,
    30384, 30418, 30452, 30486, 30520, 30554, 30587, 30621, 30654, 30687, 30719, 30752, 30784,
    30817, 30849, 30880, 30912, 30944, 30975, 31006, 31037, 31068, 31099, 31129, 31160, 31190,
    31220, 31250, 31280, 31309, 31339, 31368, 31397, 31426, 31455, 31484, 31513, 31541, 31569,
    31598, 31626, 31654, 31681, 31709, 31737, 31764, 31791, 31818, 31846, 31872, 31899, 31926,
    31952, 31979, 32005, 32031, 32058, 32084, 32109, 32135, 32161, 32186, 32212, 32237, 32262,
    32287, 32312, 32337, 32362, 32387, 32411, 32436, 32460, 32484, 32508, 32533, 32557, 32580,
    32604, 32628, 32651, 32675, 32698, 32722, 32745, 32768, 32791, 32814, 32837, 32860, 32882,
    32905, 32927, 32950, 32972, 32994, 33017, 33039, 33061, 33083, 33104, 33126, 33148, 33170,
    33191, 33213, 33234, 33255, 33276, 33298, 33319, 33340, 33361, 33381, 33402, 33423, 33443,
    33464, 33484, 33505, 33525, 33546, 33566, 33586, 33606, 33626, 33646, 33666, 33686, 33705,
    33725, 33745, 33764, 33784, 33803, 33822, 33842, 33861, 33880, 33899, 33918, 33937, 33956,
    33975, 33994, 34012, 34031, 34050, 34068, 34087, 34105, 34123, 34142, 34160, 34178, 34196,
    34214, 34233, 34251, 34268, 34286, 34304, 34322, 34340, 34357, 34375, 34392, 34410, 34427,
    34445, 34462, 34480, 34497, 34514, 34531, 34548, 34565, 34582, 34599, 34616, 34633, 34650,
    34667, 34683, 34700, 34717, 34733, 34750, 34766, 34783, 34799, 34815, 34832, 34848, 34864,
    34880, 34896, 34913, 34929, 34945, 34960, 34976, 34992, 35008, 35024, 35040, 35055, 35071,
    35087, 35102, 35118, 35133, 35149, 35164, 35179, 35195, 35210, 35225, 35240, 35256, 35271,
    35286, 35301, 35316, 35331, 35346, 35361, 35376, 35390, 35405, 35420, 35435, 35449, 35464,
    35479, 35493, 35508, 35522, 35537, 35551, 35566, 35580, 35594, 35609, 35623, 35637, 35651,
    35665, 35679, 35694, 35708, 35722, 35736, 35750, 35763, 35777, 35791, 35805, 35819, 35833,
    35846, 35860, 35874, 35887, 35901, 35914, 35928, 35942, 35955, 35968, 35982, 35995, 36009,
    36022, 36035, 36048, 36062, 36075, 36088, 36101, 36114, 36127, 36141, 36154, 36167, 36180,
    36192, 36205, 36218, 36231, 36244, 36257, 36270, 36282, 36295, 36308, 36320, 36333, 36346,
    36358, 36371, 36383, 36396, 36408, 36421, 36433, 36446, 36458, 36470, 36483, 36495, 36507,
    36519, 36532, 36544, 36556, 36568, 36580, 36592, 36604, 36617, 36629, 36641, 36653, 36664,
    36676, 36688, 36700, 36712, 36724, 36736, 36747, 36759, 36771, 36783, 36794, 36806, 36818,
    36829, 36841, 36852, 36864,
];

#[inline]
pub(crate) const fn log2_q12(c: u64) -> u64 {
    if c <= 512 {
        LOG2_Q12[c as usize] as u64
    } else {
        9u64 << 12u64
    }
}

/// Approximate `log2(c) * 4096` for any positive `c`; accurate to within 26 Q12 units (~0.0063 bits).
#[inline]
pub(crate) fn log2_q12_any(c: u64) -> u64 {
    if c <= 512 {
        return LOG2_Q12[c as usize] as u64;
    }
    let sh: u64 = 55u64.wrapping_sub(c.leading_zeros() as u64);
    (sh << 12u64).wrapping_add(LOG2_Q12[((c >> (sh & 63)) & 511) as usize] as u64)
}

pub(crate) const FSE_COST_ABSENT: u16 = 0xffff;

pub(crate) const fn make_len_info(base: &[u64], bits: &[u64]) -> [u64; 64] {
    let mut out = [0u64; 64];
    let mut i_next__: u64 = 0;
    while i_next__ < base.len() as u64 {
        let i = i_next__;
        i_next__ += 1;

        out[i as usize] = (base[i as usize] << 8u64) | bits[i as usize];
    }
    out
}

pub(crate) const LL_INFO: [u64; 64] = make_len_info(&LL_BASE, &LL_BITS);

pub(crate) const ML_INFO: [u64; 64] = make_len_info(&ML_BASE, &ML_BITS);

pub(crate) const fn make_ll_fast() -> [u32; 64] {
    let mut out: [u32; 64] = [0u32; 64];
    let mut v_next__: u64 = 0u64;
    while v_next__ < 64 {
        let v = v_next__;
        v_next__ += 1;

        let c: u64 = LL_CODE_LUT[v as usize] as u64;
        let b: u64 = LL_BITS[c as usize];
        let ex: u64 = v - LL_BASE[c as usize];
        out[v as usize] = (c | (b << 8u64) | (ex << 16u64)) as u32;
    }
    out
}

pub(crate) const fn make_ml_fast() -> [u32; 131] {
    let mut out: [u32; 131] = [0u32; 131];
    let mut v_next__: u64 = 3u64;
    while v_next__ < 131 {
        let v = v_next__;
        v_next__ += 1;

        let c: u64 = ML_CODE_LUT[v as usize] as u64;
        let b: u64 = ML_BITS[c as usize];
        let ex: u64 = v - ML_BASE[c as usize];
        out[v as usize] = (c | (b << 8u64) | (ex << 16u64)) as u32;
    }
    out
}

pub(crate) const LL_FAST: [u32; 64] = make_ll_fast();

pub(crate) const ML_FAST: [u32; 131] = make_ml_fast();

pub(crate) const fn make_predef_enc(kind: u64) -> FseTable {
    let mut t: FseTable = fse_table_new();
    let _ = fse_table_predef(kind, &mut t);
    t
}

pub(crate) const fn make_table_cost(t: &FseTable) -> [u16; 64] {
    let mut out = [FSE_COST_ABSENT; 64];
    let log_q12: u64 = t.log << 12u64;
    let mut s_next__: u64 = 0;
    while s_next__ < 64u64 {
        let s = s_next__;
        s_next__ += 1;

        let c: u64 = t.count[s as usize] as u64;
        if c > 0 {
            out[s as usize] = (log_q12 - log2_q12(c)) as u16;
        }
    }
    out
}

pub(crate) const PREDEF_ENC_LL: FseTable = make_predef_enc(0);

pub(crate) const PREDEF_ENC_OF: FseTable = make_predef_enc(1);

pub(crate) const PREDEF_ENC_ML: FseTable = make_predef_enc(2);

pub(crate) const PREDEF_COST_LL: [u16; 64] = make_table_cost(&PREDEF_ENC_LL);

pub(crate) const PREDEF_COST_OF: [u16; 64] = make_table_cost(&PREDEF_ENC_OF);

pub(crate) const PREDEF_COST_ML: [u16; 64] = make_table_cost(&PREDEF_ENC_ML);

/// Chooses the RFC 8878 FSE accuracy log used by [[fse_normalize]] (`5 <= acc <= max_log`),
/// raising `acc` until `1 << acc >= active` whenever `max_log` allows it.
#[inline]
pub(crate) fn fse_pick_acc(total: u64, active: u64, max_log: u64) -> u64 {
    let la: u64 = log2(total);
    let acc0: u64 = if la > 2 { la - 2 } else { 0 };
    let mut acc: u64 = if acc0 < 5 {
        5
    } else if acc0 > max_log {
        max_log
    } else {
        acc0
    };
    while (1u64 << (acc & 63)) < active && acc < max_log {
        acc = acc + 1;
    }
    acc
}

/// Cumulative lower bound `sum_{k=1}^{active-1} floor(log2(k + 1))` on the last `active - 1`
/// nonzero symbol counts emitted by [[fse_write_desc]]. With `k` nonzero symbols left, each
/// consumes `|count| >= 1`, so `remaining >= k + 1` and the cutoff coder emits at least
/// `floor(log2(remaining)) >= floor(log2(k + 1))` bits (holds for both `+c` and `-1` counts).
pub(crate) const fn make_fse_min_tail_bits() -> [u8; 54] {
    let mut out: [u8; 54] = [0u8; 54];
    let mut sum: u64 = 0;
    let mut a_next__: u64 = 2u64;
    while a_next__ < 54 {
        let a = a_next__;
        a_next__ += 1;

        sum = sum + log2(a);
        out[a as usize] = sum as u8;
    }
    out
}

pub(crate) const FSE_MIN_TAIL_BITS: [u8; 54] = make_fse_min_tail_bits();

/// Proven byte-length lower bound for [[fse_write_desc]] at accuracy log `acc >= 5` with
/// `active` nonzero symbols (`2 <= active <= 53`): 4-bit accuracy field, at least `acc` bits for
/// the first nonzero symbol (`remaining = 2^acc + 1`), and `FSE_MIN_TAIL_BITS[active]`. Zero
/// symbols only add extra bits (`>= floor(log2(remaining)) + 2`) without reducing `remaining`.
#[inline]
pub(crate) fn fse_min_desc_bytes(acc: u64, active: u64) -> u64 {
    let tail: u64 = if active < 54 {
        FSE_MIN_TAIL_BITS[active as usize] as u64
    } else {
        208
    };
    (4 + acc + tail + 7) >> 3u64
}

/// Normalizes a histogram to RFC 8878 FSE counts summing to `1 << acc` (largest-remainder
/// apportionment, every present symbol at least once). Returns `(accuracy, described_symbols)`,
/// or `(0, 0)` when fewer than two symbols are present or the table cannot fit `max_log`.
pub(crate) fn fse_normalize(
    hist: [u64; 64],
    max_sym: u64,
    max_log: u64,
    counts: &mut [i64; 64],
) -> (u64, u64) {
    fse_normalize_ex(hist, max_sym, max_log, false, counts)
}

pub(crate) fn fse_normalize_ex(
    hist: [u64; 64],
    max_sym: u64,
    max_log: u64,
    allow_low: bool,
    counts: &mut [i64; 64],
) -> (u64, u64) {
    for s in 0u64..64 {
        counts[s as usize] = 0;
    }
    let mut active: u64 = 0;
    let mut highest: u64 = 0;
    let mut total: u64 = 0;
    for s in 0u64..max_sym.wrapping_add(1) {
        let c: u64 = hist[(s & 63) as usize];
        if c > 0 {
            active = active.wrapping_add(1);
            total = total.wrapping_add(c);
            highest = s;
        }
    }
    if active < 2 || total == 0 {
        return (0, 0);
    }
    let acc: u64 = fse_pick_acc(total, active, max_log);
    let size: u64 = 1u64 << (acc & 63);
    if size < active {
        return (0, 0);
    }
    let mut rem: [u64; 64] = [0u64; 64];
    let mut sum: u64 = 0;
    for s in 0u64..highest.wrapping_add(1) {
        let c: u64 = hist[(s & 63) as usize];
        if c > 0 {
            let scaled: u64 = c.wrapping_mul(size);
            let q: u64 = scaled / total;
            rem[(s & 63) as usize] = scaled % total;
            if allow_low && q == 0 && (scaled << 1u64) < total {
                counts[(s & 63) as usize] = -1;
                rem[(s & 63) as usize] = 0;
                sum = sum.wrapping_add(1);
            } else {
                let v: u64 = if q == 0 { 1 } else { q };
                counts[(s & 63) as usize] = v as i64;
                sum = sum.wrapping_add(v);
            }
        }
    }
    while sum > size {
        let mut victim: u64 = FSE_NONE;
        let mut most: u64 = 1;
        for s in 0u64..highest.wrapping_add(1) {
            let cv: i64 = counts[(s & 63) as usize];
            if cv > 1 && cv as u64 > most {
                most = cv as u64;
                victim = s;
            }
        }
        if victim == FSE_NONE {
            return (0, 0);
        }
        counts[(victim & 63) as usize] = counts[(victim & 63) as usize].wrapping_sub(1);
        sum = sum.wrapping_sub(1);
    }
    while sum < size {
        let mut found: bool = false;
        let mut pick: u64 = 0;
        let mut bestr: u64 = 0;
        let mut besth: u64 = 0;
        for s in 0u64..highest.wrapping_add(1) {
            if counts[(s & 63) as usize] > 0 {
                let r: u64 = rem[(s & 63) as usize];
                let h: u64 = hist[(s & 63) as usize];
                if !found || r > bestr || (r == bestr && h > besth) {
                    found = true;
                    pick = s;
                    bestr = r;
                    besth = h;
                }
            }
        }
        if !found {
            return (0, 0);
        }
        counts[(pick & 63) as usize] = counts[(pick & 63) as usize].wrapping_add(1);
        rem[(pick & 63) as usize] = 0;
        sum = sum.wrapping_add(1);
    }
    (acc, highest.wrapping_add(1))
}

/// Writes one RFC 8878 FSE table description (accuracy log, then per-symbol counts with the zero
/// run encoding) in the forward bit order `fse_read_counts_i16` reads.
pub(crate) fn fse_write_desc(counts: [i64; 64], count_len: u64, acc: u64, dst: &mut Vec<u8>) {
    let mut fb: FwdBits = FwdBits { bits: 0, used: 0 };
    fwd_put(dst, &mut fb, acc.wrapping_sub(5), 4);
    let mut remaining: u64 = (1u64 << (acc & 63)).wrapping_add(1);
    let mut s: u64 = 0;
    while remaining > 1 && s < count_len {
        let count: i64 = counts[(s & 63) as usize];
        let value: u64 = count.wrapping_add(1) as u64;
        let n: u64 = log2(remaining).wrapping_add(1);
        let cutoff: u64 = (1u64 << (n & 63)).wrapping_sub(1).wrapping_sub(remaining);
        if value < cutoff {
            fwd_put(dst, &mut fb, value, n.wrapping_sub(1));
        } else if value < (1u64 << (n.wrapping_sub(1) & 63)) {
            fwd_put(dst, &mut fb, value, n.wrapping_sub(1));
            fwd_put(dst, &mut fb, 0, 1);
        } else {
            fwd_put(
                dst,
                &mut fb,
                value
                    .wrapping_sub((1u64 << (n.wrapping_sub(1) & 63)))
                    .wrapping_add(cutoff),
                n.wrapping_sub(1),
            );
            fwd_put(dst, &mut fb, 1, 1);
        }
        if count == -1 {
            remaining = remaining.wrapping_sub(1);
        } else {
            remaining = remaining.wrapping_sub(count as u64);
        }
        s = s.wrapping_add(1);
        if count == 0 {
            let mut z: u64 = 0;
            while s.wrapping_add(z) < count_len && counts[(s.wrapping_add(z) & 63) as usize] == 0 {
                z = z.wrapping_add(1);
            }
            let mut left: u64 = z;
            while left >= 3 {
                fwd_put(dst, &mut fb, 3, 2);
                left = left.wrapping_sub(3);
            }
            fwd_put(dst, &mut fb, left, 2);
            s = s.wrapping_add(z);
        }
    }
    fwd_flush(dst, &mut fb);
}

/// RFC 8878 caps Huffman codes at 11 bits; the tree description's implied last weight relies on it.
pub(crate) const HUF_MAX_BITS: u64 = 11;
