//! Translated from `std.tests.crypto_sha256`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/sha256_tests.blood
#[test]
#[cfg(test)]
fn sha256_blocks_matches_fips_180_4_abc_with_array_coercion_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let blk: [u8; 64] = rt::crypto::sha256_abc_block();
        let st: [u32; 8] = rt::crypto::sha256_abc_zero_alloc(&blk);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], rt::crypto::SHA256_TEST_ABC_WANT[i as usize]);
        }
        Ok(())
    });
}

// std/crypto/sha256_tests.blood
#[test]
#[cfg(test)]
fn sha256_blocks_ignores_0_63_trailing_bytes_and_matches_two_block_fips_vector() {
    rt::testing::check(|| {
        let mut st: [u32; 8] = rt::crypto::SHA256_TEST_IV;
        let short: [u8; 63] = [0xa5; 63];
        rt::crypto::sha256_blocks(&mut st, &short[..0]);
        rt::crypto::sha256_blocks(&mut st, &short[..1]);
        rt::crypto::sha256_blocks(&mut st, &short);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], rt::crypto::SHA256_TEST_IV[i as usize]);
        }
        // 64B padded "abc" + 37 trailing garbage bytes -> identical to 64B padded "abc".
        // 64B padded "abc" + 37 trailing garbage bytes -> identical to 64B padded "abc".
        let abc: [u8; 64] = rt::crypto::sha256_abc_block();
        let mut with_tail: [u8; 101] = [0x5a; 101];
        for i in 0u64..64 {
            with_tail[i as usize] = abc[i as usize];
        }
        rt::crypto::sha256_blocks(&mut st, &with_tail);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], rt::crypto::SHA256_TEST_ABC_WANT[i as usize]);
        }
        // State slices longer than 8 leave words 8.. untouched.
        // State slices longer than 8 leave words 8.. untouched.
        let mut wide: [u32; 10] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19, 0xdeadbeef, 0xcafebabe,
        ];
        rt::crypto::sha256_blocks(&mut wide, &abc);
        for i in 0u64..8 {
            assert_eq!(
                wide[i as usize],
                rt::crypto::SHA256_TEST_ABC_WANT[i as usize]
            );
        }
        assert!(wide[8] == 0xdeadbeef && wide[9] == 0xcafebabe);
        // Multi-block streaming equivalence: 2-block call == two 1-block calls.
        // Multi-block streaming equivalence: 2-block call == two 1-block calls.
        let mut two: [u8; 128] = [0u8; 128];
        for i in 0u64..128 {
            two[i as usize] = ((i * 13 + 7) & 0xff) as u8;
        }
        let mut bulk: [u32; 8] = rt::crypto::SHA256_TEST_IV;
        rt::crypto::sha256_blocks(&mut bulk, &two);
        let mut split: [u32; 8] = rt::crypto::SHA256_TEST_IV;
        rt::crypto::sha256_blocks(&mut split, &two[..64]);
        rt::crypto::sha256_blocks(&mut split, &two[64..128]);
        for i in 0u64..8 {
            assert_eq!(bulk[i as usize], split[i as usize]);
        }
        Ok(())
    });
}

// std/crypto/sha256_tests.blood
#[test]
#[cfg(test)]
fn sha256_reset_restores_fresh_state_after_finish_and_wipe_and_wipe_stays_idempotent() {
    rt::testing::check(|| {
        let msg: [u8; 3] = [0x61, 0x62, 0x63];
        let want: [u8; 32] = rt::crypto::sha256(&msg);
        let mut h: Sha256 = rt::Sha256::new();
        assert!(!h.is_wiped());
        h.update(&msg);
        assert!(h.fill == 3 && h.total == 3 && !h.is_wiped());
        let first: [u8; 32] = h.finish();
        rt::crypto::sha256_assert_wiped(h);
        for i in 0u64..32 {
            assert_eq!(first[i as usize], want[i as usize]);
        }
        h.reset();
        assert!(!h.wiped);
        assert!(h.fill == 0 && h.total == 0);
        h.update(&msg);
        let second: [u8; 32] = h.finish();
        rt::crypto::sha256_assert_wiped(h);
        for i in 0u64..32 {
            assert_eq!(second[i as usize], want[i as usize]);
        }
        let mut w: Sha256 = rt::Sha256::new();
        w.update(&msg);
        w.wipe();
        rt::crypto::sha256_assert_wiped(w);
        w.wipe();
        rt::crypto::sha256_assert_wiped(w);
        w.reset();
        assert!(!w.wiped);
        w.update(&msg);
        let third: [u8; 32] = w.finish();
        rt::crypto::sha256_assert_wiped(w);
        for i in 0u64..32 {
            assert_eq!(third[i as usize], want[i as usize]);
        }
        let mut f: Sha256 = rt::Sha256::new();
        f.update(&msg);
        let mut out: [u8; 32] = [0u8; 32];
        f.finish_into(&mut out);
        assert!(!f.is_wiped());
        for i in 0u64..32 {
            assert_eq!(out[i as usize], want[i as usize]);
        }
        f.finish_into_wipe(&mut out);
        rt::crypto::sha256_assert_wiped(f);
        f.reset();
        assert!(!f.wiped);
        f.finish_into(&mut out);
        assert_eq!(
            &*rt::enc::hex_32(out),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        Ok(())
    });
}

// std/crypto/sha256_tests.blood
#[test]
#[cfg(test)]
fn sha256_and_sha256_into_match_across_small_copy_and_update_split_boundaries() {
    rt::testing::check(|| {
        let mut buf: [u8; 260] = [0u8; 260];
        for i in 0u64..260 {
            buf[i as usize] = ((i * 73 + 19) & 255) as u8;
        }
        let steps: [u64; 14] = [1, 2, 3, 4, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64];
        let lens: [u64; 15] = [0, 1, 3, 4, 7, 8, 15, 16, 17, 55, 56, 63, 64, 128, 260];
        for li in 0u64..15 {
            let n: u64 = lens[li as usize];
            let mut ref_d: [u8; 32] = [0u8; 32];
            rt::crypto::sha256_into(&buf[..n as usize], &mut ref_d);
            assert!(&ref_d[..] == &rt::crypto::sha256(&buf[..n as usize])[..]);
            for si in 0u64..14 {
                let step: u64 = steps[si as usize];
                let mut h: Sha256 = rt::Sha256::new();
                let mut p: u64 = 0;
                while p < n {
                    let end: u64 = if p + step <= n { p + step } else { n };
                    h.update(&buf[p as usize..end as usize]);
                    p = end;
                }
                let mut got: [u8; 32] = [0u8; 32];
                h.finish_into_wipe(&mut got);
                assert!(&got[..] == &ref_d[..]);
            }
        }
        Ok(())
    });
}
