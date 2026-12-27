//! Translated from `std.tests.crypto_sha1`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/sha1_tests.blood
#[test]
#[cfg(test)]
fn sha1_matches_the_fips_180_4_vectors_including_two_block_padding() {
    rt::testing::check(|| {
        assert_eq!(
            &*rt::enc::hex_str(&rt::crypto::sha1(b"")),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
        assert_eq!(
            &*rt::enc::hex_str(&rt::crypto::sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        // 56 bytes leaves `rem >= 56`: the 0x80 pad and the length word need a second block.
        // 56 bytes leaves `rem >= 56`: the 0x80 pad and the length word need a second block.
        let two: Str = Str::lit("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq");
        assert_eq!(two.len() as u64, 56);
        assert_eq!(
            &*rt::enc::hex_str(&rt::crypto::sha1(two.as_bytes())),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
        Ok(())
    });
}

// std/crypto/sha1_tests.blood
#[test]
#[cfg(test)]
fn sha1_matches_at_every_block_boundary_the_padding_can_land_on() {
    rt::testing::check(|| {
        // Lengths where the 0x80 pad and 8-byte length fit, just miss, or start a new block.
        // Lengths where the 0x80 pad and 8-byte length fit, just miss, or start a new block.
        let cases: Vec<(u64, Str)> = vec![
            (55, Str::lit("c1c8bbdc22796e28c0e15163d20899b65621d65a")),
            (56, Str::lit("c2db330f6083854c99d4b5bfb6e8f29f201be699")),
            (63, Str::lit("03f09f5b158a7a8cdad920bddc29b81c18a551f5")),
            (64, Str::lit("0098ba824b5c16427bd7a1122a5a442a25ec644d")),
            (65, Str::lit("11655326c708d70319be2610e8a57d9a5b959d3b")),
            (119, Str::lit("ee971065aaa017e0632a8ca6c77bb3bf8b1dfc56")),
            (120, Str::lit("f34c1488385346a55709ba056ddd08280dd4c6d6")),
            (128, Str::lit("ad5b3fdbcb526778c2839d2f151ea753995e26a0")),
            (183, Str::lit("021fedbd6b884e3cdd89d7477ffe852155c37456")),
            (184, Str::lit("2a4c545628c4875631e342e101f8af11cf48d252")),
            (191, Str::lit("f0d0429532d8c279879349ef6d15ec39a1f337c7")),
            (192, Str::lit("9b1a580cb91c62712ce65498ebad252a1d83051d")),
            (193, Str::lit("8a3a12a43de5d50c9b65809e21f11912fd66a237")),
            (247, Str::lit("4f29a70ace594ef0853c89c7c7522cdf8c156b92")),
            (248, Str::lit("d1d8b02edb3538460a99c23d618365b0d6d79ce3")),
            (256, Str::lit("9c78512ad150c8b5d8918395ad0e5169397d2b62")),
            (320, Str::lit("c673529ce3a278578ef05d2b80ba3ba364e32190")),
        ];
        for (n, want) in cases.iter() {
            let mut msg: Str = Str::new();
            for _ in 0..*n {
                msg.push_str("a");
            }
            assert_eq!(
                &*rt::enc::hex_str(&rt::crypto::sha1(msg.as_bytes())),
                AsRef::<str>::as_ref(&want)
            );
        }
        Ok(())
    });
}

// std/crypto/sha1_tests.blood
#[test]
#[cfg(test)]
fn sha1_and_sha1_into_match_across_small_copy_rolling_and_quad_split_boundaries() {
    rt::testing::check(|| {
        let mut buf: [u8; 260] = [0u8; 260];
        for i in 0u64..260 {
            buf[i as usize] = ((i * 53 + 11) & 255) as u8;
        }
        let steps: [u64; 14] = [1, 2, 3, 4, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64];
        let lens: [u64; 16] = [0, 1, 3, 4, 7, 8, 15, 16, 17, 55, 56, 63, 64, 127, 128, 260];
        for li in 0u64..16 {
            let n: u64 = lens[li as usize];
            let mut ref_d: [u8; 20] = [0u8; 20];
            rt::crypto::sha1_into(&buf[..n as usize], &mut ref_d);
            assert!(&ref_d[..] == &rt::crypto::sha1(&buf[..n as usize])[..]);
            for si in 0u64..14 {
                let step: u64 = steps[si as usize];
                let mut h: Sha1 = rt::Sha1::new();
                let mut p: u64 = 0;
                while p < n {
                    let end: u64 = if p + step <= n { p + step } else { n };
                    h.update(&buf[p as usize..end as usize]);
                    p = end;
                }
                let mut got: [u8; 20] = [0u8; 20];
                h.finish_into_wipe(&mut got);
                assert!(&got[..] == &ref_d[..]);
            }
        }
        Ok(())
    });
}
