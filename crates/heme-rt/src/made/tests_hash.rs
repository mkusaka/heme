//! Translated from `std.tests.hash`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn blake3_2mb_subtree_flush_boundaries_match_streaming_1kb_chunks() {
    rt::testing::check(|| {
        let sizes: [u64; 5] = [2097151, 2097152, 2097153, 2105344, 4194304];
        let big: Bytes = rt::hash_tests::make_pattern(4194304);
        let all = &big[..];
        for s_idx in 0u64..5 {
            let n: u64 = sizes[s_idx as usize];
            let v = &all[..n as usize];
            let oneshot: [u8; 32] = rt::hash::blake3(v);
            let mut hs: Blake3 = rt::Blake3::new();
            let mut at: u64 = 0;
            loop {
                if at >= n {
                    break;
                }
                let step: u64 = if n - at < 1024 { n - at } else { 1024 };
                hs.update(&v[at as usize..(at + step) as usize]);
                at = at + step;
                continue;
            }
            assert!(rt::hash_tests::eq32(oneshot, hs.finish()));
            let mut hbulk: Blake3 = rt::Blake3::new();
            hbulk.update(v);
            assert!(rt::hash_tests::eq32(oneshot, hbulk.finish()));
        }
        Ok(())
    });
}

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn xxh64_and_xxh64_match_official_cyan4973_xxhash_sanity_vectors_and_streaming_splits() {
    rt::testing::check(|| {
        assert_eq!(rt::hash_tests::xxh64_zero_alloc(b"", 0), 0xef46db3751d8e999);
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(b"a", 0),
            0xd24ec4f1a98c6e5b
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(b"abc", 0),
            0x44bc2cf5ad770999
        );
        let prime32: u64 = 2654435761;
        let sanity_b: Bytes = rt::hash_tests::make_xxh_sanity_buffer(4097);
        let s = &sanity_b[..];
        // Official XSUM_XXH64_testdata vectors (unseeded and PRIME32-seeded).
        // Official XSUM_XXH64_testdata vectors (unseeded and PRIME32-seeded).
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..0], 0),
            0xef46db3751d8e999
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..0], prime32),
            0xac75fda2929b17ef
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..1], 0),
            0xe934a84adb052768
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..1], prime32),
            0x5014607643a9b4c3
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..4], 0),
            0x9136a0dca57457ee
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..14], 0),
            0x8282dcc4994e35c8
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..14], prime32),
            0xc3bd6bf63deb6df0
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..222], 0),
            0xb641ae8cb691c174
        );
        assert_eq!(
            rt::hash_tests::xxh64_zero_alloc(&s[..222], prime32),
            0x20cb8ab7ae10c14a
        );
        // Streaming Xxh64 matches one-shot xxh64 across stripe and 256-byte unroll boundaries.
        // Streaming Xxh64 matches one-shot xxh64 across stripe and 256-byte unroll boundaries.
        let lens: [u64; 11] = [0, 1, 4, 8, 14, 31, 32, 33, 255, 256, 4097];
        let steps: [u64; 8] = [1, 7, 31, 32, 33, 255, 256, 257];
        let seeds: [u64; 3] = [0, prime32, 0x9e3779b97f4a7c15];
        for si in 0u64..3 {
            let seed: u64 = seeds[si as usize];
            for li in 0u64..11 {
                let slice = &s[..lens[li as usize] as usize];
                let want: u64 = rt::hash_tests::xxh64_zero_alloc(slice, seed);
                for ki in 0u64..8 {
                    assert_eq!(
                        rt::hash_tests::xxh64_stream_zero_alloc(slice, seed, steps[ki as usize]),
                        want
                    );
                }
            }
        }
        // Xxh64.finish leaves the running hasher reusable for subsequent updates.
        // Xxh64.finish leaves the running hasher reusable for subsequent updates.
        let mut h: Xxh64 = rt::Xxh64::new(prime32);
        h.update(&s[..14]);
        assert_eq!(h.finish(), 0xc3bd6bf63deb6df0);
        h.update(&s[14..222]);
        assert_eq!(h.finish(), 0x20cb8ab7ae10c14a);
        Ok(())
    });
}

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn crc32_of_4_mib_equals_zlib_s_answer_one_shot_and_in_three_parts() {
    rt::testing::check(|| {
        let n: u64 = 4 * 1024 * 1024;
        let mut buf: Bytes = Bytes::with_capacity(n as usize);
        for i in 0..n {
            rt::push_byte(&mut buf, (i % 251) as u8);
        }
        let v = &buf[..];
        // `zlib.crc32` of the same 4 MiB pattern: the outside oracle for the sixty-four byte block.
        // `zlib.crc32` of the same 4 MiB pattern: the outside oracle for the sixty-four byte block.
        assert_eq!(rt::hash::crc32(v), 0xa130_4fd3);
        let a: u64 = 1_000_003;
        let b: u64 = 2_500_007;
        let head: u32 = rt::hash::crc32(&v[..a as usize]);
        let mid: u32 = rt::hash::crc32_from(head, &v[a as usize..b as usize]);
        assert_eq!(
            rt::hash::crc32_from(mid, &v[b as usize..n as usize]),
            0xa130_4fd3
        );
        Ok(())
    });
}

// std/hash_tests.blood
#[test]
#[cfg(test)]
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
        // High-bit bytes must zero-extend, never sign-extend.
        let b80: [u8; 1] = [0x80];
        let bff: [u8; 1] = [0xff];
        let hi4: [u8; 4] = [0x80, 0x81, 0xfe, 0xff];
        assert_eq!(rt::hash::fnv1a32(&b80[..1]), 0x850b_939f);
        assert_eq!(rt::hash::fnv1a32(&bff[..1]), 0x7a0b_824e);
        assert_eq!(rt::hash::fnv1a32(&hi4[..4]), 0xe78b_e909);
        let mut all_hi: [u8; 128] = [0u8; 128];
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

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn wyhash_matches_wyhash_bit_for_bit_across_lengths_0_260_512_1024_and_multiple_seeds() {
    rt::testing::check(|| {
        assert_eq!(rt::hash::wyhash(b"", 0), 9453038937549525072);
        assert_eq!(rt::hash::wyhash(b"abc", 0), 5716280943428598282);
        assert_eq!(rt::hash::wyhash(b"abc", 12345), 16794823783071483351);
        let data: Bytes = rt::hash_tests::make_pattern(1024);
        let view = &data[..];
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

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn blake3_chunk_cv_parent_cv_and_parent_root_match_blake3_across_boundaries() {
    rt::testing::check(|| {
        assert_eq!(rt::hash::BLAKE3_CHUNK_LEN, 1024);
        let buf: Bytes = rt::hash_tests::make_pattern(102400);
        let view = &buf[..];
        let lens: Vec<u64> = vec![
            0, 1, 63, 64, 65, 1023, 1024, 1025, 2047, 2048, 2049, 4095, 4096, 4097, 8191, 8192,
            8193, 16383, 16384, 16385, 32768, 65536, 102400,
        ];
        for &n in lens.iter() {
            let s = &view[..n as usize];
            assert!(rt::hash_tests::eq32(
                rt::hash_tests::manual_tree_hash(s),
                rt::hash::blake3(s)
            ));
        }
        // Single-chunk non-root CV omits ROOT, so it must differ from one-shot blake3.
        // Single-chunk non-root CV omits ROOT, so it must differ from one-shot blake3.
        for &n in [0u64, 1u64, 63u64, 64u64, 65u64, 1023u64, 1024u64].iter() {
            let s = &view[..n as usize];
            assert!(!rt::hash_tests::eq32(
                rt::hash_tests::cv_to_bytes(rt::hash::blake3_chunk_cv(s, 0)),
                rt::hash::blake3(s)
            ));
        }
        // Distinct 64-bit chunk counters (including across the u32 high-word boundary) produce distinct CVs.
        // Distinct 64-bit chunk counters (including across the u32 high-word boundary) produce distinct CVs.
        let empty_0: [u32; 8] = rt::hash::blake3_chunk_cv(&view[..0], 0);
        let empty_1: [u32; 8] = rt::hash::blake3_chunk_cv(&view[..0], 1);
        let empty_hi: [u32; 8] = rt::hash::blake3_chunk_cv(&view[..0], 0x1_0000_0000);
        assert!(rt::hash_tests::eq_cv(
            empty_0,
            rt::hash::blake3_chunk_cv(b"", 0)
        ));
        assert!(!rt::hash_tests::eq_cv(empty_0, empty_1));
        assert!(!rt::hash_tests::eq_cv(empty_0, empty_hi));
        Ok(())
    });
}

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn blake3_subtree_cv_handles_4_mib_exact_and_8_mib_multi_span_subtrees() {
    rt::testing::check(|| {
        let four_m: u64 = 4096 * rt::hash::BLAKE3_CHUNK_LEN;
        let eight_m: u64 = 2 * four_m;
        let buf: Bytes = rt::hash_tests::make_pattern(eight_m + 37);
        let view = &buf[..];
        let left: [u32; 8] = rt::hash::blake3_subtree_cv(&view[..four_m as usize], 0);
        let right: [u32; 8] =
            rt::hash::blake3_subtree_cv(&view[four_m as usize..eight_m as usize], 4096);
        assert!(rt::hash_tests::eq32(
            rt::hash::blake3_parent_root(left, right),
            rt::hash::blake3(&view[..eight_m as usize])
        ));
        let all8: [u32; 8] = rt::hash::blake3_subtree_cv(&view[..eight_m as usize], 0);
        assert!(rt::hash_tests::eq_cv(
            all8,
            rt::hash::blake3_parent_cv(left, right)
        ));
        let tail_cv: [u32; 8] =
            rt::hash::blake3_chunk_cv(&view[eight_m as usize..(eight_m + 37) as usize], 8192);
        assert!(rt::hash_tests::eq32(
            rt::hash::blake3_parent_root(all8, tail_cv),
            rt::hash::blake3(view)
        ));
        Ok(())
    });
}

// std/hash_tests.blood
#[test]
#[cfg(test)]
fn xxh64_short_long_split_and_streaming_interleaved_state_copy_boundaries() {
    rt::testing::check(|| {
        let raw: Bytes = rt::hash_tests::make_pattern(4113);
        let v = &raw[..];
        let seeds: [u64; 4] = [0, 1, 0x1234_5678_9abc_def0, 0xffff_ffff_ffff_ffff];
        let steps: [u64; 10] = [1, 2, 3, 4, 7, 8, 15, 16, 17, 33];
        for si in 0u64..4 {
            let seed: u64 = seeds[si as usize];
            for n in 0u64..=96 {
                let sl = &v[(n % 7) as usize..((n % 7) + n) as usize];
                let want: u64 = rt::hash::xxh64(sl, seed);
                let mut h1 = rt::Xxh64::new(seed);
                let mut i: u64 = 0;
                while i < n {
                    h1.update(&sl[i as usize..(i + 1) as usize]);
                    i += 1;
                }
                assert_eq!(h1.finish(), want);
                if n % 9 == 0 || n == 31 || n == 32 || n == 64 {
                    for ti in 0u64..10 {
                        let step: u64 = steps[ti as usize];
                        let mut hs = rt::Xxh64::new(seed);
                        let mut at: u64 = 0;
                        while at < n {
                            let take: u64 = if n - at < step { n - at } else { step };
                            hs.update(&sl[at as usize..(at + take) as usize]);
                            at += take;
                        }
                        assert_eq!(hs.finish(), want);
                    }
                }
            }
            let big = &v[5..4101];
            let mut hb = rt::Xxh64::new(seed);
            let mut at: u64 = 0;
            while at < big.len() as u64 {
                let take: u64 = if big.len() as u64 - at < 257 {
                    big.len() as u64 - at
                } else {
                    257
                };
                hb.update(&big[at as usize..(at + take) as usize]);
                at += take;
            }
            assert_eq!(hb.finish(), rt::hash::xxh64(big, seed));
        }
        Ok(())
    });
}
