//! Translated from `std.bytes_ops_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static BYTES_OPS_CONST_EDGES_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_ops_tests::bytes_ops_const_edges());

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FIND_BYTE_CONST_PROBE_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_ops_tests::find_byte_const_probe());

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_find_pos(
    buf: &mut Vec<u8>,
    from: u64,
    to: u64,
    slack: u64,
    pos: u64,
    a: u8,
    b: u8,
    c: u8,
) {
    buf[pos as usize] = c;
    let v = &buf[..(to + slack) as usize];
    assert_eq!(rt::bytes::find_byte(v, from, to, c), pos);
    assert_eq!(rt::bytes::find_byte2(v, from, to, a, c), pos);
    assert_eq!(rt::bytes::find_byte3(v, from, to, a, b, c), pos);
    buf[pos as usize] = 0x41;
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_byte_non_needle(a: u8, b: u8, c: u8) -> u8 {
    let mut fill: u8 = a ^ 0x55;
    while fill == a || fill == b || fill == c {
        fill = fill.wrapping_add(1);
    }
    fill
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_byte_scalar_ref(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    let mut i: u64 = from;
    while i < to {
        let ch: u8 = buf[i as usize];
        if ch == a || ch == b || ch == c {
            return i;
        }
        i += 1;
    }
    to
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_byte_xorshift(x0: u64) -> u64 {
    let x: u64 = x0 ^ (x0 << 13u64);
    let y: u64 = x ^ (x >> 7u64);
    y ^ (y << 17u64)
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static COUNT_AND_RFIND_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_ops_tests::count_and_rfind_const_probe());

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static FIND_SHORT_EQ_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_ops_tests::find_short_eq_const_ok());

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bytes_ops_const_edges() -> bool {
    let a: [u8; 132] = [0x80; 132];
    let b: [u8; 132] = [0x80; 132];
    let mut c: [u8; 132] = [0x80; 132];
    c[131] = 0x81;
    let mut d: [u8; 132] = [0x80; 132];
    d[96] = 0xff;
    let a2: [u8; 260] = [0x80; 260];
    let b2: [u8; 260] = [0x80; 260];
    let mut c2: [u8; 260] = [0x80; 260];
    c2[224] = 0x81;
    let mut d2: [u8; 260] = [0x80; 260];
    d2[259] = 0xff;
    rt::bytes::common_prefix_len(&a[..132], &b[..132]) == 132
        && rt::bytes::eq(&a[..132], &b[..132])
        && rt::bytes::common_prefix_len(&a[..132], &c[..132]) == 131
        && !rt::bytes::eq(&a[..132], &c[..132])
        && rt::bytes::common_prefix_len(&a[..132], &d[..132]) == 96
        && rt::bytes::find(&a[..132], 0, 132, &[0x80, 0x80, 0x80, 0x81]) == 132
        && rt::bytes::find(&c[..132], 0, 132, &[0x80, 0x80, 0x80, 0x81]) == 128
        && rt::bytes::common_prefix_len(&a2[..260], &b2[..260]) == 260
        && rt::bytes::eq(&a2[..260], &b2[..260])
        && rt::bytes::common_prefix_len(&a2[..260], &c2[..260]) == 224
        && !rt::bytes::eq(&a2[..260], &c2[..260])
        && rt::bytes::common_prefix_len(&a2[..260], &d2[..260]) == 259
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_byte_const_probe() -> bool {
    let small: [u8; 15] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut big: [u8; 900] = [0x41; 900];
    big[29] = 0x22;
    big[35] = 0x09;
    big[271] = 0x5c;
    big[272] = 0x0a;
    big[310] = 0x11;
    big[311] = 0x12;
    big[550] = 0xfe;
    big[600] = 0xff;
    big[800] = 0x00;
    big[78] = 0x31;
    big[92] = 0x32;
    big[93] = 0x33;
    big[94] = 0x39;
    big[108] = 0x34;
    big[109] = 0x35;
    big[110] = 0x3a;
    big[124] = 0x36;
    big[125] = 0x37;
    big[126] = 0x38;
    big[45] = 0x42;
    big[49] = 0x43;
    big[60] = 0x44;
    big[156] = 0x45;
    big[157] = 0x46;
    big[158] = 0x47;
    big[286] = 0x48;
    big[287] = 0x49;
    big[288] = 0x4a;
    rt::bytes::find_byte(b"", 0, 0, 0) == 0
        && rt::bytes::find_byte(&small[..15], 0, 15, 15) == 14
        && rt::bytes::find_byte2(&small[..15], 0, 15, 16, 12) == 11
        && rt::bytes::find_byte3(&small[..15], 0, 7, 8, 9, 10) == 7
        && rt::bytes::find_byte2(&big[..900], 0, 303, 0x09, 0x5c) == 35
        && rt::bytes::find_byte(&big[..900], 0, 303, 0x0a) == 272
        && rt::bytes::find_byte(&big[..900], 0, 304, 0x0a) == 272
        && rt::bytes::find_byte(&big[..900], 0, 303, 0x11) == 303
        && rt::bytes::find_byte2(&big[..900], 0, 336, 0x12, 0x11) == 310
        && rt::bytes::find_byte(&big[..900], 0, 336, 0xfe) == 336
        && rt::bytes::find_byte2(&big[..900], 0, 337, 0x12, 0x11) == 310
        && rt::bytes::find_byte(&big[..900], 0, 600, 0xfe) == 550
        && rt::bytes::find_byte(&big[..900], 0, 900, 0xfe) == 550
        && rt::bytes::find_byte3(&big[..900], 30, 801, 0x22, 0x00, 0x7f) == 800
        && rt::bytes::find_byte3(&big[..900], 30, 800, 0x22, 0x00, 0x7f) == 800
        && rt::bytes::find_byte(&big[..900], 30, 79, 0x31) == 78
        && rt::bytes::find_byte(&big[..900], 30, 78, 0x31) == 78
        && rt::bytes::find_byte(&big[..900], 30, 79, 0x22) == 79
        && rt::bytes::find_byte(&big[..900], 30, 93, 0x32) == 92
        && rt::bytes::find_byte(&big[..900], 30, 92, 0x32) == 92
        && rt::bytes::find_byte(&big[..900], 30, 94, 0x33) == 93
        && rt::bytes::find_byte(&big[..900], 30, 94, 0x22) == 94
        && rt::bytes::find_byte(&big[..900], 30, 95, 0x39) == 94
        && rt::bytes::find_byte(&big[..900], 30, 109, 0x34) == 108
        && rt::bytes::find_byte(&big[..900], 30, 110, 0x35) == 109
        && rt::bytes::find_byte(&big[..900], 30, 110, 0x22) == 110
        && rt::bytes::find_byte(&big[..900], 30, 111, 0x3a) == 110
        && rt::bytes::find_byte(&big[..900], 30, 125, 0x36) == 124
        && rt::bytes::find_byte(&big[..900], 30, 126, 0x37) == 125
        && rt::bytes::find_byte(&big[..900], 30, 126, 0x22) == 126
        && rt::bytes::find_byte(&big[..900], 30, 127, 0x38) == 126
        && rt::bytes::find_byte(&big[..900], 30, 126, 0x38) == 126
        && rt::bytes::find_byte(&big[..900], 30, 127, 0x22) == 127
        && rt::bytes::find_byte(&big[..900], 30, 46, 0x42) == 45
        && rt::bytes::find_byte(&big[..900], 30, 45, 0x42) == 45
        && rt::bytes::find_byte(&big[..900], 30, 46, 0x22) == 46
        && rt::bytes::find_byte(&big[..900], 30, 50, 0x43) == 49
        && rt::bytes::find_byte(&big[..900], 30, 49, 0x43) == 49
        && rt::bytes::find_byte(&big[..900], 30, 50, 0x22) == 50
        && rt::bytes::find_byte(&big[..900], 30, 61, 0x44) == 60
        && rt::bytes::find_byte(&big[..900], 30, 60, 0x44) == 60
        && rt::bytes::find_byte(&big[..900], 30, 61, 0x22) == 61
        && rt::bytes::find_byte(&big[..900], 30, 157, 0x45) == 156
        && rt::bytes::find_byte(&big[..900], 30, 156, 0x45) == 156
        && rt::bytes::find_byte(&big[..900], 30, 157, 0x22) == 157
        && rt::bytes::find_byte(&big[..900], 30, 158, 0x46) == 157
        && rt::bytes::find_byte(&big[..900], 30, 157, 0x46) == 157
        && rt::bytes::find_byte(&big[..900], 30, 158, 0x22) == 158
        && rt::bytes::find_byte(&big[..900], 30, 159, 0x47) == 158
        && rt::bytes::find_byte(&big[..900], 30, 158, 0x47) == 158
        && rt::bytes::find_byte(&big[..900], 30, 159, 0x22) == 159
        && rt::bytes::find_byte(&big[..900], 0, 287, 0x48) == 286
        && rt::bytes::find_byte(&big[..900], 0, 286, 0x48) == 286
        && rt::bytes::find_byte(&big[..900], 0, 288, 0x49) == 287
        && rt::bytes::find_byte(&big[..900], 0, 287, 0x49) == 287
        && rt::bytes::find_byte(&big[..900], 0, 289, 0x4a) == 288
        && rt::bytes::find_byte(&big[..900], 0, 288, 0x4a) == 288
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn count_and_rfind_const_probe() -> bool {
    let a: [u8; 600] = [0x0a; 600];
    let mut b: [u8; 600] = [0x61; 600];
    b[0] = 0xff;
    b[33] = 0xff;
    b[599] = 0x80;
    rt::bytes::count_byte(&a[..0], 0x0a) == 0
        && rt::bytes::count_byte(&a[..7], 0x0a) == 7
        && rt::bytes::count_byte(&a[..8], 0x0a) == 8
        && rt::bytes::count_byte(&a[..15], 0x0a) == 15
        && rt::bytes::count_byte(&a[..31], 0x0a) == 31
        && rt::bytes::count_byte(&a[..64], 0x0a) == 64
        && rt::bytes::count_byte(&a[1..599], 0x0a) == 598
        && rt::bytes::count_byte(&b[..600], 0x0a) == 0
        && rt::bytes::rfind_byte(&b[..600], 0xff) == Some(33)
        && rt::bytes::rfind_byte(&b[..33], 0xff) == Some(0)
        && matches!(rt::bytes::rfind_byte(&b[1..33], 0xff), None)
        && rt::bytes::rfind_byte(&b[..600], 0x80) == Some(599)
        && rt::bytes::rfind_byte(&b[..15], 0xff) == Some(0)
        && rt::bytes::rfind_byte(&b[..7], 0xff) == Some(0)
}

// std/bytes/ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn find_short_eq_const_ok() -> bool {
    let s: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_-");
    let bad: Str = Str::lit("abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_+");
    let b = s.as_bytes();
    let bb = bad.as_bytes();
    let u: Str = Str::lit("a\u{00e9}b\u{20ac}c");
    rt::bytes::find(b, 0, 15, b"o") == 14
        && rt::bytes::find(b, 0, 16, b"p") == 15
        && rt::bytes::find(b, 0, 16, b"q") == 16
        && rt::bytes::find(b, 3, 5, b"de") == 3
        && rt::bytes::find(b, 3, 5, b"df") == 5
        && rt::bytes::find(b, 2, 30, b"xyz") == 23
        && rt::bytes::find(b, 0, 35, b"45678") == 30
        && rt::bytes::find(b, 0, 36, b"56789") == 31
        && rt::bytes::find(b, 1, 17, b"bcdefghijklmnopq") == 1
        && rt::bytes::find(b, 1, 18, b"bcdefghijklmnopqr") == 1
        && rt::bytes::find(b, 1, 18, b"bcdefghijklmnopqR") == 18
        && rt::bytes::find(b, 0, 64, b) == 0
        && rt::bytes::find(b, 0, 64, bb) == 64
        && rt::bytes::find(b, 20, 50, b"0123456789ABCDEFG") == 26
        && rt::bytes::find(b, 20, 50, b"0123456789XBCDEFG") == 50
        && rt::bytes::find(b, 0, 64, b"0123456789ABCDEFG") == 26
        && s.contains("")
        && s.contains(&*s)
        && !s.contains(&*bad)
        && !"abc".contains(&*s)
        && rt::text::find_sub_in(&u, 2, 5, "b") == Some(3)
        && matches!(rt::text::find_sub_in(&u, 2, 3, "b"), None)
}
