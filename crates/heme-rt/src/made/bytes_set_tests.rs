//! Translated from `std.bytes_set_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_ALL: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::range(0, 255));

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_ASCII_ALPHA_NUM: std::sync::LazyLock<ByteSet> = std::sync::LazyLock::new(|| {
    rt::ByteSet::union(
        rt::ByteSet::union(
            rt::ByteSet::range(b'a', b'z'),
            rt::ByteSet::range(b'A', b'Z'),
        ),
        rt::ByteSet::range(b'0', b'9'),
    )
});

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_ASCII_DIGIT: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::range(b'0', b'9'));

// std/bytes/set_tests.blood
#[cfg(test)]
/// >8 distinct high-nibble rows (10 rows), but only 2 distinct low-nibble columns (`lo = 0` and
/// `lo = 1`), exercising column-equivalence-class `ByteSetMode.NibbleLut` packing.
#[cfg(test)]
pub static SET_COL_PACKED: std::sync::LazyLock<ByteSet> = std::sync::LazyLock::new(|| {
    rt::ByteSet::of(&[
        0x00, 0x11, 0x20, 0x21, 0x30, 0x41, 0x50, 0x51, 0x60, 0x71, 0x80, 0x81, 0x90, 0xa1, 0xb0,
        0xb1, 0xc0, 0xd1, 0xe0, 0xf1,
    ])
});

// std/bytes/set_tests.blood
#[cfg(test)]
/// 16 bytes with distinct high AND low nibbles (`0x00, 0x11, 0x22, ..., 0xFF`): 16 distinct rows
/// and 16 distinct columns, forcing `ByteSetMode.Bitmap`.
#[cfg(test)]
pub static SET_DIAGONAL: std::sync::LazyLock<ByteSet> = std::sync::LazyLock::new(|| {
    rt::ByteSet::of(&[
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ])
});

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_DUAL: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::of(b"\r\n"));

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_EMPTY: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::new());

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_HTTP_DELIM: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::of(b"()<>@,;:\\\"/[]?={} \t"));

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_JSON_ESCAPE: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::ascii_ctrl_or(b"\"\\"));

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_SINGLE: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::of(b"\n"));

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SET_WIN_PATH_INVALID: std::sync::LazyLock<ByteSet> =
    std::sync::LazyLock::new(|| rt::ByteSet::ascii_ctrl_or(b"<>:\"/\\|?*"));

// std/bytes/set_tests.blood
#[cfg(test)]
/// Counts how many of the 256 possible byte values belong to `set`.
#[cfg(test)]
pub(crate) fn count_members(set: ByteSet) -> u64 {
    let mut n: u64 = 0;
    for b in 0u64..256 {
        if set.contains(b as u8) {
            n += 1;
        }
    }
    n
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// Verifies that `set`'s nibble LUTs match `contains` for all 256 byte values whenever `mode`
/// is not `Bitmap`.
#[cfg(test)]
pub(crate) fn lut_matches_all_256(set: ByteSet) -> bool {
    let _budget = AllocBudget::new(0);
    let (lo_lut, hi_lut) = set.nibble_luts();
    for b in 0u64..256 {
        let byte: u8 = b as u8;
        let in_bm: bool = set.contains(byte);
        let in_lut: bool =
            (lo_lut[(byte & 15) as u64 as usize] & hi_lut[(byte >> 4u8) as u64 as usize]) != 0;
        if in_bm != in_lut {
            return false;
        }
    }
    true
}

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn zero_alloc_builders() -> bool {
    let _budget = AllocBudget::new(0);
    let e: ByteSet = rt::ByteSet::new();
    let s1: ByteSet = rt::ByteSet::of(b"ab");
    let s2: ByteSet = rt::ByteSet::range(b'a', b'b');
    let u: ByteSet = rt::ByteSet::union(rt::ByteSet::of(b"b"), rt::ByteSet::of(b"a"));
    let ctrl: ByteSet = rt::ByteSet::ascii_ctrl_or(b"\"\\");
    let e_bm: [u64; 4] = e.bitmap();
    let rebuilt_win =
        rt::ByteSet::from_bitmap((*rt::bytes_set_tests::SET_WIN_PATH_INVALID).bitmap());
    let rebuilt_col = rt::ByteSet::from_bitmap((*rt::bytes_set_tests::SET_COL_ONLY).bitmap());
    let rebuilt_diag = rt::ByteSet::from_bitmap((*rt::bytes_set_tests::SET_DIAGONAL).bitmap());
    let (diag_lo, diag_hi) = (*rt::bytes_set_tests::SET_DIAGONAL).nibble_luts();
    for i in 0u64..16 {
        if diag_lo[i as usize] != 0 || diag_hi[i as usize] != 0 {
            return false;
        }
    }
    assert!(rebuilt_col.mode() == ByteSetMode::NibbleLut);
    assert!(rt::bytes_set_tests::lut_matches_all_256(rebuilt_col));
    rebuilt_win == (*rt::bytes_set_tests::SET_WIN_PATH_INVALID)
        && rebuilt_col == (*rt::bytes_set_tests::SET_COL_ONLY)
        && rebuilt_diag == (*rt::bytes_set_tests::SET_DIAGONAL)
        && e.mode() == ByteSetMode::Empty
        && e_bm[0] == 0
        && e_bm[1] == 0
        && e_bm[2] == 0
        && e_bm[3] == 0
        && s1 == s2
        && s2 == u
        && ctrl == (*rt::bytes_set_tests::SET_JSON_ESCAPE)
        && ctrl.contains(b'"')
        && ctrl.contains(b'\\')
        && ctrl.contains(0)
        && ctrl.contains(31)
        && !ctrl.contains(b' ')
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// Differential check of `find_first`, `find_first_not`, and `contains_any` against the scalar
/// oracle across empty slices, sampled SIMD-boundary lengths in `1..=140`, unaligned start
/// offsets, and planted hits/misses.
#[cfg(test)]
pub(crate) fn check_set_against_oracle(set: ByteSet, non_member: u8, member: u8, kind: SetKind) {
    // Empty slice and out-of-range `from`.
    // Empty slice and out-of-range `from`.
    let empty: [u8; 0] = [];
    let (ef, efn, eany) = rt::bytes_set_tests::zero_alloc_queries(set, &empty, 0);
    assert!(ef == rt::bytes_set_tests::oracle_find_first(set, &empty, 0));
    assert!(efn == rt::bytes_set_tests::oracle_find_first_not(set, &empty, 0));
    assert!(eany == rt::bytes_set_tests::oracle_contains_any(set, &empty));
    assert!(set.find_first(&empty, 5) == None);
    assert!(set.find_first_not(&empty, 5) == None);
    // Sampled lengths in 1..=140 covering short tails and every SIMD boundary, with a single planted hit/miss.
    // Sampled lengths in 1..=140 covering short tails and every SIMD boundary, with a single planted hit/miss.
    let mut buf: [u8; 140] = [non_member; 140];
    let lengths: [u64; 18] = [
        1, 2, 7, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64, 65, 95, 96, 128, 140,
    ];
    for li in 0..lengths.len() as u64 {
        let n: u64 = lengths[li as usize];
        let view = &buf[..n as usize];
        // Baseline filled with `non_member` (or `member` for `SetKind.Full`).
        // Baseline filled with `non_member` (or `member` for `SetKind.Full`).
        let (f0, fn0, any0) = rt::bytes_set_tests::zero_alloc_queries(set, view, 0);
        assert!(f0 == rt::bytes_set_tests::oracle_find_first(set, view, 0));
        assert!(fn0 == rt::bytes_set_tests::oracle_find_first_not(set, view, 0));
        assert!(any0 == rt::bytes_set_tests::oracle_contains_any(set, view));
        assert!(set.find_first(view, n) == None);
        assert!(set.find_first_not(view, n) == None);
        assert!(set.find_first(view, n + 7) == None);
        assert!(set.find_first_not(view, n + 7) == None);
        if matches!(kind, SetKind::Partial) {
            // Plant a single member at start, middle, and last positions, plus unaligned `from`.
            // Plant a single member at start, middle, and last positions, plus unaligned `from`.
            let positions: [u64; 4] = [0, n / 2, if n > 1 { n - 2 } else { 0 }, n - 1];
            for pi in 0..positions.len() as u64 {
                let pos: u64 = positions[pi as usize];
                buf[pos as usize] = member;
                let sview = &buf[..n as usize];
                let froms: [u64; 5] = [0, 1, 7, 17, pos];
                for fi in 0..froms.len() as u64 {
                    let from: u64 = froms[fi as usize];
                    let (f, fn_, any) = rt::bytes_set_tests::zero_alloc_queries(set, sview, from);
                    assert!(f == rt::bytes_set_tests::oracle_find_first(set, sview, from));
                    assert!(fn_ == rt::bytes_set_tests::oracle_find_first_not(set, sview, from));
                    assert!(any == rt::bytes_set_tests::oracle_contains_any(set, sview));
                }
                buf[pos as usize] = non_member;
            }
        }
    }
    // Inverted check: fill with `member` and (for `Partial`) plant `non_member` to stress `find_first_not`.
    // Inverted check: fill with `member` and (for `Partial`) plant `non_member` to stress `find_first_not`.
    if !matches!(kind, SetKind::Empty) {
        let mut filled: [u8; 140] = [member; 140];
        for li in 0..lengths.len() as u64 {
            let n: u64 = lengths[li as usize];
            let view_all = &filled[..n as usize];
            for &from in [0u64, 1u64, 15u64, 33u64, 65u64].iter() {
                let (fa, fna, anya) = rt::bytes_set_tests::zero_alloc_queries(set, view_all, from);
                assert!(fa == rt::bytes_set_tests::oracle_find_first(set, view_all, from));
                assert!(fna == rt::bytes_set_tests::oracle_find_first_not(set, view_all, from));
                assert!(anya == rt::bytes_set_tests::oracle_contains_any(set, view_all));
            }
            if matches!(kind, SetKind::Partial) {
                let pos: u64 = n - 1;
                filled[pos as usize] = non_member;
                let view_miss = &filled[..n as usize];
                for &from in [0u64, 1u64, 15u64, 33u64, 65u64].iter() {
                    assert!(
                        set.find_first_not(view_miss, from)
                            == rt::bytes_set_tests::oracle_find_first_not(set, view_miss, from)
                    );
                }
                filled[pos as usize] = member;
            }
        }
    }
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// Simple scalar reference oracle for `contains_any`.
#[cfg(test)]
pub(crate) fn oracle_contains_any(set: ByteSet, data: &[u8]) -> bool {
    match rt::bytes_set_tests::oracle_find_first(set, data, 0) {
        Some(_) => true,
        None => false,
    }
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// Simple scalar reference oracle for `find_first`.
#[cfg(test)]
pub(crate) fn oracle_find_first(set: ByteSet, data: &[u8], from: u64) -> Option<u64> {
    if from >= data.len() as u64 {
        return None;
    }
    for i in from..data.len() as u64 {
        if set.contains(data[i as usize]) {
            return Some(i);
        }
    }
    None
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// Simple scalar reference oracle for `find_first_not`.
#[cfg(test)]
pub(crate) fn oracle_find_first_not(set: ByteSet, data: &[u8], from: u64) -> Option<u64> {
    if from >= data.len() as u64 {
        return None;
    }
    for i in from..data.len() as u64 {
        if !set.contains(data[i as usize]) {
            return Some(i);
        }
    }
    None
}

// std/bytes/set_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn zero_alloc_queries(
    set: ByteSet,
    data: &[u8],
    from: u64,
) -> (Option<u64>, Option<u64>, bool) {
    let _budget = AllocBudget::new(0);
    let f: Option<u64> = set.find_first(data, from);
    let fn_: Option<u64> = set.find_first_not(data, from);
    let any: bool = set.contains_any(data);
    (f, fn_, any)
}

// std/bytes/set_tests.blood
#[cfg(test)]
/// 9 distinct non-zero high-nibble row masks (`1..=9`) across 4 low-nibble columns (`0..=3`),
/// forcing `from_bitmap` past `try_pack_rows` into `try_pack_cols` (`ByteSetMode.NibbleLut`).
#[cfg(test)]
pub static SET_COL_ONLY: std::sync::LazyLock<ByteSet> = std::sync::LazyLock::new(|| {
    rt::ByteSet::from_bitmap([0x0004_0003_0002_0001, 0x0008_0007_0006_0005, 0x0009, 0])
});
