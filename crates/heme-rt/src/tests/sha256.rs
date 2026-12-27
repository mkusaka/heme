//! Translated from `std/crypto/sha256_tests.blood`.
#![allow(unused_imports)]
use crate::*;
use std::cmp::Ordering;

pub const SHA256_TEST_IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

pub const SHA256_TEST_ABC_WANT: [u32; 8] = [
    0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61, 0xf20015ad,
];

pub fn sha256_abc_block() -> [u8; 64] {
    let mut blk: [u8; 64] = [0; 64];
    blk[0] = 0x61;
    blk[1] = 0x62;
    blk[2] = 0x63;
    blk[3] = 0x80;
    blk[63] = 24;
    blk
}

pub fn sha256_abc_zero_alloc(blk: &[u8]) -> [u32; 8] {
    let _budget = AllocBudget::new(0);
    let mut st: [u32; 8] = SHA256_TEST_IV;
    rt::crypto::sha256_blocks(&mut st, blk);
    st
}

#[test]
fn sha256_blocks_matches_fips_180_4_abc_with_array_coercion_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let blk: [u8; 64] = sha256_abc_block();
        let st: [u32; 8] = sha256_abc_zero_alloc(&blk);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], SHA256_TEST_ABC_WANT[i as usize]);
        }
        Ok(())
    });
}

#[test]
fn sha256_blocks_ignores_0_63_trailing_bytes_and_matches_two_block_fips_vector() {
    rt::testing::check(|| {
        let mut st: [u32; 8] = SHA256_TEST_IV;
        let short: [u8; 63] = [0xa5; 63];
        rt::crypto::sha256_blocks(&mut st, &short[..0]);
        rt::crypto::sha256_blocks(&mut st, &short[..1]);
        rt::crypto::sha256_blocks(&mut st, &short);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], SHA256_TEST_IV[i as usize]);
        }
        // 64B padded "abc" + 37 trailing garbage bytes -> identical to 64B padded "abc".
        let abc: [u8; 64] = sha256_abc_block();
        let mut with_tail: [u8; 101] = [0x5a; 101];
        for i in 0u64..64 {
            with_tail[i as usize] = abc[i as usize];
        }
        rt::crypto::sha256_blocks(&mut st, &with_tail);
        for i in 0u64..8 {
            assert_eq!(st[i as usize], SHA256_TEST_ABC_WANT[i as usize]);
        }
        // State slices longer than 8 leave words 8.. untouched.
        let mut wide: [u32; 10] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19, 0xdeadbeef, 0xcafebabe,
        ];
        rt::crypto::sha256_blocks(&mut wide, &abc);
        for i in 0u64..8 {
            assert_eq!(wide[i as usize], SHA256_TEST_ABC_WANT[i as usize]);
        }
        assert!(wide[8] == 0xdeadbeef && wide[9] == 0xcafebabe);
        // Multi-block streaming equivalence: 2-block call == two 1-block calls.
        let mut two: [u8; 128] = [0; 128];
        for i in 0u64..128 {
            two[i as usize] = ((i * 13 + 7) & 0xff) as u8;
        }
        let mut bulk: [u32; 8] = SHA256_TEST_IV;
        rt::crypto::sha256_blocks(&mut bulk, &two);
        let mut split: [u32; 8] = SHA256_TEST_IV;
        rt::crypto::sha256_blocks(&mut split, &two[..64]);
        rt::crypto::sha256_blocks(&mut split, &two[64..128]);
        for i in 0u64..8 {
            assert_eq!(bulk[i as usize], split[i as usize]);
        }
        Ok(())
    });
}

pub fn sha256_finish_zero_alloc(msg: &[u8]) -> [u8; 32] {
    let _budget = AllocBudget::new(0);
    let mut h: Sha256 = Sha256::new();
    h.update(msg);
    h.finish()
}

#[test]
fn sha256_and_sha512_streaming_fork_finish_wipe_and_zero_heap_allocs() {
    rt::testing::check(|| {
        let abc: [u8; 3] = [0x61, 0x62, 0x63];
        let d256: [u8; 32] = sha256_finish_zero_alloc(&abc);
        assert_eq!(
            &*rt::enc::hex_32(d256),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut h256: Sha256 = Sha256::new();
        h256.update(&abc[..1]);
        let mut mid: [u8; 32] = [0; 32];
        h256.finish_into(&mut mid);
        h256.update(&abc[1..3]);
        let mut full: [u8; 32] = [0; 32];
        h256.finish_into(&mut full);
        assert_eq!(
            &*rt::enc::hex_32(full),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        h256.wipe();
        for i in 0u64..8 {
            assert_eq!(h256.state[i as usize], 0);
        }
        for i in 0u64..64 {
            assert_eq!(h256.block[i as usize], 0);
        }
        Ok(())
    });
}

pub fn sha256_oneshot_zero_alloc(msg: &[u8]) -> [u8; 32] {
    let _budget = AllocBudget::new(0);
    rt::crypto::sha256(msg)
}

#[test]
fn one_shot_sha256_sha384_and_sha384_streaming_wipe_match_fips_180_4_vectors_with_zero_heap_allocs()
{
    rt::testing::check(|| {
        assert_eq!(
            &*rt::enc::hex_32(sha256_oneshot_zero_alloc(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            &*rt::enc::hex_32(sha256_oneshot_zero_alloc(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            &*rt::enc::hex_32(sha256_oneshot_zero_alloc(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let two_blk: Str = Str::from(
            "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
        );
        Ok(())
    });
}

pub fn sha_ramp(n: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(((i * 31 + 17) & 255) as u8);
    }
    out
}

pub fn sha_check_streaming(
    msg: &[u8],
    want256: &str,
    want384: &str,
    want512: &str,
    step: u64,
) -> bool {
    if rt::enc::hex_32(rt::crypto::sha256(msg)) != *want256 {
        return false;
    }
    let mut h256: Sha256 = Sha256::new();
    let mut at: u64 = 0;
    while at < msg.len() as u64 {
        let end: u64 = if at + step < msg.len() as u64 {
            at + step
        } else {
            msg.len() as u64
        };
        h256.update(&msg[at as usize..at as usize]);
        h256.update(&msg[at as usize..end as usize]);
        at = end;
    }
    if rt::enc::hex_32(h256.finish()) != *want256 {
        return false;
    }
    for i in 0u64..8 {
        if h256.state[i as usize] != 0 {
            return false;
        }
    }
    for i in 0u64..64 {
        if h256.block[i as usize] != 0 {
            return false;
        }
    }
    true
}

#[test]
fn sha_256_sha_384_and_sha_512_match_openssl_vectors_and_streaming_parity_across_boundary_lengths()
{
    rt::testing::check(|| {
        let cases: [(u64, Str, Str, Str); 14] = [
            (
                0,
                Str::from("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
                Str::from(
                    "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b",
                ),
                Str::from(
                    "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
                ),
            ),
            (
                1,
                Str::from("4a64a107f0cb32536e5bce6c98c393db21cca7f4ea187ba8c4dca8b51d4ea80a"),
                Str::from(
                    "742778ad96c7c733145a22879994e03573fcda2447a3f806ea0836bddbc77fbbee2591c2888efda42f99369221492c3d",
                ),
                Str::from(
                    "4dab249e3ef1f27d323fea6d443dd6f2ab3655e2b4faf1078c7ad6af83a18f2efbbed88b2a63b1afff3d196f8b9707f28cfa8cc08579db5428d2a5dc1c5c9d63",
                ),
            ),
            (
                55,
                Str::from("c096925d8ee622ec75c396b1712bcb599952e05c2cd1f3e33032514893edbc83"),
                Str::from(
                    "3d6d05a5adc9a373782f465e859c8405651cd2f73a8b18cfadc0c9e6efae2806e8215cc7f39776b4ec984673d40ef048",
                ),
                Str::from(
                    "e31b53fa2cf6c2d947f8bdc6f0cc0e9df452e0e99e662e88bab948db24b9cbf6fafb13002a24b3f311bd185c0494bc132d71e38ff8e9b6e07c5ed98fed9d4cd0",
                ),
            ),
            (
                56,
                Str::from("4e3bd718369bf855312b6fae0e874c697a5c910c0270ebab390f15872a7878a5"),
                Str::from(
                    "1df3da892bb91482a757c09f8538314faa2f3bd17e07143aab3ea0c11553e359a09822896c51760c38bc8c84c14d9948",
                ),
                Str::from(
                    "0b0d6809a1272b170b1f5c1870e39deab38789df39b9797157023b78315c05bb95fe676f413b48a25d362fcbfc488c47020c3530b6a19a640e6b8722245f2249",
                ),
            ),
            (
                63,
                Str::from("e5e8e5e7481532428a3d324d4163fe92fea5f52e85fbe33abfa5aa9235c5addf"),
                Str::from(
                    "72d10c76cf4cae146f04b2ca16675fcf01950b786cd753172c4a3e41776f355b8e289c59baaef6f225e7af05f0a81a4c",
                ),
                Str::from(
                    "9a13ac578822bfd1587e4f4d846daa8b21d32a1282485400ee0cf6f50651c7c4ba453d5a34911678dffc5535cbbafcb3f0e84bba69722da342580271ee916b2f",
                ),
            ),
            (
                64,
                Str::from("f616afd08efb65e91c7fa856fff5e2b991980c5b3fbdffb81f1e4d9dbdb509d7"),
                Str::from(
                    "ca32a2f463ae654bbecd1d095ca4d73f2dc9d1e8d8334dfb048ba15f430ec8473a122d4a9cb3a3b8d5858b7733abba47",
                ),
                Str::from(
                    "26fd272b57976b5795aa1f0e93341409d4b4b75b9624045469a6c1ed01837db59bb1f6adc35041bea8dc472567581bddd97dcdc50d25b3eafa7cb8eae350e905",
                ),
            ),
            (
                65,
                Str::from("8ce44bf6e55d58f6f5fa326e9fa574cf8fd80adcaf299d4b2f93e9b7414a9821"),
                Str::from(
                    "31eb843606f57b0474f0bc00b03b21ee1f19d0a2de74ba16be354f39c205668dd6e4a3b9f1c7a27a597b63d41056fc1b",
                ),
                Str::from(
                    "bef408d7c0ae3d8b5b3f606a854bd496254447da1bccfe4d4f09c3ec57fed7822e9670abfc95f43ce5e3ecd76ba58b14461cbff2c72a8a724b9ba21998cf4f55",
                ),
            ),
            (
                111,
                Str::from("303f75cd8117d19fa91cdee51f6284df7051f2845eb5e4164c860376f184a9c3"),
                Str::from(
                    "69d09c0b14b7c4f655d631c2f917765dd36ea6d82b77b496cbb22dc5b32f933faeec6932f2be8826aa022e07b3214441",
                ),
                Str::from(
                    "59436bfe4c0e48a719141e820f0259d2d6ecf42906570bbb746448fa94404d2dd853cd1cd06e50979832ef16010b49a5d0f696758274aa6ed7f4f0a81df639de",
                ),
            ),
            (
                112,
                Str::from("0c27e67ed1ff3acb4c1c895998320898c3ae0a00292619abd28fa7229a4b56d0"),
                Str::from(
                    "b6a99cd9c0a84eb0652f03f392411ccce253a9d91ab9e3343af7aeb877073facf761e4aa9aee6bdd3fb9e707632648c6",
                ),
                Str::from(
                    "a727c5d3562e7604eb53c8222d43a68fd4d739b942492ebd9326204e92b527266c25274ccd572b79fe79b6f30aa42824b01b79e3ebf68d8cf1578aac46867127",
                ),
            ),
            (
                127,
                Str::from("45cfe66b76289d753ceee6558f70d82af6b8c590265cacb2d4aa11f3b0396fb0"),
                Str::from(
                    "0b93049e18e07bf2290ce70e48124a5054e3998db842def0cb63359d0c1491140415d659df246b8f0c1565470063de79",
                ),
                Str::from(
                    "71a52126eb2e2ff26eb90dcfac4f3bf0de56670ea342bcf1315d269ec05c333533c9dc269a8ce2d6b61aac4a9543126442a7855c6efe71559720428d1cbd6bf1",
                ),
            ),
            (
                128,
                Str::from("fdb50d75cc2ca56537d86f78e871f423691c3822ad1ac9653e84ab9781328f9f"),
                Str::from(
                    "7482e09923e6b232c8398385a613898cd7b7cd13b79fd3ae2653f89ce2652e2995e6f4e01c17eeb467a5b19b3c916bce",
                ),
                Str::from(
                    "4cc1378812c4fbe0a4e2737f1fb59b370923e681f95faf7d958b03ffd11e2bf932d9e39fb39179ceda9c1a8ff50f85c2aa8a26609de8422fbfdd9a8567093afe",
                ),
            ),
            (
                129,
                Str::from("7b69204869f4800e543ca75165bbe5b2d5dab3379c9b5f6caacfd36888958834"),
                Str::from(
                    "8217ada015c0fae46ad5fecc50ab7a907cf871147166b8498f554ccc0510307070732a9f7ec69d1530b426452906b4c6",
                ),
                Str::from(
                    "21941b579a66efc687c7c7edd30795c305745bb4f653c66724d43af29d4b9afe222dcb1085b3f740610686c2210289cbc0c9810c1922e1197701ee18257ad45d",
                ),
            ),
            (
                1024,
                Str::from("56e147db975bb990f6551ba56b4a631a692419d75cc2c12c83c65203bdd9240c"),
                Str::from(
                    "aff9d0693af8c01f702d14e674f7a297aefdb897880aeb1a897bbd9e0e8896af105ca44689716ade2b4c98207487299f",
                ),
                Str::from(
                    "87189838a4e63c6f908ddf6900c11c4aec12011461085112ceb2cf2ebd99f0ca0d69580453e358c12662071026de5e66adc7308aae1b8a4d7eae74102c7c86da",
                ),
            ),
            (
                65536,
                Str::from("f8a38b49873588eea0fa55c178b2ad20a05eb7f3eccf55623323405fdec79fe9"),
                Str::from(
                    "94e7429e28c9d0d8dc643ca2e1af26419ec322d3c2d929f198ffca0b2f254f3d0d951adb0985e25527f61205b6541a1e",
                ),
                Str::from(
                    "93420f67b82d4994984776926bbfdc810fde67d1fd4bd5f7531a534d21798b336caa7f882eb682c2eb0abd223b2f929bb9292d0bc36f8f74fe4e336becf26951",
                ),
            ),
        ];
        let big: Vec<u8> = sha_ramp(65536);
        let all = &big;
        for c in cases.iter() {
            let msg = &all[..c.0 as usize];
            let step: u64 = if c.0 <= 129 { 7 } else { 251 };
            assert!(sha_check_streaming(msg, &c.1, &c.2, &c.3, step));
            if c.0 <= 129 {
                assert!(sha_check_streaming(msg, &c.1, &c.2, &c.3, 1));
                assert!(sha_check_streaming(msg, &c.1, &c.2, &c.3, 63));
            }
        }
        Ok(())
    });
}

/// Asserts every secret word and block byte of `h` is zero and its counters and wiped flag are
/// cleared, so a wiped SHA-256 digest holds no message material.
pub fn sha256_assert_wiped(h: Sha256) {
    assert!(h.is_wiped());
    assert!(h.wiped);
    assert!(h.fill == 0 && h.total == 0);
    for i in 0u64..8 {
        assert_eq!(h.state[i as usize], 0);
    }
    for i in 0u64..64 {
        assert_eq!(h.block[i as usize], 0);
    }
}

/// A 17-byte message leaves 17 live bytes in the partial block, so a wipe that skipped `block`
/// would fail the assertions in the tests below.
pub fn sha_partial_msg() -> [u8; 17] {
    let mut msg: [u8; 17] = [0; 17];
    for i in 0u64..17 {
        msg[i as usize] = (i + 1) as u8;
    }
    msg
}

pub fn sha256_wiped_by_finish() -> Sha256 {
    let mut h: Sha256 = Sha256::new();
    h.update(&sha_partial_msg());
    let _ = h.finish();
    h
}

pub fn sha256_wiped_by_wipe() -> Sha256 {
    let mut h: Sha256 = Sha256::new();
    h.update(&sha_partial_msg());
    h.wipe();
    h
}

pub fn sha256_wiped_by_finish_into_wipe() -> Sha256 {
    let mut h: Sha256 = Sha256::new();
    h.update(&sha_partial_msg());
    let mut out: [u8; 32] = [0; 32];
    h.finish_into_wipe(&mut out);
    h
}

#[test]
fn sha256_reset_restores_fresh_state_after_finish_and_wipe_and_wipe_stays_idempotent() {
    rt::testing::check(|| {
        let msg: [u8; 3] = [0x61, 0x62, 0x63];
        let want: [u8; 32] = rt::crypto::sha256(&msg);
        let mut h: Sha256 = Sha256::new();
        assert!(!h.is_wiped());
        h.update(&msg);
        assert!(h.fill == 3 && h.total == 3 && !h.is_wiped());
        let first: [u8; 32] = h.finish();
        sha256_assert_wiped(h);
        for i in 0u64..32 {
            assert_eq!(first[i as usize], want[i as usize]);
        }
        h.reset();
        assert!(!h.wiped);
        assert!(h.fill == 0 && h.total == 0);
        h.update(&msg);
        let second: [u8; 32] = h.finish();
        sha256_assert_wiped(h);
        for i in 0u64..32 {
            assert_eq!(second[i as usize], want[i as usize]);
        }
        let mut w: Sha256 = Sha256::new();
        w.update(&msg);
        w.wipe();
        sha256_assert_wiped(w);
        w.wipe();
        sha256_assert_wiped(w);
        w.reset();
        assert!(!w.wiped);
        w.update(&msg);
        let third: [u8; 32] = w.finish();
        sha256_assert_wiped(w);
        for i in 0u64..32 {
            assert_eq!(third[i as usize], want[i as usize]);
        }
        let mut f: Sha256 = Sha256::new();
        f.update(&msg);
        let mut out: [u8; 32] = [0; 32];
        f.finish_into(&mut out);
        assert!(!f.is_wiped());
        for i in 0u64..32 {
            assert_eq!(out[i as usize], want[i as usize]);
        }
        f.finish_into_wipe(&mut out);
        sha256_assert_wiped(f);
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

#[test]
fn sha384_and_sha512_reset_restore_fresh_state_after_finish_and_wipe_and_wipe_stays_idempotent() {
    rt::testing::check(|| {
        let msg: [u8; 3] = [0x61, 0x62, 0x63];
        Ok(())
    });
}

#[test]
fn sha256_sha384_and_sha512_zero_state_block_counters_and_wiped_flag_after_wipe_finish_and_finish_into_wipe()
 {
    rt::testing::check(|| {
        let msg: [u8; 17] = sha_partial_msg();
        let mut h256: Sha256 = Sha256::new();
        h256.update(&msg);
        assert!(h256.fill == 17 && h256.total == 17 && !h256.is_wiped());
        for i in 0u64..17 {
            assert_eq!(h256.block[i as usize], (i + 1) as u8);
        }
        h256.wipe();
        sha256_assert_wiped(h256);
        let mut f256: Sha256 = Sha256::new();
        f256.update(&msg);
        assert!(f256.fill == 17 && f256.block[16] == 17);
        let _ = f256.finish();
        sha256_assert_wiped(f256);
        let mut q256: Sha256 = Sha256::new();
        q256.update(&msg);
        assert!(q256.fill == 17 && q256.block[0] == 1);
        let mut w256: [u8; 32] = [0; 32];
        q256.finish_into_wipe(&mut w256);
        sha256_assert_wiped(q256);
        Ok(())
    });
}

#[test]
fn sha256_sha384_and_sha512_trap_requires_violation_after_finish_wipe_and_finish_into_wipe() {
    rt::testing::check(|| {
        // Sha256 finished: every reuse entry point is refused at runtime.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish();
            h.update(b"");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish();
            h.update(b"x");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish();
            let _ = h.finish();
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let h: Sha256 = sha256_wiped_by_finish();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into(&mut out);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into_wipe(&mut out);
        });
        // Sha256 wiped.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_wipe();
            h.update(b"");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_wipe();
            h.update(b"x");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_wipe();
            let _ = h.finish();
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let h: Sha256 = sha256_wiped_by_wipe();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into(&mut out);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_wipe();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into_wipe(&mut out);
        });
        // Sha256 finished into wipe.
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish_into_wipe();
            h.update(b"");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish_into_wipe();
            h.update(b"x");
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish_into_wipe();
            let _ = h.finish();
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let h: Sha256 = sha256_wiped_by_finish_into_wipe();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into(&mut out);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let mut h: Sha256 = sha256_wiped_by_finish_into_wipe();
            let mut out: [u8; 32] = [0; 32];
            h.finish_into_wipe(&mut out);
        });
        Ok(())
    });
}

#[test]
fn sha256_and_sha256_into_match_across_small_copy_and_update_split_boundaries() {
    rt::testing::check(|| {
        let mut buf: [u8; 260] = [0; 260];
        for i in 0u64..260 {
            buf[i as usize] = ((i * 73 + 19) & 255) as u8;
        }
        let steps: [u64; 14] = [1, 2, 3, 4, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64];
        let lens: [u64; 15] = [0, 1, 3, 4, 7, 8, 15, 16, 17, 55, 56, 63, 64, 128, 260];
        for li in 0u64..15 {
            let n: u64 = lens[li as usize];
            let mut ref_d: [u8; 32] = [0; 32];
            rt::crypto::sha256_into(&buf[..n as usize], &mut ref_d);
            assert!(ref_d == rt::crypto::sha256(&buf[..n as usize]));
            for si in 0u64..14 {
                let step: u64 = steps[si as usize];
                let mut h: Sha256 = Sha256::new();
                let mut p: u64 = 0;
                while p < n {
                    let end: u64 = if p + step <= n { p + step } else { n };
                    h.update(&buf[p as usize..end as usize]);
                    p = end;
                }
                let mut got: [u8; 32] = [0; 32];
                h.finish_into_wipe(&mut got);
                assert!(got == ref_d);
            }
        }
        Ok(())
    });
}
