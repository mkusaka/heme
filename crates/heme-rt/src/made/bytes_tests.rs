//! Translated from `std.bytes_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_ascii_err(dirty: &[u8]) -> Option<u64> {
    let _budget = AllocBudget::new(0);
    rt::bytes_tests::to_str_ascii_err_at(dirty)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_ascii_heap_one(xs: &[u8]) -> Result<Str, Malformed> {
    let _budget = AllocBudget::new(1);
    rt::bytes::to_str_ascii(xs)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_ascii_sso(empty: &Bytes, small: &Bytes) -> Result<(Str, Str), Malformed> {
    let _budget = AllocBudget::new(0);
    Ok((
        rt::bytes::bytes_::to_str_ascii(empty)?,
        rt::bytes::to_str_ascii(small)?,
    ))
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_bytes_into_str(b: Bytes) -> Result<Str, Malformed> {
    let _budget = AllocBudget::new(0);
    rt::bytes_into_str(b)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_bytes_into_str_err(b: Bytes) -> Option<u64> {
    let _budget = AllocBudget::new(0);
    rt::bytes_tests::into_str_err_at(b)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_bytes_into_str_zero_copy(b: Bytes) -> Result<Str, Malformed> {
    let _budget = AllocBudget::new(0);
    rt::bytes_into_str(b)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_find_any(hay: &[u8], n1: &[u8], n2: &[u8], n3: &[u8]) -> (u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    (
        rt::bytes::find(hay, 0, hay.len() as u64, n1),
        rt::bytes::find(hay, 0, hay.len() as u64, n2),
        rt::bytes::find(hay, 0, hay.len() as u64, n3),
    )
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_is_ascii(clean: &[u8], dirty: &[u8]) -> (bool, bool) {
    let _budget = AllocBudget::new(0);
    (rt::bytes::is_ascii(clean), rt::bytes::is_ascii(dirty))
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_of_str_empty() -> Vec<u8> {
    let _budget = AllocBudget::new(0);
    "".as_bytes().to_vec()
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_of_str_one(s: &str) -> Vec<u8> {
    let _budget = AllocBudget::new(1);
    s.as_bytes().to_vec()
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_push_bulk(b: &mut Bytes, xs: &[u8]) {
    let _budget = AllocBudget::new(1);
    rt::push_bytes(b, xs);
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_push_i64(b: &mut Bytes, x: i64) {
    let _budget = AllocBudget::new(0);
    rt::bytes::bytes_::push_i64(b, x);
}

// std/bytes_tests.blood
#[cfg(test)]
/// Fits in 18 spare bytes (below the 20-byte fast-path threshold) without reallocating.
#[cfg(test)]
pub(crate) fn budget_push_int_tight(b: &mut Bytes) {
    let _budget = AllocBudget::new(0);
    rt::bytes::bytes_::push_u64(b, 12345);
    rt::push_byte(b, b',');
    rt::bytes::bytes_::push_i64(b, -6789);
    rt::push_byte(b, b',');
    rt::bytes::bytes_::push_i64(b, 42);
    rt::push_byte(b, b',');
    rt::bytes::bytes_::push_u64(b, 0);
    rt::push_byte(b, b',');
    rt::bytes::bytes_::push_u64(b, 9);
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_push_scalars(b: &mut Bytes) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::bytes::bytes_::push_scalar(b, 97)
        + rt::bytes::bytes_::push_scalar(b, 0xe9)
        + rt::bytes::bytes_::push_scalar(b, 0x2192)
        + rt::bytes::bytes_::push_scalar(b, 0x1d11e)
        + rt::bytes::bytes_::push_scalar(b, 0xd800)
        + rt::bytes::bytes_::push_scalar(b, 0x11_0000)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_push_u64(b: &mut Bytes) {
    let _budget = AllocBudget::new(0);
    let vals: [u64; 8] = [
        0,
        9,
        10,
        99,
        100,
        10_000_000_000_000_000,
        100_000_000_000_000_000,
        u64::MAX,
    ];
    for i in 0u64..8 {
        if i > 0 {
            rt::push_byte(b, b',');
        }
        rt::bytes::bytes_::push_u64(b, vals[i as usize]);
    }
}

// std/bytes_tests.blood
#[cfg(test)]
// Allocation budget wrappers
#[cfg(test)]
pub(crate) fn budget_unused_empty() -> (u64, u64, u64, u64, u64, u64) {
    let _budget = AllocBudget::new(0);
    let d: Bytes = Default::default();
    let vc: Vec<u8> = Vec::with_capacity(0);
    (
        Bytes::new().capacity() as u64,
        Bytes::with_capacity(0).capacity() as u64,
        vec![0; 0].capacity() as u64,
        d.capacity() as u64,
        vec![0u8; 0].capacity() as u64,
        vc.capacity() as u64,
    )
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_validate_utf8(valid: &[u8], invalid: &[u8]) -> (bool, bool) {
    let _budget = AllocBudget::new(0);
    (
        rt::bytes::is_valid_utf8(valid),
        rt::bytes::is_valid_utf8(invalid),
    )
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_vec_into_str(v: Vec<u8>) -> Result<Str, Malformed> {
    let _budget = AllocBudget::new(0);
    rt::bytes_into_str(v)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_write_spare_empty(empty: &mut Bytes) -> SpareEmptyStats {
    let _budget = AllocBudget::new(0);
    let mut capacity: u64 = 1;
    let mut remaining: u64 = 1;
    let mut written_len: u64 = 1;
    let mut total_len: u64 = 1;
    let mut written_slice_len: u64 = 1;
    let mut history_len: u64 = 1;
    let added = write_spare(empty, 0, |w: &mut SpareWriter| {
        capacity = w.capacity();
        remaining = w.remaining();
        written_len = w.written_len();
        total_len = w.total_len();
        written_slice_len = w.written().len() as u64;
        history_len = w.history().len() as u64;
        w.push_bytes(b"");
        w.fill(0xAA, 0);
        w.push_xor(b"", b"");
    });
    SpareEmptyStats {
        added,
        capacity,
        remaining,
        written_len,
        total_len,
        written_slice_len,
        history_len,
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_bytes(b: &mut Bytes, byte: u8, count: u64) {
    for _i in 0..count {
        rt::push_byte(b, byte);
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pattern_vec(n: u64, mul: u64, add: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(((i * mul + add) & 255) as u8);
    }
    out
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_err_at(xs: &[u8]) -> Option<u64> {
    match 'try_1: {
        match rt::bytes::validate_utf8(xs) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vec_cap_param(v: &Vec<u8>) -> u64 {
    v.capacity() as u64
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn vec_cap_view(v: &Vec<u8>) -> u64 {
    v.capacity() as u64
}

#[cfg(test)]
#[cfg(test)]
pub use rt::grow_u8 as vec_test_grow_u8;

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn trigger_malformed() -> Result<(), Malformed> {
    let mut tmp: [u8; 2] = [0u8; 2];
    let _ = rt::enc::hex_decode("zz", &mut tmp)?;
    Ok(())
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_prefixed_bytes(got: &Bytes, prefix: u64, want: &[u8], label: &str) {
    assert!(
        got.len() as u64 == prefix + want.len() as u64,
        "{}",
        rt::text(&[&label, &": length mismatch"])
    );
    for i in 0..prefix {
        assert!(
            got[i as usize] == 0xaa,
            "{}",
            rt::text(&[&label, &": prefix byte clobbered"])
        );
    }
    assert!(
        &got[prefix as usize..(prefix + want.len() as u64) as usize] == want,
        "{}",
        rt::text(&[&label, &": payload mismatch"])
    );
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_prefixed_bytes(prefix: u64, cap: u64) -> Bytes {
    if prefix == 0 {
        return Bytes::new();
    }
    let mut out = Bytes::with_capacity(cap as usize);
    for _ in 0..prefix {
        rt::push_byte(&mut out, 0xaa);
    }
    out
}

// std/bytes_tests.blood
#[cfg(test)]
// Assertion helpers
#[cfg(test)]
pub(crate) fn assert_bounds_trap(mut run: impl FnMut()) {
    rt::testing::expect_trap_msg("bounds_check", || {
        run();
    });
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static BYTES_EQ_VM_EDGES_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_tests::bytes_eq_vm_edges());

// std/bytes_tests.blood
#[cfg(test)]
// Reference oracles and helpers
#[cfg(test)]
pub(crate) fn is_ascii_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ascii_boundary_lens() -> Vec<u64> {
    let mut lens: Vec<u64> = Vec::with_capacity(141);
    for i in 0u64..131 {
        lens.push(i);
    }
    for i in 255u64..261 {
        lens.push(i);
    }
    for i in 512u64..516 {
        lens.push(i);
    }
    lens
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_str_ascii_err_at(xs: &[u8]) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes::to_str_ascii(xs) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ALLOW_VCHAR_HI: [u8; 16] = [
    0x00, 0x00, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const ALLOW_VCHAR_LO: [u8; 16] = [
    0xf8, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0xfc, 0x7c,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static NIBBLE_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_tests::nibble_const_probe());

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const STOP_TEST_HI: [u8; 16] = [
    0x01, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const STOP_TEST_LO: [u8; 16] = [
    0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x03, 0x02, 0x03, 0x03, 0x03, 0x03, 0x03, 0x0f,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_stop_nibble_variants(s: &[u8], from: u64, to: u64, a: u8, b: u8, want: u64) {
    assert_eq!(
        rt::bytes::find_stop_nibble(
            s,
            from,
            to,
            rt::bytes_tests::STOP_TEST_LO,
            rt::bytes_tests::STOP_TEST_HI
        ),
        want
    );
    assert_eq!(
        rt::bytes::find_stop_nibble_not(
            s,
            from,
            to,
            rt::bytes_tests::ALLOW_VCHAR_LO,
            rt::bytes_tests::ALLOW_VCHAR_HI
        ),
        want
    );
    assert_eq!(
        rt::bytes::find_stop_nibble_or2(
            s,
            from,
            to,
            rt::bytes_tests::STOP_TEST_LO,
            rt::bytes_tests::STOP_TEST_HI,
            a,
            b
        ),
        want
    );
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn matches_utf8_oracle(xs: &[u8]) -> bool {
    let want: Option<u64> = match 'try_1: {
        let mut i: u64 = 0;
        while i < xs.len() as u64 {
            i += match rt::bytes::utf8_step(xs, i) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    };
    rt::bytes_tests::utf8_err_at(xs) == want && rt::bytes::is_valid_utf8(xs) == matches!(want, None)
}

// std/bytes_tests.blood
#[cfg(test)]
/// Checks `is_valid_utf8`, `validate_utf8`, and `to_str` fail at `prefix + rel`, unpadded and padded.
#[cfg(test)]
pub(crate) fn bad_utf8_matches(prefix: u64, bad: &[u8], rel: u64) -> bool {
    let mut b = Bytes::with_capacity((prefix + bad.len() as u64 + 5) as usize);
    for i in 0..prefix {
        rt::push_byte(&mut b, (97 + (i % 26)) as u8);
    }
    rt::push_bytes(&mut b, bad);
    let want = prefix + rel;
    let ok = !rt::bytes::is_valid_utf8(&b)
        && rt::bytes_tests::utf8_err_at(&b) == Some(want)
        && rt::bytes_tests::to_str_err_at(&b) == Some(want);
    if !ok {
        return false;
    }
    rt::push_bytes(&mut b, "tail!".as_bytes());
    !rt::bytes::is_valid_utf8(&b)
        && rt::bytes_tests::utf8_err_at(&b) == Some(want)
        && rt::bytes_tests::to_str_err_at(&b) == Some(want)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_probe(
    buf: &mut Bytes,
    pre: u64,
    mid: &[u8],
    tail: u8,
    post: u64,
) -> Option<u64> {
    buf.clear();
    rt::bytes_tests::fill_bytes(buf, b'a', pre);
    rt::push_bytes(buf, mid);
    rt::bytes_tests::fill_bytes(buf, tail, post);
    rt::bytes_tests::utf8_err_at(buf)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_utf8_fill(b: &mut Bytes, unit: &[u8], len: u64) {
    let end = b.len() as u64 + len;
    while (b.len() as u64 + unit.len() as u64) <= end {
        rt::push_bytes(b, unit);
    }
    while (b.len() as u64) < end {
        rt::push_byte(b, b'a');
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn decode_err_at(xs: &[u8], i: u64) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes::decode_utf8_at(xs, i) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn decode_matches_step(xs: &[u8], i: u64) -> bool {
    if i >= xs.len() as u64 {
        return rt::bytes_tests::decode_err_at(xs, i) == Some(xs.len() as u64);
    }
    let step_len: Option<u64> = rt::bytes::utf8_step(xs, i).ok();
    let step_err: Option<u64> = match 'try_1: {
        let _ = match rt::bytes::utf8_step(xs, i) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    };
    let decode_len: Option<u64> = match 'try_2: {
        let dec = match rt::bytes::decode_utf8_at(xs, i) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(Some(dec.len))
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    };
    step_len == decode_len && step_err == rt::bytes_tests::decode_err_at(xs, i)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn into_str_err_at(b: Bytes) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes_into_str(b) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_str_range_err_at(b: &Bytes, from: u64, to: u64) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes::bytes_::to_str_range(b, from, to) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const HEX_CASES: [(u64, u64, Case, &str); 14] = [
    (0, 0, Case::Lower, "0"),
    (0, 1, Case::Lower, "0"),
    (0, 8, Case::Lower, "00000000"),
    (1, 8, Case::Lower, "00000001"),
    (0x2a, 0, Case::Lower, "2a"),
    (0x2a, 4, Case::Lower, "002a"),
    (0x1234, 2, Case::Lower, "1234"),
    (0xdead_beef, 8, Case::Lower, "deadbeef"),
    (0xdead_beef, 8, Case::Upper, "DEADBEEF"),
    (0xffff_ffff, 0, Case::Lower, "ffffffff"),
    (0x0123_4567_89ab_cdef, 16, Case::Lower, "0123456789abcdef"),
    (0x0123_4567_89ab_cdef, 0, Case::Lower, "123456789abcdef"),
    (u64::MAX, 16, Case::Upper, "FFFFFFFFFFFFFFFF"),
    (0x5, 20, Case::Lower, "00000000000000000005"),
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const U64_DEC_CASES: [(u64, &str); 24] = [
    (0, "0"),
    (1, "1"),
    (9, "9"),
    (10, "10"),
    (99, "99"),
    (100, "100"),
    (9999, "9999"),
    (10_000, "10000"),
    (12_345_678, "12345678"),
    (99_999_999, "99999999"),
    (100_000_000, "100000000"),
    (123_456_789, "123456789"),
    (1_234_567_890, "1234567890"),
    (4_294_967_295, "4294967295"),
    (12_345_678_901, "12345678901"),
    (123_456_789_012, "123456789012"),
    (1_234_567_890_123, "1234567890123"),
    (12_345_678_901_234, "12345678901234"),
    (123_456_789_012_345, "123456789012345"),
    (1_234_567_890_123_456, "1234567890123456"),
    (10_000_000_000_000_000, "10000000000000000"),
    (123_456_789_012_345_678, "123456789012345678"),
    (1_234_567_890_123_456_789, "1234567890123456789"),
    (u64::MAX, "18446744073709551615"),
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn hex_err_bytes(b: &mut Bytes, s: &str) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes::bytes_::push_hex_decoded(b, s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn hex_err_vec(v: &mut Vec<u8>, s: &str) -> Option<u64> {
    match 'try_1: {
        let _ = match rt::bytes_::push_hex_decoded(v, s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PARSE_I64_BYTES_ERR: [(&str, ParseOutcome); 9] = [
    ("9223372036854775808", ParseOutcome::Overflow),
    ("+9223372036854775808", ParseOutcome::Overflow),
    ("-9223372036854775809", ParseOutcome::Overflow),
    ("", ParseOutcome::Malformed(0)),
    ("-", ParseOutcome::Malformed(1)),
    ("+", ParseOutcome::Malformed(1)),
    ("42x", ParseOutcome::Malformed(2)),
    ("-12345678x", ParseOutcome::Malformed(9)),
    (" 42", ParseOutcome::Malformed(0)),
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PARSE_I64_ERR: [(&str, u8, u64, ParseOutcome); 15] = [
    ("9223372036854775808", 10, 0, ParseOutcome::Overflow),
    ("+9223372036854775808", 10, 0, ParseOutcome::Overflow),
    ("xx+9223372036854775808!", 10, 2, ParseOutcome::Overflow),
    ("-9223372036854775809", 10, 0, ParseOutcome::Overflow),
    ("18446744073709551616", 10, 0, ParseOutcome::Overflow),
    ("-18446744073709551616", 10, 0, ParseOutcome::Overflow),
    ("+8000000000000000", 16, 0, ParseOutcome::Overflow),
    ("", 10, 0, ParseOutcome::Malformed(0)),
    ("ab", 10, 2, ParseOutcome::Malformed(2)),
    ("-", 10, 0, ParseOutcome::Malformed(1)),
    ("+", 10, 0, ParseOutcome::Malformed(1)),
    ("x-y", 10, 1, ParseOutcome::Malformed(2)),
    ("--1", 10, 0, ParseOutcome::Malformed(1)),
    ("+-1", 10, 0, ParseOutcome::Malformed(1)),
    (" 42", 10, 0, ParseOutcome::Malformed(0)),
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const PARSE_I64_OK: [(&str, u8, u64, i64, u64); 11] = [
    ("0", 10, 0, 0, 1),
    ("-0", 10, 0, 0, 2),
    ("+0", 10, 0, 0, 2),
    ("42", 10, 0, 42, 2),
    ("+42,next", 10, 0, 42, 3),
    (
        "id=-000000000000000000009223372036854775808;",
        10,
        3,
        i64::MIN,
        43,
    ),
    ("9223372036854775807x", 10, 0, i64::MAX, 19),
    ("+9223372036854775807", 10, 0, i64::MAX, 20),
    ("-9223372036854775808", 10, 0, i64::MIN, 20),
    ("-8000000000000000g", 16, 0, i64::MIN, 17),
    ("+ff;", 16, 0, 255, 3),
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_parse_i64_err(src: &[u8], radix: u8, start: u64, want: ParseOutcome) {
    let (outcome, at) = rt::bytes_tests::parse_i64_outcome(src, radix, start);
    assert!(outcome == want);
    assert_eq!(at, start);
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_parse_u64_err(src: &[u8], radix: u8, start: u64, want: ParseOutcome) {
    let (outcome, at) = rt::bytes_tests::parse_u64_outcome(src, radix, start);
    assert!(outcome == want);
    assert_eq!(at, start);
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_i64_bytes_outcome(src: &[u8]) -> ParseOutcome {
    match 'try_1: {
        let _ = match rt::num::parse_i64_bytes(src) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(ParseOutcome::Ok)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => ParseOutcome::Malformed(at),
        Err(rt::OneOf2::B(Overflow {})) => ParseOutcome::Overflow,
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static BYTES_VM_CHECK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes_tests::bytes_vm_smoke());

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_bytes_zero_spare(path: &str, payload: &[u8]) -> Result<(), Errno> {
    let f1 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f1_guard = Scoped::new(f1, rt::os::close_quiet);
    let mut fresh = Bytes::new();
    assert_eq!(fresh.len() as u64, 0);
    assert_eq!(fresh.capacity() as u64, 0);
    let first_new = rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)?;
    assert!(first_new > 0);
    assert_eq!(fresh.len() as u64, first_new);
    assert!(fresh.capacity() as u64 >= first_new);
    while rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)? > 0 {}
    assert!(&fresh == payload);
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)?, 0);
    let mut eof = Bytes::new();
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut eof, f1, 0)?, 0);
    assert!(eof.is_empty());
    let f2 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f2_guard = Scoped::new(f2, rt::os::close_quiet);
    let mut full = Bytes::with_capacity(4);
    rt::push_bytes(&mut full, b"PRE:");
    while full.len() < full.capacity() {
        rt::push_byte(&mut full, b'.');
    }
    let plen = full.len() as u64;
    let pcap = full.capacity() as u64;
    assert_eq!(plen, pcap);
    assert!(pcap >= 4);
    let first_full = rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)?;
    assert!(first_full > 0);
    assert_eq!(full.len() as u64, plen + first_full);
    assert!(full.capacity() as u64 > pcap);
    while rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)? > 0 {}
    assert_eq!(full.len() as u64, plen + payload.len() as u64);
    assert!(&full[..4] == b"PRE:");
    assert!(&full[plen as usize..] == payload);
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)?, 0);
    for i in 4..plen {
        assert_eq!(full[i as usize], b'.');
    }
    let f3 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f3_guard = Scoped::new(f3, rt::os::close_quiet);
    let mut spare = Bytes::with_capacity(256);
    let scap = spare.capacity() as u64;
    assert!(rt::bytes::bytes_::read_from_fd(&mut spare, f3, 0)? > 0);
    assert_eq!(spare.capacity() as u64, scap);
    while rt::bytes::bytes_::read_from_fd(&mut spare, f3, 0)? > 0 {}
    assert_eq!(spare.capacity() as u64, scap);
    assert!(&spare == payload);
    Ok(())
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_vec_zero_spare(path: &str, payload: &[u8]) -> Result<(), Errno> {
    let f1 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f1_guard = Scoped::new(f1, rt::os::close_quiet);
    let mut fresh: Vec<u8> = Vec::new();
    assert_eq!(fresh.len() as u64, 0);
    assert_eq!(fresh.capacity() as u64, 0);
    let first_new = rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)?;
    assert!(first_new > 0);
    assert_eq!(fresh.len() as u64, first_new);
    assert!(fresh.capacity() as u64 >= first_new);
    while rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)? > 0 {}
    assert!(&fresh == payload);
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut fresh, f1, 0)?, 0);
    let mut eof: Vec<u8> = Vec::new();
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut eof, f1, 0)?, 0);
    assert!(eof.is_empty());
    let f2 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f2_guard = Scoped::new(f2, rt::os::close_quiet);
    let mut full: Vec<u8> = Vec::with_capacity(4);
    rt::push_bytes(&mut full, "PRE:".as_bytes());
    while full.len() < full.capacity() {
        rt::push_byte(&mut full, b'.');
    }
    let plen = full.len() as u64;
    let pcap = full.capacity() as u64;
    assert_eq!(plen, pcap);
    assert!(pcap >= 4);
    let first_full = rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)?;
    assert!(first_full > 0);
    assert_eq!(full.len() as u64, plen + first_full);
    assert!(full.capacity() as u64 > pcap);
    while rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)? > 0 {}
    assert_eq!(full.len() as u64, plen + payload.len() as u64);
    assert!(&full[..4] == b"PRE:");
    assert!(&full[plen as usize..] == payload);
    assert_eq!(rt::bytes::bytes_::read_from_fd(&mut full, f2, 0)?, 0);
    for i in 4..plen {
        assert_eq!(full[i as usize], b'.');
    }
    let f3 = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let _f3_guard = Scoped::new(f3, rt::os::close_quiet);
    let mut spare: Vec<u8> = Vec::with_capacity(256);
    let scap = spare.capacity() as u64;
    assert!(rt::bytes::bytes_::read_from_fd(&mut spare, f3, 0)? > 0);
    while rt::bytes::bytes_::read_from_fd(&mut spare, f3, 0)? > 0 {}
    assert!((rt::perf::steps() != 0 || spare.capacity() as u64 == scap));
    assert!(&spare == payload);
    Ok(())
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_temp_file(prefix: &str, data: &[u8]) -> Result<Str, IoError> {
    let tf = rt::TempFile::create(prefix)?;
    let path = tf.path();
    let w_err: Option<IoError> = match 'try_1: {
        match tf.write_all(data) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if let Some(e) = &w_err {
        rt::TempFile::remove(tf);
        return Err(e.clone());
    }
    Ok(
        match 'try_2: {
            match rt::TempFile::close(tf) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(path.clone())
        } {
            Ok(v) => v,
            Err(e) => {
                let _ = match 'try_3: {
                    match rt::sys::fs::remove(&path) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                return Err(e);
            }
        },
    )
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_read_at_err_pair(raw: i32, at: u64, len: u64, want: i32, cap_check: CapCheck) {
    let check_cap = matches!(cap_check, CapCheck::Keep);
    let mut bb = Bytes::new();
    rt::push_bytes(&mut bb, "pre:".as_bytes());
    let bc = bb.capacity() as u64;
    let eb: i32 = match 'try_1: {
        let _ = match rt::bytes::bytes_::read_at(&mut bb, raw, at, len) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    assert_eq!(eb, want);
    assert!(&bb == b"pre:");
    assert!((!check_cap || bb.capacity() as u64 == bc));
    let mut vv: Vec<u8> = Vec::new();
    rt::push_bytes(&mut vv, "pre:".as_bytes());
    let vc = vv.capacity() as u64;
    let ev: i32 = match 'try_2: {
        let _ = match rt::bytes::bytes_::read_at(&mut vv, raw, at, len) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    assert_eq!(ev, want);
    assert!(&vv == b"pre:");
    assert!((!check_cap || rt::perf::steps() != 0 || vv.capacity() as u64 == vc));
}

// std/bytes_tests.blood
#[cfg(test)]
// Constants and fixture tables
/// Non-empty-only operations (`Set`, `CopyWithin`) sit last so empty buffers skip them cleanly.
#[cfg(test)]
pub const BUF_OPS: [BufOp; 12] = [
    BufOp::PushByte,
    BufOp::PushBytes,
    BufOp::PushStrRange,
    BufOp::Reserve,
    BufOp::Clear,
    BufOp::Truncate,
    BufOp::Resize,
    BufOp::Consume,
    BufOp::CopyFrom,
    BufOp::Zeroize,
    BufOp::Set,
    BufOp::CopyWithin,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const CHUNK_LENS: [u64; 8] = [0, 1, 2, 7, 16, 23, 24, 33];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const INIT_CAPS: [u64; 8] = [0, 1, 8, 22, 23, 24, 32, 64];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RESERVE_EXTRAS: [u64; 6] = [0, 1, 8, 32, 64, 128];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const RESIZE_LENS: [u64; 8] = [0, 1, 16, 23, 24, 32, 64, 100];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_buf_model(t: &mut Tape, b: &Bytes, v: &Vec<u8>, model: &Vec<u8>) {
    let n = model.len() as u64;
    assert_eq!(b.len() as u64, n);
    assert_eq!(v.len() as u64, n);
    assert!(b.is_empty() == (n == 0));
    assert!(v.is_empty() == (n == 0));
    assert!(b.capacity() as u64 >= n);
    assert!(v.capacity() as u64 >= n);
    assert!(rt::bytes::eq(b, model));
    assert!(rt::bytes::eq(v, model));
    if n > 0 {
        let i = rt::bytes_tests::draw_below(t, n);
        assert_eq!(b[i as usize], model[i as usize]);
        assert_eq!(v[i as usize], model[i as usize]);
    }
    let lo = rt::bytes_tests::draw_up_to(t, n);
    let hi = lo + rt::bytes_tests::draw_up_to(t, n - lo);
    let span = Span {
        off: lo as u32,
        len: (hi - lo) as u32,
    };
    let sub = &model[lo as usize..hi as usize];
    assert!(rt::bytes::eq(&b[lo as usize..hi as usize], sub));
    assert!(rt::bytes::eq(&v[lo as usize..hi as usize], sub));
    assert!(rt::bytes::eq(rt::vec_::view_span(b, span), sub));
    assert!(rt::bytes::eq(rt::vec_::view_span(v, span), sub));
}

// std/bytes_tests.blood
#[cfg(test)]
// Seeded generators
/// Skip t.pick(1) on singleton ranges: std.Tape.pick(1) still pushes a draw onto the tape.
#[cfg(test)]
pub(crate) fn draw_below(t: &mut Tape, n: u64) -> u64 {
    if n <= 1 { 0 } else { t.pick(n) }
}

// std/bytes_tests.blood
#[cfg(test)]
/// Draws a byte biased toward whitespace, delimiters, ASCII edges, and UTF-8 lead bytes.
#[cfg(test)]
pub(crate) fn draw_byte(t: &mut Tape) -> u8 {
    if t.pick(3) != 0 {
        rt::bytes_tests::HOT_BYTES[t.pick(rt::bytes_tests::HOT_BYTES.len() as u64) as usize]
    } else {
        t.pick(256) as u8
    }
}

// std/bytes_tests.blood
#[cfg(test)]
/// Skip t.pick(1) when hi == 0 so empty dynamic ranges do not record a singleton draw.
#[cfg(test)]
pub(crate) fn draw_up_to(t: &mut Tape, hi: u64) -> u64 {
    if hi == 0 { 0 } else { t.pick(hi + 1) }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SPARE_CAPS: [u64; 8] = [0, 1, 8, 16, 32, 64, 128, 160];

// std/bytes_tests.blood
#[cfg(test)]
/// `CopyWithin` sits last so an empty history skips it without a wasted draw.
#[cfg(test)]
pub const SPARE_OPS: [SpareOp; 5] = [
    SpareOp::Push,
    SpareOp::Fill,
    SpareOp::PushBytes,
    SpareOp::PushXor,
    SpareOp::CopyWithin,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn draw_spare_count(t: &mut Tape, rem: u64) -> u64 {
    [0u64, 1, 2, 3, 7, 8, 15, 16, 33, rem][t.pick(10) as usize].min(rem)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_put_step(
    expected: &mut Vec<u8>,
    got_bytes: &[u8],
    got_vec: &[u8],
    oracle: &[u8],
    at: u64,
    width: u64,
) {
    for k in 0..width {
        expected[(at + k) as usize] = oracle[(at + k) as usize];
    }
    assert!(got_bytes == expected);
    assert!(got_vec == expected);
}

// std/bytes_tests.blood
#[cfg(test)]
/// Draws a `u64` mixing width boundaries, asymmetric patterns, and uniform values.
#[cfg(test)]
pub(crate) fn draw_word(t: &mut Tape) -> u64 {
    if t.pick(3) == 0 {
        rt::bytes_tests::EDGE_WORDS[t.pick(rt::bytes_tests::EDGE_WORDS.len() as u64) as usize]
    } else {
        t.uint_span(0, u64::MAX)
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn push_ref_word(out: &mut Vec<u8>, w: u64, width: u64, order: ByteOrder) {
    for i in 0..width {
        out.push(
            (w >> ((if matches!(order, ByteOrder::Big) {
                width - 1 - i
            } else {
                i
            }) * 8)) as u8,
        );
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_load_unsigned(xs: &[u8], at: u64, width: u64, order: ByteOrder) -> u64 {
    let mut acc: u64 = 0;
    for i in 0..width {
        acc = acc
            | ((xs[(at + i) as usize] as u64)
                << ((if matches!(order, ByteOrder::Big) {
                    width - 1 - i
                } else {
                    i
                }) * 8));
    }
    acc
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sign_extend_24(raw: u32) -> i32 {
    if raw >= 0x80_0000 {
        (raw | 0xff00_0000) as i32
    } else {
        raw as i32
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_find(hay: &[u8], from: u64, to: u64, needle: &[u8]) -> u64 {
    let m = needle.len() as u64;
    if m == 0 {
        return from;
    }
    if to - from < m {
        return to;
    }
    for i in from..=(to - m) {
        if rt::bytes_tests::ref_eq(&hay[i as usize..(i + m) as usize], needle) {
            return i;
        }
    }
    to
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const UTF8_POKES: [u8; 21] = [
    0x61, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xc1, 0xc2, 0xdf, 0xe0, 0xe1, 0xed, 0xee, 0xef,
    0xf0, 0xf1, 0xf4, 0xf5, 0xff,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn utf8_valid_units() -> Vec<Vec<u8>> {
    vec![
        vec![0x61],
        vec![0xc2, 0x80],
        vec![0xdf, 0xbf],
        vec![0xe0, 0xa0, 0x80],
        vec![0xe1, 0x80, 0x80],
        vec![0xed, 0x9f, 0xbf],
        vec![0xee, 0x80, 0x80],
        vec![0xf0, 0x90, 0x80, 0x80],
        vec![0xf1, 0x80, 0x80, 0x80],
        vec![0xf4, 0x8f, 0xbf, 0xbf],
    ]
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn has_alpha_digit(n: u64, radix: u64) -> bool {
    if radix <= 10 {
        return false;
    }
    let mut x = n;
    while x > 0 {
        if x % radix >= 10 {
            return true;
        }
        x = x / radix;
    }
    false
}

// std/bytes_tests.blood
#[cfg(test)]
/// Scalar unsigned integer formatter for radices 2..=36 with minimum `width`.
#[cfg(test)]
pub(crate) fn ref_radix(n: u64, radix: u64, width: u64, casing: Case) -> Str {
    let digits = match casing {
        Case::Upper => Str::lit("0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        Case::Lower => Str::lit("0123456789abcdefghijklmnopqrstuvwxyz"),
    };
    let mut rev: Vec<u8> = Vec::with_capacity(64);
    let mut x = n;
    if x == 0 {
        rev.push(b'0');
    } else {
        while x > 0 {
            rev.push(digits.as_bytes()[(x % radix) as usize]);
            x = x / radix;
        }
    }
    while (rev.len() as u64) < width {
        rev.push(b'0');
    }
    let mut out = Bytes::with_capacity(rev.len());
    for i in 0..rev.len() as u64 {
        rt::push_byte(&mut out, rev[(rev.len() as u64 - 1 - i) as usize]);
    }
    rt::bytes_into_str(out).unwrap_or_default()
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bytes_eq_vm_edges() -> bool {
    let left: [u8; 8] = [10, 20, 30, 40, 50, 60, 70, 80];
    let right: [u8; 8] = [99, 10, 20, 30, 40, 50, 60, 70];
    let diff_start: [u8; 5] = [11, 20, 30, 40, 50];
    let diff_mid: [u8; 5] = [10, 20, 31, 40, 50];
    let diff_end: [u8; 5] = [10, 20, 30, 40, 51];
    let mut long_a: [u8; 36] = [0u8; 36];
    let mut long_b: [u8; 36] = [0u8; 36];
    for i in 0u64..36 {
        long_a[i as usize] = (i + 1) as u8;
        long_b[i as usize] = (i + 1) as u8;
    }
    let eq_long = rt::bytes::eq(&long_a[..36], &long_b[..36]);
    long_b[35] = 99;
    rt::bytes::eq(b"", b"")
        && rt::bytes::eq(&left[..0], &right[3..3])
        && !rt::bytes::eq(b"", b"x")
        && !rt::bytes::eq(b"x", b"")
        && !rt::bytes::eq(&left[..4], &left[..5])
        && rt::bytes::eq(&left[..7], &right[1..8])
        && !rt::bytes::eq(&left[..5], &diff_start[..5])
        && !rt::bytes::eq(&left[..5], &diff_mid[..5])
        && !rt::bytes::eq(&left[..5], &diff_end[..5])
        && eq_long
        && !rt::bytes::eq(&long_a[..36], &long_b[..36])
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn nibble_const_probe() -> bool {
    for i in 0u64..32 {
        if (*rt::bytes_tests::STOP_TEST_LUT32)[i as usize]
            != rt::bytes_tests::STOP_TEST_BASE[(i & 15) as usize]
        {
            return false;
        }
    }
    for i in 0u64..64 {
        if (*rt::bytes_tests::STOP_TEST_LUT64)[i as usize]
            != rt::bytes_tests::STOP_TEST_BASE[(i & 15) as usize]
        {
            return false;
        }
    }
    let mut buf: [u8; 100] = [65u8; 100];
    buf[64] = 0x7f;
    buf[96] = 0xef;
    let s = &buf[..100];
    rt::bytes::find_stop_nibble(
        s,
        0,
        100,
        rt::bytes_tests::STOP_TEST_LO,
        rt::bytes_tests::STOP_TEST_HI,
    ) == 64
        && rt::bytes::find_stop_nibble(
            s,
            65,
            100,
            rt::bytes_tests::STOP_TEST_LO,
            rt::bytes_tests::STOP_TEST_HI,
        ) == 96
        && rt::bytes::find_stop_nibble_not(
            s,
            0,
            100,
            rt::bytes_tests::ALLOW_VCHAR_LO,
            rt::bytes_tests::ALLOW_VCHAR_HI,
        ) == 64
        && rt::bytes::find_stop_nibble_or2(
            s,
            0,
            64,
            rt::bytes_tests::STOP_TEST_LO,
            rt::bytes_tests::STOP_TEST_HI,
            65,
            66,
        ) == 0
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn to_str_err_at(xs: &[u8]) -> Option<u64> {
    match 'try_1: {
        let _ = match bytes_to_str(xs) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_i64_outcome(src: &[u8], radix: u8, start: u64) -> (ParseOutcome, u64) {
    let mut at = start;
    let outcome: ParseOutcome = match 'try_1: {
        let _ = match rt::bytes::parse_i64(src, radix, &mut at) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(ParseOutcome::Ok)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at: p })) => ParseOutcome::Malformed(p),
        Err(rt::OneOf2::B(Overflow {})) => ParseOutcome::Overflow,
    };
    (outcome, at)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_u64_outcome(src: &[u8], radix: u8, start: u64) -> (ParseOutcome, u64) {
    let mut at = start;
    let outcome: ParseOutcome = match 'try_1: {
        let _ = match rt::bytes::parse_u64(src, radix, &mut at) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(ParseOutcome::Ok)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at: p })) => ParseOutcome::Malformed(p),
        Err(rt::OneOf2::B(Overflow {})) => ParseOutcome::Overflow,
    };
    (outcome, at)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn bytes_vm_smoke() -> bool {
    let mut b = Bytes::with_capacity(160);
    if rt::bytes::bytes_::push_scalar(&mut b, 65) != 1
        || rt::bytes::bytes_::push_scalar(&mut b, 0xe9) != 2
        || rt::bytes::bytes_::push_scalar(&mut b, 0x2192) != 3
        || rt::bytes::bytes_::push_scalar(&mut b, 0x1f600) != 4
        || rt::bytes::bytes_::push_scalar(&mut b, 0xd800) != 3
        || rt::bytes::bytes_::push_scalar(&mut b, 0x11_0000) != 3
    {
        return false;
    }
    {
        let byte = b'a';
        rt::bytes_tests::fill_bytes(&mut b, byte, 120)
    };
    let v = &b[..];
    if !rt::bytes::is_valid_utf8(v) || !rt::bytes::eq(v, v) {
        return false;
    }
    let mut c = Bytes::with_capacity(160);
    rt::push_bytes(&mut c, v);
    c[135] = b'b';
    if rt::bytes::eq(v, &c) {
        return false;
    }
    c[70] = 0xff;
    !rt::bytes::is_valid_utf8(&c)
}

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const HOT_BYTES: [u8; 16] = [
    0x00, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x20, 0x22, 0x2f, 0x5c, 0x61, 0x62, 0x7f, 0x80, 0xc3, 0xff,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const EDGE_WORDS: [u64; 16] = [
    0,
    1,
    0x7f,
    0x80,
    0x7fff,
    0x8000,
    0xffff,
    0x7f_ffff,
    0x80_0000,
    0xff_ffff,
    0x7fff_ffff,
    0x8000_0000,
    0x0102_0304_0506_0708,
    0x7fff_ffff_ffff_ffff,
    0x8000_0000_0000_0000,
    u64::MAX,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const STOP_TEST_BASE: [u8; 16] = [
    0x10, 0x21, 0x32, 0x43, 0x54, 0x65, 0x76, 0x87, 0x98, 0xa9, 0xba, 0xcb, 0xdc, 0xed, 0xfe, 0x0f,
];

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static STOP_TEST_LUT32: std::sync::LazyLock<[u8; 32]> =
    std::sync::LazyLock::new(|| rt::bytes::repeat_lut16_to_32(rt::bytes_tests::STOP_TEST_BASE));

// std/bytes_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static STOP_TEST_LUT64: std::sync::LazyLock<[u8; 64]> =
    std::sync::LazyLock::new(|| rt::bytes::repeat_lut16_to_64(rt::bytes_tests::STOP_TEST_BASE));
