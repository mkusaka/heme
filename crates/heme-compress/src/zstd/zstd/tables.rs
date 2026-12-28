//! `pkg/zstd/zstd/tables.blood`.
use super::*;

/// RFC 8878 §3.1.1.3.2.1. Code `c` covers `base[c] .. base[c] + 2^bits[c]`.
pub(crate) const LL_BASE: [u64; 36] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32, 40, 48, 64,
    128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768, 65536,
];

pub(crate) const LL_BITS: [u64; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10, 11,
    12, 13, 14, 15, 16,
];

pub(crate) const ML_BASE: [u64; 53] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
    28, 29, 30, 31, 32, 33, 34, 35, 37, 39, 41, 43, 47, 51, 59, 67, 83, 99, 131, 259, 515, 1027,
    2051, 4099, 8195, 16387, 32771, 65539,
];

pub(crate) const ML_BITS: [u64; 53] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

/// Invert the short length ranges at compile time. The long ranges start at
/// powers of two (plus 3 for matches), so the encoder uses log2 for those.
pub(crate) const fn fill_length_codes(base: &[u64], bits: &[u64], codes: &mut [u8]) {
    let mut code_next__: u64 = 0;
    while code_next__ < base.len() as u64 {
        let code = code_next__;
        code_next__ += 1;

        let first = base[code as usize];
        if first >= codes.len() as u64 {
            break;
        }
        let end = first + (1u64 << bits[code as usize]);
        let mut length_next__: u64 = first;
        while length_next__ < end {
            let length = length_next__;
            length_next__ += 1;

            codes[length as usize] = code as u8;
        }
    }
}

pub(crate) const LL_CODE_LUT: [u8; 64] = {
    let mut codes = [0u8; 64];
    fill_length_codes(&LL_BASE, &LL_BITS, &mut codes);
    codes
};

pub(crate) const ML_CODE_LUT: [u8; 131] = {
    let mut codes = [0u8; 131];
    fill_length_codes(&ML_BASE, &ML_BITS, &mut codes);
    codes
};

#[inline]
pub(crate) const fn ll_code(length: u64) -> u64 {
    if length < LL_CODE_LUT.len() as u64 {
        return LL_CODE_LUT[length as usize] as u64;
    }
    min_u64(19 + log2(length), 35)
}

#[inline]
pub(crate) const fn ml_code(length: u64) -> u64 {
    if length < ML_CODE_LUT.len() as u64 {
        return ML_CODE_LUT[length as usize] as u64;
    }
    min_u64(36 + log2(length - 3), 52)
}

/// Packs a sequence FSE row: bits 0..31 hold `val_base` (with 3 pre-subtracted for explicit
/// `OF` codes `symbol >= 2` so the fast loop adds `extra` directly), bits 32..39 hold `extra`,
/// bits 40..47 hold `bits`, bits 48..62 hold `base`, and bit 63 marks slow-path entries
/// (`LL` with `extra != 0`, `OF` with `extra <= 1`, or `ML` with `extra != 0 || val_base > 32`).
#[inline]
pub(crate) fn pack_seq_entry(kind: u64, symbol: u64, bits: u64, base: u64) -> u64 {
    let val_base: u64 = if kind == 0 {
        LL_BASE[symbol as usize]
    } else if kind == 1 {
        if symbol >= 2 {
            1u64.wrapping_shl(symbol as u32).wrapping_sub(3)
        } else {
            1u64.wrapping_shl(symbol as u32)
        }
    } else {
        ML_BASE[symbol as usize]
    };
    let extra: u64 = if kind == 0 {
        LL_BITS[symbol as usize]
    } else if kind == 1 {
        symbol
    } else {
        ML_BITS[symbol as usize]
    };
    let slow: u64 = if (kind == 0 && extra != 0)
        || (kind == 1 && extra <= 1)
        || (kind == 2 && (extra != 0 || val_base > 32))
    {
        1u64 << 63u64
    } else {
        0
    };
    val_base | (extra << 32) | (bits << 40) | (base << 48) | slow
}

/// Precomputed RFC 8878 §3.1.1.3.2.2 predefined sequence tables (verified in `zstd_tests`).
pub(crate) const PREDEF_LL: [u64; 64] = [
    0x40000000000,
    0x10040000000000,
    0x20050000000001,
    0x50000000003,
    0x50000000004,
    0x50000000006,
    0x50000000007,
    0x50000000009,
    0x5000000000a,
    0x5000000000c,
    0x6000000000e,
    0x8000050100000010,
    0x8000050100000014,
    0x8000050100000016,
    0x800005020000001c,
    0x8000050300000020,
    0x8000050400000030,
    0x8020050600000040,
    0x8000050700000080,
    0x8000060800000100,
    0x8000060a00000400,
    0x8000060c00001000,
    0x20040000000000,
    0x40000000001,
    0x50000000002,
    0x20050000000004,
    0x50000000005,
    0x20050000000007,
    0x50000000008,
    0x2005000000000a,
    0x5000000000b,
    0x6000000000d,
    0x8020050100000010,
    0x8000050100000012,
    0x8020050100000016,
    0x8000050200000018,
    0x8020050300000020,
    0x8000050300000028,
    0x8000040600000040,
    0x8010040600000040,
    0x8020050700000080,
    0x8000060900000200,
    0x8000060b00000800,
    0x30040000000000,
    0x10040000000001,
    0x20050000000002,
    0x20050000000003,
    0x20050000000005,
    0x20050000000006,
    0x20050000000008,
    0x20050000000009,
    0x2005000000000b,
    0x2005000000000c,
    0x6000000000f,
    0x8020050100000012,
    0x8020050100000014,
    0x8020050200000018,
    0x802005020000001c,
    0x8020050300000028,
    0x8020050400000030,
    0x8000061000010000,
    0x8000060f00008000,
    0x8000060e00004000,
    0x8000060d00002000,
];

pub(crate) const PREDEF_OF: [u64; 32] = [
    0x8000050000000001,
    0x4060000003d,
    0x509000001fd,
    0x50f00007ffd,
    0x515001ffffd,
    0x50300000005,
    0x4070000007d,
    0x50c00000ffd,
    0x5120003fffd,
    0x517007ffffd,
    0x5050000001d,
    0x408000000fd,
    0x50e00003ffd,
    0x514000ffffd,
    0x50200000001,
    0x1004070000007d,
    0x50b000007fd,
    0x5110001fffd,
    0x516003ffffd,
    0x5040000000d,
    0x100408000000fd,
    0x50d00001ffd,
    0x5130007fffd,
    0x8000050100000002,
    0x1004060000003d,
    0x50a000003fd,
    0x5100000fffd,
    0x51c0ffffffd,
    0x51b07fffffd,
    0x51a03fffffd,
    0x51901fffffd,
    0x51800fffffd,
];

pub(crate) const PREDEF_ML: [u64; 64] = [
    0x60000000003,
    0x40000000004,
    0x20050000000005,
    0x50000000006,
    0x50000000008,
    0x50000000009,
    0x5000000000b,
    0x6000000000d,
    0x60000000010,
    0x60000000013,
    0x60000000016,
    0x60000000019,
    0x6000000001c,
    0x6000000001f,
    0x8000060000000022,
    0x8000060100000025,
    0x8000060100000029,
    0x800006020000002f,
    0x800006030000003b,
    0x8000060400000053,
    0x8000060700000083,
    0x8000060900000203,
    0x10040000000004,
    0x40000000005,
    0x20050000000006,
    0x50000000007,
    0x20050000000009,
    0x5000000000a,
    0x6000000000c,
    0x6000000000f,
    0x60000000012,
    0x60000000015,
    0x60000000018,
    0x6000000001b,
    0x6000000001e,
    0x8000060000000021,
    0x8000060100000023,
    0x8000060100000027,
    0x800006020000002b,
    0x8000060300000033,
    0x8000060400000043,
    0x8000060500000063,
    0x8000060800000103,
    0x20040000000004,
    0x30040000000004,
    0x10040000000005,
    0x20050000000007,
    0x20050000000008,
    0x2005000000000a,
    0x2005000000000b,
    0x6000000000e,
    0x60000000011,
    0x60000000014,
    0x60000000017,
    0x6000000001a,
    0x6000000001d,
    0x60000000020,
    0x8000061000010003,
    0x8000060f00008003,
    0x8000060e00004003,
    0x8000060d00002003,
    0x8000060c00001003,
    0x8000060b00000803,
    0x8000060a00000403,
];

pub(crate) const LL_PACK: [u64; 64] = [
    0x0,
    0x1,
    0x2,
    0x3,
    0x4,
    0x5,
    0x6,
    0x7,
    0x8,
    0x9,
    0xa,
    0xb,
    0xc,
    0xd,
    0xe,
    0xf,
    0x8000000100000010,
    0x8000000100000012,
    0x8000000100000014,
    0x8000000100000016,
    0x8000000200000018,
    0x800000020000001c,
    0x8000000300000020,
    0x8000000300000028,
    0x8000000400000030,
    0x8000000600000040,
    0x8000000700000080,
    0x8000000800000100,
    0x8000000900000200,
    0x8000000a00000400,
    0x8000000b00000800,
    0x8000000c00001000,
    0x8000000d00002000,
    0x8000000e00004000,
    0x8000000f00008000,
    0x8000001000010000,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
];

pub(crate) const OF_PACK: [u64; 64] = [
    0x8000000000000001,
    0x8000000100000002,
    0x200000001,
    0x300000005,
    0x40000000d,
    0x50000001d,
    0x60000003d,
    0x70000007d,
    0x8000000fd,
    0x9000001fd,
    0xa000003fd,
    0xb000007fd,
    0xc00000ffd,
    0xd00001ffd,
    0xe00003ffd,
    0xf00007ffd,
    0x100000fffd,
    0x110001fffd,
    0x120003fffd,
    0x130007fffd,
    0x14000ffffd,
    0x15001ffffd,
    0x16003ffffd,
    0x17007ffffd,
    0x1800fffffd,
    0x1901fffffd,
    0x1a03fffffd,
    0x1b07fffffd,
    0x1c0ffffffd,
    0x1d1ffffffd,
    0x1e3ffffffd,
    0x1f7ffffffd,
    141733920768,
    150323855360,
    163208757248,
    184683593728,
    223338299392,
    158913789952,
    438086664192,
    717259538432,
    1271310319616,
    2375116914688,
    4578435137536,
    8980776615936,
    17781164605440,
    35377645617152,
    70566312673280,
    140939351818240,
    281681135140864,
    563160406818816,
    1126114655207424,
    2252018857017344,
    4503822965669888,
    9007426888007680,
    18014630437715968,
    36029033242165248,
    72057834556096512,
    144115432888991744,
    288230625259814912,
    576461005706493952,
    1152921762304884736,
    2305843271206699008,
    4611686284715360256,
    9223372307437715456,
];

pub(crate) const ML_PACK: [u64; 64] = [
    0x3,
    0x4,
    0x5,
    0x6,
    0x7,
    0x8,
    0x9,
    0xa,
    0xb,
    0xc,
    0xd,
    0xe,
    0xf,
    0x10,
    0x11,
    0x12,
    0x13,
    0x14,
    0x15,
    0x16,
    0x17,
    0x18,
    0x19,
    0x1a,
    0x1b,
    0x1c,
    0x1d,
    0x1e,
    0x1f,
    0x20,
    0x8000000000000021,
    0x8000000000000022,
    0x8000000100000023,
    0x8000000100000025,
    0x8000000100000027,
    0x8000000100000029,
    0x800000020000002b,
    0x800000020000002f,
    0x8000000300000033,
    0x800000030000003b,
    0x8000000400000043,
    0x8000000400000053,
    0x8000000500000063,
    0x8000000700000083,
    0x8000000800000103,
    0x8000000900000203,
    0x8000000a00000403,
    0x8000000b00000803,
    0x8000000c00001003,
    0x8000000d00002003,
    0x8000000e00004003,
    0x8000000f00008003,
    0x8000001000010003,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
    0x0,
];

/// Validates normalized counts and spreads FSE symbols into stack scratch arrays (shared by
/// custom sequence tables and FSE-compressed Huffman weight headers).
pub(crate) fn fse_spread(
    counts: [i64; 64],
    count_len: u64,
    accuracy: u64,
    max_acc: u64,
    syms: &mut [u8; 512],
    next: &mut [u64; 64],
) -> Result<(), Error> {
    if accuracy < 5 || accuracy > max_acc || count_len > 64 {
        return Err(Error::Corrupt);
    }
    let size: u64 = 1u64 << (accuracy & 15);
    if size > 512 {
        return Err(Error::Corrupt);
    }
    let mut sum: u64 = 0;
    let mut active: u64 = 0;
    for s in 0..count_len {
        let c: i64 = counts[(s & 63) as usize];
        if c < -1 || c > size as i64 {
            return Err(Error::Corrupt);
        }
        if c != 0 {
            active = active.wrapping_add(1);
        }
        sum = sum.wrapping_add((if c == -1 { 1 } else { c as u64 }));
    }
    if sum != size || active < 2 {
        return Err(Error::Corrupt);
    }
    let mut high: u64 = size;
    for s in 0..count_len {
        let c: i64 = counts[(s & 63) as usize];
        if c == -1 {
            high = high.wrapping_sub(1);
            syms[(high & 511) as usize] = s as u8;
            next[(s & 63) as usize] = 1;
        } else {
            next[(s & 63) as usize] = c as u64;
        }
    }
    let step: u64 = (size >> 1u64).wrapping_add((size >> 3u64)).wrapping_add(3);
    let mask: u64 = size.wrapping_sub(1);
    let mut pos: u64 = 0;
    for s in 0..count_len {
        let c: i64 = counts[(s & 63) as usize];
        if c > 0 {
            let sb: u8 = s as u8;
            for _i in 0..c as u64 {
                syms[(pos & 511) as usize] = sb;
                pos = pos.wrapping_add(step) & mask;
                while pos >= high {
                    pos = pos.wrapping_add(step) & mask;
                }
            }
        }
    }
    if pos != 0 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// For each distance 1..15, repeat the match seed across a vector. The next
/// vector starts 16 bytes later in the same period. Row zero is unused.
pub(crate) const fn overlap_indices(advance: u64) -> [u8; 256] {
    let mut indices = [0u8; 256];
    let mut distance_next__: u64 = 1;
    while distance_next__ < 16u64 {
        let distance = distance_next__;
        distance_next__ += 1;

        let mut lane_next__: u64 = 0;
        while lane_next__ < 16u64 {
            let lane = lane_next__;
            lane_next__ += 1;

            indices[(distance * 16 + lane) as usize] = ((advance + lane) % distance) as u8;
        }
    }
    indices
}

pub(crate) const OVERLAP_IDX0: [u8; 256] = overlap_indices(0);

pub(crate) const OVERLAP_STEP16: [u8; 256] = overlap_indices(16);
