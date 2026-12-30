//! Translated from `std.tests.bytes`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes_tests.blood
// Deterministic tests
#[test]
#[cfg(test)]
fn allocation_budgets_hold_for_empty_bulk_scan_ascii_utf_8_transfer_and_format_paths() {
    rt::testing::check(|| {
        let (c_new, c_cap0, c_zero0, c_def, c_vzero0, c_vcap0) =
            rt::bytes_tests::budget_unused_empty();
        assert_eq!(c_new, 0);
        assert_eq!(c_cap0, 0);
        assert_eq!(c_zero0, 0);
        assert_eq!(c_def, 0);
        assert_eq!(c_vzero0, 0);
        assert_eq!(c_vcap0, 0);
        let want: u64 = 1_600_000;
        let payload = rt::bytes_tests::pattern_vec(want, 1, 0);
        let mut bulk = Bytes::new();
        rt::bytes_tests::budget_push_bulk(&mut bulk, &payload);
        assert_eq!(bulk.len() as u64, want);
        assert_eq!(bulk.capacity() as u64, want);
        assert_eq!(bulk[0], 0);
        assert_eq!(bulk[1], 1);
        assert_eq!(bulk[(want - 1) as usize], ((want - 1) & 255) as u8);
        assert!(rt::bytes::eq(&bulk, &payload));
        let mut empty_ws = Bytes::new();
        let stats = rt::bytes_tests::budget_write_spare_empty(&mut empty_ws);
        assert_eq!(stats.added, 0);
        assert_eq!(stats.capacity, 0);
        assert_eq!(stats.remaining, 0);
        assert_eq!(stats.written_len, 0);
        assert_eq!(stats.total_len, 0);
        assert_eq!(stats.written_slice_len, 0);
        assert_eq!(stats.history_len, 0);
        assert!(empty_ws.is_empty());
        assert_eq!(empty_ws.capacity() as u64, 0);
        let mut bh = Bytes::with_capacity(560);
        for _i in 0u64..20 {
            rt::push_bytes(&mut bh, "alpha_0 value_xa node_id ".as_bytes());
        }
        let ps = bh.len() as u64;
        rt::push_bytes(
            &mut bh,
            "struct enum trait service layer impl const namespace ".as_bytes(),
        );
        let (p1, p2, p3) =
            rt::bytes_tests::budget_find_any(&bh, b"struct", b"namespace", b"missing_keyword_xyz");
        assert_eq!(p1, ps);
        assert_eq!(p2, ps + 43);
        assert_eq!(p3, bh.len() as u64);
        for &kw in ["enum", "trait", "service", "layer", "impl", "const"].iter() {
            let kv = kw.as_bytes().to_vec();
            let p = rt::bytes::find(&bh, 0, bh.len() as u64, &kv);
            assert!(p >= ps);
            assert!(p < bh.len() as u64);
        }
        let empty_a = Bytes::new();
        let mut small_a = Bytes::new();
        rt::push_bytes(&mut small_a, "hi".as_bytes());
        let (sso_empty, sso_small) = rt::bytes_tests::budget_ascii_sso(&empty_a, &small_a)?;
        assert_eq!(&*sso_empty, "");
        assert_eq!(&*sso_small, "hi");
        let mut long_a = Bytes::with_capacity(64);
        rt::bytes_tests::fill_bytes(&mut long_a, b'a', 64);
        let heap_a = rt::bytes_tests::budget_ascii_heap_one(&long_a)?;
        assert_eq!(heap_a.len() as u64, 64);
        for i in 0u64..64 {
            assert_eq!(heap_a.as_bytes()[i as usize], b'a');
        }
        let u_bad = "café-λ-🔥".as_bytes().to_vec();
        assert!(rt::bytes_tests::budget_ascii_err(&u_bad) == Some(3));
        let mut clean = Bytes::with_capacity(600);
        for i in 0u64..600 {
            rt::push_byte(&mut clean, (i & 127) as u8);
        }
        let mut dirty = rt::clone_vec(&clean);
        for &pos in [
            0u64, 1, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 255, 256, 257, 511, 512,
            519, 599,
        ]
        .iter()
        {
            let saved = dirty[pos as usize];
            for &bad_byte in [0x80u8, 0xFF].iter() {
                dirty[pos as usize] = bad_byte;
                let (ok_clean, ok_dirty) = rt::bytes_tests::budget_is_ascii(&clean, &dirty);
                assert!(ok_clean);
                assert!(!ok_dirty);
                assert!(rt::bytes_tests::utf8_err_at(&dirty) == Some(pos));
            }
            dirty[pos as usize] = saved;
        }
        assert!(rt::bytes::is_ascii(&dirty));
        let mut valid = Bytes::new();
        for _i in 0u64..8 {
            rt::push_bytes(
                &mut valid,
                "abcdefghijkl\u{00e9}\u{00fc}\u{4e2d} \u{1f600}".as_bytes(),
            );
        }
        let mut bad = Bytes::new();
        rt::push_bytes(&mut bad, "0123456789abcdef0123456789abcdef".as_bytes());
        rt::push_bytes(&mut bad, b"\xed\xa0\x80end!");
        let (ok_valid, ok_bad) = rt::bytes_tests::budget_validate_utf8(&valid, &bad);
        assert!(ok_valid);
        assert!(!ok_bad);
        assert_eq!(&*rt::bytes_tests::budget_bytes_into_str(Bytes::new())?, "");
        assert_eq!(
            &*rt::bytes_tests::budget_bytes_into_str(Bytes::with_capacity(4096))?,
            ""
        );
        let lower = "abcdefghijklmnopqrstuvwxyz";
        for n in 0u64..=26 {
            let mut b = Bytes::with_capacity(n as usize);
            for i in 0..n {
                rt::push_byte(&mut b, (97 + (i % 26)) as u8);
            }
            let want_s = &lower[..n as usize];
            let mut got = rt::bytes_tests::budget_bytes_into_str(b)?;
            assert_eq!(got.len() as u64, n);
            assert_eq!(&*got, AsRef::<str>::as_ref(&want_s));
            assert_eq!(&*got.clone(), AsRef::<str>::as_ref(&want_s));
            assert!(&got[..n as usize] == want_s);
            if n > 0 {
                assert!(&got[..1] == &want_s[..1]);
                assert!(
                    &got[(n - 1) as usize..n as usize] == &want_s[(n - 1) as usize..n as usize]
                );
            }
            got.push_str("!");
            assert_eq!(got.len() as u64, n + 1);
        }
        for &pad in [1u64, 2, 23, 24, 100].iter() {
            let mut b = Bytes::with_capacity(4096);
            for i in 0..pad {
                rt::push_byte(&mut b, (65 + (i % 26)) as u8);
            }
            let mut got = rt::bytes_tests::budget_bytes_into_str(b)?;
            assert_eq!(got.len() as u64, pad);
            for i in 0..pad {
                assert_eq!(got.as_bytes()[i as usize], (65 + (i % 26)) as u8);
            }
            got.push_str("TAIL");
            assert_eq!(got.len() as u64, pad + 4);
        }
        let mut tb = Bytes::with_capacity(64);
        rt::push_bytes(&mut tb, b"valid\xff");
        tb.truncate(5);
        assert_eq!(&*rt::bytes_tests::budget_bytes_into_str(tb)?, "valid");
        let zs = rt::bytes_tests::budget_bytes_into_str(vec![0; 32])?;
        assert_eq!(zs.len() as u64, 32);
        for i in 0u64..32 {
            assert_eq!(zs.as_bytes()[i as usize], 0);
        }
        let mut b8 = Bytes::with_capacity(8192);
        let mut u8b = Bytes::with_capacity(8192);
        let mut b8_want = Str::new();
        let mut u8_want = Str::new();
        for _i in 0u64..128 {
            let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
            rt::push_bytes(&mut b8, line.as_bytes());
            b8_want.push_str(line);
        }
        for _i in 0u64..256 {
            let piece = "café λ 世界 🚀 ";
            rt::push_bytes(&mut u8b, piece.as_bytes());
            u8_want.push_str(piece);
        }
        let b8_got = rt::bytes_tests::budget_bytes_into_str(b8)?;
        assert_eq!(b8_got.len() as u64, 8192);
        assert_eq!(&*b8_got, &*b8_want);
        let u8_got = rt::bytes_tests::budget_bytes_into_str(u8b)?;
        assert_eq!(u8_got.len() as u64, u8_want.len() as u64);
        assert_eq!(&*u8_got, &*u8_want);
        let mut b16 = Bytes::with_capacity(16_384);
        for _i in 0u64..256 {
            rt::push_bytes(
                &mut b16,
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".as_bytes(),
            );
        }
        let s16 = rt::bytes_tests::budget_bytes_into_str_zero_copy(b16)?;
        assert_eq!(s16.len() as u64, 16_384);
        assert!(&s16[..16] == "0123456789abcdef");
        assert!(&s16[16_368..16_384] == "0123456789abcdef");
        let mut bad4 = Bytes::with_capacity(4096);
        bad4.resize(4000, b'a');
        rt::push_byte(&mut bad4, 0xff);
        assert!(rt::bytes_tests::budget_bytes_into_str_err(bad4) == Some(4000));
        let mut v16: Vec<u8> = Vec::with_capacity(16_384);
        for _i in 0u64..256 {
            rt::push_bytes(
                &mut v16,
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".as_bytes(),
            );
        }
        let vs16 = rt::bytes_tests::budget_vec_into_str(v16)?;
        assert_eq!(vs16.len() as u64, 16_384);
        assert!(&vs16[..16] == "0123456789abcdef");
        assert!(&vs16[16_368..16_384] == "0123456789abcdef");
        let oe = rt::bytes_tests::budget_of_str_empty();
        assert!(oe.is_empty());
        assert_eq!(oe.capacity() as u64, 0);
        let mut big = Str::new();
        for _i in 0u64..64 {
            big.push_str("abcd");
        }
        let gb = rt::bytes_tests::budget_of_str_one(&big);
        assert_eq!(gb.len() as u64, 256);
        assert_eq!(gb[0], b'a');
        assert_eq!(gb[1], b'b');
        assert_eq!(gb[2], b'c');
        assert_eq!(gb[3], b'd');
        assert_eq!(gb[255], b'd');
        let gu = rt::bytes_tests::budget_of_str_one("café-λ-🔥");
        assert!(&gu == b"caf\xc3\xa9-\xce\xbb-\xf0\x9f\x94\xa5");
        assert_eq!(&*bytes_to_str(&gu)?, "café-λ-🔥");
        let mut bu = Bytes::with_capacity(128);
        rt::bytes_tests::budget_push_u64(&mut bu);
        assert_eq!(
            &*bytes_to_str(&bu)?,
            "0,9,10,99,100,10000000000000000,100000000000000000,18446744073709551615"
        );
        let mut tight = Bytes::with_capacity(18);
        rt::bytes_tests::budget_push_int_tight(&mut tight);
        assert_eq!(tight.capacity() as u64, 18);
        assert_eq!(&*bytes_to_str(&tight)?, "12345,-6789,42,0,9");
        for spare in 19u64..=30 {
            let mut sq = Bytes::with_capacity(spare as usize);
            rt::bytes_tests::budget_push_int_tight(&mut sq);
            assert_eq!(sq.capacity() as u64, spare);
            assert_eq!(&*bytes_to_str(&sq)?, "12345,-6789,42,0,9");
        }
        let mut exact20 = Bytes::with_capacity(20);
        rt::bytes_tests::budget_push_i64(&mut exact20, i64::MIN);
        assert_eq!(exact20.capacity() as u64, 20);
        assert_eq!(&*bytes_to_str(&exact20)?, "-9223372036854775808");
        let mut pre = Bytes::with_capacity(32);
        assert_eq!(rt::bytes_tests::budget_push_scalars(&mut pre), 16);
        assert_eq!(pre.len() as u64, 16);
        assert!(&pre == b"a\xc3\xa9\xe2\x86\x92\xf0\x9d\x84\x9e\xef\xbf\xbd\xef\xbf\xbd");
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_growth_reserve_clear_truncate_and_set_match_the_capacity_contract() {
    rt::testing::check(|| {
        // First push takes 64 bytes; subsequent overflows at least double; clear keeps cap.
        // First push takes 64 bytes; subsequent overflows at least double; clear keeps cap.
        let mut g = Bytes::new();
        assert_eq!(g.len() as u64, 0);
        assert_eq!(g.capacity() as u64, 0);
        rt::push_byte(&mut g, 0);
        let c1 = g.capacity() as u64;
        assert_eq!(g.len() as u64, 1);
        assert_eq!(c1, 64);
        assert_eq!(g[0], 0);
        for i in 1..c1 {
            rt::push_byte(&mut g, (i & 255) as u8);
        }
        assert_eq!(g.capacity() as u64, c1);
        rt::push_byte(&mut g, (c1 & 255) as u8);
        let c2 = g.capacity() as u64;
        assert_eq!(g.len() as u64, c1 + 1);
        assert!(c2 >= c1 * 2);
        for i in (c1 + 1)..=c2 {
            rt::push_byte(&mut g, (i & 255) as u8);
        }
        let c3 = g.capacity() as u64;
        assert!(c3 >= c2 * 2);
        for i in (c2 + 1)..1000 {
            rt::push_byte(&mut g, (i & 255) as u8);
        }
        assert_eq!(g.len() as u64, 1000);
        assert!(g.capacity() >= 1000);
        for i in 0u64..1000 {
            assert_eq!(g[i as usize], (i & 255) as u8);
        }
        let gcap = g.capacity() as u64;
        g.clear();
        rt::push_byte(&mut g, 7);
        assert_eq!(g.len() as u64, 1);
        assert_eq!(g.capacity() as u64, gcap);
        assert_eq!(g[0], 7);
        let mut r = Bytes::with_capacity(4);
        rt::push_bytes(&mut r, b"\x01\x02\x03\x04");
        rt::push_bytes(&mut r, b"");
        let rcap = r.capacity() as u64;
        bytes_reserve(&mut r, 0);
        assert_eq!(r.capacity() as u64, rcap);
        rt::push_byte(&mut r, 5);
        let rcap2 = r.capacity() as u64;
        let mut re = Bytes::new();
        bytes_reserve(&mut re, 10);
        assert!(re.is_empty());
        assert!(re.capacity() >= 10);
        bytes_reserve(&mut r, 1);
        assert_eq!(r.capacity() as u64, rcap2);
        assert!(rcap >= 4);
        r.truncate(2);
        r[0] = 9;
        assert_eq!(r.len() as u64, 2);
        assert_eq!(r.capacity() as u64, rcap2);
        assert_eq!(r[0], 9);
        assert_eq!(r[1], 2);
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_and_vec_u8_preserve_backing_zeroize_slice_mut_ownership_into_vec_into_buf_and_grow_u8() {
    rt::testing::check(|| {
        let mut b = vec![0; 16];
        for i in 0u64..16 {
            assert_eq!(b[i as usize], 0);
        }
        {
            let sm = &mut b[14..16];
            assert_eq!(sm.len() as u64, 2);
            sm[0] = b'A';
            sm[1] = b'B';
        }
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&b, 14, 16)?, "AB");
        assert!(rt::vec_::view_span(&b, Span { off: 14, len: 2 }) == b"AB");
        assert!(rt::vec_::view_span(&b, Span { off: 0, len: 0 }).is_empty());
        assert!(rt::vec_::view_span(&b, Span { off: 16, len: 0 }).is_empty());
        let mut empty_sm = Bytes::new();
        assert_eq!((&mut empty_sm[..0]).len() as u64, 0);
        let mut sm_b = Bytes::new();
        rt::push_bytes(&mut sm_b, "abcdef".as_bytes());
        assert_eq!((&mut sm_b[..0]).len() as u64, 0);
        assert_eq!((&mut sm_b[3..3]).len() as u64, 0);
        assert_eq!((&mut sm_b[6..6]).len() as u64, 0);
        b.resize(4, 0);
        rt::bytes::push_str_range(&mut b, "hello-world", 5, 6);
        b.resize(14, 42);
        rt::bytes::bytes_::truncate_zeroize(&mut b, 10);
        assert_eq!(b.len() as u64, 10);
        // zeroize wipes full backing capacity even after partial consume, full consume, or clear.
        // zeroize wipes full backing capacity even after partial consume, full consume, or clear.
        let cap = b.capacity() as u64;
        for &used in [5u64, 10].iter() {
            b.resize(10, 42);
            b.drain(..used as usize);
            assert_eq!(b.len() as u64, 10 - used);
            rt::bytes::bytes_::zeroize(&mut b);
            assert!(b.is_empty());
            assert_eq!(b.capacity() as u64, cap);
        }
        b.resize(10, 42);
        b.clear();
        rt::bytes::bytes_::zeroize(&mut b);
        assert!(b.is_empty());
        assert_eq!(b.capacity() as u64, cap);
        // to_str owns its bytes across rewrite; into_vec trims spare and isolates clones; 256B binary round-trip.
        // to_str owns its bytes across rewrite; into_vec trims spare and isolates clones; 256B binary round-trip.
        let mut own = Bytes::with_capacity(16);
        rt::push_bytes(&mut own, "owned-text".as_bytes());
        let copied = bytes_to_str(&own).unwrap_or_default();
        own.truncate(0);
        rt::push_bytes(&mut own, "XXXXXXXXXX".as_bytes());
        assert_eq!(&*copied, "owned-text");
        assert_eq!(&*bytes_to_str(&own)?, "XXXXXXXXXX");
        let mut mb = Bytes::with_capacity(64);
        rt::push_bytes(&mut mb, "héllo-world".as_bytes());
        assert_eq!(&*bytes_to_str(&mb)?, "héllo-world");
        let mut eb = Bytes::with_capacity(64);
        rt::push_bytes(&mut eb, "grew".as_bytes());
        assert_eq!(&*bytes_to_str(&eb)?, "grew");
        assert!(Bytes::new().is_empty());
        let mut v1: Vec<u8> = Vec::with_capacity(64);
        v1.push(b'h');
        v1.push(b'i');
        let mut b1 = v1;
        assert_eq!(&*bytes_to_str(&b1)?, "hi");
        rt::push_bytes(&mut b1, "-from!".as_bytes());
        assert_eq!(&*bytes_to_str(&b1)?, "hi-from!");
        b1.drain(..3);
        b1.truncate(4);
        assert_eq!(&*bytes_to_str(&b1)?, "from");
        let mut orig = Bytes::with_capacity(32);
        rt::push_bytes(&mut orig, "abcd".as_bytes());
        let snap = rt::clone_vec(&orig);
        let mut owned = orig;
        owned[0] = b'Z';
        owned.push(b'!');
        assert_eq!(&*bytes_to_str(&snap)?, "abcd");
        assert_eq!(owned.len() as u64, 5);
        assert_eq!(owned[0], b'Z');
        assert_eq!(owned[4], b'!');
        let mut raw_bin = Bytes::with_capacity(300);
        for i in 0u64..256 {
            rt::push_byte(&mut raw_bin, i as u8);
        }
        let rv = raw_bin;
        assert_eq!(rv.len() as u64, 256);
        for i in 0u64..256 {
            assert_eq!(rv[i as usize], i as u8);
        }
        let rb = rv;
        assert_eq!(rb.len() as u64, 256);
        for i in 0u64..256 {
            assert_eq!(rb[i as usize], i as u8);
        }
        // Span edges, 0-len copy at end, into_buf, zeroed_u8, literal cap, grow_u8, backing zeroize, and Wipe.
        // Span edges, 0-len copy at end, into_buf, zeroed_u8, literal cap, grow_u8, backing zeroize, and Wipe.
        let mut v: Vec<u8> = Vec::with_capacity(64);
        rt::push_bytes(&mut v, "abcdef".as_bytes());
        copy_bytes(&mut v, 6, b"xy", 0, 0);
        copy_bytes(&mut v, 6, b"x", 0, 0);
        assert!(rt::vec_::view_span(&v, Span { off: 0, len: 0 }).is_empty());
        assert!(rt::vec_::view_span(&v, Span { off: 6, len: 0 }).is_empty());
        assert!(rt::vec_::view_span(&v, Span { off: 2, len: 3 }) == b"cde");
        let raw_buf = v;
        assert_eq!(raw_buf.len() as u64, 6);
        assert_eq!(raw_buf[0], b'a');
        assert_eq!(raw_buf[5], b'f');
        let vz: Vec<u8> = vec![0u8; 16];
        for i in 0u64..16 {
            assert_eq!(vz[i as usize], 0);
        }
        let lit: Vec<u8> = b"abc".to_vec();
        assert!(lit.capacity() >= 3);
        assert!(rt::bytes_tests::vec_cap_param(&lit) >= 3);
        assert!(rt::bytes_tests::vec_cap_view(&lit) >= 3);
        let mut vg: Vec<u8> = Vec::new();
        rt::vec_::grow_u8(&mut vg, 10);
        let vc1 = vg.capacity() as u64;
        if rt::perf::steps() == 0 {
            assert!(vc1 >= 64);
            rt::push_bytes(&mut vg, "keep".as_bytes());
            rt::vec_::grow_u8(&mut vg, vc1 + 1);
            assert_eq!(&*bytes_to_str(&vg)?, "keep");
            assert!(vg.capacity() as u64 >= vc1 * 2);
        } else {
            assert_eq!(vc1, 0);
            rt::push_bytes(&mut vg, "keep".as_bytes());
            assert_eq!(vg.capacity() as u64, 4);
        }
        let mut vgl: Vec<u8> = Vec::new();
        rt::vec_::grow_u8(&mut vgl, 500);
        assert!(vgl.is_empty());
        assert!((rt::perf::steps() != 0 || vgl.capacity() >= 500));
        let mut vwc: Vec<u8> = Vec::with_capacity(64);
        if rt::perf::steps() == 0 {
            let wc = vwc.capacity() as u64;
            assert!(wc >= 64);
            rt::push_byte(&mut vwc, 7);
            vwc.truncate(0);
            assert_eq!(vwc.capacity() as u64, wc);
        }
        let mut vc: Vec<u8> = Vec::new();
        rt::push_bytes(&mut vc, "abcd234h".as_bytes());
        let vc_cap = vc.capacity() as u64;
        vc.drain(..0);
        assert_eq!(vc.len() as u64, 8);
        vc.drain(..3);
        assert_eq!(&*bytes_to_str(&vc)?, "d234h");
        vc.drain(..5);
        assert!(vc.is_empty());
        if rt::perf::steps() == 0 {
            assert_eq!(vc.capacity() as u64, vc_cap);
        }
        let mut vr: Vec<u8> = Vec::new();
        rt::vec_::resize_u8(&mut vr, 0, 9);
        assert!(vr.is_empty());
        assert_eq!(vr.capacity() as u64, 0);
        rt::vec_::resize_u8(&mut vr, 20, 0x5A);
        assert_eq!(vr.len() as u64, 20);
        assert_eq!(vr[0], 0x5A);
        assert_eq!(vr[19], 0x5A);
        rt::vec_::resize_u8(&mut vr, 5, 0);
        assert_eq!(vr.len() as u64, 5);
        rt::vec_::resize_u8(&mut vr, 12, 0);
        assert_eq!(vr[4], 0x5A);
        for i in 5u64..12 {
            assert_eq!(vr[i as usize], 0);
        }
        let mut sec: Vec<u8> = Vec::with_capacity(48);
        rt::vec_::resize_u8(&mut sec, 32, 0xA5);
        let scap = sec.capacity() as u64;
        rt::bytes_::truncate_zeroize(&mut sec, 40);
        assert_eq!(sec.len() as u64, 32);
        rt::bytes_::truncate_zeroize(&mut sec, 10);
        assert_eq!(sec.len() as u64, 10);
        if rt::perf::steps() == 0 {
            rt::bytes_tests::vec_test_grow_u8(&mut sec, 10, 32);
            for i in 10u64..32 {
                assert_eq!(sec[i as usize], 0);
            }
            sec.truncate(10);
        }
        sec.drain(..4);
        rt::bytes_::zeroize(&mut sec);
        assert!(sec.is_empty());
        if rt::perf::steps() == 0 {
            assert_eq!(sec.capacity() as u64, scap);
            rt::bytes_tests::vec_test_grow_u8(&mut sec, 0, 32);
            for i in 0u64..32 {
                assert_eq!(sec[i as usize], 0);
            }
            sec.truncate(0);
        }
        let mut esec: Vec<u8> = Vec::new();
        rt::bytes_::zeroize(&mut esec);
        assert!(esec.is_empty());
        assert_eq!(esec.capacity() as u64, 0);
        let mut wv: Vec<u8> = Vec::new();
        rt::push_bytes(&mut wv, "secret".as_bytes());
        rt::crypto_volatile_zero_vec_u8(&mut wv);
        assert!(wv.is_empty());
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_write_spare_handles_freed_blocks_push_with_copy_within_static_isolation_and_swap() {
    rt::testing::check(|| {
        // Freed 24-byte 0xA5 block is never committed or readable via write_spare.
        // Freed 24-byte 0xA5 block is never committed or readable via write_spare.
        {
            let mut victim = Bytes::with_capacity(24);
            victim.resize(24, 0xA5);
            assert_eq!(std::hint::black_box::<u8>(victim[0]), 0xA5);
        }
        let mut poc = Bytes::new();
        assert_eq!(
            write_spare(&mut poc, 24, |w: &mut SpareWriter| {
                assert_eq!(w.capacity(), 24);
                assert_eq!(w.remaining(), 24);
                assert_eq!(w.written_len(), 0);
                assert_eq!(w.total_len(), 0);
                assert_eq!(w.written().len() as u64, 0);
                assert_eq!(w.history().len() as u64, 0);
            }),
            0
        );
        assert_eq!(poc.len() as u64, 0);
        // Exact write, grow partial write, zero write, and rollback on failure.
        // Exact write, grow partial write, zero write, and rollback on failure.
        let mut b = Bytes::with_capacity(4);
        rt::push_bytes(&mut b, "hi".as_bytes());
        assert_eq!(
            write_spare(&mut b, 2, |w: &mut SpareWriter| {
                assert_eq!(w.capacity(), 2);
                assert_eq!(w.total_len(), 2);
                assert_eq!(w.written_len(), 0);
                assert_eq!(w.remaining(), 2);
                w.push(b'!');
                w.push(b'?');
                assert!(w.written() == b"!?");
                assert!(w.history() == b"hi!?");
                assert_eq!(w.last_byte(), b'?');
            }),
            2
        );
        assert!(&b == b"hi!?");
        assert_eq!(
            write_spare(&mut b, 200, |w: &mut SpareWriter| {
                assert_eq!(w.capacity(), 200);
                w.push_bytes(b"ABC");
                assert_eq!(w.written_len(), 3);
                assert_eq!(w.remaining(), 197);
            }),
            3
        );
        assert_eq!(b.len() as u64, 7);
        assert!(&b == b"hi!?ABC");
        assert_eq!(
            write_spare(&mut b, 16, |w: &mut SpareWriter| {
                assert_eq!(w.capacity(), 16);
                assert_eq!(w.remaining(), 16);
            }),
            0
        );
        assert_eq!(b.len() as u64, 7);
        assert!(&b == b"hi!?ABC");
        let rolled: Option<u64> = match 'try_1: {
            let _ = match rt::write_spare_or(
                &mut b,
                32,
                |w: &mut SpareWriter| -> Result<_, Malformed> {
                    w.push(0xAA);
                    w.fill(0xBB, 4);
                    rt::bytes_tests::trigger_malformed()?;
                    Ok(())
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(rolled == Some(0));
        assert!(&b == b"hi!?ABC");
        // fill + push_xor across 32-byte SIMD path + tail, and push_with atomic rollback.
        // fill + push_xor across 32-byte SIMD path + tail, and push_with atomic rollback.
        let lhs = rt::bytes_tests::pattern_vec(41, 7, 3);
        let rhs = rt::bytes_tests::pattern_vec(41, 13, 5);
        let mut fx = Bytes::new();
        assert_eq!(
            write_spare(&mut fx, 80, |w: &mut SpareWriter| {
                w.fill(0x5C, 35);
                w.push_xor(&lhs, &rhs);
            }),
            76
        );
        for i in 0u64..35 {
            assert_eq!(fx[i as usize], 0x5C);
        }
        for i in 0u64..41 {
            assert_eq!(fx[(35 + i) as usize], (lhs[i as usize] ^ rhs[i as usize]));
        }
        let mut pw = Bytes::new();
        rt::push_byte(&mut pw, 9);
        assert_eq!(
            rt::sure(rt::write_spare_or(
                &mut pw,
                16,
                |w: &mut SpareWriter| -> Result<_, std::convert::Infallible> {
                    let mut next: u8 = 10;
                    rt::sure(w.push_with(0, || -> Result<_, std::convert::Infallible> {
                        next = 99;
                        Ok(99)
                    }));
                    assert_eq!(next, 10);
                    assert_eq!(w.written_len(), 0);
                    rt::sure(w.push_with(3, || -> Result<_, std::convert::Infallible> {
                        let v = next;
                        next += 1;
                        Ok(v)
                    }));
                    let failed = match 'try_4: {
                        let mut step: u8 = 0;
                        match w.push_with(4, || -> Result<_, Malformed> {
                            if step == 2 {
                                rt::bytes_tests::trigger_malformed()?;
                            }
                            step += 1;
                            Ok(0xEE)
                        }) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Malformed { .. }) => true,
                    };
                    assert!(failed);
                    assert!(w.written() == b"\x0a\x0b\x0c");
                    Ok(())
                }
            )),
            3
        );
        assert!(&pw == b"\x09\x0a\x0b\x0c");
        // Exact-cap copy_within (no wild-copy past cap), static literal detach, and nested swap rollback.
        // Exact-cap copy_within (no wild-copy past cap), static literal detach, and nested swap rollback.
        let mut cw = Bytes::new();
        rt::push_bytes(&mut cw, "HIST_".as_bytes());
        assert_eq!(
            write_spare(&mut cw, 256, |w: &mut SpareWriter| {
                w.copy_within(5, 10);
                assert_eq!(w.byte_at(0), b'H');
                assert_eq!(w.byte_at(14), b'_');
                assert!(w.written() == b"HIST_HIST_");
                w.copy_within(1, 0);
                w.push(b'R');
                w.copy_within(1, 37);
                w.push_bytes(b"xyz");
                w.copy_within(3, 17);
                w.copy_within(8, 5);
                w.copy_within(8, 19);
                w.copy_within(16, 6);
                w.copy_within(16, 24);
                w.copy_within(16, 41);
            }),
            163
        );
        let cv = &cw[..];
        let xyz: [u8; 3] = [b'x', b'y', b'z'];
        assert!(&cv[..15] == b"HIST_HIST_HIST_");
        for i in 15u64..53 {
            assert_eq!(cv[i as usize], b'R');
        }
        for i in 0u64..20 {
            assert_eq!(cv[(53 + i) as usize], xyz[(i % 3) as usize]);
        }
        for i in 73u64..97 {
            assert_eq!(cv[i as usize], cv[(i - 8) as usize]);
        }
        for i in 97u64..168 {
            assert_eq!(cv[i as usize], cv[(i - 16) as usize]);
        }
        let mut tight = Bytes::new();
        rt::push_bytes(&mut tight, "0123456789abcdef".as_bytes());
        assert_eq!(
            write_spare(&mut tight, 17, |w: &mut SpareWriter| w.copy_within(16, 17)),
            17
        );
        assert!(&tight == b"0123456789abcdef0123456789abcdef0");
        let a_lit: Vec<u8> = vec![65, 66, 67, 68];
        let mut b_iso = rt::clone_vec(&a_lit);
        b_iso.truncate(1);
        assert_eq!(
            write_spare(&mut b_iso, 2, |w: &mut SpareWriter| {
                w.push(b'x');
                w.push(b'y');
            }),
            2
        );
        assert!(&a_lit == b"ABCD");
        assert!(&b_iso == b"Axy");
        let mut b_lit = vec![65, 66, 67, 68];
        b_lit.truncate(1);
        assert_eq!(
            write_spare(&mut b_lit, 2, |w: &mut SpareWriter| {
                w.push(b'1');
                w.push(b'2');
            }),
            2
        );
        assert!(&b_lit == b"A12");
        let mut s1 = Bytes::new();
        rt::push_bytes(&mut s1, "short".as_bytes());
        let mut s2 = Bytes::new();
        rt::push_bytes(&mut s2, "much-longer-prefix".as_bytes());
        let swapped = match 'try_9: {
            let _ = match rt::write_spare_or(
                &mut s1,
                8,
                |w1: &mut SpareWriter| -> Result<_, Malformed> {
                    w1.push(b'!');
                    let _ = write_spare(&mut s2, 8, |w2: &mut SpareWriter| std::mem::swap(w1, w2));
                    rt::bytes_tests::trigger_malformed()?;
                    Ok(())
                },
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Malformed { .. }) => true,
        };
        assert!(swapped);
        assert!(&s1 == b"much-longer-prefix");
        assert!(&s2 == b"short!");
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn spare_write_exact_uninit_writes_exact_spare_slices() {
    rt::testing::check(|| {
        let mut b = Bytes::new();
        rt::push_bytes(&mut b, b"pre:");
        assert_eq!(
            write_spare(&mut b, 10, |w: &mut SpareWriter| {
                rt::bytes::fill_exact_for_tests(w, 0, b'x');
                assert_eq!(w.written_len(), 0);
                assert_eq!(w.remaining(), 10);
                rt::bytes::fill_exact_for_tests(w, 4, b'a');
                assert_eq!(w.written_len(), 4);
                assert_eq!(w.total_len(), 8);
                assert_eq!(w.remaining(), 6);
                rt::bytes::fill_exact_for_tests(w, 6, b'b');
                assert_eq!(w.written_len(), 10);
                assert_eq!(w.remaining(), 0);
            }),
            10
        );
        assert!(rt::bytes::eq(&b, b"pre:aaaabbbbbb"));
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn endian_helpers_preserve_exact_layouts_24_bit_truncation_sign_extension_stores_and_literal_detach()
 {
    rt::testing::check(|| {
        let data: &[u8] = b"\x00\x00\xff\xff\x01\x23\x89\xab\xcd\xef\x7f\x80\xfe\xdc\x10\x32";
        for len in 2..=data.len() as u64 {
            let sub = &data[..len as usize];
            for at in 0..=(len - 2) {
                let le = sub[at as usize] as u16 | ((sub[(at + 1) as usize] as u16) << 8);
                let be = ((sub[at as usize] as u16) << 8) | sub[(at + 1) as usize] as u16;
                assert_eq!(load_u16_le(sub, at), le);
                assert_eq!(load_u16_be(sub, at), be);
                assert_eq!(rt::bytes::load_i16_le(sub, at), le as i16);
                assert_eq!(rt::bytes::load_i16_be(sub, at), be as i16);
            }
        }
        assert_eq!(load_u16_le(b"\x34\x12", 0), 0x1234);
        assert_eq!(load_u16_be(b"\x12\x34", 0), 0x1234);
        assert_eq!(load_u16_le(data, 14), 0x3210);
        assert_eq!(load_u16_be(data, 14), 0x1032);
        assert_eq!(load_u32_be(data, 4), 0x0123_89ab);
        assert_eq!(load_u64_be(data, 4), 0x0123_89ab_cdef_7f80);
        let mut buf = Bytes::with_capacity(3);
        rt::push_byte(&mut buf, 0xaa);
        rt::push_bytes(&mut buf, &0x0102u16.to_be_bytes());
        rt::bytes::bytes_::push_u24_be(&mut buf, 0x010203);
        rt::push_bytes(&mut buf, &0x0102_0304u32.to_be_bytes());
        rt::push_bytes(&mut buf, &0x0102_0304_0506_0708u64.to_be_bytes());
        rt::push_bytes(&mut buf, &0x0102u16.to_le_bytes());
        assert!(&buf[1..6] == b"\x01\x02\x01\x02\x03");
        assert!(&buf[6..10] == b"\x01\x02\x03\x04");
        assert!(&buf[10..18] == b"\x01\x02\x03\x04\x05\x06\x07\x08");
        assert!(&buf[18..20] == b"\x02\x01");
        // Force the cold reserve-and-store fallback on empty (cap = 0) and one-byte-short (cap = width, len = 1) buffers.
        // Force the cold reserve-and-store fallback on empty (cap = 0) and one-byte-short (cap = width, len = 1) buffers.
        for prefix in 0u64..=1 {
            let mut grow_u16_le = rt::bytes_tests::make_prefixed_bytes(prefix, 2);
            rt::push_bytes(&mut grow_u16_le, &0x0102u16.to_le_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u16_le,
                prefix,
                b"\x02\x01",
                "push_u16_le slow",
            );
            let mut grow_u16_be = rt::bytes_tests::make_prefixed_bytes(prefix, 2);
            rt::push_bytes(&mut grow_u16_be, &0x0102u16.to_be_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u16_be,
                prefix,
                b"\x01\x02",
                "push_u16_be slow",
            );
            let mut grow_u24_le = rt::bytes_tests::make_prefixed_bytes(prefix, 3);
            rt::bytes::bytes_::push_u24_le(&mut grow_u24_le, 0xab01_0203);
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u24_le,
                prefix,
                b"\x03\x02\x01",
                "push_u24_le slow",
            );
            let mut grow_u24_be = rt::bytes_tests::make_prefixed_bytes(prefix, 3);
            rt::bytes::bytes_::push_u24_be(&mut grow_u24_be, 0xab01_0203);
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u24_be,
                prefix,
                b"\x01\x02\x03",
                "push_u24_be slow",
            );
            let mut grow_u32_le = rt::bytes_tests::make_prefixed_bytes(prefix, 4);
            rt::push_bytes(&mut grow_u32_le, &0x0102_0304u32.to_le_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u32_le,
                prefix,
                b"\x04\x03\x02\x01",
                "push_u32_le slow",
            );
            let mut grow_u32_be = rt::bytes_tests::make_prefixed_bytes(prefix, 4);
            rt::push_bytes(&mut grow_u32_be, &0x0102_0304u32.to_be_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u32_be,
                prefix,
                b"\x01\x02\x03\x04",
                "push_u32_be slow",
            );
            let mut grow_u64_le = rt::bytes_tests::make_prefixed_bytes(prefix, 8);
            rt::push_bytes(&mut grow_u64_le, &0x0102_0304_0506_0708u64.to_le_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u64_le,
                prefix,
                b"\x08\x07\x06\x05\x04\x03\x02\x01",
                "push_u64_le slow",
            );
            let mut grow_u64_be = rt::bytes_tests::make_prefixed_bytes(prefix, 8);
            rt::push_bytes(&mut grow_u64_be, &0x0102_0304_0506_0708u64.to_be_bytes());
            rt::bytes_tests::assert_prefixed_bytes(
                &grow_u64_be,
                prefix,
                b"\x01\x02\x03\x04\x05\x06\x07\x08",
                "push_u64_be slow",
            );
        }
        let mut b24 = Bytes::with_capacity(3);
        rt::bytes::bytes_::push_u24_be(&mut b24, 0xab01_0203);
        assert!(&b24 == b"\x01\x02\x03");
        rt::bytes::bytes_::put_u24_be(&mut b24, 0, u32::MAX);
        assert_eq!(rt::bytes::load_u24_be(&b24, 0), 0xff_ffff);
        rt::bytes::bytes_::put_u24_be(&mut b24, 0, 0xff00_0000);
        assert_eq!(rt::bytes::load_u24_be(&b24, 0), 0);
        // Exact-end puts (no trailing sentinel byte) preserve length and preceding bytes for every width.
        // Exact-end puts (no trailing sentinel byte) preserve length and preceding bytes for every width.
        let mut e2b = vec![0; 3];
        let mut e2v: Vec<u8> = vec![0u8; 3];
        e2b[0] = 0xAA;
        rt::bytes::set_byte(&mut e2v, 0, 0xAA);
        store_u16_le(&mut e2b, 1, 0x1234);
        store_u16_le(&mut e2v, 1, 0x1234);
        assert!(&e2b == b"\xaa\x34\x12");
        assert!(&e2v == b"\xaa\x34\x12");
        store_u16_be(&mut e2b, 1, 0xCAFE);
        store_u16_be(&mut e2v, 1, 0xCAFE);
        assert!(&e2b == b"\xaa\xca\xfe");
        assert!(&e2v == b"\xaa\xca\xfe");
        let mut e3b = vec![0; 4];
        let mut e3v: Vec<u8> = vec![0u8; 4];
        e3b[0] = 0xAA;
        rt::bytes::set_byte(&mut e3v, 0, 0xAA);
        rt::bytes::bytes_::put_u24_le(&mut e3b, 1, 0xBB_345678);
        rt::vec_::put_u24_le(&mut e3v, 1, 0xBB_345678);
        assert!(&e3b == b"\xaa\x78\x56\x34");
        assert!(&e3v == b"\xaa\x78\x56\x34");
        rt::bytes::bytes_::put_u24_be(&mut e3b, 1, 0xCC_112233);
        rt::vec_::put_u24_be(&mut e3v, 1, 0xCC_112233);
        assert!(&e3b == b"\xaa\x11\x22\x33");
        assert!(&e3v == b"\xaa\x11\x22\x33");
        let mut e4b = vec![0; 5];
        let mut e4v: Vec<u8> = vec![0u8; 5];
        e4b[0] = 0xAA;
        rt::bytes::set_byte(&mut e4v, 0, 0xAA);
        store_u32_le(&mut e4b, 1, 0x89AB_CDEF);
        store_u32_le(&mut e4v, 1, 0x89AB_CDEF);
        assert!(&e4b == b"\xaa\xef\xcd\xab\x89");
        assert!(&e4v == b"\xaa\xef\xcd\xab\x89");
        store_u32_be(&mut e4b, 1, 0xDEAD_BEEF);
        store_u32_be(&mut e4v, 1, 0xDEAD_BEEF);
        assert!(&e4b == b"\xaa\xde\xad\xbe\xef");
        assert!(&e4v == b"\xaa\xde\xad\xbe\xef");
        let mut e8b = vec![0; 34];
        let mut e8v: Vec<u8> = vec![0u8; 34];
        e8b[25] = 0xAA;
        rt::bytes::set_byte(&mut e8v, 25, 0xAA);
        store_u64_le(&mut e8b, 26, 0x0102_0304_0506_0708);
        store_u64_le(&mut e8v, 26, 0x0102_0304_0506_0708);
        assert_eq!(e8b.len() as u64, 34);
        assert_eq!(e8v.len() as u64, 34);
        assert!(&e8b[25..34] == b"\xaa\x08\x07\x06\x05\x04\x03\x02\x01");
        assert!(&e8v[25..34] == b"\xaa\x08\x07\x06\x05\x04\x03\x02\x01");
        store_u64_be(&mut e8b, 26, 0xFEDC_BA98_7654_3210);
        store_u64_be(&mut e8v, 26, 0xFEDC_BA98_7654_3210);
        assert_eq!(e8b.len() as u64, 34);
        assert_eq!(e8v.len() as u64, 34);
        assert!(&e8b[25..34] == b"\xaa\xfe\xdc\xba\x98\x76\x54\x32\x10");
        assert!(&e8v[25..34] == b"\xaa\xfe\xdc\xba\x98\x76\x54\x32\x10");
        for i in 0u64..25 {
            assert_eq!(e8b[i as usize], 0);
            assert_eq!(e8v[i as usize], 0);
        }
        // Reverse-order big-endian puts preserve already-written trailing neighbors and guard bytes.
        // Reverse-order big-endian puts preserve already-written trailing neighbors and guard bytes.
        let mut rev_b = vec![0; 19];
        let mut rev_v: Vec<u8> = vec![0u8; 19];
        rev_b[0] = 0xAA;
        rev_b[18] = 0xBB;
        rt::bytes::set_byte(&mut rev_v, 0, 0xAA);
        rt::bytes::set_byte(&mut rev_v, 18, 0xBB);
        store_u64_be(&mut rev_b, 10, 0x0102_0304_0506_0708);
        store_u64_be(&mut rev_v, 10, 0x0102_0304_0506_0708);
        store_u32_be(&mut rev_b, 6, 0x0102_0304);
        store_u32_be(&mut rev_v, 6, 0x0102_0304);
        rt::bytes::bytes_::put_u24_be(&mut rev_b, 3, 0xFF01_0203);
        rt::vec_::put_u24_be(&mut rev_v, 3, 0xFF01_0203);
        store_u16_be(&mut rev_b, 1, 0x0102);
        store_u16_be(&mut rev_v, 1, 0x0102);
        let rev_want =
            *b"\xaa\x01\x02\x01\x02\x03\x01\x02\x03\x04\x01\x02\x03\x04\x05\x06\x07\x08\xbb";
        assert_eq!(rev_b.len() as u64, 19);
        assert_eq!(rev_v.len() as u64, 19);
        assert!(&rev_b == &rev_want);
        assert!(&rev_v == &rev_want);
        let mut raw: Vec<u8> = vec![0xAAu8; 24];
        {
            let s = &mut raw[..24];
            store_u16_be(s, 1, 0x0102);
            store_u32_be(s, 3, 0x0304_0506);
            store_u64_be(s, 7, 0x0708_090A_0B0C_0D0E);
        }
        assert_eq!(raw[0], 0xAA);
        assert_eq!(raw[15], 0xAA);
        assert!(&(&raw)[1..15] == b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e");
        let mut mb: Vec<u8> = vec![0x55; 18];
        store_u16_be(&mut mb, 1, 0xCAFE);
        store_u32_be(&mut mb, 3, 0xDEAD_BEEF);
        store_u64_be(&mut mb, 7, 0x1122_3344_5566_7788);
        let mv = &mb[..];
        assert_eq!(mv[0], 0x55);
        assert_eq!(mv[15], 0x55);
        assert_eq!(load_u16_be(mv, 1), 0xCAFE);
        assert_eq!(load_u32_be(mv, 3), 0xDEAD_BEEF);
        assert_eq!(load_u64_be(mv, 7), 0x1122_3344_5566_7788);
        let i24_le: &[u8] =
            b"\xff\x00\x00\x00\x01\x00\x00\xff\xff\x7f\x00\x00\x80\xff\xff\xff\xef\xcd\xab\x00";
        let i24_be: &[u8] =
            b"\xff\x00\x00\x00\x00\x00\x01\x7f\xff\xff\x80\x00\x00\xff\xff\xff\xab\xcd\xef\x00";
        for &(at, wl, wb) in [
            (1u64, 0i32, 0i32),
            (4, 1, 1),
            (7, 8_388_607, 8_388_607),
            (10, -8_388_608, -8_388_608),
            (13, -1, -1),
            (16, -5_517_841, -5_517_841),
            (17, 43_981, -3_281_152),
        ]
        .iter()
        {
            assert_eq!(rt::bytes::load_i24_le(i24_le, at), wl);
            assert_eq!(rt::bytes::load_i24_be(i24_be, at), wb);
        }
        assert_eq!(rt::bytes::load_i16_be(b"\xfe\xdc", 0), -292);
        assert_eq!(rt::bytes::load_i16_le(b"\xdc\xfe", 0), -292);
        assert_eq!(
            rt::bytes::load_i32_be(b"\x80\x00\x00\x01", 0),
            -2_147_483_647
        );
        assert_eq!(
            rt::bytes::load_i64_be(b"\xff\xff\xff\xff\xff\xff\xff\xfe", 0),
            -2
        );
        let mut sg = Bytes::new();
        rt::push_byte(&mut sg, 0x99);
        for &x in [-1i16, i16::MIN, i16::MAX].iter() {
            rt::push_bytes(&mut sg, &(x as u16).to_le_bytes());
            rt::push_bytes(&mut sg, &(x as u16).to_be_bytes());
        }
        for &x in [-1i32, i32::MIN, i32::MAX].iter() {
            rt::push_bytes(&mut sg, &(x as u32).to_le_bytes());
            rt::push_bytes(&mut sg, &(x as u32).to_be_bytes());
        }
        for &x in [-1i64, i64::MIN, i64::MAX].iter() {
            rt::push_bytes(&mut sg, &(x as u64).to_le_bytes());
            rt::push_bytes(&mut sg, &(x as u64).to_be_bytes());
        }
        let sv = &sg[..];
        assert_eq!(rt::bytes::load_i16_le(sv, 1), -1);
        assert_eq!(rt::bytes::load_i16_be(sv, 3), -1);
        assert_eq!(rt::bytes::load_i16_le(sv, 5), i16::MIN);
        assert_eq!(rt::bytes::load_i16_be(sv, 7), i16::MIN);
        assert_eq!(rt::bytes::load_i16_le(sv, 9), i16::MAX);
        assert_eq!(rt::bytes::load_i16_be(sv, 11), i16::MAX);
        assert_eq!(rt::bytes::load_i32_le(sv, 13), -1);
        assert_eq!(rt::bytes::load_i32_be(sv, 17), -1);
        assert_eq!(rt::bytes::load_i32_le(sv, 21), i32::MIN);
        assert_eq!(rt::bytes::load_i32_be(sv, 25), i32::MIN);
        assert_eq!(rt::bytes::load_i32_le(sv, 29), i32::MAX);
        assert_eq!(rt::bytes::load_i32_be(sv, 33), i32::MAX);
        assert_eq!(rt::bytes::load_i64_le(sv, 37), -1);
        assert_eq!(rt::bytes::load_i64_be(sv, 45), -1);
        assert_eq!(rt::bytes::load_i64_le(sv, 53), i64::MIN);
        assert_eq!(rt::bytes::load_i64_be(sv, 61), i64::MIN);
        assert_eq!(rt::bytes::load_i64_le(sv, 69), i64::MAX);
        assert_eq!(rt::bytes::load_i64_be(sv, 77), i64::MAX);
        assert_eq!(
            rt::bytes::load_u24_le(b"\x00\x00\x00\x03\x02\x01\xff\xff\xff\x78\x56\x34", 2),
            0x0002_0300
        );
        let mut lit: Vec<u8> = b"abcd".to_vec();
        store_u16_le(&mut lit, 1, 0x5958);
        assert_eq!(&*bytes_to_str(&lit)?, "aXYd");
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn out_of_bounds_endian_ops_encode_utf8_at_and_vec_u8_mutators_trap_bounds_check() {
    rt::testing::check(|| {
        let data: &[u8] = b"01234567";
        {
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = load_u16_le(b"", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = load_u16_le(b"x", 0);
            });
            for &at in [1u64, 2, u64::MAX - 1, u64::MAX].iter() {
                rt::bytes_tests::assert_bounds_trap(|| {
                    let _ = load_u16_le(b"xy", at);
                });
            }
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = load_u16_le(&data[..2], 1);
            });
            for &at in [1u64, u64::MAX].iter() {
                rt::bytes_tests::assert_bounds_trap(|| {
                    let _ = load_u16_be(b"xy", at);
                });
            }
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i16_le(b"xy", u64::MAX);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_u24_le(b"xy", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_u24_be(b"xy", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i64_be(b"1234567", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_le(b"", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_le(b"xy", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_le(&data[..2], 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_be(b"", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_be(b"xy", 0);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let _ = rt::bytes::load_i24_be(&data[..2], 0);
            });
            for &at in [1u64, u64::MAX - 1, u64::MAX].iter() {
                rt::bytes_tests::assert_bounds_trap(|| {
                    let _ = rt::bytes::load_i24_le(b"xyz", at);
                });
                rt::bytes_tests::assert_bounds_trap(|| {
                    let _ = rt::bytes::load_i24_be(b"xyz", at);
                });
            }
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut b = Bytes::with_capacity(8);
                rt::push_bytes(&mut b, &0u16.to_be_bytes());
                rt::bytes::bytes_::put_u24_be(&mut b, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut b = vec![0; 8];
                rt::bytes::bytes_::put_u24_be(&mut b, u64::MAX, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = vec![0u8; 7];
                let m = &mut s[..7];
                store_u64_be(m, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = vec![0u8; 8];
                let m = &mut s[..8];
                store_u32_be(m, u64::MAX, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = vec![0u8; 1];
                let m = &mut s[..1];
                let _ = rt::bytes::encode_utf8_at(m, 0, 0xE9);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = vec![0u8; 3];
                let m = &mut s[..3];
                let _ = rt::bytes::encode_utf8_at(m, 0, 0x1F600);
            });
            // Vec<u8> put_* and mutators trap past the initialized length even when the backing allocation has room.
            // Vec<u8> put_* and mutators trap past the initialized length even when the backing allocation has room.
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_byte(&mut s, 0);
                store_u16_le(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 2, 0);
                rt::vec_::put_u24_le(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 3, 0);
                store_u32_le(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 7, 0);
                store_u64_le(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_byte(&mut s, 0);
                store_u16_be(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 2, 0);
                rt::vec_::put_u24_be(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 3, 0);
                store_u32_be(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::vec_::resize_u8(&mut s, 7, 0);
                store_u64_be(&mut s, 0, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = vec![0u8; 16];
                store_u64_le(&mut s, u64::MAX, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                let _ = s[2];
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                rt::bytes::set_byte(&mut s, 2, 1);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                let _ = &s[1..3];
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                let _ = &s[2..1];
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                let _ = rt::vec_::view_span(&s, Span { off: 1, len: 2 });
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                copy_bytes(&mut s, 1, b"xy", 0, 2);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                copy_bytes(&mut s, 1, b"xy", 0, 2);
            });
            rt::bytes_tests::assert_bounds_trap(|| {
                let mut s: Vec<u8> = Vec::with_capacity(64);
                rt::push_bytes(&mut s, "ab".as_bytes());
                s.drain(..3);
            });
            Ok(())
        }
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn sparewriter_traps_bounds_check_on_out_of_bounds_operations_and_integer_overflow_on_max_add() {
    rt::testing::check(|| {
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 0, |w: &mut SpareWriter| w.push(1));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 2, |w: &mut SpareWriter| w.push_bytes(b"abc"));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 2, |w: &mut SpareWriter| w.fill(1, 3));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| w.push_xor(b"ab", b"abc"));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 2, |w: &mut SpareWriter| w.push_xor(b"abc", b"xyz"));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            rt::push_byte(&mut b, 1);
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| w.copy_within(0, 0));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            rt::push_byte(&mut b, 1);
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| w.copy_within(2, 1));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            rt::push_byte(&mut b, 1);
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| w.copy_within(1, 5));
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            rt::push_byte(&mut b, 1);
            let _ = write_spare(&mut b, 8, |w: &mut SpareWriter| {
                let _ = w.byte_at(1);
            });
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 8, |w: &mut SpareWriter| {
                let _ = w.last_byte();
            });
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 2, |w: &mut SpareWriter| {
                rt::sure(w.push_with(3, || -> Result<_, std::convert::Infallible> { Ok(1) }))
            });
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| {
                rt::bytes::fill_exact_for_tests(w, 5, 1)
            });
        });
        rt::bytes_tests::assert_bounds_trap(|| {
            let mut b = Bytes::new();
            let _ = write_spare(&mut b, 4, |w: &mut SpareWriter| {
                rt::bytes::fill_exact_for_tests(w, u64::MAX, 1)
            });
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut b = Bytes::new();
            rt::push_byte(&mut b, 1);
            let _ = write_spare(&mut b, u64::MAX, |_w: &mut SpareWriter| {});
        });
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_eq_covers_lengths_single_byte_flips_mismatches_and_unaligned_mod_8_pairs() {
    rt::testing::check(|| {
        assert!((*rt::bytes_tests::BYTES_EQ_VM_EDGES_OK));
        let ra: [u8; 4] = [1, 2, 3, 4];
        let rb: [u8; 4] = [9, 8, 7, 6];
        let ev: Vec<u8> = Vec::new();
        let eb = Bytes::new();
        assert!(rt::bytes::eq(b"", b""));
        assert!(rt::bytes::eq(&ra[..0], &rb[3..3]));
        assert!(rt::bytes::eq(&ev, &eb));
        assert!(&ra[2..2] == &rb[1..1]);
        assert!(!rt::bytes::eq(b"", b"a"));
        assert!(!rt::bytes::eq(b"a", b""));
        let a = rt::bytes_tests::pattern_vec(320, 29, 17);
        let mut b = rt::clone_vec(&a);
        assert!(!rt::bytes::eq(b"abc", b"abcd"));
        assert!(!rt::bytes::eq(b"abcd", b"abc"));
        assert!(!rt::bytes::eq(&a[..64], &b[..65]));
        assert!(!rt::bytes::eq(&a[..129], &b[..128]));
        assert!(!rt::bytes::eq(&a[..257], &b[..256]));
        let mut lens: Vec<u64> = Vec::with_capacity(90);
        for n in 0u64..70 {
            lens.push(n);
        }
        for &n in [
            95u64, 96, 97, 127, 128, 129, 159, 160, 161, 191, 192, 193, 223, 224, 225, 255, 256,
            257,
        ]
        .iter()
        {
            lens.push(n);
        }
        for &n in lens.iter() {
            assert!(rt::bytes::eq(&a[..n as usize], &b[..n as usize]));
            for i in 0..n {
                let orig = b[i as usize];
                b[i as usize] = orig ^ 0x80;
                assert!(!rt::bytes::eq(&a[..n as usize], &b[..n as usize]));
                b[i as usize] = orig ^ 0x01;
                assert!(!rt::bytes::eq(&a[..n as usize], &b[..n as usize]));
                b[i as usize] = orig;
            }
        }
        let mut sa = Bytes::with_capacity(280);
        let mut sb = Bytes::with_capacity(280);
        for i in 0u64..280 {
            rt::push_byte(&mut sa, (0xA5 ^ (i & 255)) as u8);
            rt::push_byte(&mut sb, (0x5A ^ (i & 255)) as u8);
        }
        for oa in 0u64..8 {
            for ob in 0u64..8 {
                for &len in [
                    0u64, 1, 2, 3, 4, 7, 8, 15, 16, 24, 31, 32, 33, 63, 64, 65, 129,
                ]
                .iter()
                {
                    for k in 0..len {
                        let v = ((k * 41 + oa * 7 + ob * 3 + 11) & 255) as u8;
                        sa[(oa + k) as usize] = v;
                        sb[(ob + k) as usize] = v;
                    }
                    assert!(rt::bytes::eq(
                        &sa[oa as usize..(oa + len) as usize],
                        &sb[ob as usize..(ob + len) as usize]
                    ));
                    if len > 0 {
                        for &(pos, mask) in
                            [(ob, 0x55u8), (ob + len / 2, 0x33), (ob + len - 1, 0x0F)].iter()
                        {
                            let s0 = sb[pos as usize];
                            sb[pos as usize] = s0 ^ mask;
                            assert!(!rt::bytes::eq(
                                &sa[oa as usize..(oa + len) as usize],
                                &sb[ob as usize..(ob + len) as usize]
                            ));
                            sb[pos as usize] = s0;
                        }
                    }
                }
            }
        }
        Ok(())
    });
}

// std/bytes_tests.blood
/// Keeps `std.bytes.eq` verified as a standalone pure test across inline, 32B-unrolled, and tail lengths.
#[test]
#[cfg(test)]
fn bytes_eq_stays_pure_across_short_32_byte_unrolled_and_tail_lengths() {
    rt::testing::check(|| {
        let a = rt::bytes_tests::pattern_vec(140, 31, 7);
        let mut b = rt::clone_vec(&a);
        for &len in [
            0u64, 1, 3, 4, 7, 8, 16, 31, 32, 33, 39, 40, 41, 63, 64, 65, 71, 72, 73, 96, 97, 129,
        ]
        .iter()
        {
            assert!(rt::bytes::eq(&a[..len as usize], &b[..len as usize]));
            if len > 0 {
                let o = b[(len - 1) as usize];
                b[(len - 1) as usize] = o ^ 1;
                assert!(!rt::bytes::eq(&a[..len as usize], &b[..len as usize]));
                b[(len - 1) as usize] = o;
            }
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn find_rfind_rfind_byte_find_pair_offsets_find_byte3_and_trims_hold_exact_edges() {
    rt::testing::check(|| {
        let abc: &[u8] = b"abc";
        let emp = &abc[..0];
        assert!(emp.starts_with(emp));
        assert!(emp.ends_with(emp));
        assert!(abc.starts_with(emp));
        assert!(abc.ends_with(emp));
        assert!(abc.starts_with(abc));
        assert!(abc.ends_with(abc));
        assert!(abc.starts_with(b"ab"));
        assert!(abc.ends_with(b"bc"));
        assert!(!abc[..2].starts_with(abc));
        assert!(!abc[1..3].ends_with(abc));
        assert!(!abc.starts_with(b"xbc"));
        assert!(!abc.ends_with(b"abx"));
        assert!(!abc.starts_with(b"c"));
        assert!(!abc.ends_with(b"a"));
        let ababa: &[u8] = b"ababa!";
        assert!(matches!(rt::bytes::rfind_byte(&ababa[..0], b'a'), None));
        assert!(rt::bytes::rfind_byte(&ababa[..1], b'a') == Some(0));
        assert!(matches!(rt::bytes::rfind_byte(ababa, b'?'), None));
        assert!(rt::bytes::rfind_byte(ababa, b'a') == Some(4));
        assert!(rt::bytes::rfind_byte(ababa, b'!') == Some(5));
        let mut rb: Vec<u8> = vec![0u8; 131];
        rb[1] = 1;
        rb[2] = 2;
        rb[65] = 2;
        rb[66] = 3;
        rb[129] = 4;
        rb[130] = 5;
        let rv = &(&rb)[1..130];
        assert!(rt::bytes::rfind_byte(rv, 1) == Some(0));
        assert!(rt::bytes::rfind_byte(rv, 2) == Some(64));
        assert!(rt::bytes::rfind_byte(rv, 3) == Some(65));
        assert!(rt::bytes::rfind_byte(rv, 4) == Some(128));
        assert!(matches!(rt::bytes::rfind_byte(rv, 5), None));
        // ASCII trims: all 6 whitespace bytes, 270B sweep, all 256 byte values, and lengths 0..=300.
        // ASCII trims: all 6 whitespace bytes, 270B sweep, all 256 byte values, and lengths 0..=300.
        let ws: &[u8] = b" \t\r\n\x0b\x0c\xff \t\x80\r\n\t ";
        assert!(rt::bytes::trim_ascii(&ws[..6]).is_empty());
        assert!(rt::bytes::trim_ascii_start(ws) == b"\xff \t\x80\r\n\t ");
        assert!(rt::bytes::trim_ascii_end(ws) == b" \t\r\n\x0b\x0c\xff \t\x80");
        assert!(rt::bytes::trim_ascii(ws) == b"\xff \t\x80");
        let mut tb = Bytes::new();
        tb.resize(300, b' ');
        for off in 0u64..270 {
            tb[off as usize] = b'A';
            assert_eq!(
                rt::bytes::trim_ascii_start(&tb[..270]).len() as u64,
                270 - off
            );
            assert_eq!(rt::bytes::trim_ascii_end(&tb[..270]).len() as u64, off + 1);
            tb[off as usize] = 0;
            assert_eq!(
                rt::bytes::trim_ascii_start(&tb[..270]).len() as u64,
                270 - off
            );
            assert_eq!(rt::bytes::trim_ascii_end(&tb[..270]).len() as u64, off + 1);
            if off + 33 < 270 {
                tb[(off + 33) as usize] = b'B';
                assert_eq!(rt::bytes::trim_ascii_end(&tb[..270]).len() as u64, off + 34);
                tb[(off + 33) as usize] = b' ';
            }
            tb[off as usize] = b' ';
        }
        for bv in 0u64..256 {
            tb[135] = bv as u8;
            let w = rt::bytes_tests::is_ascii_ws(bv as u8);
            assert_eq!(
                rt::bytes::trim_ascii_start(&tb[..270]).len() as u64,
                (if w { 0 } else { 135 })
            );
            assert_eq!(
                rt::bytes::trim_ascii_end(&tb[..270]).len() as u64,
                (if w { 0 } else { 136 })
            );
        }
        tb[135] = b' ';
        for len in 0u64..=300 {
            assert!(rt::bytes::trim_ascii_start(&tb[..len as usize]).is_empty());
            assert!(rt::bytes::trim_ascii_end(&tb[..len as usize]).is_empty());
            if len >= 3 {
                let mid = len / 2;
                tb[mid as usize] = 0;
                assert_eq!(
                    rt::bytes::trim_ascii_start(&tb[..len as usize]).len() as u64,
                    len - mid
                );
                assert_eq!(
                    rt::bytes::trim_ascii_end(&tb[..len as usize]).len() as u64,
                    mid + 1
                );
                tb[mid as usize] = b' ';
            }
        }
        // find_pair_offsets distinct picks and exact rank tie-breaking.
        // find_pair_offsets distinct picks and exact rank tie-breaking.
        let st: &[u8] = b"\"status\":500";
        let (s1, s2) = rt::bytes::find_pair_offsets(st);
        assert!(s1 != s2);
        assert!(st[s1 as usize] != st[s2 as usize]);
        let qa: &[u8] = b"\"a\"";
        let (q1, q2) = rt::bytes::find_pair_offsets(qa);
        assert!(q1 != q2);
        assert!(qa[q1 as usize] != qa[q2 as usize]);
        assert!(rt::bytes::find_pair_offsets(b"aaaa") == (0, 3));
        assert!(rt::bytes::find_pair_offsets(b"aa") == (0, 1));
        assert!(rt::bytes::find_pair_offsets(b"\"\"\"") == (0, 2));
        assert!(rt::bytes::find_pair_offsets(b"  \xc0\xff") == (0, 2));
        assert!(rt::bytes::find_pair_offsets(b"AAA") == (0, 2));
        assert!(rt::bytes::find_pair_offsets(b"eazq") == (3, 2));
        assert!(rt::bytes::find_pair_offsets(b"struct") == (3, 4));
        // find: JSON decoys, pair decoys across selected needle lengths up to 33 bytes, subrange bounds, and overlaps.
        // find: JSON decoys, pair decoys across selected needle lengths up to 33 bytes, subrange bounds, and overlaps.
        let mut jhay = Bytes::new();
        for _i in 0u64..20 {
            rt::push_bytes(
                &mut jhay,
                "{\"method\":\"GET\",\"status\":200,\"path\":\"/health\"}\n".as_bytes(),
            );
        }
        let jexp = jhay.len() as u64 + 17;
        rt::push_bytes(
            &mut jhay,
            "{\"method\":\"POST\",\"status\":500,\"path\":\"/api\"}\n".as_bytes(),
        );
        assert_eq!(rt::bytes::find(&jhay, 0, jhay.len() as u64, st), jexp);
        assert_eq!(
            rt::bytes::find(&jhay, jexp + 1, jhay.len() as u64, st),
            jhay.len() as u64
        );
        assert_eq!(
            rt::bytes::find(&jhay, 0, jhay.len() as u64, b"\"status\":503"),
            jhay.len() as u64
        );
        assert_eq!(rt::bytes::find(b"a_aa_aaa_aaaa_aaaaa", 0, 19, b"aaaa"), 9);
        assert_eq!(rt::bytes::find(b"a_aa_aaa_aaaa_aaaaa", 10, 19, b"aaaa"), 14);
        assert_eq!(rt::bytes::find(b"a_aa_aaa_aaaa_aaaaa", 0, 12, b"aaaa"), 12);
        assert_eq!(rt::bytes::find(b"", 0, 0, b""), 0);
        assert_eq!(rt::bytes::find(b"abcdef", 4, 6, b""), 4);
        assert_eq!(rt::bytes::find(b"abcdef", 0, 6, b"abcdefg"), 6);
        let mut hay = Bytes::with_capacity(512);
        rt::bytes_tests::fill_bytes(&mut hay, b'.', 512);
        let mut needle = Bytes::with_capacity(40);
        for &m in [1u64, 2, 3, 4, 5, 8, 9, 16, 17, 24, 32, 33].iter() {
            needle.clear();
            for k in 0..m {
                rt::push_byte(&mut needle, (65 + (k % 20)) as u8);
            }
            let needle_view = &needle[..];
            for &pos in [
                0u64, 1, 17, 30, 31, 32, 33, 62, 63, 64, 65, 91, 95, 96, 126, 127, 128, 129, 159,
                160, 255, 256, 310, 420,
            ]
            .iter()
            {
                for j in 0u64..512 {
                    hay[j as usize] = b'.';
                }
                if m >= 3 && pos >= m + 10 {
                    copy_bytes(&mut hay, 5, needle_view, 0, m);
                    hay[(5 + (m >> 1)) as usize] = b'#';
                    if pos >= m + 80 {
                        let (k1, k2) = rt::bytes::find_pair_offsets(needle_view);
                        hay[(70 + k1) as usize] = needle_view[k1 as usize];
                        hay[(70 + k2) as usize] = needle_view[k2 as usize];
                    }
                }
                copy_bytes(&mut hay, pos, needle_view, 0, m);
                assert_eq!(rt::bytes::find(&hay, 0, 512, needle_view), pos);
                assert_eq!(
                    rt::bytes::find(&hay, 0, pos + m - 1, needle_view),
                    pos + m - 1
                );
                assert_eq!(rt::bytes::find(&hay, pos + 1, 512, needle_view), 512);
                assert_eq!(
                    rt::bytes::find(
                        &hay,
                        if pos > 7 { pos - 7 } else { 0 },
                        pos + m,
                        needle_view
                    ),
                    pos
                );
            }
        }
        for &sz in [5u64, 31, 32, 33, 63, 64, 65, 127, 128, 129, 132, 160].iter() {
            for j in 0..(sz - 5) {
                hay[j as usize] = b'x';
            }
            copy_bytes(&mut hay, sz - 5, b"match", 0, 5);
            assert_eq!(rt::bytes::find(&hay, 0, sz, b"match"), sz - 5);
        }
        let mut ov: u64 = 0;
        let mut cur: u64 = 0;
        while cur < 9 {
            let p = rt::bytes::find(b"ababababa", cur, 9, b"aba");
            if p == 9 {
                break;
            }
            ov += 1;
            cur = p + 1;
        }
        assert_eq!(ov, 4);
        for &to in [128u64, 159, 160, 191, 192, 255, 256, 319, 320, 383, 419].iter() {
            for j in 0u64..420 {
                hay[j as usize] = b'x';
            }
            hay[to as usize] = b',';
            assert_eq!(rt::bytes::find_byte3(&hay, 0, to, b',', 10, 13), to);
            hay[(to - 1) as usize] = 13;
            assert_eq!(rt::bytes::find_byte3(&hay, 0, to, b',', 10, 13), to - 1);
        }
        let mut rf: Vec<u8> = vec![0u8; 140];
        rf[0] = 0xff;
        rf[1] = 0x10;
        rf[2] = 0x20;
        rf[63] = 0xff;
        rf[64] = 0x10;
        rf[65] = 0x20;
        rf[127] = 0xff;
        rf[128] = 0x10;
        rf[129] = 0x21;
        let rfv = &rf[..];
        assert!(rt::bytes::rfind(b"", b"") == Some(0));
        assert!(rt::bytes::rfind(b"abc", b"") == Some(3));
        assert!(matches!(rt::bytes::rfind(b"", b"a"), None));
        assert!(matches!(rt::bytes::rfind(b"ab", b"abc"), None));
        assert!(rt::bytes::rfind(b"ababa", b"a") == Some(4));
        assert!(rt::bytes::rfind(b"ababa", b"b") == Some(3));
        assert!(matches!(rt::bytes::rfind(b"ababa", b"z"), None));
        assert!(rt::bytes::rfind(b"abcdef", b"abc") == Some(0));
        assert!(rt::bytes::rfind(b"abc", b"abc") == Some(0));
        assert!(rt::bytes::rfind(b"abcdef", b"def") == Some(3));
        assert!(rt::bytes::rfind(b"aaaa", b"aa") == Some(2));
        assert!(rt::bytes::rfind(b"ababa", b"aba") == Some(2));
        assert!(rt::bytes::rfind(b"ababc", b"aba") == Some(0));
        assert!(matches!(rt::bytes::rfind(b"axayaba", b"aza"), None));
        assert!(matches!(rt::bytes::rfind(b"xab", b"abc"), None));
        assert!(rt::bytes::rfind(rfv, b"\xff\x10\x20") == Some(63));
        assert!(rt::bytes::rfind(&rfv[..65], b"\xff\x10\x20") == Some(0));
        assert!(matches!(
            rt::bytes::rfind(&rfv[1..65], b"\xff\x10\x20"),
            None
        ));
        assert!(rt::bytes::rfind(&rfv[63..140], b"\xff\x10\x20") == Some(0));
        assert!(matches!(
            rt::bytes::rfind(&rfv[64..140], b"\xff\x10\x20"),
            None
        ));
        assert!(rt::bytes::rfind(&rfv[64..140], b"\xff\x10\x21") == Some(63));
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn find_non_ascii_is_ascii_to_str_ascii_and_validate_utf8_agree_across_simd_lengths() {
    rt::testing::check(|| {
        let ctl = rt::bytes::to_str_ascii(b"\x00\x7fabc").unwrap_or_default();
        assert_eq!(ctl.len() as u64, 5);
        assert_eq!(ctl.as_bytes()[0], 0);
        assert_eq!(ctl.as_bytes()[1], 0x7f);
        assert_eq!(ctl.as_bytes()[4], b'c');
        assert_eq!(rt::bytes::find_non_ascii(b"", 0, 0), 0);
        assert!(rt::bytes_tests::to_str_ascii_err_at(b"ab\x80\xff") == Some(2));
        let mut d600 = Bytes::with_capacity(600);
        rt::bytes_tests::fill_bytes(&mut d600, b'a', 600);
        for &k in [5u64, 64, 128, 299].iter() {
            d600[k as usize] = 0xFF;
        }
        for &k in [0u64, 1, 5, 64, 65, 128, 256, 299, 300].iter() {
            assert_eq!(rt::bytes::find_non_ascii(&d600, k, k), k);
        }
        for &k in [5u64, 64, 128, 299].iter() {
            d600[k as usize] = b'a';
        }
        for &(from, to) in [(0u64, 1u64), (3, 9), (1, 65), (64, 128)].iter() {
            if from > 0 {
                d600[(from - 1) as usize] = 0xFF;
            }
            d600[to as usize] = 0x80;
            assert_eq!(rt::bytes::find_non_ascii(&d600, from, to), to);
            d600[from as usize] = 0x80;
            assert_eq!(rt::bytes::find_non_ascii(&d600, from, to), from);
            if from > 0 {
                d600[(from - 1) as usize] = b'a';
            }
            d600[from as usize] = b'a';
            d600[to as usize] = b'a';
        }
        d600[0] = 0xFF;
        d600[599] = 0x80;
        assert_eq!(
            rt::bytes::to_str_ascii(&d600[1..599])
                .unwrap_or_default()
                .len() as u64,
            598
        );
        d600[10] = 0x80;
        assert!(rt::bytes_tests::to_str_ascii_err_at(&d600[1..599]) == Some(9));
        assert!(rt::bytes_tests::to_str_ascii_err_at(&d600[10..599]) == Some(0));
        d600[0] = b'a';
        d600[10] = b'a';
        d600[599] = b'a';
        for &at in [0u64, 63, 64, 127, 128, 191, 192, 255].iter() {
            d600[at as usize] = 0x80;
            assert_eq!(rt::bytes::find_non_ascii(&d600, 0, 600), at);
            d600[at as usize] = b'a';
        }
        for &p in [63u64, 127, 191].iter() {
            d600[p as usize] = 0x80;
            d600[(p + 1) as usize] = 0x80;
            assert_eq!(rt::bytes::find_non_ascii(&d600, 0, 600), p);
            d600[p as usize] = b'a';
            d600[(p + 1) as usize] = b'a';
        }
        d600[100] = 0x80;
        d600[200] = 0x80;
        assert_eq!(rt::bytes::find_non_ascii(&d600, 110, 600), 200);
        let mut tail = Bytes::with_capacity(64);
        rt::push_bytes(&mut tail, "ascii prefix".as_bytes());
        rt::bytes_tests::fill_bytes(&mut tail, 0xFF, 32);
        tail.truncate(12);
        assert_eq!(&*rt::bytes::bytes_::to_str_ascii(&tail)?, "ascii prefix");
        let bads: [u8; 7] = [0x80, 0xC0, 0xC2, 0xE0, 0xF0, 0xF5, 0xFF];
        let mut d = Bytes::with_capacity(520);
        let mut twin = Bytes::with_capacity(520);
        for &len in rt::bytes_tests::ascii_boundary_lens().iter() {
            d.clear();
            twin.clear();
            for i in 0..len {
                let ch = (i & 127) as u8;
                rt::push_byte(&mut d, ch);
                rt::push_byte(&mut twin, ch);
            }
            assert!(rt::bytes::is_ascii(&d));
            assert!(rt::bytes::is_valid_utf8(&d));
            assert_eq!(rt::bytes::find_non_ascii(&d, 0, len), len);
            let ws = bytes_to_str(&d)?;
            assert_eq!(&*rt::bytes::to_str_ascii(&d)?, &*ws);
            assert_eq!(&*rt::bytes::bytes_::to_str_ascii(&d)?, &*ws);
            for pos in 0..len {
                let orig = d[pos as usize];
                d[pos as usize] = 0x80;
                assert!(!rt::bytes::is_ascii(&d));
                assert_eq!(rt::bytes::find_non_ascii(&d, 0, len), pos);
                assert!(rt::bytes_tests::to_str_ascii_err_at(&d) == Some(pos));
                let receiver_err: Option<u64> = match 'try_10: {
                    let _ = match rt::bytes::bytes_::to_str_ascii(&d) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Malformed { at }) => Some(at),
                };
                assert!(receiver_err == Some(pos));
                assert!(!rt::bytes::eq(&d, &twin));
                d[pos as usize] = 0xFF;
                assert!(!rt::bytes::is_ascii(&d));
                assert!(rt::bytes_tests::utf8_err_at(&d) == Some(pos));
                assert!(rt::bytes_tests::to_str_ascii_err_at(&d) == Some(pos));
                if len <= 129 {
                    let bb = bads[((len + pos) % 7) as usize];
                    let lead = bb == 0xC2 || bb == 0xE0 || bb == 0xF0;
                    d[pos as usize] = bb;
                    assert!(!rt::bytes::is_ascii(&d));
                    let want_err = if lead && pos + 1 >= len {
                        len
                    } else if lead {
                        pos + 1
                    } else {
                        pos
                    };
                    assert!(rt::bytes_tests::utf8_err_at(&d) == Some(want_err));
                    assert!(rt::bytes_tests::to_str_ascii_err_at(&d) == Some(pos));
                }
                d[pos as usize] = orig;
            }
        }
        for &el in [35u64, 48, 64, 65, 66, 67, 69, 131, 256].iter() {
            d.clear();
            rt::bytes_tests::fill_bytes(&mut d, b'x', el);
            d[0] = 0xC3;
            d[1] = 0xA9;
            assert!(rt::bytes::is_valid_utf8(&d));
            assert!(!rt::bytes::is_ascii(&d));
            d[(el - 3) as usize] = 0xE4;
            d[(el - 2) as usize] = 0xB8;
            d[(el - 1) as usize] = 0xAD;
            assert!(rt::bytes::is_valid_utf8(&d));
            d[(el - 1) as usize] = b' ';
            assert!(rt::bytes_tests::utf8_err_at(&d) == Some(el - 1));
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn find_stop_nibble_helpers_match_scalar_oracle_across_boundaries_lanes_and_all_256_bytes() {
    rt::testing::check(|| {
        assert!((*rt::bytes_tests::NIBBLE_CONST_OK));
        rt::bytes_tests::assert_stop_nibble_variants(b"", 0, 0, b'"', b'\\', 0);
        let all_stop: Vec<u8> = vec![0u8; 130];
        let asv = &all_stop[..];
        for &k in [0u64, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 96, 130].iter() {
            rt::bytes_tests::assert_stop_nibble_variants(asv, k, k, 0x80, 0xff, k);
        }
        let mut raw: Vec<u8> = vec![0u8; 166];
        for &n in [
            0u64, 1, 15, 16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 95, 96, 97, 127, 128, 129,
            160, 161,
        ]
        .iter()
        {
            for i in 0..n {
                raw[(3 + i) as usize] = b'A';
            }
            raw[(3 + n) as usize] = 0;
            for &from in [0u64, 1, 15, 16, 31, 32, 33, 63, 64, 65].iter() {
                if from > n {
                    continue;
                }
                if from > 0 {
                    raw[(3 + from - 1) as usize] = 0x7f;
                }
                let cur = &(&raw)[3..(3 + n) as usize];
                rt::bytes_tests::assert_stop_nibble_variants(cur, from, n, b'"', b'\\', n);
                for &pos in [
                    0u64, 1, 14, 15, 16, 17, 30, 31, 32, 33, 47, 48, 62, 63, 64, 65, 95, 96, 97,
                    127, 128, 159, 160,
                ]
                .iter()
                {
                    if pos < from || pos >= n {
                        continue;
                    }
                    raw[(3 + pos) as usize] = 0xef;
                    if pos + 1 < n {
                        raw[(3 + pos + 1) as usize] = 0;
                    }
                    let hay_view = &(&raw)[3..(3 + n) as usize];
                    rt::bytes_tests::assert_stop_nibble_variants(
                        hay_view, from, n, b'"', b'\\', pos,
                    );
                    assert_eq!(
                        rt::bytes::find_stop_nibble(
                            hay_view,
                            from,
                            pos,
                            rt::bytes_tests::STOP_TEST_LO,
                            rt::bytes_tests::STOP_TEST_HI
                        ),
                        pos
                    );
                    raw[(3 + pos) as usize] = b'A';
                    if pos + 1 < n {
                        raw[(3 + pos + 1) as usize] = b'A';
                    }
                }
                if from > 0 {
                    raw[(3 + from - 1) as usize] = b'A';
                }
            }
        }
        let mut buf: Vec<u8> = vec![b'a'; 131];
        buf[130] = 0;
        for &(from, to, pos) in [
            (0u64, 12u64, 11u64),
            (10, 20, 19),
            (0, 16, 15),
            (0, 32, 31),
            (0, 33, 32),
            (0, 64, 63),
            (0, 65, 64),
            (0, 130, 32),
            (0, 130, 95),
            (0, 130, 96),
        ]
        .iter()
        {
            if from > 0 {
                buf[(from - 1) as usize] = 0;
            }
            buf[to as usize] = 0;
            for bv in 0u64..256 {
                let c = bv as u8;
                buf[pos as usize] = c;
                let sv = &buf[..];
                let base = (bv < 32 && bv != 9) || bv == 127 || bv == 0xef;
                assert_eq!(
                    rt::bytes::find_stop_nibble(
                        sv,
                        from,
                        to,
                        rt::bytes_tests::STOP_TEST_LO,
                        rt::bytes_tests::STOP_TEST_HI
                    ),
                    (if base { pos } else { to })
                );
                assert_eq!(
                    rt::bytes::find_stop_nibble_not(
                        sv,
                        from,
                        to,
                        rt::bytes_tests::ALLOW_VCHAR_LO,
                        rt::bytes_tests::ALLOW_VCHAR_HI
                    ),
                    (if bv < 33 || bv > 126 { pos } else { to })
                );
                assert_eq!(
                    rt::bytes::find_stop_nibble_or2(
                        sv,
                        from,
                        to,
                        rt::bytes_tests::STOP_TEST_LO,
                        rt::bytes_tests::STOP_TEST_HI,
                        b'"',
                        b'\\'
                    ),
                    (if base || c == b'"' || c == b'\\' {
                        pos
                    } else {
                        to
                    })
                );
                assert_eq!(
                    rt::bytes::find_stop_nibble_or2(
                        sv,
                        from,
                        to,
                        rt::bytes_tests::STOP_TEST_LO,
                        rt::bytes_tests::STOP_TEST_HI,
                        0x80,
                        0xff
                    ),
                    (if base || c == 0x80 || c == 0xff {
                        pos
                    } else {
                        to
                    })
                );
                assert_eq!(
                    rt::bytes::find_stop_nibble_or2(
                        sv,
                        from,
                        to,
                        rt::bytes_tests::STOP_TEST_LO,
                        rt::bytes_tests::STOP_TEST_HI,
                        b' ',
                        b' '
                    ),
                    (if base || c == b' ' { pos } else { to })
                );
            }
            buf[pos as usize] = b'a';
            if from > 0 {
                buf[(from - 1) as usize] = b'a';
            }
            buf[to as usize] = b'a';
        }
        let lo: [u8; 16] = [1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 4, 0, 8, 0];
        let hi: [u8; 16] = [1, 0, 2, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let nlo: [u8; 16] = [1u8; 16];
        let nhi: [u8; 16] = [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut mb: Vec<u8> = vec![b'a'; 160];
        for &n in [16u64, 31, 32, 33, 63, 64, 65, 96, 128, 160].iter() {
            assert_eq!(rt::bytes::find_stop_nibble(&mb, 0, n, lo, hi), n);
            assert_eq!(rt::bytes::find_stop_nibble_not(&mb, 0, n, nlo, nhi), n);
            assert_eq!(
                rt::bytes::find_stop_nibble_or2(&mb, 0, n, lo, hi, b'"', b'\''),
                n
            );
            for &pos in [0u64, 15, 31, 32, 63, 64, n - 1].iter() {
                if pos >= n {
                    continue;
                }
                for &st in [60u8, 34, 39].iter() {
                    mb[pos as usize] = st;
                    assert_eq!(
                        rt::bytes::find_stop_nibble(&mb, 0, n, lo, hi),
                        (if st == 60 { pos } else { n })
                    );
                    assert_eq!(
                        rt::bytes::find_stop_nibble_or2(&mb, 0, n, lo, hi, b'"', b'\''),
                        pos
                    );
                }
                mb[pos as usize] = 0x1f;
                assert_eq!(rt::bytes::find_stop_nibble_not(&mb, 0, n, nlo, nhi), pos);
                mb[pos as usize] = b'a';
            }
        }
        for &fr in [0u64, 1, 7, 33].iter() {
            let (p0, p1) = (fr + 63, fr + 64);
            mb[p0 as usize] = b'<';
            mb[p1 as usize] = b'<';
            assert_eq!(rt::bytes::find_stop_nibble(&mb, fr, 160, lo, hi), p0);
            mb[p0 as usize] = b'a';
            assert_eq!(rt::bytes::find_stop_nibble(&mb, fr, 160, lo, hi), p1);
            mb[p0 as usize] = b'"';
            mb[p1 as usize] = b'\'';
            assert_eq!(
                rt::bytes::find_stop_nibble_or2(&mb, fr, 160, lo, hi, b'"', b'\''),
                p0
            );
            mb[p0 as usize] = b'a';
            assert_eq!(
                rt::bytes::find_stop_nibble_or2(&mb, fr, 160, lo, hi, b'"', b'\''),
                p1
            );
            mb[p0 as usize] = 0x1f;
            mb[p1 as usize] = 0x1f;
            assert_eq!(rt::bytes::find_stop_nibble_not(&mb, fr, 160, nlo, nhi), p0);
            mb[p0 as usize] = b'a';
            assert_eq!(rt::bytes::find_stop_nibble_not(&mb, fr, 160, nlo, nhi), p1);
            mb[(fr + 10) as usize] = b'"';
            assert_eq!(
                rt::bytes::find_stop_nibble_or2(&mb, fr, 160, lo, hi, b'"', b'\''),
                fr + 10
            );
            mb[(fr + 10) as usize] = b'a';
            mb[p1 as usize] = b'a';
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn validate_utf8_accepts_empty_ascii_unicode_limits_offsets_ascii_skips_and_boundary_truncations() {
    rt::testing::check(|| {
        assert!(rt::bytes::is_valid_utf8(b""));
        assert!(matches!(rt::bytes_tests::utf8_err_at(b""), None));
        assert_eq!(&*bytes_to_str(b"").unwrap_or_else(|_| Str::lit("x")), "");
        let mut b = Bytes::with_capacity(620);
        for len in 0u64..=80 {
            b.clear();
            for i in 0..len {
                rt::push_byte(&mut b, (i & 127) as u8);
            }
            assert!(rt::bytes::is_valid_utf8(&b));
        }
        b.clear();
        for &cp in [
            0x80u32, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x1_0000, 0x3_ffff, 0x4_0000, 0x10_ffff,
        ]
        .iter()
        {
            let _ = rt::bytes::bytes_::push_scalar(&mut b, cp);
        }
        assert!(rt::bytes::is_valid_utf8(&b));
        assert!(matches!(rt::bytes_tests::utf8_err_at(&b), None));
        let multi = "\u{00e9}\u{0800}\u{d7ff}\u{e000}\u{10000}\u{1f600}\u{10ffff}";
        for off in 0u64..=64 {
            b.clear();
            {
                let byte = b'a';
                rt::bytes_tests::fill_bytes(&mut b, byte, off)
            };
            rt::push_bytes(&mut b, multi.as_bytes());
            assert!(rt::bytes::is_valid_utf8(&b));
            assert_eq!(
                bytes_to_str(&b).unwrap_or_default().len() as u64,
                b.len() as u64
            );
            {
                let byte = b'z';
                rt::bytes_tests::fill_bytes(&mut b, byte, 96)
            };
            assert!(rt::bytes::is_valid_utf8(&b));
        }
        for &st in [
            "\u{00e9}a",
            "\u{4e2d}",
            "\u{1f600}",
            "a\u{1f600}",
            "ab\u{1f600}",
        ]
        .iter()
        {
            b.clear();
            rt::push_bytes(&mut b, st.as_bytes());
            for _i in 0u64..10 {
                rt::push_bytes(&mut b, "abc\u{00e9}\u{4e2d}\u{1f600}".as_bytes());
            }
            assert!(rt::bytes::is_valid_utf8(&b));
        }
        for &len in [
            63u64, 64, 65, 67, 127, 128, 255, 256, 257, 300, 319, 320, 321, 323, 600,
        ]
        .iter()
        {
            b.clear();
            for i in 0..len {
                rt::push_byte(&mut b, (32 + (i % 95)) as u8);
            }
            assert!(rt::bytes::is_valid_utf8(&b));
            rt::push_byte(&mut b, 0xc3);
            assert!(rt::bytes_tests::matches_utf8_oracle(&b));
        }
        let tails: Vec<Vec<u8>> = vec![
            vec![0xc0],
            vec![0xc1],
            vec![0xc3],
            vec![0xe0],
            vec![0xe0, 0xa0],
            vec![0xed, 0x9f],
            vec![0xf0],
            vec![0xf0, 0x9f],
            vec![0xf0, 0x9f, 0x98],
            vec![0xf4, 0x8f, 0xbf],
            vec![0xf5],
            vec![0xff],
        ];
        for &pre in [
            0u64, 1, 2, 3, 30, 31, 32, 33, 34, 62, 63, 64, 65, 66, 67, 95, 96, 97, 127, 128, 129,
            322, 323,
        ]
        .iter()
        {
            for ti in 0..tails.len() as u64 {
                b.clear();
                if pre >= 10 {
                    rt::push_bytes(&mut b, b"\xc3\xa9");
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, pre - 2)
                    };
                } else {
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, pre)
                    };
                }
                rt::push_bytes(&mut b, &tails[ti as usize]);
                assert!(rt::bytes_tests::matches_utf8_oracle(&b));
                {
                    let byte = b'b';
                    rt::bytes_tests::fill_bytes(&mut b, byte, 80)
                };
                assert!(rt::bytes_tests::matches_utf8_oracle(&b));
            }
        }
        let mut big = Bytes::with_capacity(16_512);
        rt::push_bytes(&mut big, "\u{00e9}a".as_bytes());
        rt::bytes_tests::fill_bytes(&mut big, b'a', 16_382);
        rt::push_bytes(&mut big, "\u{1f600}".as_bytes());
        rt::bytes_tests::fill_bytes(&mut big, b'b', 80);
        assert!(rt::bytes::is_valid_utf8(&big));
        let bad_pos = big.len() as u64;
        rt::push_byte(&mut big, 0xf5);
        rt::bytes_tests::fill_bytes(&mut big, b'c', 64);
        assert!(rt::bytes_tests::utf8_err_at(&big) == Some(bad_pos));
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn validate_utf8_rejects_malformed_utf_8_at_exact_offsets() {
    rt::testing::check(|| {
        let cases: Vec<(Vec<u8>, u64)> = vec![
            (vec![0x80], 0),
            (vec![0xc0, 0xaf], 0),
            (vec![0xc1, 0xbf], 0),
            (vec![0xc2, 0x7f], 1),
            (vec![0xc2, 0xc0], 1),
            (vec![0xe0, 0x80, 0x80], 1),
            (vec![0xe0, 0x9f, 0xbf], 1),
            (vec![0xed, 0xa0, 0x80], 1),
            (vec![0xed, 0xbf, 0xbf], 1),
            (vec![0xe4, 0xb8, 0x7f], 2),
            (vec![0xf0, 0x8f, 0xbf, 0xbf], 1),
            (vec![0xf4, 0x90, 0x80, 0x80], 1),
            (vec![0xf5, 0x80, 0x80, 0x80], 0),
            (vec![0xf0, 0x9f, 0x20, 0x80], 2),
            (vec![0xf0, 0x9f, 0x98, 0x20], 3),
            (vec![0xff], 0),
            (vec![0xc3], 1),
            (vec![0xe4, 0xb8], 2),
            (vec![0xf0, 0x9f, 0x98], 3),
        ];
        for &p in [0u64, 1, 7, 8, 15, 16, 40].iter() {
            for ci in 0..cases.len() as u64 {
                assert!(rt::bytes_tests::bad_utf8_matches(
                    p,
                    &cases[ci as usize].0,
                    cases[ci as usize].1
                ));
            }
        }
        for &pfx in [2u64, 3, 31, 32, 33, 62, 63, 64, 65, 125, 128].iter() {
            assert!(rt::bytes_tests::bad_utf8_matches(pfx, b"\xe0\x80\x80", 1));
            assert!(rt::bytes_tests::bad_utf8_matches(pfx, b"\xed\xa0\x80", 1));
            assert!(rt::bytes_tests::bad_utf8_matches(
                pfx,
                b"\xf4\x90\x80\x80",
                1
            ));
        }
        for bv in 128u64..256 {
            if bv < 194 || bv > 244 {
                let one: [u8; 1] = [bv as u8];
                assert!(rt::bytes_tests::bad_utf8_matches(12, &one[..1], 0));
            }
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn validate_utf8_covers_rfc_3629_ranges_and_all_65_536_p1_c_pairs_in_a_64_lane_simd_block() {
    rt::testing::check(|| {
        let mut buf = Bytes::with_capacity(128);
        for b1 in 0x80u64..0xc0 {
            let x = b1 as u8;
            for lead in 0xc0u64..0xc2 {
                let m: [u8; 2] = [lead as u8, x];
                assert!(rt::bytes_tests::utf8_probe(&mut buf, 19, &m[..2], b'b', 60) == Some(19));
            }
            let m_e0: [u8; 3] = [0xe0, x, 0x80];
            assert!(
                rt::bytes_tests::utf8_probe(&mut buf, 33, &m_e0[..3], b'c', 48)
                    == (if b1 < 0xa0 { Some(34) } else { None })
            );
            let m_ed: [u8; 3] = [0xed, x, 0xbf];
            assert!(
                rt::bytes_tests::utf8_probe(&mut buf, 35, &m_ed[..3], b'c', 48)
                    == (if b1 >= 0xa0 { Some(36) } else { None })
            );
            let m_f0: [u8; 4] = [0xf0, x, 0x80, 0x80];
            assert!(
                rt::bytes_tests::utf8_probe(&mut buf, 36, &m_f0[..4], b'c', 48)
                    == (if b1 < 0x90 { Some(37) } else { None })
            );
            let m_f4: [u8; 4] = [0xf4, x, 0xbf, 0xbf];
            assert!(
                rt::bytes_tests::utf8_probe(&mut buf, 34, &m_f4[..4], b'c', 48)
                    == (if b1 >= 0x90 { Some(35) } else { None })
            );
        }
        let wraps: Vec<Vec<u8>> = vec![
            vec![0xf0, 0xf0, 0x90, 0x80],
            vec![0xf4, 0xff, 0x80, 0x80],
            vec![0xf0, 0xf4, 0x80, 0x80],
            vec![0xc3, 0xa9, 0x80],
            vec![0xe4, 0xb8, 0x80, 0xbf],
            vec![0xf0, 0x9f, 0x98, 0x80, 0x90],
            vec![0xf5, 0x80, 0x80, 0x80],
            vec![0xff],
        ];
        for wi in 0..wraps.len() as u64 {
            buf.clear();
            rt::bytes_tests::fill_bytes(&mut buf, b'x', 20);
            rt::push_bytes(&mut buf, &wraps[wi as usize]);
            rt::bytes_tests::fill_bytes(&mut buf, b'y', 64);
            assert!(rt::bytes_tests::matches_utf8_oracle(&buf));
        }
        for &lead in [0xf1u8, 0xf2, 0xf3].iter() {
            buf.clear();
            rt::bytes_tests::fill_bytes(&mut buf, b'a', 128);
            buf[16] = lead;
            buf[17] = 0x90;
            buf[18] = 0x80;
            buf[19] = 0x80;
            buf[52] = lead;
            buf[53] = 0xbf;
            buf[54] = 0xbf;
            buf[55] = 0xbf;
            assert!(rt::bytes::is_valid_utf8(&buf));
            buf[16] = 0xf0;
            buf[17] = 0x8f;
            assert!(rt::bytes_tests::utf8_err_at(&buf) == Some(17));
            buf[17] = 0x90;
            buf[52] = 0xf0;
            buf[53] = 0x80;
            assert!(rt::bytes_tests::utf8_err_at(&buf) == Some(53));
        }
        // Exhaustive 256 x 256 (p1, c) pairs at offsets 19..=22 inside a 72-byte buffer.
        // Valid U+00E9 at 6..=7 lets the first scalar step finish at 8 so the 64B SIMD block covers
        // 8..=71; a second U+00E9 at 68..=69 keeps kl_eval32 active even for pure-ASCII (p1, c) pairs.
        // Exhaustive 256 x 256 (p1, c) pairs at offsets 19..=22 inside a 72-byte buffer.
        // Valid U+00E9 at 6..=7 lets the first scalar step finish at 8 so the 64B SIMD block covers
        // 8..=71; a second U+00E9 at 68..=69 keeps kl_eval32 active even for pure-ASCII (p1, c) pairs.
        buf.clear();
        rt::bytes_tests::fill_bytes(&mut buf, b'a', 72);
        buf[6] = 0xc3;
        buf[7] = 0xa9;
        buf[68] = 0xc3;
        buf[69] = 0xa9;
        for p1 in 0u64..256 {
            buf[19] = p1 as u8;
            for c in 0u64..256 {
                buf[20] = c as u8;
                buf[21] = if p1 >= 0xe0 && p1 <= 0xf4 { 0x80 } else { b'a' };
                buf[22] = if p1 >= 0xf0 && p1 <= 0xf4 { 0x80 } else { b'a' };
                assert!(rt::bytes_tests::matches_utf8_oracle(&buf));
            }
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn validate_utf8_matches_utf8_step_across_sequence_classes_doubling_runs_and_64_kib_chunks() {
    rt::testing::check(|| {
        let fills: Vec<Vec<u8>> = vec![
            vec![0x61],
            vec![0xc3, 0xa9, 0x62],
            vec![0xe4, 0xb8, 0xad],
            vec![0xf0, 0x9f, 0x98, 0x80, 0xed, 0x9f, 0xbf],
        ];
        let seqs: Vec<Vec<u8>> = vec![
            vec![0xc2, 0x80],
            vec![0xdf, 0xbf],
            vec![0xe0, 0xa0, 0x80],
            vec![0xed, 0x9f, 0xbf],
            vec![0xee, 0x80, 0x80],
            vec![0xf0, 0x90, 0x80, 0x80],
            vec![0xf4, 0x8f, 0xbf, 0xbf],
            vec![0x80],
            vec![0xbf, 0xbf],
            vec![0xc0, 0x80],
            vec![0xc1, 0xbf],
            vec![0xc2],
            vec![0xdf, 0xc2, 0x80],
            vec![0xe0, 0x9f, 0xbf],
            vec![0xe1, 0x80],
            vec![0xed, 0xa0, 0x80],
            vec![0xe2, 0x82, 0xac, 0x80],
            vec![0xf0, 0x8f, 0xbf, 0xbf],
            vec![0xf1, 0x80, 0x80],
            vec![0xf4, 0x90, 0x80, 0x80],
            vec![0xf5, 0x80, 0x80, 0x80],
            vec![0xf0, 0x9f, 0x98, 0x80, 0x80],
            vec![0xf0, 0xe4, 0xb8, 0xad],
            vec![0xf1, 0xf0, 0x9f, 0x98, 0x80],
            vec![0xf4, 0xef, 0xbf, 0xbf, 0xbf],
            vec![0xff],
        ];
        let mut b = Bytes::with_capacity(300);
        for fi in 0..fills.len() as u64 {
            for si in 0..seqs.len() as u64 {
                for off in 0u64..=140 {
                    b.clear();
                    rt::bytes_tests::push_utf8_fill(&mut b, &fills[fi as usize], off);
                    rt::push_bytes(&mut b, &seqs[si as usize]);
                    assert!(rt::bytes_tests::matches_utf8_oracle(&b));
                    let end = b.len() as u64;
                    rt::bytes_tests::push_utf8_fill(&mut b, &fills[fi as usize], 70);
                    assert!(rt::bytes_tests::matches_utf8_oracle(&b));
                    b.truncate(end as usize);
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 130)
                    };
                    assert!(rt::bytes_tests::matches_utf8_oracle(&b));
                }
            }
        }
        let mut text = Bytes::with_capacity(131_200);
        rt::bytes_tests::push_utf8_fill(&mut text, b"\xe4\xb8\xad", 131_200);
        assert!(rt::bytes::is_valid_utf8(&text));
        for &st in [
            67u64, 195, 451, 963, 1987, 4035, 8131, 16_323, 32_707, 65_475, 131_011,
        ]
        .iter()
        {
            for d in 0u64..5 {
                let p = st + d - 2;
                assert!(
                    rt::bytes_tests::utf8_err_at(&(&text)[..p as usize])
                        == (if p % 3 == 0 { None } else { Some(p) })
                );
                let saved = text[p as usize];
                text[p as usize] = 0xff;
                assert!(rt::bytes_tests::utf8_err_at(&(&text)[..(p + 70) as usize]) == Some(p));
                text[p as usize] = saved;
            }
        }
        let rares: Vec<Vec<u8>> = vec![
            vec![0xe0, 0xa0, 0x80],
            vec![0xe1, 0x80, 0x80],
            vec![0xed, 0x80, 0x80],
            vec![0xed, 0x9f, 0xbf],
            vec![0xf1, 0x80, 0x80, 0x80],
            vec![0xf2, 0x80, 0x80, 0x80],
            vec![0xf3, 0x8f, 0xbf, 0xbf],
            vec![0xf4, 0x80, 0x80, 0x80],
            vec![0xf4, 0x8f, 0xbf, 0xbf],
        ];
        for ri in 0..rares.len() as u64 {
            b.clear();
            {
                let byte = b'a';
                rt::bytes_tests::fill_bytes(&mut b, byte, 20)
            };
            rt::push_bytes(&mut b, &rares[ri as usize]);
            {
                let byte = b'b';
                rt::bytes_tests::fill_bytes(&mut b, byte, 64)
            };
            assert!(rt::bytes::is_valid_utf8(&b));
        }
        let mut big = Bytes::with_capacity(140_000);
        rt::bytes_tests::fill_bytes(&mut big, b'a', 10);
        rt::push_bytes(&mut big, b"\xe1\x80\x80");
        while big.len() < 65_537 {
            rt::push_bytes(&mut big, b"\xc3\xa9");
            rt::bytes_tests::fill_bytes(&mut big, b'b', 14);
        }
        big.truncate(65_537);
        rt::push_bytes(&mut big, b"\xf1\x80\x80\x80");
        let sticky = big.len() as u64 + 100;
        while big.len() < 131_075 {
            rt::push_bytes(&mut big, b"\xed\x80\x80");
            rt::bytes_tests::fill_bytes(&mut big, b'c', 13);
        }
        rt::bytes_tests::fill_bytes(&mut big, b'd', 384);
        let post = big.len() as u64 + 16;
        for _i in 0u64..80 {
            rt::push_bytes(&mut big, b"\xf0\x9f\x98\x80");
            rt::bytes_tests::fill_bytes(&mut big, b'e', 12);
        }
        assert!(rt::bytes::is_valid_utf8(&big));
        let (s1, s2, s3) = (
            big[sticky as usize],
            big[(sticky + 1) as usize],
            big[(sticky + 2) as usize],
        );
        big[sticky as usize] = 0xed;
        big[(sticky + 1) as usize] = 0xa0;
        big[(sticky + 2) as usize] = 0x80;
        assert!(rt::bytes_tests::utf8_err_at(&big) == Some(sticky + 1));
        big[sticky as usize] = s1;
        big[(sticky + 1) as usize] = s2;
        big[(sticky + 2) as usize] = s3;
        big[(post + 1) as usize] = 0x8f;
        assert!(rt::bytes_tests::utf8_err_at(&big) == Some(post + 1));
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn is_valid_utf8_range_matches_is_valid_utf8_across_lookahead_terminator_prefix_and_chunk_edges() {
    rt::testing::check(|| {
        let span = "\u{00e9}\u{4e2d}\u{1f600}";
        let mut badbuf: Vec<u8> = Vec::with_capacity(96);
        for i in 0u64..96 {
            badbuf.push(if i % 2 == 0 { 0xff } else { 0x80 });
        }
        for &at in [0u64, 1, 2, 3, 16, 64, 95, 96].iter() {
            assert!(rt::bytes::is_valid_utf8_range(&badbuf, at, at));
        }
        let mut b = Bytes::with_capacity(140);
        for &term in [0x22u8, 0x2c, 0x00, 0x7f].iter() {
            for slack in 0u64..=36 {
                b.clear();
                rt::push_bytes(&mut b, "aaa".as_bytes());
                rt::push_bytes(&mut b, span.as_bytes());
                rt::push_byte(&mut b, term);
                {
                    let byte = b'x';
                    rt::bytes_tests::fill_bytes(&mut b, byte, slack)
                };
                assert!(rt::bytes::is_valid_utf8_range(&b, 3, 12));
            }
        }
        for &fill in [0u64, 24, 28, 29, 30, 31, 32, 56, 60, 62, 63, 64, 65].iter() {
            for tail in 0u64..4 {
                for kind in 0u64..2 {
                    b.clear();
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 3 + fill)
                    };
                    rt::push_bytes(&mut b, span.as_bytes());
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, tail)
                    };
                    let to = b.len() as u64;
                    rt::push_byte(&mut b, b'"');
                    rt::push_byte(&mut b, if kind == 1 { 0xff } else { b'z' });
                    {
                        let byte = b'z';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 39)
                    };
                    assert!(rt::bytes::is_valid_utf8_range(&b, 3, to));
                }
            }
        }
        let look_bad: Vec<Vec<u8>> = vec![vec![0xff], vec![0x80], vec![0xed, 0xa0, 0x80]];
        for bi in 0..look_bad.len() as u64 {
            b.clear();
            rt::push_bytes(&mut b, "aaa".as_bytes());
            rt::push_bytes(&mut b, span.as_bytes());
            rt::push_byte(&mut b, b'"');
            rt::push_bytes(&mut b, &look_bad[bi as usize]);
            {
                let byte = b'a';
                rt::bytes_tests::fill_bytes(&mut b, byte, 40)
            };
            assert!(rt::bytes::is_valid_utf8_range(&b, 3, 12));
        }
        for &pos in [0u64, 1, 2, 12].iter() {
            for &hb in [0x80u8, 0xc3].iter() {
                for &inv in [false, true].iter() {
                    b.clear();
                    rt::push_bytes(&mut b, "aaa".as_bytes());
                    rt::push_bytes(&mut b, span.as_bytes());
                    rt::push_byte(&mut b, b'"');
                    {
                        let byte = b'x';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 40)
                    };
                    if inv {
                        b[4] = 0xff;
                    }
                    b[pos as usize] = hb;
                    assert!(
                        rt::bytes::is_valid_utf8_range(&b, 3, 12)
                            == rt::bytes::is_valid_utf8(&b[3..12])
                    );
                }
            }
        }
        for from in 0u64..=4 {
            b.clear();
            {
                let byte = b'a';
                rt::bytes_tests::fill_bytes(&mut b, byte, from)
            };
            rt::push_bytes(&mut b, span.as_bytes());
            rt::push_byte(&mut b, b'"');
            {
                let byte = b'x';
                rt::bytes_tests::fill_bytes(&mut b, byte, 40)
            };
            assert!(rt::bytes::is_valid_utf8_range(&b, from, from + 9));
        }
        let bads: Vec<Vec<u8>> = vec![
            vec![0x80],
            vec![0xc3],
            vec![0xe2, 0x82],
            vec![0xf0, 0x9f, 0x98],
            vec![0xc0, 0xaf],
            vec![0xe0, 0x80, 0x80],
            vec![0xed, 0xa0, 0x80],
            vec![0xf4, 0x90, 0x80, 0x80],
            vec![0xff],
        ];
        for si in 0..bads.len() as u64 {
            for &fill in [0u64, 1, 29, 30, 31, 32, 33, 62, 63, 64, 65].iter() {
                for &utf_tail in [true, false].iter() {
                    b.clear();
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 3 + fill)
                    };
                    rt::push_bytes(&mut b, &bads[si as usize]);
                    let to = b.len() as u64;
                    rt::push_byte(&mut b, b'"');
                    if utf_tail {
                        for _i in 0u64..20 {
                            rt::push_bytes(&mut b, "\u{00e9}".as_bytes());
                        }
                    } else {
                        {
                            let byte = b'a';
                            rt::bytes_tests::fill_bytes(&mut b, byte, 40)
                        };
                    }
                    assert!(!rt::bytes::is_valid_utf8_range(&b, 3, to));
                }
            }
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn decode_utf8_at_encode_utf8_at_push_scalar_and_utf8_safe_prefix_len_cover_all_widths() {
    rt::testing::check(|| {
        let mut scratch: Vec<u8> = vec![0x5Au8; 8];
        for &(cp, ww) in [
            (0x00u32, 1u64),
            (0x7F, 1),
            (0x80, 2),
            (0xE9, 2),
            (0x7FF, 2),
            (0x800, 3),
            (0x20AC, 3),
            (0xD7FF, 3),
            (0xE000, 3),
            (0xFFFF, 3),
            (0x1_0000, 4),
            (0x1_F600, 4),
            (0x10_FFFF, 4),
        ]
        .iter()
        {
            let w = {
                let ds = &mut scratch[..8];
                for k in 0u64..8 {
                    ds[k as usize] = 0x5A;
                }
                rt::bytes::encode_utf8_at(ds, 2, cp)?
            };
            assert_eq!(w, ww);
            assert_eq!(scratch[1], 0x5A);
            assert_eq!(scratch[(2 + w) as usize], 0x5A);
            let dec = rt::bytes::decode_utf8_at(&scratch, 2)?;
            assert_eq!(dec.c, cp);
            assert_eq!(dec.len, ww);
            let mut rb = Bytes::new();
            assert_eq!(rt::bytes::bytes_::push_scalar(&mut rb, cp), ww);
            assert!(&(&scratch)[2..(2 + w) as usize] == &rb);
        }
        let mut lim = Bytes::new();
        assert_eq!(rt::bytes::bytes_::push_scalar(&mut lim, 0xd7ff), 3);
        assert_eq!(rt::bytes::bytes_::push_scalar(&mut lim, 0xe000), 3);
        assert_eq!(rt::bytes::bytes_::push_scalar(&mut lim, 0x10_ffff), 4);
        assert_eq!(&*bytes_to_str(&lim)?, "\u{d7ff}\u{e000}\u{10ffff}");
        for &bad_cp in [0xD800u32, 0xDBFF, 0xDC00, 0xDFFF, 0x11_0000, u32::MAX].iter() {
            let mut out: Vec<u8> = vec![0x33u8; 6];
            let err: Option<u64> = match 'try_4: {
                let ds = &mut out[..6];
                let _ = match rt::bytes::encode_utf8_at(ds, 1, bad_cp) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => Some(at),
            };
            assert!(err == Some(1));
            assert!(&out == b"\x33\x33\x33\x33\x33\x33");
            let mut ps = Bytes::with_capacity(2);
            rt::push_byte(&mut ps, b'a');
            assert_eq!(rt::bytes::bytes_::push_scalar(&mut ps, bad_cp), 3);
            rt::push_byte(&mut ps, b'z');
            assert!(&ps == b"a\xef\xbf\xbdz");
        }
        let dec_cases: Vec<(Vec<u8>, u64, u64)> = vec![
            (Vec::new(), 0, 0),
            (vec![97, 98], 2, 2),
            (vec![97, 98], 9, 2),
            (vec![97, 98], u64::MAX, 2),
            (vec![0x80], 0, 0),
            (vec![0xbf], 0, 0),
            (vec![0xc0, 0xaf], 0, 0),
            (vec![0xc1, 0xbf], 0, 0),
            (vec![0xf5, 0x80, 0x80, 0x80], 0, 0),
            (vec![0xff], 0, 0),
            (vec![97, 0xe0, 0x9f, 0x80], 1, 2),
            (vec![97, 0xed, 0xa0, 0x80], 1, 2),
            (vec![97, 0xed, 0xbf, 0xbf], 1, 2),
            (vec![97, 0xf0, 0x8f, 0x80, 0x80], 1, 2),
            (vec![97, 0xf4, 0x90, 0x80, 0x80], 1, 2),
            (vec![97, 0xf0, 0x9f, 0x98], 1, 4),
            (vec![0xc3], 0, 1),
            (vec![0xe2], 0, 1),
            (vec![0xe2, 0x82], 0, 2),
            (vec![0xf0], 0, 1),
            (vec![0xf0, 0x9f], 0, 2),
            (vec![0xf0, 0x9f, 0x98], 0, 3),
            (vec![0xc2, 0x7f], 0, 1),
            (vec![0xc2, 0xc0], 0, 1),
            (vec![0xe2, 0x82, 0x7f], 0, 2),
            (vec![0xe2, 0x82, 0xc0], 0, 2),
            (vec![0xf0, 0x9f, 0x41, 0x80], 0, 2),
            (vec![0xf0, 0x9f, 0xc0, 0x80], 0, 2),
            (vec![0xf0, 0x9f, 0x98, 0x7f], 0, 3),
            (vec![0xf0, 0x9f, 0x98, 0xc0], 0, 3),
            (vec![0xe0, 0x9f], 0, 1),
            (vec![0xf0, 0x90, 0x41], 0, 2),
        ];
        for ci in 0..dec_cases.len() as u64 {
            assert!(
                rt::bytes_tests::decode_err_at(&dec_cases[ci as usize].0, dec_cases[ci as usize].1)
                    == Some(dec_cases[ci as usize].2)
            );
            assert!(rt::bytes_tests::decode_matches_step(
                &dec_cases[ci as usize].0,
                dec_cases[ci as usize].1
            ));
        }
        for &lead in [
            0x80u8, 0xC0, 0xC1, 0xC2, 0xDF, 0xE0, 0xED, 0xEF, 0xF0, 0xF4, 0xF5, 0xFF,
        ]
        .iter()
        {
            let a1: [u8; 1] = [lead];
            let a4: [u8; 4] = [lead, 0x80, 0x80, 0x80];
            assert!(rt::bytes_tests::decode_matches_step(&a1[..1], 0));
            assert!(rt::bytes_tests::decode_matches_step(&a4[..4], 0));
        }
        let oks: Vec<Vec<u8>> = vec![
            vec![0xc2, 0x80],
            vec![0xdf, 0xbf],
            vec![0xe0, 0xa0, 0x80],
            vec![0xed, 0x9f, 0xbf],
            vec![0xef, 0xbf, 0xbf],
            vec![0xf0, 0x90, 0x80, 0x80],
            vec![0xf4, 0x8f, 0xbf, 0xbf],
        ];
        for oi in 0..oks.len() as u64 {
            assert!(rt::bytes_tests::decode_matches_step(&oks[oi as usize], 0));
        }
        let mix: &[u8] = b"a\xc3\xa9\xe2\x82\xac\xf0\x9f\x98\x80z";
        assert_eq!(rt::bytes::utf8_safe_prefix_len(b"", 0), 0);
        assert_eq!(rt::bytes::utf8_safe_prefix_len(b"", 5), 0);
        assert_eq!(rt::bytes::utf8_safe_prefix_len(b"\xf0\x9f", 99), 0);
        for &(at, want) in [
            (0u64, 0u64),
            (1, 1),
            (2, 1),
            (3, 3),
            (4, 3),
            (5, 3),
            (6, 6),
            (7, 6),
            (8, 6),
            (9, 6),
            (10, 10),
            (11, 11),
            (99, 11),
        ]
        .iter()
        {
            assert_eq!(rt::bytes::utf8_safe_prefix_len(mix, at), want);
        }
        let safe_cases: Vec<(Vec<u8>, u64)> = vec![
            (vec![0xc2], 0),
            (vec![0xe0, 0xa0], 0),
            (vec![0xed, 0x9f], 0),
            (vec![0xf0, 0x90], 0),
            (vec![0xf0, 0x90, 0x80], 0),
            (vec![0xf4, 0x8f], 0),
            (vec![0xf4, 0x8f, 0xbf], 0),
            (vec![0xe2, 97], 2),
            (vec![0xf0, 97, 98], 3),
            (vec![0xf0, 0x9f, 97], 3),
            (vec![0x80], 1),
            (vec![0x80, 0x80], 2),
            (vec![0xc0], 1),
            (vec![0xc1], 1),
            (vec![0xf5], 1),
            (vec![0xff], 1),
            (vec![0xe0, 0x9f], 2),
            (vec![0xed, 0xa0], 2),
            (vec![0xed, 0xbf], 2),
            (vec![0xf0, 0x8f], 2),
            (vec![0xf0, 0x8f, 0x80], 3),
            (vec![0xf4, 0x90], 2),
            (vec![0xf4, 0x90, 0x80], 3),
        ];
        for ci in 0..safe_cases.len() as u64 {
            let s = &safe_cases[ci as usize].0;
            assert_eq!(
                rt::bytes::utf8_safe_prefix_len(s, s.len() as u64),
                safe_cases[ci as usize].1
            );
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_and_vec_u8_support_utf_8_views_into_str_transfers_and_into_str_lossy() {
    rt::testing::check(|| {
        let e0 = Bytes::new();
        let e64 = Bytes::with_capacity(64);
        assert_eq!(&*bytes_to_str(&e0)?, "");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&e0, 0, 0)?, "");
        assert_eq!(&*bytes_to_str(&e64)?, "");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&e64, 0, 0)?, "");
        let mut dirty = Bytes::with_capacity(32);
        rt::push_bytes(&mut dirty, b"ok\xff\xfe");
        dirty.truncate(2);
        assert_eq!(&*bytes_to_str(&dirty)?, "ok");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&dirty, 0, 2)?, "ok");
        dirty.drain(..1);
        assert_eq!(&*bytes_to_str(&dirty)?, "k");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&dirty, 0, 1)?, "k");
        dirty.clear();
        assert_eq!(&*bytes_to_str(&dirty)?, "");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&dirty, 0, 0)?, "");
        let mut mb = Bytes::new();
        rt::push_bytes(&mut mb, "aé€🔥".as_bytes());
        for (lo, hi, want) in [
            (0u64, 10u64, Str::lit("aé€🔥")),
            (0, 1, Str::lit("a")),
            (1, 3, Str::lit("é")),
            (3, 6, Str::lit("€")),
            (6, 10, Str::lit("🔥")),
            (1, 6, Str::lit("é€")),
        ]
        .iter()
        {
            rt::assert_text(
                &"to_str_range",
                &rt::bytes::bytes_::to_str_range(&mb, *lo, *hi)?,
                &want,
            );
        }
        for k in 0u64..=10 {
            assert_eq!(&*rt::bytes::bytes_::to_str_range(&mb, k, k)?, "");
        }
        for &(lo, hi, want) in [
            (1u64, 2u64, 1u64),
            (3, 4, 1),
            (3, 5, 2),
            (6, 7, 1),
            (6, 8, 2),
            (6, 9, 3),
            (2, 10, 0),
            (4, 10, 0),
            (5, 10, 0),
            (7, 10, 0),
            (8, 10, 0),
            (9, 10, 0),
        ]
        .iter()
        {
            assert!(rt::bytes_tests::to_str_range_err_at(&mb, lo, hi) == Some(want));
        }
        let mut bad_s = Bytes::new();
        rt::push_bytes(&mut bad_s, b"ok\xc0\x80\xed\xa0\x80\xf4\x90\x80\x80end");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&bad_s, 0, 2)?, "ok");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&bad_s, 11, 14)?, "end");
        assert!(rt::bytes_tests::to_str_range_err_at(&bad_s, 1, 4) == Some(1));
        assert!(rt::bytes_tests::to_str_range_err_at(&bad_s, 4, 7) == Some(1));
        assert!(rt::bytes_tests::to_str_range_err_at(&bad_s, 7, 14) == Some(1));
        let mut ab_bad = Bytes::new();
        rt::push_bytes(&mut ab_bad, b"ab\xffcd");
        let ab_err: Option<u64> = match 'try_4: {
            let _ = match bytes_to_str(&ab_bad) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(ab_err == Some(2));
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&ab_bad, 0, 2)?, "ab");
        assert_eq!(&*rt::bytes::bytes_::to_str_range(&ab_bad, 3, 5)?, "cd");
        assert!(rt::bytes_tests::to_str_range_err_at(&ab_bad, 1, 4) == Some(1));
        // Bytes.into_str: multibyte 22..=25 SSO boundary (dot-call) and from_vec inputs.
        // Bytes.into_str: multibyte 22..=25 SSO boundary (dot-call) and from_vec inputs.
        for (s, ln) in [
            (Str::lit("01234567890123456789é"), 22u64),
            (Str::lit("01234567890123456789€"), 23),
            (Str::lit("01234567890123456789🚀"), 24),
            (Str::lit("01234567890123456789🚀!"), 25),
        ]
        .iter()
        {
            let mut b = Bytes::new();
            rt::push_bytes(&mut b, s.as_bytes());
            assert_eq!(&*rt::bytes_into_str(b)?, AsRef::<str>::as_ref(&s));
            assert_eq!(s.len() as u64, *ln);
        }
        assert_eq!(&*rt::bytes_into_str(vec![104, 105])?, "hi");
        assert_eq!(
            &*rt::bytes_into_str("012345678901234567890123456789".as_bytes().to_vec())?,
            "012345678901234567890123456789"
        );
        let err_cases: Vec<(u64, Vec<u8>, u64)> = vec![
            (0, vec![0x80], 0),
            (0, vec![0xff], 0),
            (0, vec![0xc0, 0xaf], 0),
            (10, vec![0xe0, 0x80, 0xaf], 1),
            (22, vec![0xed, 0xa0, 0x80], 1),
            (23, vec![0xf4, 0x90, 0x80, 0x80], 1),
            (24, vec![0xc3], 1),
            (63, vec![0xe2, 0x82], 2),
            (128, vec![0xf0, 0x9f, 0x98], 3),
            (1024, vec![0x80], 0),
        ];
        for ci in 0..err_cases.len() as u64 {
            let pre = err_cases[ci as usize].0;
            let rel = err_cases[ci as usize].2;
            let seq = &err_cases[ci as usize].1;
            let mut be = Bytes::with_capacity((pre + seq.len() as u64) as usize);
            rt::bytes_tests::fill_bytes(&mut be, b'a', pre);
            rt::push_bytes(&mut be, seq);
            assert!(rt::bytes_tests::into_str_err_at(be) == Some(pre + rel));
            let mut bm = Bytes::with_capacity(4096);
            rt::bytes_tests::fill_bytes(&mut bm, b'a', pre);
            rt::push_bytes(&mut bm, seq);
            rt::push_bytes(&mut bm, "trailing-ascii".as_bytes());
            let wm = rt::bytes_tests::utf8_err_at(&bm);
            assert!(matches!(wm, Some(_)));
            assert!(rt::bytes_tests::into_str_err_at(bm) == wm);
        }
        // Vec<u8> UTF-8 conversions and into_str_lossy.
        // Vec<u8> UTF-8 conversions and into_str_lossy.
        let mut vv: Vec<u8> = Vec::new();
        rt::push_bytes(&mut vv, "café ok".as_bytes());
        assert_eq!(&*bytes_to_str(&vv)?, "café ok");
        assert_eq!(&*rt::vec_::to_str_range(&vv, 6, 8)?, "ok");
        let va_err: Option<u64> = match 'try_7: {
            let _ = match rt::vec_::to_str_ascii(&vv) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(va_err == Some(3));
        assert_eq!(&*rt::bytes_into_str(Vec::new())?, "");
        assert_eq!(&*rt::bytes_into_str(Vec::with_capacity(128))?, "");
        let vsm: Vec<u8> = vec![104, 105];
        let vst: Vec<u8> = b"012345678901234567890123456789".to_vec();
        assert_eq!(&*rt::bytes_into_str(vsm)?, "hi");
        assert_eq!(&*rt::bytes_into_str(vst)?, "012345678901234567890123456789");
        let vbad: Vec<u8> = b"ab\xff".to_vec();
        let vt_err: Option<u64> = match 'try_8: {
            let _ = match bytes_to_str(&vbad) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        let vi_err: Option<u64> = match 'try_9: {
            let _ = match rt::bytes_into_str(vbad) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(vt_err == Some(2));
        assert!(vi_err == Some(2));
        assert_eq!(
            &*rt::bytes::bytes_::into_str_lossy(Bytes::with_capacity(64)),
            ""
        );
        let mut l1 = Bytes::new();
        rt::push_bytes(&mut l1, "hello".as_bytes());
        assert_eq!(&*rt::bytes::bytes_::into_str_lossy(l1), "hello");
        let mut l2 = Bytes::new();
        rt::push_bytes(&mut l2, "caf\u{00e9} \u{1f33f}".as_bytes());
        assert_eq!(
            &*rt::bytes::bytes_::into_str_lossy(l2),
            "caf\u{00e9} \u{1f33f}"
        );
        let mut l3 = Bytes::new();
        rt::push_bytes(&mut l3, b"a\xff\xc3b\xe2\x82");
        assert_eq!(
            &*rt::bytes::bytes_::into_str_lossy(l3),
            "a\u{fffd}\u{fffd}b\u{fffd}"
        );
        use rt::vec_::into_str_lossy;
        assert_eq!(into_str_lossy(Vec::new()), "");
        assert_eq!(into_str_lossy(Vec::with_capacity(64)), "");
        assert_eq!(into_str_lossy(b"hello".to_vec()), "hello");
        let vl2 = "caf\u{e9} \u{1f33f}";
        assert_eq!(into_str_lossy(vl2.as_bytes().to_vec()), vl2);
        let mut vl_heap = Vec::with_capacity(64);
        let want_heap = "01234567890123456789caf\u{e9} \u{1f33f}!";
        vl_heap.extend_from_slice(want_heap.as_bytes());
        assert_eq!(into_str_lossy(vl_heap), want_heap);
        assert_eq!(
            into_str_lossy(b"a\xff\xc3b\xe2\x82".to_vec()),
            "a\u{fffd}\u{fffd}b\u{fffd}"
        );
        assert_eq!(
            into_str_lossy(b"\x80ok\xf0\x9f\x98".to_vec()),
            "\u{fffd}ok\u{fffd}"
        );
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn push_u64_push_i64_push_hex_and_push_hex_decoded_hold_exact_bounds() {
    rt::testing::check(|| {
        for (n, w, casing, want) in rt::bytes_tests::HEX_CASES.iter() {
            let mut b = Bytes::new();
            let mut v: Vec<u8> = Vec::new();
            rt::bytes::bytes_::push_hex(&mut b, *n, *w, *casing);
            rt::vec_::push_hex(&mut v, *n, *w, *casing);
            rt::assert_text(&"push_hex", &bytes_to_str(&b)?, &want);
            assert!(rt::bytes::eq(&v, &b));
        }
        let mut hb = Bytes::new();
        let mut hv: Vec<u8> = Vec::new();
        rt::bytes::bytes_::push_hex(&mut hb, 0, 0, Case::Lower);
        rt::vec_::push_hex(&mut hv, 0, 0, Case::Lower);
        rt::push_byte(&mut hb, b' ');
        rt::push_byte(&mut hv, b' ');
        rt::bytes::bytes_::push_hex(&mut hb, 0xAB, 4, Case::Upper);
        rt::vec_::push_hex(&mut hv, 0xAB, 4, Case::Upper);
        rt::push_byte(&mut hb, b' ');
        rt::push_byte(&mut hv, b' ');
        rt::bytes::bytes_::push_hex(&mut hb, 0x1234, 2, Case::Lower);
        rt::vec_::push_hex(&mut hv, 0x1234, 2, Case::Lower);
        rt::push_byte(&mut hb, b' ');
        rt::push_byte(&mut hv, b' ');
        rt::bytes::bytes_::push_hex(&mut hb, 0xF, 20, Case::Lower);
        rt::vec_::push_hex(&mut hv, 0xF, 20, Case::Lower);
        assert_eq!(&*bytes_to_str(&hb)?, "0 00AB 1234 0000000000000000000f");
        assert_eq!(&*bytes_to_str(&hv)?, "0 00AB 1234 0000000000000000000f");
        let mut bi = Bytes::new();
        for &(i, x) in [
            (0u64, i64::MIN),
            (1, -100_000_000),
            (2, -1),
            (3, 0),
            (4, i64::MAX),
        ]
        .iter()
        {
            if i > 0 {
                rt::push_byte(&mut bi, b',');
            }
            rt::bytes::bytes_::push_i64(&mut bi, x);
        }
        assert_eq!(
            &*bytes_to_str(&bi)?,
            "-9223372036854775808,-100000000,-1,0,9223372036854775807"
        );
        for spare in 19u64..=30 {
            for (val, want) in rt::bytes_tests::U64_DEC_CASES.iter() {
                let mut b = Bytes::with_capacity(spare as usize);
                rt::bytes::bytes_::push_u64(&mut b, *val);
                assert_eq!(&*bytes_to_str(&b)?, AsRef::<str>::as_ref(&want));
            }
            let mut nb = Bytes::with_capacity(spare as usize);
            rt::bytes::bytes_::push_i64(&mut nb, i64::MIN);
            assert_eq!(&*bytes_to_str(&nb)?, "-9223372036854775808");
            let mut sb = Bytes::with_capacity(spare as usize);
            rt::bytes::bytes_::push_i64(&mut sb, -12345);
            assert_eq!(&*bytes_to_str(&sb)?, "-12345");
        }
        let mut dv: Vec<u8> = Vec::new();
        let mut dvf: Vec<u8> = Vec::with_capacity(256);
        let mut db = Bytes::new();
        rt::push_bytes(&mut dv, "".as_bytes());
        assert!(dv.is_empty());
        assert_eq!(dv.capacity() as u64, 0);
        rt::push_bytes(&mut dv, "hi".as_bytes());
        rt::push_byte(&mut dv, b':');
        rt::bytes::push_str_range(&mut dv, "hello-world", 5, 0);
        rt::bytes::push_str_range(&mut dv, "hello-world", 5, 6);
        assert_eq!(&*bytes_to_str(&dv)?, "hi:-world");
        dv.clear();
        for &x in [0u64, 9, 10, 1_234_567_890, u64::MAX].iter() {
            rt::vec_::push_u64(&mut dv, x);
            rt::vec_::push_u64(&mut dvf, x);
            rt::bytes::bytes_::push_u64(&mut db, x);
        }
        for &x in [0i64, -1, 42, -999_999, i64::MIN].iter() {
            rt::vec_::push_i64(&mut dv, x);
            rt::vec_::push_i64(&mut dvf, x);
            rt::bytes::bytes_::push_i64(&mut db, x);
        }
        assert!(rt::bytes::eq(&dv, &db));
        assert!(rt::bytes::eq(&dvf, &db));
        let mut sv: Vec<u8> = Vec::new();
        let mut sb = Bytes::new();
        for &cp in [0x41u32, 0xE9, 0x20AC, 0x1F680, 0xD800, 0xDFFF, 0x11_0000].iter() {
            assert_eq!(
                rt::vec_::push_scalar(&mut sv, cp),
                rt::bytes::bytes_::push_scalar(&mut sb, cp)
            );
        }
        assert!(rt::bytes::eq(&sv, &sb));
        let mut he = Bytes::new();
        let mut hve: Vec<u8> = Vec::new();
        assert_eq!(rt::bytes::bytes_::push_hex_decoded(&mut he, "")?, 0);
        assert_eq!(he.capacity() as u64, 0);
        assert_eq!(rt::bytes_::push_hex_decoded(&mut hve, "")?, 0);
        assert_eq!(hve.capacity() as u64, 0);
        rt::push_bytes(&mut he, "ok:".as_bytes());
        rt::push_bytes(&mut hve, "ok:".as_bytes());
        assert_eq!(
            rt::bytes::bytes_::push_hex_decoded(&mut he, "00090a0F10AbCdEfFF")?,
            9
        );
        assert_eq!(
            rt::bytes_::push_hex_decoded(&mut hve, "00090a0F10AbCdEfFF")?,
            9
        );
        assert!(&he == b"ok:\x00\x09\x0a\x0f\x10\xab\xcd\xef\xff");
        assert!(rt::bytes::eq(&hve, &he));
        for (bad, at) in [
            (Str::lit("abc"), 3u64),
            (Str::lit("zz00"), 0),
            (Str::lit("001g"), 3),
            (Str::lit("é00"), 0),
            (Str::lit("00é"), 2),
        ]
        .iter()
        {
            assert!(rt::bytes_tests::hex_err_bytes(&mut he, bad) == Some(*at));
            assert_eq!(he.len() as u64, 12);
            assert!(rt::bytes_tests::hex_err_vec(&mut hve, bad) == Some(*at));
            assert_eq!(hve.len() as u64, 12);
        }
        let raw = rt::bytes_tests::pattern_vec(9000, 37, 13);
        let hex = rt::enc::hex_str(&raw);
        let mut dec = Bytes::new();
        assert_eq!(rt::bytes::bytes_::push_hex_decoded(&mut dec, &hex)?, 9000);
        assert!(rt::bytes::eq(&dec, &raw));
        let mut bad_hex = Bytes::new();
        rt::push_bytes(&mut bad_hex, hex.as_bytes());
        bad_hex[16_381] = b'z';
        assert!(rt::bytes_tests::hex_err_bytes(&mut he, &bytes_to_str(&bad_hex)?) == Some(16_381));
        assert_eq!(he.len() as u64, 12);
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_parse_i64_parse_i64_bytes_and_filter_str_check_bounds_and_preserve_cursors() {
    rt::testing::check(|| {
        for (s, r, start, want, end) in [
            (
                Str::lit("18446744073709551615"),
                10u8,
                0u64,
                u64::MAX,
                20u64,
            ),
            (Str::lit("fFfFfFfFfFfFfFfF"), 16, 0, u64::MAX, 16),
            (
                Str::lit("1111111111111111111111111111111111111111111111111111111111111111"),
                2,
                0,
                u64::MAX,
                64,
            ),
            (Str::lit("3w5e11264sgsf"), 36, 0, u64::MAX, 13),
            (Str::lit("0000000000000000000000042xyz"), 10, 0, 42, 25),
        ]
        .iter()
        {
            let mut at = *start;
            assert_eq!(rt::bytes::parse_u64(s.as_bytes(), *r, &mut at)?, *want);
            assert_eq!(at, *end);
        }
        rt::bytes_tests::assert_parse_u64_err(
            b"xx18446744073709551616",
            10,
            2,
            ParseOutcome::Overflow,
        );
        rt::bytes_tests::assert_parse_u64_err(b"10000000000000000", 16, 0, ParseOutcome::Overflow);
        rt::bytes_tests::assert_parse_u64_err(b"", 10, 0, ParseOutcome::Malformed(0));
        rt::bytes_tests::assert_parse_u64_err(b"abc2", 2, 3, ParseOutcome::Malformed(3));
        for (s, r, start, want, end) in rt::bytes_tests::PARSE_I64_OK.iter() {
            let mut at = *start;
            assert_eq!(rt::bytes::parse_i64(s.as_bytes(), *r, &mut at)?, *want);
            assert_eq!(at, *end);
        }
        for (s, r, start, want) in rt::bytes_tests::PARSE_I64_ERR.iter() {
            rt::bytes_tests::assert_parse_i64_err(s.as_bytes(), *r, *start, *want);
        }
        rt::bytes_tests::assert_parse_i64_err(b"\xff", 10, 0, ParseOutcome::Malformed(0));
        for (s, want) in [
            (Str::lit("0"), 0i64),
            (Str::lit("-0"), 0),
            (Str::lit("+0"), 0),
            (Str::lit("42"), 42),
            (Str::lit("+42"), 42),
            (Str::lit("9223372036854775807"), i64::MAX),
            (Str::lit("+9223372036854775807"), i64::MAX),
            (Str::lit("-9223372036854775808"), i64::MIN),
            (
                Str::lit("-000000000000000000009223372036854775808"),
                i64::MIN,
            ),
        ]
        .iter()
        {
            assert_eq!(rt::num::parse_i64_bytes(s.as_bytes())?, *want);
        }
        let wrapped: &[u8] = b"[+9223372036854775807]";
        assert_eq!(rt::num::parse_i64_bytes(&wrapped[1..21])?, i64::MAX);
        for (s, want) in rt::bytes_tests::PARSE_I64_BYTES_ERR.iter() {
            assert!(rt::bytes_tests::parse_i64_bytes_outcome(s.as_bytes()) == *want);
        }
        assert!(rt::bytes_tests::parse_i64_bytes_outcome(b"\xff") == ParseOutcome::Malformed(0));
        assert!(
            rt::bytes_tests::parse_i64_bytes_outcome(b"1234567\xff") == ParseOutcome::Malformed(7)
        );
        assert_eq!(
            &*rt::bytes::filter_str("hi", |src, out: &mut Bytes| {
                rt::push_bytes(out, src);
                rt::push_bytes(out, "!".as_bytes());
            })?,
            "hi!"
        );
        let ferr: Option<u64> = match 'try_6: {
            let _ = match rt::bytes::filter_str("x", |_s, out: &mut Bytes| {
                rt::push_byte(out, b'A');
                rt::push_byte(out, 0xFF);
            }) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => Some(at),
        };
        assert!(ferr == Some(1));
        Ok(())
    });
}

// std/bytes_tests.blood
/// Internal splice reaching `priv fn write_quoted<S: QuoteSink>`.
#[test]
#[cfg(test)]
fn vec_u8_quotesink_matches_std_text_fmt_quoted() {
    rt::testing::check(|| {
        for &s in ["plain", "a\"b\\c\nd\re\tf\0g", "café λ", "ctrl\x01\x7fend"].iter() {
            let mut out: Vec<u8> = Vec::new();
            rt::write_quoted(&mut out, s);
            rt::assert_text(&"QuoteSink", &bytes_to_str(&out)?, &rt::text::fmt_quoted(s));
        }
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn fill_bytes_upto_and_callers_cover_edge_counts_fills_zero_alloc_and_const_parity() {
    rt::testing::check(|| {
        assert_eq!((*rt::FILL_BYTES_CT_CHECKSUM), 1079);
        assert_eq!(
            (*rt::FILL_BYTES_CT_CHECKSUM),
            rt::fill_bytes_parity_checksum()
        );
        let mut empty: [u8; 0] = [];
        rt::budget_fill_bytes_upto(&mut empty, 0xAA, 0);
        rt::budget_fill_bytes_upto(&mut empty, 0xAA, 1);
        rt::budget_fill_bytes_upto(&mut empty, 0xAA, u64::MAX);
        let mut buf: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];
        rt::budget_fill_bytes_upto(&mut buf, 0x11, 0);
        rt::budget_fill_bytes_upto(&mut buf, 0x11, 5);
        rt::budget_fill_bytes_upto(&mut buf, 0x11, u64::MAX);
        assert_eq!(buf[0], 0xAA);
        assert_eq!(buf[1], 0xBB);
        assert_eq!(buf[2], 0xCC);
        assert_eq!(buf[3], 0xDD);
        rt::budget_fill_bytes_upto(&mut buf, 0x11, 1);
        assert_eq!(buf[0], 0x11);
        assert_eq!(buf[1], 0xBB);
        assert_eq!(buf[2], 0xCC);
        assert_eq!(buf[3], 0xDD);
        rt::budget_fill_bytes_upto(&mut buf, 0, 2);
        assert_eq!(buf[0], 0);
        assert_eq!(buf[1], 0);
        assert_eq!(buf[2], 0xCC);
        assert_eq!(buf[3], 0xDD);
        rt::budget_fill_bytes_upto(&mut buf, 0xFF, 4);
        for i in 0u64..4 {
            assert_eq!(buf[i as usize], 0xFF);
        }
        let mut wide: [u8; 8] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80];
        rt::budget_fill_bytes_upto(&mut wide[2..6], 0x77, 5);
        assert_eq!(wide[2], 0x30);
        assert_eq!(wide[3], 0x40);
        assert_eq!(wide[4], 0x50);
        assert_eq!(wide[5], 0x60);
        rt::budget_fill_bytes_upto(&mut wide[2..6], 0x77, 3);
        assert_eq!(wide[1], 0x20);
        assert_eq!(wide[2], 0x77);
        assert_eq!(wide[3], 0x77);
        assert_eq!(wide[4], 0x77);
        assert_eq!(wide[5], 0x60);
        assert_eq!(wide[6], 0x70);
        let sizes: [u64; 18] = [
            0, 1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 257,
        ];
        let fills: [u8; 3] = [0, 7, 0xFF];
        let stale: u8 = 0xA5;
        let mut b = Bytes::with_capacity(300);
        let mut v: Vec<u8> = Vec::with_capacity(300);
        for &sz in sizes.iter() {
            for &fv in fills.iter() {
                rt::budget_bytes_resize_in_cap(&mut b, 300, stale);
                b.truncate(3);
                rt::budget_bytes_resize_in_cap(&mut b, 3 + sz, fv);
                let bv = &b[..];
                assert_eq!(bv.len() as u64, 3 + sz);
                for i in 0u64..3 {
                    assert_eq!(bv[i as usize], stale);
                }
                for i in 0..sz {
                    assert_eq!(bv[(3 + i) as usize], fv);
                }
                rt::budget_vec_resize_in_cap(&mut v, 300, stale);
                v.truncate(2);
                rt::budget_vec_resize_in_cap(&mut v, 2 + sz, fv);
                assert_eq!(v.len() as u64, 2 + sz);
                assert_eq!(v[0], stale);
                assert_eq!(v[1], stale);
                for i in 0..sz {
                    assert_eq!(v[(2 + i) as usize], fv);
                }
            }
        }
        b.clear();
        let wrote = write_spare(&mut b, 51, |w| {
            w.fill(0x42, 10);
            w.push(0x99);
            w.copy_within(1, 40);
        });
        assert_eq!(wrote, 51);
        let sv = &b[..];
        for i in 0u64..10 {
            assert_eq!(sv[i as usize], 0x42);
        }
        for i in 10u64..51 {
            assert_eq!(sv[i as usize], 0x99);
        }
        v.clear();
        let zn = rt::sure(rt::write_zeroed_u8(
            &mut v,
            33,
            |dst| -> Result<_, std::convert::Infallible> {
                assert_eq!(dst.len() as u64, 33);
                for i in 0u64..33 {
                    assert_eq!(dst[i as usize], 0);
                }
                Ok(33)
            },
        ));
        assert_eq!(zn, 33);
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn const_bir_vm_smoke_check_passes() {
    rt::testing::check(|| {
        assert!((*rt::bytes_tests::BYTES_VM_CHECK));
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn vec_u8_pure_helpers_stay_deterministic_and_execute_on_the_vm() {
    rt::testing::check(|| {
        let mut v: Vec<u8> = vec![0u8; 4];
        store_u16_le(&mut v, 0, 0x3231);
        store_u16_be(&mut v, 2, 0x3334);
        rt::push_byte(&mut v, b':');
        rt::push_bytes(&mut v, "ok".as_bytes());
        rt::bytes::push_str_range(&mut v, "abcdef", 1, 2);
        rt::vec_::push_u64(&mut v, 42);
        rt::vec_::push_i64(&mut v, -7);
        assert_eq!(rt::vec_::push_scalar(&mut v, 0x21), 1);
        rt::vec_::push_hex(&mut v, 0xAB, 2, Case::Lower);
        assert_eq!(rt::bytes_::push_hex_decoded(&mut v, "4142")?, 2);
        rt::bytes::set_byte(&mut v, 0, b'9');
        assert_eq!(v[0], b'9');
        copy_bytes(&mut v, 1, b"X", 0, 1);
        copy_bytes(&mut v, 2, b"Y", 0, 1);
        assert!(rt::bytes::eq(
            rt::vec_::view_span(&v, Span { off: 0, len: 4 }),
            b"9XY4"
        ));
        assert_eq!(&*rt::vec_::to_str_range(&v, 5, 7)?, "ok");
        v.drain(..5);
        rt::vec_::resize_u8(&mut v, 4, 0);
        assert_eq!(&*rt::vec_::to_str_ascii(&v)?, "okbc");
        rt::bytes_::truncate_zeroize(&mut v, 2);
        assert_eq!(&*bytes_to_str(&v)?, "ok");
        assert_eq!(&*rt::bytes_into_str(v)?, "ok");
        let mut e: Vec<u8> = Vec::new();
        rt::vec_::push_u24_le(&mut e, 0x010203);
        rt::vec_::push_u24_be(&mut e, 0x010203);
        rt::push_bytes(&mut e, &1u32.to_le_bytes());
        rt::push_bytes(&mut e, &1u32.to_be_bytes());
        rt::push_bytes(&mut e, &2u64.to_le_bytes());
        rt::push_bytes(&mut e, &2u64.to_be_bytes());
        rt::vec_::put_u24_le(&mut e, 0, 0x040506);
        rt::vec_::put_u24_be(&mut e, 3, 0x040506);
        store_u32_le(&mut e, 6, 3);
        store_u32_be(&mut e, 10, 3);
        store_u64_le(&mut e, 14, 4);
        store_u64_be(&mut e, 22, 4);
        assert_eq!(e.len() as u64, 30);
        Ok(())
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn read_from_fd_with_min_spare_0_reads_into_new_full_and_spare_buffers() {
    rt::testing::check(|| {
        let payload = rt::bytes_tests::pattern_vec(100, 29, 7);
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();

            let path = rt::bytes_tests::make_temp_file("b2_read_zero_spare", &payload)?;
            let end_1__ = 'defer_1: {
                match rt::bytes_tests::assert_bytes_zero_spare(&path, &payload) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::bytes_tests::assert_vec_zero_spare(&path, &payload) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                Ok(())
            };
            rt::os::unlink_quiet(&path);
            end_1__
        }
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn bytes_read_at_and_vec_read_at_enforce_max_file_len_avoid_huge_reserves_and_grow_geometrically() {
    rt::testing::check(|| {
        let _layer_8 = rt::sys::SystemFs::provide();
        let _layer_9 = rt::sys::SystemEnv::provide();

        let ps = rt::bytes_tests::make_temp_file("b2_read_at_small", b"0123456789")?;
        let end_1__ = 'defer_1: {
            let fs = match rt::os::open(&ps, rt::os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let raw_s = fs.raw;
                rt::bytes_tests::assert_read_at_err_pair(
                    -1,
                    rt::sys::MAX_FILE_LEN + 1,
                    0,
                    libc::EINVAL,
                    CapCheck::Keep,
                );
                rt::bytes_tests::assert_read_at_err_pair(
                    -1,
                    rt::sys::MAX_FILE_LEN + 1,
                    16,
                    libc::EINVAL,
                    CapCheck::Keep,
                );
                rt::bytes_tests::assert_read_at_err_pair(-1, 0, 16, libc::EBADF, CapCheck::Ignore);
                for &at in [0u64, rt::sys::MAX_FILE_LEN].iter() {
                    let mut bz = Bytes::new();
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut bz, -1, at, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert_eq!(bz.capacity() as u64, 0);
                    let mut vz: Vec<u8> = Vec::new();
                    let vc = vz.capacity() as u64;
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut vz, -1, at, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert!(vz.is_empty());
                    assert!((rt::perf::steps() != 0 || vz.capacity() as u64 == vc));
                }
                for &huge in [1_099_511_627_776u64, u64::MAX].iter() {
                    let mut hb = Bytes::new();
                    rt::push_bytes(&mut hb, "pre:".as_bytes());
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut hb, raw_s, 2, huge) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        8
                    );
                    assert!(&hb == b"pre:23456789");
                    assert!(hb.capacity() < 1_048_576);
                    let mut hv: Vec<u8> = Vec::new();
                    rt::push_bytes(&mut hv, "pre:".as_bytes());
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut hv, raw_s, 2, huge) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        8
                    );
                    assert!(&hv == b"pre:23456789");
                    assert!((rt::perf::steps() != 0 || hv.capacity() < 1_048_576));
                }
                for &edge in [rt::sys::MAX_FILE_LEN - 4, rt::sys::MAX_FILE_LEN].iter() {
                    let mut eb = Bytes::new();
                    rt::push_bytes(&mut eb, "pre:".as_bytes());
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut eb, raw_s, edge, 16) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert!(&eb == b"pre:");
                    let mut ev: Vec<u8> = Vec::new();
                    rt::push_bytes(&mut ev, "pre:".as_bytes());
                    assert_eq!(
                        match rt::bytes::bytes_::read_at(&mut ev, raw_s, edge, 16) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert!(&ev == b"pre:");
                }
                let payload = rt::bytes_tests::pattern_vec(100_000, 37, 11);
                let pv = &payload[..];
                let pb = match rt::bytes_tests::make_temp_file("b2_read_at_big", pv) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e.into()),
                };
                let end_6__ = 'defer_6: {
                    let fb = match rt::os::open(&pb, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 Err(e.into()),
                    };
                    let end_7__ = 'defer_7: {
                        let raw_b = fb.raw;
                        let mut fresh_b = Bytes::new();
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut fresh_b, raw_b, 0, 100_000) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            100_000
                        );
                        assert!(&fresh_b == pv);
                        assert!(fresh_b.capacity() < 1_048_576);
                        let mut pre_b = Bytes::with_capacity(131_072);
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut pre_b, raw_b, 0, 100_000) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            100_000
                        );
                        assert!(&pre_b == pv);
                        assert!((rt::perf::steps() != 0 || pre_b.capacity() == 131_072));
                        let mut fresh_v: Vec<u8> = Vec::new();
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut fresh_v, raw_b, 0, 100_000) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            100_000
                        );
                        assert!(&fresh_v == pv);
                        assert!((rt::perf::steps() != 0 || fresh_v.capacity() < 1_048_576));
                        let mut pre_v: Vec<u8> = Vec::with_capacity(131_072);
                        let pre_vc = pre_v.capacity() as u64;
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut pre_v, raw_b, 0, 100_000) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            100_000
                        );
                        assert!(&pre_v == pv);
                        assert!((rt::perf::steps() != 0 || pre_v.capacity() as u64 == pre_vc));
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut pre_v, raw_b, 0, 1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(pre_v.len() as u64, 100_001);
                        assert!(&pre_v[..100_000] == pv);
                        assert_eq!((&pre_v)[100_000], pv[0]);
                        assert!((rt::perf::steps() != 0 || pre_v.capacity() as u64 == pre_vc));
                        assert_eq!(
                            match rt::bytes::bytes_::read_at(&mut pre_v, raw_b, 100_000, 1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            0
                        );
                        assert_eq!(pre_v.len() as u64, 100_001);
                        assert!((rt::perf::steps() != 0 || pre_v.capacity() as u64 == pre_vc));
                        let mut head = Bytes::new();
                        assert_eq!(
                            match rt::bytes::bytes_::read_from_fd_upto(&mut head, fb, 16) {
                                Ok(v) => v,
                                Err(e) => break 'defer_7 Err(e.into()),
                            },
                            16
                        );
                        assert!(&head == &pv[..16]);
                        Ok(())
                    };
                    rt::os::close_quiet(fb);
                    end_7__
                };
                rt::os::unlink_quiet(&pb);
                end_6__
            };
            rt::os::close_quiet(fs);
            end_2__
        };
        rt::os::unlink_quiet(&ps);
        end_1__
    });
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn count_byte_matches_scalar_across_simd_widths_and_tails() {
    rt::testing::check(|| {
        for &n in [
            0u64, 1, 7, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64, 65, 95, 96, 97, 100, 127, 128, 129,
            511, 512, 513, 543, 544, 545, 575,
        ]
        .iter()
        {
            let mut buf: Vec<u8> = vec![b'a'; n as usize];
            assert_eq!(rt::bytes::count_byte(&buf, b'x'), 0);
            assert_eq!(rt::bytes::count_byte(&buf, b'a'), n);
            if n > 0 {
                buf[0] = b'x';
                buf[(n - 1) as usize] = b'x';
                let want = if n == 1 { 1 } else { 2 };
                assert!(rt::bytes::count_byte(&buf, b'x') == want);
                assert_eq!(rt::bytes::count_byte(&buf, b'a'), n - want);
            }
            let mut pat: Vec<u8> = Vec::with_capacity(n as usize);
            let mut want_p: u64 = 0;
            for i in 0..n {
                let v = if (i % 7) == 3 || (i % 19) == 0 {
                    b'z'
                } else {
                    (i & 63) as u8
                };
                if v == b'z' {
                    want_p += 1;
                }
                pat.push(v);
            }
            assert_eq!(rt::bytes::count_byte(&pat, b'z'), want_p);
        }
        Ok(())
    });
}

// std/bytes_tests.blood
// Seeded property tests
#[test]
#[cfg(test)]
fn seeded_bytes_and_vec_u8_match_a_plain_byte_list_under_random_mutator_sequences() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let alpha = "abcdefghijklmnopqrstuvwxyz0123456789!@#%^&*()-_=+[]{}|;:,.<>?/~";
        let mut chunk: Vec<u8> = Vec::with_capacity(64);
        let mut tmp: Vec<u8> = Vec::with_capacity(256);
        for _trial in 0u64..48 {
            let cap0 = rt::bytes_tests::INIT_CAPS
                [t.pick(rt::bytes_tests::INIT_CAPS.len() as u64) as usize];
            let mut b = if cap0 == 0 {
                Bytes::new()
            } else {
                Bytes::with_capacity(cap0 as usize)
            };
            let mut v: Vec<u8> = if cap0 == 0 {
                Vec::new()
            } else {
                Vec::with_capacity(cap0 as usize)
            };
            let mut model: Vec<u8> = Vec::new();
            for _step in 0u64..40 {
                let n = model.len() as u64;
                let cap_b = b.capacity() as u64;
                let cap_v = v.capacity() as u64;
                let op_count = if n == 0 {
                    rt::bytes_tests::BUF_OPS.len() as u64 - 2
                } else {
                    rt::bytes_tests::BUF_OPS.len() as u64
                };
                match rt::bytes_tests::BUF_OPS[t.pick(op_count) as usize] {
                    BufOp::PushByte => {
                        let c = rt::bytes_tests::draw_byte(&mut t);
                        rt::push_byte(&mut b, c);
                        rt::push_byte(&mut v, c);
                        model.push(c);
                    }
                    BufOp::PushBytes => {
                        let m = rt::bytes_tests::CHUNK_LENS
                            [t.pick(rt::bytes_tests::CHUNK_LENS.len() as u64) as usize];
                        chunk.clear();
                        for _i in 0..m {
                            let c = rt::bytes_tests::draw_byte(&mut t);
                            chunk.push(c);
                            rt::push_byte(&mut v, c);
                            model.push(c);
                        }
                        rt::push_bytes(&mut b, &chunk);
                    }
                    BufOp::PushStrRange => {
                        let from = t.uint_span(0, alpha.len() as u64);
                        let cnt = rt::bytes_tests::draw_up_to(
                            &mut t,
                            (alpha.len() as u64 - from).min(24),
                        );
                        rt::bytes::push_str_range(&mut b, alpha, from, cnt);
                        rt::bytes::push_str_range(&mut v, alpha, from, cnt);
                        for i in from..(from + cnt) {
                            model.push(alpha.as_bytes()[i as usize]);
                        }
                    }
                    BufOp::Reserve => {
                        let extra = rt::bytes_tests::RESERVE_EXTRAS
                            [t.pick(rt::bytes_tests::RESERVE_EXTRAS.len() as u64) as usize];
                        bytes_reserve(&mut b, extra);
                        if n + extra > v.capacity() as u64 {
                            rt::vec_::grow_u8(&mut v, n + extra);
                        }
                        assert!(b.capacity() as u64 >= n + extra);
                        if rt::perf::steps() == 0 {
                            assert!(v.capacity() as u64 >= n + extra);
                        }
                    }
                    BufOp::Clear => {
                        b.clear();
                        v.clear();
                        model.clear();
                        assert_eq!(b.capacity() as u64, cap_b);
                        if rt::perf::steps() == 0 {
                            assert_eq!(v.capacity() as u64, cap_v);
                        }
                    }
                    BufOp::Truncate => {
                        let keep = rt::bytes_tests::draw_up_to(&mut t, n);
                        if t.bool() {
                            b.truncate(keep as usize);
                            v.truncate(keep as usize);
                        } else {
                            rt::bytes::bytes_::truncate_zeroize(&mut b, keep);
                            rt::bytes_::truncate_zeroize(&mut v, keep);
                        }
                        model.truncate(keep as usize);
                        assert_eq!(b.capacity() as u64, cap_b);
                        if rt::perf::steps() == 0 {
                            assert_eq!(v.capacity() as u64, cap_v);
                        }
                    }
                    BufOp::Resize => {
                        let nl = rt::bytes_tests::RESIZE_LENS
                            [t.pick(rt::bytes_tests::RESIZE_LENS.len() as u64) as usize];
                        let fill = if nl > n {
                            rt::bytes_tests::draw_byte(&mut t)
                        } else {
                            0
                        };
                        b.resize(nl as usize, fill);
                        rt::vec_::resize_u8(&mut v, nl, fill);
                        if nl < n {
                            model.truncate(nl as usize);
                        } else {
                            for _i in n..nl {
                                model.push(fill);
                            }
                        }
                    }
                    BufOp::Consume => {
                        let drop = rt::bytes_tests::draw_up_to(&mut t, n);
                        b.drain(..drop as usize);
                        v.drain(..drop as usize);
                        tmp.clear();
                        for i in drop..n {
                            tmp.push(model[i as usize]);
                        }
                        model.clear();
                        for i in 0..tmp.len() as u64 {
                            model.push(tmp[i as usize]);
                        }
                        assert_eq!(b.capacity() as u64, cap_b);
                        if rt::perf::steps() == 0 {
                            assert_eq!(v.capacity() as u64, cap_v);
                        }
                    }
                    BufOp::CopyFrom => {
                        let at = rt::bytes_tests::draw_up_to(&mut t, n);
                        let cnt = rt::bytes_tests::draw_up_to(&mut t, (n - at).min(16));
                        if t.bool() {
                            let sf = t.pick(5);
                            chunk.clear();
                            for _i in 0..sf {
                                chunk.push(0xAA);
                            }
                            for _i in 0..cnt {
                                chunk.push(rt::bytes_tests::draw_byte(&mut t));
                            }
                            for _i in sf..4 {
                                chunk.push(0x55);
                            }
                            copy_bytes(&mut b, at, &chunk, sf, cnt);
                            copy_bytes(&mut v, at, &chunk, sf, cnt);
                            for i in 0..cnt {
                                model[(at + i) as usize] = chunk[(sf + i) as usize];
                            }
                        } else {
                            let sf = t.uint_span(0, alpha.len() as u64 - cnt);
                            copy_bytes(&mut b, at, alpha.as_bytes(), sf, cnt);
                            copy_bytes(&mut v, at, alpha.as_bytes(), sf, cnt);
                            for i in 0..cnt {
                                model[(at + i) as usize] = alpha.as_bytes()[(sf + i) as usize];
                            }
                        }
                    }
                    BufOp::Zeroize => {
                        rt::bytes::bytes_::zeroize(&mut b);
                        rt::bytes_::zeroize(&mut v);
                        model.clear();
                        assert_eq!(b.capacity() as u64, cap_b);
                        if rt::perf::steps() == 0 {
                            assert_eq!(v.capacity() as u64, cap_v);
                        }
                    }
                    BufOp::Set => {
                        let i = rt::bytes_tests::draw_below(&mut t, n);
                        let c = rt::bytes_tests::draw_byte(&mut t);
                        b[i as usize] = c;
                        rt::bytes::set_byte(&mut v, i, c);
                        model[i as usize] = c;
                        assert_eq!(b.capacity() as u64, cap_b);
                    }
                    BufOp::CopyWithin => {
                        let cnt = t.uint_span(0, n);
                        let src = rt::bytes_tests::draw_up_to(&mut t, n - cnt);
                        let dst = rt::bytes_tests::draw_up_to(&mut t, n - cnt);
                        copy_within(&mut b, dst, src, cnt);
                        tmp.clear();
                        for i in 0..cnt {
                            tmp.push(model[(src + i) as usize]);
                        }
                        for i in 0..cnt {
                            model[(dst + i) as usize] = tmp[i as usize];
                        }
                        copy_bytes(&mut v, dst, &tmp, 0, cnt);
                    }
                }
                rt::bytes_tests::assert_buf_model(&mut t, &b, &v, &model);
            }
            let rt = b;
            assert!(rt::bytes::eq(&rt, &model));
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_sparewriter_operations_match_a_byte_by_byte_oracle() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut model: Vec<u8> = Vec::with_capacity(256);
        let mut xs: Vec<u8> = Vec::with_capacity(64);
        let mut ys: Vec<u8> = Vec::with_capacity(64);
        for _trial in 0u64..80 {
            let pre = t.pick(33);
            let cap = rt::bytes_tests::SPARE_CAPS
                [t.pick(rt::bytes_tests::SPARE_CAPS.len() as u64) as usize];
            let mut b = Bytes::with_capacity(pre as usize);
            model.clear();
            for _i in 0..pre {
                let c = rt::bytes_tests::draw_byte(&mut t);
                rt::push_byte(&mut b, c);
                model.push(c);
            }
            let abort = t.pick(4) == 0;
            let res: Option<u64> = match 'try_3: {
                let added = match rt::write_spare_or(
                    &mut b,
                    cap,
                    |w: &mut SpareWriter| -> Result<_, Malformed> {
                        for _op in 0u64..16 {
                            let rem = w.remaining();
                            if rem == 0 {
                                break;
                            }
                            let op_count = if model.is_empty() {
                                rt::bytes_tests::SPARE_OPS.len() as u64 - 1
                            } else {
                                rt::bytes_tests::SPARE_OPS.len() as u64
                            };
                            match rt::bytes_tests::SPARE_OPS[t.pick(op_count) as usize] {
                                SpareOp::Push => {
                                    let c = rt::bytes_tests::draw_byte(&mut t);
                                    w.push(c);
                                    model.push(c);
                                }
                                SpareOp::Fill => {
                                    let cnt = rt::bytes_tests::draw_spare_count(&mut t, rem);
                                    let c = if cnt == 0 {
                                        0
                                    } else {
                                        rt::bytes_tests::draw_byte(&mut t)
                                    };
                                    w.fill(c, cnt);
                                    for _i in 0..cnt {
                                        model.push(c);
                                    }
                                }
                                SpareOp::PushBytes => {
                                    let cnt = rt::bytes_tests::draw_spare_count(&mut t, rem);
                                    xs.clear();
                                    for _i in 0..cnt {
                                        let c = rt::bytes_tests::draw_byte(&mut t);
                                        xs.push(c);
                                        model.push(c);
                                    }
                                    w.push_bytes(&xs);
                                }
                                SpareOp::PushXor => {
                                    let cnt = rt::bytes_tests::draw_spare_count(&mut t, rem);
                                    xs.clear();
                                    ys.clear();
                                    for _i in 0..cnt {
                                        let x = rt::bytes_tests::draw_byte(&mut t);
                                        let y = rt::bytes_tests::draw_byte(&mut t);
                                        xs.push(x);
                                        ys.push(y);
                                        model.push(x ^ y);
                                    }
                                    w.push_xor(&xs, &ys);
                                }
                                SpareOp::CopyWithin => {
                                    let cnt = rt::bytes_tests::draw_spare_count(&mut t, rem);
                                    let mlen = model.len() as u64;
                                    let dist = if mlen == 1 {
                                        1
                                    } else {
                                        [1u64, 2, 3, 4, 7, 8, 15, 16, 17, mlen][t.pick(10) as usize]
                                            .min(mlen)
                                    };
                                    w.copy_within(dist, cnt);
                                    for _i in 0..cnt {
                                        let prev = model[(model.len() as u64 - dist) as usize];
                                        model.push(prev);
                                    }
                                }
                            }
                            assert_eq!(w.total_len(), model.len() as u64);
                            assert!(w.written() == &(&model)[pre as usize..model.len()]);
                            if !model.is_empty() {
                                let k = rt::bytes_tests::draw_below(&mut t, model.len() as u64);
                                assert_eq!(w.byte_at(k), model[k as usize]);
                                assert_eq!(w.last_byte(), model[model.len() - 1]);
                            }
                        }
                        if abort {
                            rt::bytes_tests::trigger_malformed()?;
                        };
                        Ok(())
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(Some(added))
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => None,
            };
            if abort {
                assert!(matches!(res, None));
                assert!(&b == &(&model)[..pre as usize]);
            } else {
                assert!(res == Some(model.len() as u64 - pre));
                assert!(&b == &model);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_endian_pushes_puts_and_loads_match_byte_shift_oracles() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut fb = Bytes::with_capacity(64);
        let mut fv: Vec<u8> = Vec::with_capacity(64);
        let mut oracle: Vec<u8> = Vec::with_capacity(64);
        for trial in 0u64..120 {
            let (w16, w24, w32, w64) = (
                rt::bytes_tests::draw_word(&mut t) as u16,
                rt::bytes_tests::draw_word(&mut t) as u32,
                rt::bytes_tests::draw_word(&mut t) as u32,
                rt::bytes_tests::draw_word(&mut t),
            );
            let pad = t.pick(8);
            fb.clear();
            fv.clear();
            oracle.clear();
            for _i in 0..pad {
                rt::push_byte(&mut fb, 0xAA);
                rt::push_byte(&mut fv, 0xAA);
                oracle.push(0xAA);
            }
            rt::push_bytes(&mut fb, &w16.to_le_bytes());
            rt::push_bytes(&mut fv, &w16.to_le_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w16 as u64, 2, ByteOrder::Little);
            rt::bytes::bytes_::push_u24_le(&mut fb, w24);
            rt::vec_::push_u24_le(&mut fv, w24);
            rt::bytes_tests::push_ref_word(&mut oracle, w24 as u64, 3, ByteOrder::Little);
            rt::push_bytes(&mut fb, &w32.to_le_bytes());
            rt::push_bytes(&mut fv, &w32.to_le_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w32 as u64, 4, ByteOrder::Little);
            rt::push_bytes(&mut fb, &w64.to_le_bytes());
            rt::push_bytes(&mut fv, &w64.to_le_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w64, 8, ByteOrder::Little);
            rt::push_bytes(&mut fb, &w16.to_be_bytes());
            rt::push_bytes(&mut fv, &w16.to_be_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w16 as u64, 2, ByteOrder::Big);
            rt::bytes::bytes_::push_u24_be(&mut fb, w24);
            rt::vec_::push_u24_be(&mut fv, w24);
            rt::bytes_tests::push_ref_word(&mut oracle, w24 as u64, 3, ByteOrder::Big);
            rt::push_bytes(&mut fb, &w32.to_be_bytes());
            rt::push_bytes(&mut fv, &w32.to_be_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w32 as u64, 4, ByteOrder::Big);
            rt::push_bytes(&mut fb, &w64.to_be_bytes());
            rt::push_bytes(&mut fv, &w64.to_be_bytes());
            rt::bytes_tests::push_ref_word(&mut oracle, w64, 8, ByteOrder::Big);
            rt::push_byte(&mut fb, 0xBB);
            rt::push_byte(&mut fv, 0xBB);
            oracle.push(0xBB);
            let d = &fb[..];
            assert!(rt::bytes::eq(d, &oracle));
            assert!(rt::bytes::eq(&fv, &oracle));
            // Write in reverse order over alternating sentinels and check the full buffer after each
            // put so an overwrite of any preceding or following byte is caught before the next write.
            // Write in reverse order over alternating sentinels and check the full buffer after each
            // put so an overwrite of any preceding or following byte is caught before the next write.
            let fill: u8 = if (trial & 1) == 0 { 0x5A } else { 0xA5 };
            let mut expected_put: Vec<u8> = vec![fill; (pad + 35) as usize];
            for i in 0..pad {
                expected_put[i as usize] = 0xCC;
            }
            expected_put[(pad + 34) as usize] = 0xDD;
            let mut pb = vec![0; (pad + 35) as usize];
            let mut pv: Vec<u8> = vec![0u8; (pad + 35) as usize];
            for i in 0..(pad + 35) {
                pb[i as usize] = expected_put[i as usize];
                rt::bytes::set_byte(&mut pv, i, expected_put[i as usize]);
            }
            let oracle_view = &oracle[..];
            store_u64_be(&mut pb, pad + 26, w64);
            store_u64_be(&mut pv, pad + 26, w64);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 26, 8);
            store_u32_be(&mut pb, pad + 22, w32);
            store_u32_be(&mut pv, pad + 22, w32);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 22, 4);
            rt::bytes::bytes_::put_u24_be(&mut pb, pad + 19, w24);
            rt::vec_::put_u24_be(&mut pv, pad + 19, w24);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 19, 3);
            store_u16_be(&mut pb, pad + 17, w16);
            store_u16_be(&mut pv, pad + 17, w16);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 17, 2);
            store_u64_le(&mut pb, pad + 9, w64);
            store_u64_le(&mut pv, pad + 9, w64);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 9, 8);
            store_u32_le(&mut pb, pad + 5, w32);
            store_u32_le(&mut pv, pad + 5, w32);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 5, 4);
            rt::bytes::bytes_::put_u24_le(&mut pb, pad + 2, w24);
            rt::vec_::put_u24_le(&mut pv, pad + 2, w24);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad + 2, 3);
            store_u16_le(&mut pb, pad, w16);
            store_u16_le(&mut pv, pad, w16);
            rt::bytes_tests::assert_put_step(&mut expected_put, &pb, &pv, oracle_view, pad, 2);
            assert_eq!(pb.len() as u64, pad + 35);
            assert_eq!(pv.len() as u64, pad + 35);
            let at = t.uint_span(0, d.len() as u64 - 8);
            let (u16l, u16b) = (
                rt::bytes_tests::ref_load_unsigned(d, at, 2, ByteOrder::Little) as u16,
                rt::bytes_tests::ref_load_unsigned(d, at, 2, ByteOrder::Big) as u16,
            );
            let (u24l, u24b) = (
                rt::bytes_tests::ref_load_unsigned(d, at, 3, ByteOrder::Little) as u32,
                rt::bytes_tests::ref_load_unsigned(d, at, 3, ByteOrder::Big) as u32,
            );
            let (u32l, u32b) = (
                rt::bytes_tests::ref_load_unsigned(d, at, 4, ByteOrder::Little) as u32,
                rt::bytes_tests::ref_load_unsigned(d, at, 4, ByteOrder::Big) as u32,
            );
            let (u64l, u64b) = (
                rt::bytes_tests::ref_load_unsigned(d, at, 8, ByteOrder::Little),
                rt::bytes_tests::ref_load_unsigned(d, at, 8, ByteOrder::Big),
            );
            assert_eq!(load_u16_le(d, at), u16l);
            assert_eq!(rt::bytes::load_i16_le(d, at), u16l as i16);
            assert_eq!(load_u16_be(d, at), u16b);
            assert_eq!(rt::bytes::load_i16_be(d, at), u16b as i16);
            assert_eq!(rt::bytes::load_u24_le(d, at), u24l);
            assert_eq!(
                rt::bytes::load_i24_le(d, at),
                rt::bytes_tests::sign_extend_24(u24l)
            );
            assert_eq!(rt::bytes::load_u24_be(d, at), u24b);
            assert_eq!(
                rt::bytes::load_i24_be(d, at),
                rt::bytes_tests::sign_extend_24(u24b)
            );
            assert_eq!(load_u32_le(d, at), u32l);
            assert_eq!(rt::bytes::load_i32_le(d, at), u32l as i32);
            assert_eq!(load_u32_be(d, at), u32b);
            assert_eq!(rt::bytes::load_i32_be(d, at), u32b as i32);
            assert_eq!(load_u64_le(d, at), u64l);
            assert_eq!(rt::bytes::load_i64_le(d, at), u64l as i64);
            assert_eq!(load_u64_be(d, at), u64b);
            assert_eq!(rt::bytes::load_i64_be(d, at), u64b as i64);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_starts_with_ends_with_find_rfind_rfind_byte_find_byte3_and_trims_match_scalar_oracles() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut hay: Vec<u8> = Vec::with_capacity(180);
        let mut needle: Vec<u8> = Vec::with_capacity(40);
        for _trial in 0u64..100 {
            let n = t.pick(161);
            hay.clear();
            for _i in 0..n {
                hay.push(rt::bytes_tests::draw_byte(&mut t));
            }
            let m = [0u64, 1, 2, 3, 4, 8, 16, 33, n + 1][t.pick(9) as usize];
            needle.clear();
            if m <= n && m > 0 && t.bool() {
                let at = rt::bytes_tests::draw_up_to(&mut t, n - m);
                for i in 0..m {
                    needle.push(hay[(at + i) as usize]);
                }
                if t.pick(4) == 0 {
                    let idx = rt::bytes_tests::draw_below(&mut t, m);
                    let flipped = needle[idx as usize] ^ 0x40;
                    needle[idx as usize] = flipped;
                }
            } else {
                for _i in 0..m {
                    needle.push(rt::bytes_tests::draw_byte(&mut t));
                }
            }
            let (hay_view, needle_view) = (&hay[..], &needle[..]);
            let from = rt::bytes_tests::draw_up_to(&mut t, n);
            let to = from + rt::bytes_tests::draw_up_to(&mut t, n - from);
            let expected_starts_with =
                m <= n && rt::bytes_tests::ref_eq(&hay_view[..m as usize], needle_view);
            let expected_ends_with = m <= n
                && rt::bytes_tests::ref_eq(&hay_view[(n - m) as usize..n as usize], needle_view);
            assert!(hay_view.starts_with(needle_view) == expected_starts_with);
            assert!(rt::bytes::ends_with(hay_view, needle_view) == expected_ends_with);
            assert_eq!(
                rt::bytes::find(hay_view, from, to, needle_view),
                rt::bytes_tests::ref_find(hay_view, from, to, needle_view)
            );
            let expected_rfind: Option<u64> = if m == 0 {
                Some(n)
            } else if n < m {
                None
            } else {
                let mut found: Option<u64> = None;
                for k in 0..=(n - m) {
                    if rt::bytes_tests::ref_eq(
                        &hay_view[(n - m - k) as usize..(n - k) as usize],
                        needle_view,
                    ) {
                        found = Some(n - m - k);
                        break;
                    }
                }
                found
            };
            assert!(rt::bytes::rfind(hay_view, needle_view) == expected_rfind);
            let a = if n == 0 {
                0
            } else {
                rt::bytes_tests::draw_byte(&mut t)
            };
            let (b, c) = if from == to {
                (0u8, 0u8)
            } else {
                (
                    rt::bytes_tests::draw_byte(&mut t),
                    rt::bytes_tests::draw_byte(&mut t),
                )
            };
            let mut expected_rfind_byte: Option<u64> = None;
            for k in 0..n {
                if hay_view[(n - 1 - k) as usize] == a {
                    expected_rfind_byte = Some(n - 1 - k);
                    break;
                }
            }
            assert!(rt::bytes::rfind_byte(hay_view, a) == expected_rfind_byte);
            let mut expected_find_byte3 = to;
            for i in from..to {
                if hay_view[i as usize] == a
                    || hay_view[i as usize] == b
                    || hay_view[i as usize] == c
                {
                    expected_find_byte3 = i;
                    break;
                }
            }
            assert_eq!(
                rt::bytes::find_byte3(hay_view, from, to, a, b, c),
                expected_find_byte3
            );
            let mut lo: u64 = 0;
            while lo < n && rt::bytes_tests::is_ascii_ws(hay_view[lo as usize]) {
                lo += 1;
            }
            let mut hi = n;
            while hi > 0 && rt::bytes_tests::is_ascii_ws(hay_view[(hi - 1) as usize]) {
                hi -= 1;
            }
            let hi_both = lo.max(hi);
            assert!(rt::bytes::trim_ascii_start(hay_view) == &hay_view[lo as usize..n as usize]);
            assert!(rt::bytes::trim_ascii_end(hay_view) == &hay_view[..hi as usize]);
            assert!(rt::bytes::trim_ascii(hay_view) == &hay_view[lo as usize..hi_both as usize]);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_find_stop_nibble_matches_a_scalar_scan_on_random_nibble_masks() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut buf: Vec<u8> = Vec::with_capacity(180);
        let mut lo: [u8; 16] = [0u8; 16];
        let mut hi: [u8; 16] = [0u8; 16];
        for _trial in 0u64..80 {
            let n = t.pick(165);
            let from = rt::bytes_tests::draw_up_to(&mut t, n);
            let to = from + rt::bytes_tests::draw_up_to(&mut t, n - from);
            buf.clear();
            for _i in 0..from {
                buf.push(0xFF);
            }
            for _i in from..to {
                buf.push(t.pick(256) as u8);
            }
            for _i in to..n {
                buf.push(0xFF);
            }
            let (a, b) = if from < to {
                for i in 0u64..16 {
                    lo[i as usize] = if t.bool() {
                        0
                    } else if t.bool() {
                        1u8 << t.pick(8) as u8
                    } else {
                        t.pick(256) as u8
                    };
                    hi[i as usize] = if t.bool() {
                        0
                    } else if t.bool() {
                        1u8 << t.pick(8) as u8
                    } else {
                        t.pick(256) as u8
                    };
                }
                (t.pick(256) as u8, t.pick(256) as u8)
            } else {
                (0, 0)
            };
            let v = &buf[..];
            let mut first_match = to;
            let mut first_nonmatch = to;
            let mut first_match_or_two = to;
            for i in from..to {
                let c = v[i as usize];
                let m = (lo[(c & 15) as u64 as usize] & hi[(c >> 4) as u64 as usize]) != 0;
                if first_match == to && m {
                    first_match = i;
                }
                if first_nonmatch == to && !m {
                    first_nonmatch = i;
                }
                if first_match_or_two == to && (m || c == a || c == b) {
                    first_match_or_two = i;
                }
            }
            assert_eq!(
                rt::bytes::find_stop_nibble(v, from, to, lo, hi),
                first_match
            );
            assert_eq!(
                rt::bytes::find_stop_nibble_not(v, from, to, lo, hi),
                first_nonmatch
            );
            assert_eq!(
                rt::bytes::find_stop_nibble_or2(v, from, to, lo, hi, a, b),
                first_match_or_two
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_validate_utf8_matches_utf8_step_and_is_valid_utf8_range_matches_subslice_validation() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let units = rt::bytes_tests::utf8_valid_units();
        let mut b = Bytes::with_capacity(420);
        for _case in 0u64..2_500 {
            let len = 67 + t.pick(260);
            b.clear();
            while (b.len() as u64) < len {
                if t.pick(12) == 0 {
                    {
                        let byte = b'a';
                        rt::bytes_tests::fill_bytes(&mut b, byte, 70)
                    };
                } else {
                    rt::push_bytes(&mut b, &units[t.pick(units.len() as u64) as usize]);
                }
            }
            for _k in 0..t.pick(3) {
                let at = t.pick(b.len() as u64) as usize;
                b[at] = rt::bytes_tests::UTF8_POKES
                    [t.pick(rt::bytes_tests::UTF8_POKES.len() as u64) as usize];
            }
            assert!(rt::bytes_tests::matches_utf8_oracle(&b));
        }
        for _case in 0u64..250 {
            let len = t.pick(161);
            b.clear();
            while (b.len() as u64) < len {
                if t.bool() {
                    rt::push_byte(
                        &mut b,
                        rt::bytes_tests::UTF8_POKES
                            [t.pick(rt::bytes_tests::UTF8_POKES.len() as u64) as usize],
                    );
                } else {
                    rt::push_bytes(&mut b, &units[t.pick(units.len() as u64) as usize]);
                }
            }
            let v = &(&b)[..len as usize];
            let from = rt::bytes_tests::draw_up_to(&mut t, len);
            let to = from + rt::bytes_tests::draw_up_to(&mut t, len - from);
            assert!(
                rt::bytes::is_valid_utf8_range(v, from, to)
                    == rt::bytes::is_valid_utf8(&v[from as usize..to as usize])
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/bytes_tests.blood
#[test]
#[cfg(test)]
fn seeded_decimal_hex_and_radix_formatting_and_parsing_round_trip_across_random_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut raw: Vec<u8> = Vec::with_capacity(64);
        for _trial in 0u64..150 {
            let u = rt::bytes_tests::draw_word(&mut t);
            let s_u = rt::bytes_tests::ref_radix(u, 10, 0, Case::Lower);
            let mut bu = Bytes::new();
            let mut vu: Vec<u8> = Vec::with_capacity(t.pick(32) as usize);
            rt::bytes::bytes_::push_u64(&mut bu, u);
            rt::vec_::push_u64(&mut vu, u);
            assert_eq!(&*bytes_to_str(&bu)?, &*s_u);
            assert_eq!(&*bytes_to_str(&vu)?, &*s_u);
            let r = (2 + t.pick(35)) as u8;
            let r_case: Case = if rt::bytes_tests::has_alpha_digit(u, r as u64) && t.bool() {
                Case::Upper
            } else {
                Case::Lower
            };
            let bare = rt::bytes_tests::ref_radix(u, r as u64, 0, r_case);
            let rw = if t.bool() {
                0
            } else {
                bare.len() as u64 + t.uint_span(1, 8)
            };
            let enc = if rw == 0 {
                bare
            } else {
                rt::bytes_tests::ref_radix(u, r as u64, rw, r_case)
            };
            let framed = rt::text(&[&"::", &enc, &"!"]);
            let mut at: u64 = 2;
            assert_eq!(rt::bytes::parse_u64(framed.as_bytes(), r, &mut at)?, u);
            assert_eq!(at, 2 + enc.len() as u64);
            let h_case: Case = if rt::bytes_tests::has_alpha_digit(u, 16) && t.bool() {
                Case::Upper
            } else {
                Case::Lower
            };
            let bare_hex = rt::bytes_tests::ref_radix(u, 16, 0, h_case);
            let w = if t.bool() {
                0
            } else {
                bare_hex.len() as u64 + t.uint_span(1, 8)
            };
            let mut bh = Bytes::new();
            let mut vh: Vec<u8> = Vec::new();
            rt::bytes::bytes_::push_hex(&mut bh, u, w, h_case);
            rt::vec_::push_hex(&mut vh, u, w, h_case);
            let hs = if w == 0 {
                bare_hex
            } else {
                rt::bytes_tests::ref_radix(u, 16, w, h_case)
            };
            assert_eq!(&*bytes_to_str(&bh)?, &*hs);
            assert_eq!(&*bytes_to_str(&vh)?, &*hs);
            rt::push_byte(&mut bh, b':');
            rt::push_byte(&mut vh, b':');
            rt::bytes::bytes_::push_hex(&mut bh, u, w, h_case);
            rt::vec_::push_hex(&mut vh, u, w, h_case);
            assert_eq!(&*bytes_to_str(&bh)?, &*rt::text(&[&hs, &":", &hs]));
            assert_eq!(&*bytes_to_str(&vh)?, &*rt::text(&[&hs, &":", &hs]));
            let x = rt::bytes_tests::draw_word(&mut t) as i64;
            let mut bi = Bytes::new();
            let mut vi: Vec<u8> = Vec::with_capacity(t.pick(32) as usize);
            rt::bytes::bytes_::push_i64(&mut bi, x);
            rt::vec_::push_i64(&mut vi, x);
            let si = bytes_to_str(&bi)?;
            assert_eq!(&*bytes_to_str(&vi)?, &*si);
            let iframed = rt::text(&[&":", &si, &","]);
            let mut iat: u64 = 1;
            assert_eq!(rt::bytes::parse_i64(iframed.as_bytes(), 10, &mut iat)?, x);
            assert_eq!(iat, 1 + si.len() as u64);
            assert_eq!(rt::num::parse_i64_bytes(si.as_bytes())?, x);
            assert_eq!(rt::num::parse_i64(&si)?, x);
            let n = t.pick(65);
            raw.clear();
            for _i in 0..n {
                raw.push(t.pick(256) as u8);
            }
            let hx = rt::enc::hex_str(&raw);
            let mut db = Bytes::new();
            let mut dv: Vec<u8> = Vec::new();
            assert_eq!(rt::bytes::bytes_::push_hex_decoded(&mut db, &hx)?, n);
            assert_eq!(rt::bytes_::push_hex_decoded(&mut dv, &hx)?, n);
            assert!(rt::bytes::eq(&db, &raw));
            assert!(rt::bytes::eq(&dv, &raw));
            let odd = rt::text(&[&hx, &"a"]);
            assert!(rt::bytes_tests::hex_err_bytes(&mut db, &odd) == Some(odd.len() as u64));
            assert_eq!(db.len() as u64, n);
            if !hx.is_empty() {
                let hp = t.pick(hx.len() as u64);
                let mut bad_h = Bytes::new();
                rt::push_bytes(&mut bad_h, hx.as_bytes());
                bad_h[hp as usize] = b'z';
                assert!(
                    rt::bytes_tests::hex_err_bytes(&mut db, &bytes_to_str(&bad_h)?) == Some(hp)
                );
                assert_eq!(db.len() as u64, n);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}
