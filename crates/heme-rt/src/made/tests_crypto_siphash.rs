//! Translated from `std.tests.crypto_siphash`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn siphash24_and_siphash13_match_all_64_official_reference_vectors() {
    rt::testing::check(|| {
        assert!((*rt::crypto::SIPHASH_VM_OK));
        let key = rt::SipKey::from_bytes(rt::crypto::SIP_TEST_KEY_BYTES);
        assert_eq!(key.k0, rt::crypto::SIP_TEST_K0);
        assert_eq!(key.k1, rt::crypto::SIP_TEST_K1);
        let full = rt::crypto::sip_ramp(64);
        let all = &full[..];
        for len in 0u64..64 {
            let msg = &all[..len as usize];
            assert_eq!(
                rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, msg),
                rt::crypto::SIP_VECTORS_24[len as usize]
            );
            assert_eq!(
                rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, msg),
                rt::crypto::SIP_VECTORS_13[len as usize]
            );
            assert_eq!(key.hash24(msg), rt::crypto::SIP_VECTORS_24[len as usize]);
            assert_eq!(key.hash13(msg), rt::crypto::SIP_VECTORS_13[len as usize]);
        }
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn siphash_boundary_lengths_mod_256_length_byte_and_high_bit_bytes() {
    rt::testing::check(|| {
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, b""),
            0x726f_db47_dd0e_0e31
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, b""),
            0xabac_0158_050f_c4dc
        );
        let ramp64 = rt::crypto::sip_ramp(64);
        let s = &ramp64[..];
        // Explicit 7/8/9/15/16/64-byte block boundaries
        // Explicit 7/8/9/15/16/64-byte block boundaries
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..7]),
            0xab02_00f5_8b01_d137
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..8]),
            0x93f5_f579_9a93_2462
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..9]),
            0x9e00_82df_0ba9_e4b0
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..15]),
            0xa129_ca61_49be_45e5
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..16]),
            0x3f2a_cc7f_57c2_9bdb
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, s),
            0xacd2_c40b_8502_cad8
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..7]),
            0xd392_7d98_9bb1_1140
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..8]),
            0x3690_9511_8d29_9a8e
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..9]),
            0x25a4_8eb3_6c06_3de4
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..15]),
            0xd320_d86d_2a51_9956
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &s[..16]),
            0xcc4f_dd1a_7d90_8b66
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, s),
            0xf179_97ec_4b4a_6065
        );
        // Lengths >= 256 verify `(len & 0xff) << 56` wrapping in the final block.
        // Lengths >= 256 verify `(len & 0xff) << 56` wrapping in the final block.
        let mut zeros256: Vec<u8> = Vec::with_capacity(256);
        for _i in 0u64..256 {
            zeros256.push(0);
        }
        let ramp257 = rt::crypto::sip_ramp(257);
        let z = &zeros256[..];
        let r = &ramp257[..];
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, z),
            0x6a8a_e954_8794_5342
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, z),
            0x7408_248d_2694_d61c
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &r[..256]),
            0x75b3_e64e_167d_e370
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, &r[..256]),
            0x999d_0526_d2a7_bfd7
        );
        assert_eq!(
            rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, r),
            0x5d8f_fca6_213c_73b8
        );
        assert_eq!(
            rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, r),
            0x8a81_7b8d_55b2_9748
        );
        // Non-zero upper bytes (`0x80..0xff`) and high-bit key words guard against sign extension.
        // Non-zero upper bytes (`0x80..0xff`) and high-bit key words guard against sign extension.
        let hi_key_bytes: [u8; 16] = [
            0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe, 0xef, 0xcd, 0xab, 0x89, 0x67, 0x45,
            0x23, 0x01,
        ];
        let hi_key = rt::SipKey::from_bytes(hi_key_bytes);
        assert_eq!(hi_key.k0, 0xfedc_ba98_7654_3210);
        assert_eq!(hi_key.k1, 0x0123_4567_89ab_cdef);
        let hi7: Vec<u8> = vec![0xff, 0xfe, 0x80, 0x7f, 0xc3, 0xa5, 0x99];
        let mut hi15: Vec<u8> = Vec::with_capacity(15);
        for i in 0u64..15 {
            hi15.push((0x80 + i) as u8);
        }
        let mut hi16: Vec<u8> = Vec::with_capacity(16);
        for i in 0u64..16 {
            hi16.push((0xf0 + i) as u8);
        }
        assert_eq!(hi_key.hash13(&hi7), 0xc985_02ab_765c_d674);
        assert_eq!(hi_key.hash24(&hi7), 0xea0c_9d56_e60c_085d);
        assert_eq!(hi_key.hash13(&hi15), 0x388f_1293_43a9_acf0);
        assert_eq!(hi_key.hash24(&hi15), 0xd911_f1f3_ff29_94fa);
        assert_eq!(hi_key.hash13(&hi16), 0xb5fc_3ea3_c783_92d5);
        assert_eq!(hi_key.hash24(&hi16), 0x2557_a909_6c91_1ef9);
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn siphash_performs_zero_heap_allocations_under_budget_max_heap_allocs_0() {
    rt::testing::check(|| {
        let full = rt::crypto::sip_ramp(64);
        let mut want: u64 = 0xf179_97ec_4b4a_6065 ^ 0xacd2_c40b_8502_cad8;
        for len in 0u64..64 {
            want ^=
                rt::crypto::SIP_VECTORS_13[len as usize] ^ rt::crypto::SIP_VECTORS_24[len as usize];
        }
        let view = &full[..];
        let got: u64 = rt::crypto::sip_hash_all_zero_alloc(rt::crypto::SIP_TEST_KEY_BYTES, view);
        assert_eq!(got, want);
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn sipkey_random_reads_std_sys_random_deterministically_and_from_os_entropy() {
    rt::testing::check(|| {
        let expected_bytes = rt::rand::stream_bytes(0, 16);
        let mut expected_arr: [u8; 16] = [0u8; 16];
        for i in 0u64..16 {
            expected_arr[i as usize] = expected_bytes[i as usize];
        }
        let expected = rt::SipKey::from_bytes(expected_arr);
        {
            let _layer_2 = rt::sys::random::Fixed::provide();

            let fixed = rt::SipKey::random()?;
            assert_eq!(fixed.k0, expected.k0);
            assert_eq!(fixed.k1, expected.k1);
            assert_eq!(fixed.hash13(b"fixed-key"), expected.hash13(b"fixed-key"));
            assert_eq!(fixed.hash24(b"fixed-key"), expected.hash24(b"fixed-key"));
            assert_eq!(
                fixed.hash13_le(0x0706_0504_0302_0100, 6),
                expected.hash13_le(0x0706_0504_0302_0100, 6)
            );
        }
        {
            let _layer_3 = rt::sys::random::Live::provide();

            let a = rt::SipKey::random()?;
            let b = rt::SipKey::random()?;
            assert!((a.k0 != b.k0 || a.k1 != b.k1));
            assert!(a.hash13(b"untrusted-key") != b.hash13(b"untrusted-key"));
            assert!(a.hash24(b"untrusted-key") != b.hash24(b"untrusted-key"));
            Ok(())
        }
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn sipkey_hash13_le_matches_hash13_across_n_0_8_edge_bit_patterns_and_unmasked_upper_bits() {
    rt::testing::check(|| {
        let key = rt::SipKey::from_bytes(rt::crypto::SIP_TEST_KEY_BYTES);
        let hi_key = rt::SipKey::from_bytes([
            0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe, 0xef, 0xcd, 0xab, 0x89, 0x67, 0x45,
            0x23, 0x01,
        ]);
        let patterns: [u64; 10] = [
            0,
            0xffff_ffff_ffff_ffff,
            0x0706_0504_0302_0100,
            0x8000_0000_0000_0000,
            0x8080_8080_8080_8080,
            0xdead_beef_cafe_babe,
            0x7fff_ffff_8000_0001,
            (-1i8) as u64,
            (-1i32) as u64,
            (-128i8) as u64,
        ];
        {
            let buf = &mut rt::filled::<u8>(0, 8)[..];
            for p in 0u64..10 {
                let v: u64 = patterns[p as usize];
                for i in 0u64..8 {
                    buf[i as usize] = (v >> (i << 3)) as u8;
                }
                for n in 0u64..9 {
                    let le = &buf[..n as usize];
                    let got_a: u64 = key.hash13_le(v, n);
                    let got_b: u64 = hi_key.hash13_le(v, n);
                    assert_eq!(got_a, key.hash13(le));
                    assert_eq!(got_b, hi_key.hash13(le));
                    if n < 8 {
                        let dirty: u64 = v ^ (0xffff_ffff_ffff_ffffu64 << (n << 3));
                        assert_eq!(key.hash13_le(dirty, n), got_a);
                        assert_eq!(hi_key.hash13_le(dirty, n), got_b);
                    }
                }
            }
        }
        for n in 0u64..9 {
            assert_eq!(
                key.hash13_le(0x0706_0504_0302_0100, n),
                rt::crypto::SIP_VECTORS_13[n as usize]
            );
        }
        let digest: u64 = rt::crypto::sip_hash13_le_zero_alloc(key, 0x0706_0504_0302_0100);
        let mut want: u64 = 0;
        for n in 0u64..9 {
            want ^= rt::crypto::SIP_VECTORS_13[n as usize];
        }
        assert_eq!(digest, want);
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn siphash_overlapping_ge8_tail_matches_reference_vectors_across_len_65_72() {
    rt::testing::check(|| {
        let want13: [u64; 8] = [
            0x5e1e_6109_660f_720e,
            0xab82_99b7_8270_35ba,
            0xd01b_2444_501e_ca6a,
            0xed59_6abb_6fcd_2463,
            0x3423_fdbd_5b0f_a936,
            0x050e_3a50_6f94_abad,
            0x0d34_b6c2_9a55_9f07,
            0xbfb3_f9a3_8a57_8971,
        ];
        let want24: [u64; 8] = [
            0x36b6_bedb_91a2_5924,
            0xbe9a_ccae_8d30_b375,
            0x8825_fb68_5ac9_f3fc,
            0x1c7e_7228_d76f_34b4,
            0xc709_0e83_69cb_46b8,
            0x7151_97a9_e2cd_375c,
            0x0311_0fbb_169c_3c06,
            0x48e5_ba63_510d_c82e,
        ];
        let ramp72 = rt::crypto::sip_ramp(72);
        let all = &ramp72[..];
        for k in 0u64..8 {
            let msg = &all[..(65 + k) as usize];
            assert_eq!(
                rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, msg),
                want13[k as usize]
            );
            assert_eq!(
                rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, msg),
                want24[k as usize]
            );
        }
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn sipkey_random_rejects_short_oversized_entropy_with_eio_and_handles_large_boundary_lengths() {
    rt::testing::check(|| {
        let short_err: i32 = {
            let _layer_2 = rt::SipShortRandom::provide();

            match 'try_1: {
                let _ = match rt::SipKey::random() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            }
        };
        assert_eq!(short_err, libc::EIO);
        let long_err: i32 = {
            let _layer_4 = rt::SipLongRandom::provide();

            match 'try_3: {
                let _ = match rt::SipKey::random() {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            }
        };
        assert_eq!(long_err, libc::EIO);
        let k = rt::SipKey::from_bytes(rt::crypto::SIP_TEST_KEY_BYTES);
        let buf = rt::crypto::sip_ramp(65536);
        let lens: [u64; 10] = [0, 1, 63, 64, 65, 127, 128, 129, 1024, 65536];
        let all = &buf[..];
        for &n in lens.iter() {
            let h13 = k.hash13(&all[..n as usize]);
            let h24 = rt::crypto::siphash24(
                rt::crypto::SIP_TEST_K0,
                rt::crypto::SIP_TEST_K1,
                &all[..n as usize],
            );
            assert_eq!(
                h13,
                rt::crypto::siphash13(
                    rt::crypto::SIP_TEST_K0,
                    rt::crypto::SIP_TEST_K1,
                    &all[..n as usize]
                )
            );
            assert!(h13 != h24);
        }
        Ok(())
    });
}

// std/crypto/siphash_tests.blood
#[test]
#[cfg(test)]
fn sipkey_hash13_le_matches_sipkey_hash13_for_all_n_in_0_8() {
    rt::testing::check(|| {
        let kb: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let mut k: SipKey = rt::SipKey::from_bytes(kb);
        let buf: [u8; 8] = [0xa1, 0xb2, 0xc3, 0xd4, 0xe5, 0xf6, 0x17, 0x28];
        let v: u64 = load_u64_le(&buf, 0);
        for n in 0u64..9 {
            assert_eq!(k.hash13_le(v, n), k.hash13(&buf[..n as usize]));
        }
        rt::crypto::sipkey_volatile_zero(&mut k);
        Ok(())
    });
}
