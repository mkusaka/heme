//! Translated from `std.tests.bytes_cursor`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn writes_and_reads_all_endian_widths_bytes_and_hex_with_exact_wire_layout() {
    rt::testing::check(|| {
        let mut w = rt::Writer::new();
        assert_eq!(w.len(), 0);
        assert!(w.is_empty());
        assert!(rt::bytes::eq(w.view_of(), b""));
        w.push_u8(0xAA);
        w.push_u16_le(0x0102);
        w.push_u16_be(0x0304);
        w.push_u32_le(0x0506_0708);
        w.push_u32_be(0x090A_0B0C);
        w.push_u64_le(0x0D0E_0F10_1112_1314);
        w.push_u64_be(0x1516_1718_191A_1B1C);
        w.push_bytes(b"");
        w.push_bytes(b"hi");
        w.push_hex(0, 0, Case::Lower);
        w.push_hex(0x2A, 4, Case::Lower);
        w.push_hex(0x2A, 4, Case::Upper);
        w.push_hex(0x1234, 2, Case::Lower);
        let want: [u8; 44] = [
            0xAA, 0x02, 0x01, 0x03, 0x04, 0x08, 0x07, 0x06, 0x05, 0x09, 0x0A, 0x0B, 0x0C, 0x14,
            0x13, 0x12, 0x11, 0x10, 0x0F, 0x0E, 0x0D, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B,
            0x1C, b'h', b'i', b'0', b'0', b'0', b'2', b'a', b'0', b'0', b'2', b'A', b'1', b'2',
            b'3', b'4',
        ];
        assert_eq!(w.len(), 44);
        assert!(!w.is_empty());
        assert!(rt::bytes::eq(w.view_of(), &want));
        let mut r = rt::Reader::new(w.view_of());
        assert_eq!(r.pos(), 0);
        assert_eq!(r.remaining(), 44);
        assert!(!r.is_empty());
        assert!(r.peek_u8() == Some(0xAA));
        assert_eq!(r.pos(), 0);
        assert!(r.u8() == Some(0xAA));
        assert!(r.u16_le() == Some(0x0102));
        assert!(r.u16_be() == Some(0x0304));
        assert!(r.u32_le() == Some(0x0506_0708));
        assert!(r.u32_be() == Some(0x090A_0B0C));
        assert!(r.u64_le() == Some(0x0D0E_0F10_1112_1314));
        assert!(r.u64_be() == Some(0x1516_1718_191A_1B1C));
        assert_eq!(r.pos(), 29);
        assert_eq!(r.remaining(), 15);
        assert!(matches!(r.take(0), Some(z) if z.is_empty()));
        assert_eq!(r.pos(), 29);
        assert!(matches!(r.take(2), Some(hi) if rt::bytes::eq(hi, b"hi")));
        assert!(matches!(r.skip(0), Some(_)));
        assert!(matches!(r.skip(1), Some(_)));
        assert!(matches!(r.take(12), Some(hx) if rt::bytes::eq(hx, b"002a002A1234")));
        assert!(r.is_empty());
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.pos(), 44);
        let out = w.into_vec();
        assert!(rt::bytes::eq(&out, &want));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn returns_none_without_moving_pos_on_truncated_reads_at_every_width() {
    rt::testing::check(|| {
        let data: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
        for start in 0u64..8 {
            let mut r = rt::Reader::new(&data);
            assert!(matches!(r.skip(start), Some(_)));
            let rem: u64 = 7 - start;
            assert_eq!(r.remaining(), rem);
            assert!(r.is_empty() == (rem == 0));
            if rem < 1 {
                assert!(matches!(r.peek_u8(), None));
                assert!(matches!(r.u8(), None));
                assert_eq!(r.pos(), start);
            }
            if rem < 2 {
                assert!(matches!(r.u16_le(), None));
                assert!(matches!(r.u16_be(), None));
                assert_eq!(r.pos(), start);
            }
            if rem < 4 {
                assert!(matches!(r.u32_le(), None));
                assert!(matches!(r.u32_be(), None));
                assert_eq!(r.pos(), start);
            }
            assert!(matches!(r.u64_le(), None));
            assert!(matches!(r.u64_be(), None));
            assert_eq!(r.pos(), start);
            assert!(matches!(r.take(rem + 1), None));
            assert!(matches!(r.skip(rem + 1), None));
            assert_eq!(r.pos(), start);
            assert!(matches!(r.take(0), Some(empty) if empty.is_empty()));
            assert!(matches!(r.skip(0), Some(_)));
            assert_eq!(r.pos(), start);
        }
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn guards_pos_plus_n_against_u64_overflow_in_take_and_skip() {
    rt::testing::check(|| {
        let data = *b"abcdef";
        let mut r = rt::Reader::new(&data);
        assert!(matches!(r.skip(3), Some(_)));
        assert_eq!(r.pos(), 3);
        let huge: [u64; 5] = [
            u64::MAX,
            u64::MAX - 1,
            u64::MAX - 2,
            u64::MAX - 3,
            0x8000_0000_0000_0000,
        ];
        for &n in huge.iter() {
            assert!(matches!(r.take(n), None));
            assert_eq!(r.pos(), 3);
            assert!(matches!(r.skip(n), None));
            assert_eq!(r.pos(), 3);
        }
        assert!(matches!(r.take(3), Some(rest) if rt::bytes::eq(rest, b"def")));
        assert!(matches!(r.take(u64::MAX), None));
        assert!(matches!(r.skip(u64::MAX), None));
        assert_eq!(r.pos(), 6);
        assert!(r.is_empty());
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn handles_empty_reader_bookmarking_copy_and_chained_option_composition() {
    rt::testing::check(|| {
        let mut empty = rt::Reader::new(b"");
        assert_eq!(empty.pos(), 0);
        assert_eq!(empty.remaining(), 0);
        assert!(empty.is_empty());
        assert!(matches!(empty.peek_u8(), None));
        assert!(matches!(empty.u8(), None));
        assert!(matches!(empty.u16_le(), None));
        assert!(matches!(empty.u16_be(), None));
        assert!(matches!(empty.u32_le(), None));
        assert!(matches!(empty.u32_be(), None));
        assert!(matches!(empty.u64_le(), None));
        assert!(matches!(empty.u64_be(), None));
        assert!(matches!(empty.take(0), Some(z) if z.is_empty()));
        assert!(matches!(empty.skip(0), Some(_)));
        assert!(matches!(empty.take(1), None));
        assert!(matches!(empty.skip(1), None));
        assert!(matches!(empty.take(u64::MAX), None));
        assert!(matches!(empty.skip(u64::MAX), None));
        let mut r = rt::Reader::new(b"ABCD1234");
        let mut saved = r;
        assert!(r.u32_be() == Some(0x4142_4344));
        assert_eq!(r.pos(), 4);
        assert_eq!(saved.pos(), 0);
        assert_eq!(saved.remaining(), 8);
        assert!(matches!(saved.take(4), Some(head) if rt::bytes::eq(head, b"ABCD")));
        assert!(matches!(saved.take(4), Some(tail) if rt::bytes::eq(tail, b"1234")));
        assert!(saved.is_empty());
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn checks_writer_default_eq_empty_capacity_zero_alloc_budgets_and_const_eval() {
    rt::testing::check(|| {
        assert_eq!((*rt::bytes::cursor_tests::CONST_ROUNDTRIP_LEN), 35);
        let mut a: Writer = Default::default();
        let mut b = rt::Writer::with_capacity(0);
        assert!(a == b);
        assert!(a.is_empty());
        rt::bytes::cursor_tests::check_empty_writers_zero_alloc();
        a.push_u32_be(0xDEAD_BEEF);
        b.push_u16_be(0xDEAD);
        b.push_u16_be(0xBEEF);
        assert!(a == b);
        b.push_u8(0);
        assert!(!(a == b));
        let pre = rt::Writer::with_capacity(64);
        let buf = rt::bytes::cursor_tests::budget_writer_write_and_into_vec(pre);
        assert_eq!(buf.len() as u64, 35);
        let sum = rt::bytes::cursor_tests::budget_reader_walk(&buf);
        assert!(sum == Some(30));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn reader_signed_bool_reads_and_writer_backpatch_cover_extremes_invalid_bytes_eof_const_eval_and_bounds()
 {
    rt::testing::check(|| {
        assert_eq!((*rt::bytes::cursor_tests::CONST_SIGNED_MIN), i64::MIN);
        assert_eq!(
            rt::bytes::cursor_tests::const_signed_bool_backpatch(),
            i64::MIN
        );
        // bool rejects bytes >= 2 and EOF without advancing pos.
        // bool rejects bytes >= 2 and EOF without advancing pos.
        let mut rb = rt::Reader::new(&[0, 1, 2, 255]);
        assert!(rb.bool() == Some(false) && rb.pos() == 1);
        assert!(rb.bool() == Some(true) && rb.pos() == 2);
        assert!(matches!(rb.bool(), None) && rb.pos() == 2);
        assert!(rb.u8() == Some(2) && rb.pos() == 3);
        assert!(matches!(rb.bool(), None) && rb.pos() == 3);
        assert!(matches!(rb.skip(1), Some(())) && matches!(rb.bool(), None) && rb.pos() == 4);
        // Truncated signed reads return .None without advancing pos.
        // Truncated signed reads return .None without advancing pos.
        let mut r0 = rt::Reader::new(b"");
        assert!(matches!(r0.i8(), None) && r0.pos() == 0);
        let mut r1 = rt::Reader::new(&[0xFF]);
        assert!(matches!(r1.i16_le(), None) && matches!(r1.i16_be(), None) && r1.pos() == 0);
        let mut r3 = rt::Reader::new(&[0xFF; 3]);
        assert!(matches!(r3.i32_le(), None) && matches!(r3.i32_be(), None) && r3.pos() == 0);
        let mut r7 = rt::Reader::new(&[0xFF; 7]);
        assert!(matches!(r7.i64_le(), None) && matches!(r7.i64_be(), None) && r7.pos() == 0);
        // Signed MAX/0/-2 endian checks.
        // Signed MAX/0/-2 endian checks.
        let mut wm = rt::Writer::new();
        wm.push_u8(0x7F);
        wm.push_u16_le(0x7FFF);
        wm.push_u16_be(0xFFFE);
        wm.push_u32_le(0x7FFF_FFFF);
        wm.push_u32_be(0x8000_0000);
        wm.push_u64_le(0x7FFF_FFFF_FFFF_FFFF);
        wm.push_u64_be(0x0000_0000_0000_0000);
        let mut rm = rt::Reader::new(wm.view_of());
        assert!(rm.i8() == Some(i8::MAX));
        assert!(rm.i16_le() == Some(i16::MAX));
        assert!(rm.i16_be() == Some(-2));
        assert!(rm.i32_le() == Some(i32::MAX));
        assert!(rm.i32_be() == Some(i32::MIN));
        assert!(rm.i64_le() == Some(i64::MAX));
        assert!(rm.i64_be() == Some(0));
        assert!(rm.is_empty());
        // Writer backpatch does not change len and leaves neighboring bytes intact.
        // Writer backpatch does not change len and leaves neighboring bytes intact.
        let mut wp = rt::Writer::new();
        wp.push_bytes(&[0xAA, 0, 0, 0, 0, 0xBB]);
        wp.put_u16_le(1, 0x1234);
        wp.put_u16_be(3, 0x5678);
        assert_eq!(wp.len(), 6);
        assert!(rt::bytes::eq(
            wp.view_of(),
            &[0xAA, 0x34, 0x12, 0x56, 0x78, 0xBB]
        ));
        // Zero-allocation budget check for signed/bool reads and in-place backpatch.
        // Zero-allocation budget check for signed/bool reads and in-place backpatch.
        let mut wbuf = rt::Writer::with_capacity(8);
        wbuf.push_bytes(&[0u8; 7]);
        let mut rbuf = rt::Writer::new();
        rbuf.push_u8(1);
        rbuf.push_u8(0x80);
        rbuf.push_u16_le(0x8000);
        rbuf.push_u16_be(0xFFFF);
        rbuf.push_u32_le(0x8000_0000);
        rbuf.push_u32_be(0x7FFF_FFFF);
        rbuf.push_u64_le(0xFFFF_FFFF_FFFF_FFFF);
        rbuf.push_u64_be(0x0102_0304_0506_0708);
        let rvec = rbuf.into_vec();
        assert!(
            rt::bytes::cursor_tests::budget_signed_bool_and_patch(&mut wbuf, &rvec)
                == Some(0x0102_0304_0506_0708)
        );
        assert!(rt::bytes::eq(
            wbuf.view_of(),
            &[1, 0x00, 0x80, 0xFF, 0xFF, 0xFF, 0xFF]
        ));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn reader_view_of_returns_full_slice_and_reader_seek_validates_absolute_offsets() {
    rt::testing::check(|| {
        let mut empty = rt::Reader::new(b"");
        assert!(rt::bytes::eq(empty.view_of(), b""));
        assert!(matches!(empty.seek(0), Some(())));
        assert!(empty.pos() == 0 && empty.is_empty());
        assert!(matches!(empty.seek(1), None) && empty.pos() == 0);
        assert!(matches!(empty.seek(u64::MAX), None) && empty.pos() == 0);
        let mut r = rt::Reader::new(b"abcdef");
        assert!(rt::bytes::eq(r.view_of(), b"abcdef"));
        assert!(r.u16_be() == Some(0x6162));
        assert_eq!(r.pos(), 2);
        // view_of stays anchored at byte 0 regardless of cursor position and never moves pos.
        // view_of stays anchored at byte 0 regardless of cursor position and never moves pos.
        assert!(rt::bytes::eq(r.view_of(), b"abcdef"));
        assert_eq!(r.pos(), 2);
        assert!(matches!(r.seek(5), Some(())) && r.pos() == 5 && r.remaining() == 1);
        assert!(r.u8() == Some(b'f') && r.is_empty());
        assert!(rt::bytes::eq(r.view_of(), b"abcdef"));
        // Seek to exact EOF, same offset, and backward rewind.
        // Seek to exact EOF, same offset, and backward rewind.
        assert!(matches!(r.seek(6), Some(())) && r.pos() == 6 && r.is_empty());
        assert!(matches!(r.seek(7), None) && r.pos() == 6);
        assert!(matches!(r.seek(u64::MAX), None) && r.pos() == 6);
        assert!(matches!(r.seek(1), Some(())) && r.pos() == 1 && r.remaining() == 5);
        assert!(matches!(r.seek(1), Some(())) && r.pos() == 1);
        assert!(r.u16_be() == Some(0x6263) && r.pos() == 3);
        assert!(matches!(r.seek(7), None) && r.pos() == 3);
        assert!(matches!(r.seek(0), Some(())) && r.pos() == 0 && r.u8() == Some(b'a'));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn writer_resize_grows_with_fill_truncates_in_place_and_writer_put_bytes_overwrites_in_range() {
    rt::testing::check(|| {
        assert!((*rt::bytes::cursor_tests::CONST_SEEK_RESIZE_PUT_OK));
        assert!(rt::bytes::cursor_tests::const_seek_resize_put());
        let mut w = rt::Writer::new();
        w.put_bytes(0, b"");
        assert!(w.is_empty());
        w.resize(0, 0xFF);
        assert!(w.is_empty());
        w.resize(3, 0);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0]));
        w.resize(6, 0xAB);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0, 0xAB, 0xAB, 0xAB]));
        // Same-length resize is a no-op; truncate then re-grow overwrites old tail bytes.
        // Same-length resize is a no-op; truncate then re-grow overwrites old tail bytes.
        w.resize(6, 0xEE);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0, 0xAB, 0xAB, 0xAB]));
        w.resize(2, 0x99);
        assert!(w.len() == 2 && rt::bytes::eq(w.view_of(), &[0, 0]));
        w.resize(40, 0x5A);
        assert_eq!(w.len(), 40);
        assert!(w.view_of()[0] == 0 && w.view_of()[1] == 0);
        for i in 2u64..40 {
            assert_eq!(w.view_of()[i as usize], 0x5A);
        }
        // put_bytes at start, middle, end, and empty slice at EOF.
        // put_bytes at start, middle, end, and empty slice at EOF.
        w.resize(6, 0);
        w.put_bytes(0, b"AB");
        w.put_bytes(2, b"cd");
        w.put_bytes(4, b"EF");
        w.put_bytes(3, b"");
        w.put_bytes(6, b"");
        assert!(w.len() == 6 && rt::bytes::eq(w.view_of(), b"ABcdEF"));
        w.resize(0, 0);
        assert!(w.is_empty());
        let mut pre = rt::Writer::with_capacity(16);
        assert!(rt::bytes::cursor_tests::budget_seek_resize_put(&mut pre));
        assert!(rt::bytes::eq(
            pre.view_of(),
            &[0xCC, 0xCC, b'h', b'i', 0xCC, 0xCC, 0xDD, 0xDD]
        ));
        Ok(())
    });
}
