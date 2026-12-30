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
