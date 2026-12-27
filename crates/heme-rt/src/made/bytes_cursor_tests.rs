//! Translated from `std.bytes.cursor_tests`.
use crate::bytes::*;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_ROUNDTRIP_LEN: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| rt::bytes::cursor_tests::const_roundtrip());

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_reader_walk(data: &[u8]) -> Option<u64> {
    let _budget = AllocBudget::new(0);
    let mut r = rt::Reader::new(data);
    let p = r.peek_u8()?;
    let a = r.u8()?;
    if p != a {
        return None;
    }
    let b = r.u16_le()?;
    let c = r.u16_be()?;
    let d = r.u32_le()?;
    let e = r.u32_be()?;
    let f = r.u64_le()?;
    let g = r.u64_be()?;
    r.skip(1)?;
    let tail_len: u64 = {
        let tail = r.take(2)?;
        tail.len() as u64
    };
    let _ = r.skip(u64::MAX);
    let _ = r.take(u64::MAX);
    Some(a as u64 + b as u64 + c as u64 + d as u64 + e as u64 + f + g + tail_len)
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_writer_write_and_into_vec(mut w: Writer) -> Vec<u8> {
    let _budget = AllocBudget::new(0);
    w.push_u8(1);
    w.push_u16_le(2);
    w.push_u16_be(3);
    w.push_u32_le(4);
    w.push_u32_be(5);
    w.push_u64_le(6);
    w.push_u64_be(7);
    w.push_bytes(b"xy");
    w.push_hex(0x0F, 4, Case::Lower);
    w.into_vec()
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_empty_writers_zero_alloc() {
    let _budget = AllocBudget::new(0);
    let w0 = rt::Writer::new();
    let w1 = rt::Writer::with_capacity(0);
    assert!(w0.into_vec().is_empty());
    assert!(w1.into_vec().is_empty());
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_SIGNED_MIN: std::sync::LazyLock<i64> =
    std::sync::LazyLock::new(|| rt::bytes::cursor_tests::const_signed_bool_backpatch());

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_signed_bool_and_patch(w: &mut Writer, raw: &[u8]) -> Option<i64> {
    let _budget = AllocBudget::new(0);
    w.put_u8(0, 1);
    w.put_u16_le(1, 0x8000);
    w.put_u32_be(3, 0xFFFF_FFFF);
    let mut r = rt::Reader::new(raw);
    let flag: bool = r.bool()?;
    let a: i8 = r.i8()?;
    let b: i16 = r.i16_le()?;
    let c: i16 = r.i16_be()?;
    let d: i32 = r.i32_le()?;
    let e: i32 = r.i32_be()?;
    let f: i64 = r.i64_le()?;
    let g: i64 = r.i64_be()?;
    if flag
        && a == -128
        && b == -32768
        && c == -1
        && d == -2147483648
        && e == 0x7FFF_FFFF
        && f == -1
    {
        Some(g)
    } else {
        None
    }
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn const_signed_bool_backpatch() -> i64 {
    let mut w = rt::Writer::new();
    // Write 31 zero placeholder bytes (2 + 1 + 4 + 8 + 16), then backpatch in place.
    // Write 31 zero placeholder bytes (2 + 1 + 4 + 8 + 16), then backpatch in place.
    for _ in 0u64..31 {
        w.push_u8(0);
    }
    w.put_u8(0, 0);
    w.put_u8(1, 1);
    w.put_u8(2, 0x80);
    w.put_u16_le(3, 0x8000);
    w.put_u16_be(5, 0xFFFF);
    w.put_u32_le(7, 0x8000_0000);
    w.put_u32_be(11, 0x7FFF_FFFF);
    w.put_u64_le(15, 0xFFFF_FFFF_FFFF_FFFF);
    w.put_u64_be(23, 0x8000_0000_0000_0000);
    let raw = w.into_vec();
    let mut r = rt::Reader::new(&raw);
    if (r.bool() == Some(false))
        && (r.bool() == Some(true))
        && (r.i8() == Some(i8::MIN))
        && (r.i16_le() == Some(i16::MIN))
        && (r.i16_be() == Some(-1))
        && (r.i32_le() == Some(i32::MIN))
        && (r.i32_be() == Some(i32::MAX))
        && (r.i64_le() == Some(-1))
        && r.remaining() == 8
    {
        r.i64_be().unwrap_or(0)
    } else {
        0
    }
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_SEEK_RESIZE_PUT_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::bytes::cursor_tests::const_seek_resize_put());

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_seek_resize_put(w: &mut Writer) -> bool {
    let _budget = AllocBudget::new(0);
    w.resize(8, 0xCC);
    w.put_bytes(2, b"hi");
    w.put_bytes(8, b"");
    w.resize(6, 0);
    w.resize(8, 0xDD);
    let raw = w.view_of();
    let mut r = rt::Reader::new(raw);
    let ok_view = r.view_of().len() == 8;
    let ok_seek_mid = matches!(r.seek(2), Some(())) && r.u16_be() == Some(0x6869);
    let ok_seek_oob = matches!(r.seek(9), None) && r.pos() == 4;
    let ok_seek_eof = matches!(r.seek(8), Some(())) && r.is_empty();
    let ok_seek_zero = matches!(r.seek(0), Some(())) && r.u8() == Some(0xCC);
    ok_view && ok_seek_mid && ok_seek_oob && ok_seek_eof && ok_seek_zero
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn const_seek_resize_put() -> bool {
    let mut w = rt::Writer::new();
    w.resize(4, 0x11);
    w.put_bytes(1, &[0x22, 0x33]);
    w.resize(3, 0);
    w.resize(5, 0x44);
    let raw = w.into_vec();
    let mut r = rt::Reader::new(&raw);
    let full_ok = rt::bytes::eq(r.view_of(), &[0x11, 0x22, 0x33, 0x44, 0x44]);
    let s1 = matches!(r.seek(2), Some(())) && r.u8() == Some(0x33);
    let s2 = matches!(r.seek(6), None) && r.pos() == 3;
    let s3 = matches!(r.seek(0), Some(())) && r.u8() == Some(0x11);
    let s4 = matches!(r.seek(5), Some(())) && r.is_empty();
    full_ok && s1 && s2 && s3 && s4
}

// std/bytes/cursor_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn const_roundtrip() -> u64 {
    let mut w = rt::Writer::with_capacity(64);
    w.push_u8(0x7F);
    w.push_u16_le(0x1234);
    w.push_u16_be(0x5678);
    w.push_u32_le(0x0102_0304);
    w.push_u32_be(0x0506_0708);
    w.push_u64_le(0x1122_3344_5566_7788);
    w.push_u64_be(0x8877_6655_4433_2211);
    w.push_bytes(b"ok");
    w.push_hex(0xAB, 4, Case::Upper);
    let raw = w.into_vec();
    let mut r = rt::Reader::new(&raw);
    let a = r.u8().unwrap_or(0);
    let b = r.u16_le().unwrap_or(0);
    let c = r.u16_be().unwrap_or(0);
    let d = r.u32_le().unwrap_or(0);
    let e = r.u32_be().unwrap_or(0);
    let f = r.u64_le().unwrap_or(0);
    let g = r.u64_be().unwrap_or(0);
    let tail_ok = if let Some(s) = r.take(6) {
        rt::bytes::eq(s, b"ok00AB")
    } else {
        false
    };
    if a == 0x7F
        && b == 0x1234
        && c == 0x5678
        && d == 0x0102_0304
        && e == 0x0506_0708
        && f == 0x1122_3344_5566_7788
        && g == 0x8877_6655_4433_2211
        && tail_ok
        && r.is_empty()
    {
        r.pos()
    } else {
        0
    }
}
