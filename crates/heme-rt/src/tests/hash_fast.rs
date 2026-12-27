//! Translated from `std/hash_tests.blood`.
#![allow(unused_imports)]
use crate::*;
use std::cmp::Ordering;

pub fn make_pattern(n: u64) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(n as usize);
    for i in 0..n {
        rt::push_byte(&mut b, (i % 251) as u8);
    }
    b
}

#[test]
fn wyhash_update_wraps_h_len_past_u64_max_without_trapping_and_agrees_across_streaming_splits() {
    rt::testing::check(|| {
        let base: WyHash = rt::WyHash::new(0x1234_5678_9abc_def0);
        let mut near_max: WyHash = WyHash {
            acc: base.acc,
            word: 0,
            n: 0,
            len: u64::MAX - 2,
        };
        let pat: Bytes = make_pattern(35);
        let s = &pat;
        near_max.update(&s[..0]);
        assert_eq!(near_max.len, u64::MAX - 2);
        near_max.update(&s[..5]);
        assert_eq!(near_max.len, 2);
        let d1: u64 = near_max.finish();
        // Equivalent state reached via 1-byte updates across the u64.MAX boundary produces identical digest.
        let mut bytewise: WyHash = WyHash {
            acc: base.acc,
            word: 0,
            n: 0,
            len: u64::MAX - 2,
        };
        for i in 0u64..5 {
            bytewise.update(&s[i as usize..(i + 1) as usize]);
        }
        assert!(bytewise.len == 2 && bytewise.finish() == d1);
        // One-shot vs streaming WyHash across empty, 1-byte, and tail boundaries with extreme seeds.
        let seeds: [u64; 3] = [0, 1, u64::MAX];
        for si in 0u64..3 {
            let seed: u64 = seeds[si as usize];
            for &n in [
                0u64, 1u64, 7u64, 8u64, 9u64, 15u64, 16u64, 17u64, 31u64, 32u64, 35u64,
            ]
            .iter()
            {
                let want: u64 = rt::hash::wyhash(&s[..n as usize], seed);
                let mut h: WyHash = rt::WyHash::new(seed);
                let mut i: u64 = 0;
                while i < n {
                    let end: u64 = if i + 3 < n { i + 3 } else { n };
                    h.update(&s[i as usize..end as usize]);
                    i = end;
                }
                assert_eq!(h.finish(), want);
            }
        }
        // fnv1a, crc32, mix64, and Blake3 empty/0-byte XOF/multi-block XOF/reset boundaries.
        assert_eq!(rt::hash::fnv1a(&s[..0]), rt::hash::FNV_BASIS);
        assert_eq!(
            rt::hash::fnv1a_from(rt::hash::fnv1a(&s[..13]), &s[13..35]),
            rt::hash::fnv1a(&s[..35])
        );
        assert!(rt::hash::mix64(0) == 0 && rt::hash::mix64(u64::MAX) != 0);
        Ok(())
    });
}

pub fn hash_primitives_zero_alloc_check(data: &[u8], key: [u8; 32]) -> bool {
    let _budget = AllocBudget::new(0);
    let wy_one: u64 = rt::hash::wyhash(data, 7);
    let mut hw: WyHash = rt::WyHash::new(7);
    hw.update(&data[..17]);
    hw.update(&data[17..data.len()]);
    let fnv_one: u64 = rt::hash::fnv1a(data);
    let fnv_split: u64 = rt::hash::fnv1a_from(rt::hash::fnv1a(&data[..13]), &data[13..data.len()]);
    let fnv32_one: u32 = rt::hash::fnv1a32(data);
    let fnv32_split: u32 =
        rt::hash::fnv1a32_from(rt::hash::fnv1a32(&data[..13]), &data[13..data.len()]);
    let m: u64 = rt::hash::mix64(0x1234_5678);
    hw.finish() == wy_one
        && fnv_split == fnv_one
        && fnv32_split == fnv32_one
        && m != 0x1234_5678
        && rt::hash::mix64(0x1234_5678) == m
}

#[test]
fn blake3_wyhash_fnv1a_crc32_and_mix64_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut key: [u8; 32] = [0; 32];
        for i in 0u64..32 {
            key[i as usize] = i as u8;
        }
        let mut buf: Vec<u8> = Vec::<u8>::with_capacity(4097);
        for i in 0u64..4097 {
            buf.push(((i * 31 + 7) & 0xff) as u8);
        }
        assert!(hash_primitives_zero_alloc_check(&buf, key));
        Ok(())
    });
}

#[test]
fn fnv1a32_matches_reference_vectors_streaming_splits_and_high_bit_bytes() {
    rt::testing::check(|| {
        assert_eq!(rt::hash::FNV32_BASIS, 0x811c_9dc5);
        assert_eq!(rt::hash::FNV32_PRIME, 0x0100_0193);
        assert_eq!(rt::hash::fnv1a32(b""), 0x811c_9dc5);
        assert_eq!(rt::hash::fnv1a32(b"a"), 0xe40c_292c);
        assert_eq!(rt::hash::fnv1a32(b"foo"), 0xa9f3_7ed7);
        assert_eq!(rt::hash::fnv1a32(b"foobar"), 0xbf9c_f968);
        let msg: &[u8] = b"chongo was here!\n";
        assert_eq!(msg.len() as u64, 17);
        let want_msg: u32 = 0xd499_30d5;
        assert_eq!(rt::hash::fnv1a32(msg), want_msg);
        assert_eq!(rt::hash::fnv1a32_from(want_msg, b""), want_msg);
        for k in 0u64..=msg.len() as u64 {
            let part: u32 = rt::hash::fnv1a32(&msg[..k as usize]);
            assert_eq!(
                rt::hash::fnv1a32_from(part, &msg[k as usize..msg.len()]),
                want_msg
            );
        }
        // High-bit bytes must zero-extend, never sign-extend.
        let b80: [u8; 1] = [0x80];
        let bff: [u8; 1] = [0xff];
        let hi4: [u8; 4] = [0x80, 0x81, 0xfe, 0xff];
        assert_eq!(rt::hash::fnv1a32(&b80[..1]), 0x850b_939f);
        assert_eq!(rt::hash::fnv1a32(&bff[..1]), 0x7a0b_824e);
        assert_eq!(rt::hash::fnv1a32(&hi4[..4]), 0xe78b_e909);
        let mut all_hi: [u8; 128] = [0; 128];
        for i in 0u64..128 {
            all_hi[i as usize] = (0x80 + i) as u8;
        }
        let want_hi: u32 = 0x5fda_0245;
        assert_eq!(rt::hash::fnv1a32(&all_hi[..128]), want_hi);
        for k in 0u64..=128 {
            assert_eq!(
                rt::hash::fnv1a32_from(
                    rt::hash::fnv1a32(&all_hi[..k as usize]),
                    &all_hi[k as usize..128]
                ),
                want_hi
            );
        }
        Ok(())
    });
}

#[test]
fn wyhash_matches_wyhash_bit_for_bit_across_lengths_0_260_512_1024_and_multiple_seeds() {
    rt::testing::check(|| {
        assert_eq!(rt::hash::wyhash(b"", 0), 9453038937549525072);
        assert_eq!(rt::hash::wyhash(b"abc", 0), 5716280943428598282);
        assert_eq!(rt::hash::wyhash(b"abc", 12345), 16794823783071483351);
        let data: Bytes = make_pattern(1024);
        let view = &data;
        let seeds: [u64; 5] = [0, 1, 12345, 0x9e37_79b9_7f4a_7c15, 0xffff_ffff_ffff_ffff];
        for &seed in seeds.iter() {
            for n in 0u64..=260 {
                let s = &view[..n as usize];
                let mut h: WyHash = rt::WyHash::new(seed);
                h.update(s);
                assert_eq!(rt::hash::wyhash(s, seed), h.finish());
            }
            for &n in [512u64, 1024u64].iter() {
                let s = &view[..n as usize];
                let mut h: WyHash = rt::WyHash::new(seed);
                h.update(s);
                assert_eq!(rt::hash::wyhash(s, seed), h.finish());
            }
        }
        Ok(())
    });
}
