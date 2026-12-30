//! `pkg/zstd/zstd_decode_audit_tests.blood`.
#[allow(unused_imports)]
use super::tests_zstd::*;
#[allow(unused_imports)]
use super::tests_zstd_dict::*;
#[allow(unused_imports)]
use super::tests_zstd_options::*;
use super::*;

#[test]
fn fse_read_counts_i16_rejects_max_symbol_above_63_without_modifying_counts_or_offset() {
    rt::testing::check(|| {
        let mut counts: [i16; 64] = [0i16; 64];
        counts[0] = 7;
        let short_in: [u8; 4] = [0, 0, 0, 0];
        let mut at_short: u64 = 1;
        let err_short: bool = match 'try_1: {
            let _ = match fse_read_counts_i16(&short_in, &mut at_short, 64, 9, &mut counts) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(err_short && at_short == 1 && counts[0] == 7);
        let wide_in: [u8; 16] = [0u8; 16];
        let mut at_max: u64 = 2;
        let err_max: bool = match 'try_2: {
            let _ = match fse_read_counts_i16(&wide_in, &mut at_max, u64::MAX, 9, &mut counts) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(err_max && at_max == 2 && counts[0] == 7);
        Ok(())
    });
}

#[test]
fn huff_4stream_small_rejects_invalid_or_overflowing_output_partitions_before_writing_dst() {
    rt::testing::check(|| {
        let src: [u8; 4] = [1, 1, 1, 1];
        let tbl: [u16; 4] = [0u16; 4];
        let mut dst: [u8; 5] = [0xA5; 5];
        // Trailing dst byte left uncovered: each * 3 + last_n = 4 != 5.
        let under: bool = match 'try_3: {
            match huff_4stream_small(&src, 1, 2, 3, 1, 1, 1, &tbl, &mut dst) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(under);
        for i in 0u64..5 {
            assert_eq!(dst[i as usize], 0xA5);
        }
        // last_n > each.
        let bad_last: bool = match 'try_5: {
            match huff_4stream_small(&src, 1, 2, 3, 1, 2, 1, &tbl, &mut dst) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(bad_last);
        // Partition larger than dst.len: each * 3 + last_n = 8 != 5.
        let over: bool = match 'try_6: {
            match huff_4stream_small(&src, 1, 2, 3, 2, 2, 1, &tbl, &mut dst) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(over);
        // each > BLOCK_MAX (including u64.MAX) fails Corrupt instead of trapping on each * 2 / each * 3.
        let huge: bool = match 'try_7: {
            match huff_4stream_small(&src, 1, 2, 3, u64::MAX, 0, 1, &tbl, &mut dst) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Corrupt) => true,
            Err(e) => return Err(e.into()),
        };
        assert!(huge);
        for i in 0u64..5 {
            assert_eq!(dst[i as usize], 0xA5);
        }
        Ok(())
    });
}

#[test]
fn zstd_linear_decoder_reuses_window_as_remaining_output_shrinks_and_releases_at_zero_budget() {
    rt::testing::check(|| {
        // 1. Sized frame of 1024 1-byte raw blocks with max_window == 0: eff_window == 0 resets base
        // and hist to 0 after every block while max_more drops from 1024 down to 1.
        let n: u64 = 1_024;
        let mut wire: Vec<u8> = Vec::with_capacity((10 + n * 4) as usize);
        for &b in [
            0x28u8, 0xb5u8, 0x2fu8, 0xfdu8, 0x80u8, 0x38u8, 0x00u8, 0x04u8, 0x00u8, 0x00u8,
        ]
        .iter()
        {
            wire.push(b);
        }
        for i in 0u64..n {
            wire.push(if i + 1 == n { 0x09 } else { 0x08 });
            wire.push(0x00);
            wire.push(0x00);
            wire.push(((i * 17 + 5) & 0xff) as u8);
        }
        let want_cap: u64 = grow_target(n, n);
        let mut dec: Decoder = Decoder::with_options(DecodeOptions {
            max_out: 4_096,
            max_window: 0,
            reject_large_window: false,
        });
        let mut out: Vec<u8> = Vec::with_capacity(n as usize);
        let wv = &wire[..];
        let mut at: u64 = 0;
        let mut blocks: u64 = 0;
        while at < wv.len() as u64 {
            let consumed: u64 = dec.step(&wv[at as usize..wv.len()])?;
            assert!(consumed > 0);
            at = at + consumed;
            assert_eq!(dec.win.len() as u64, want_cap);
            let (_, m) = dec.push_bounded(&[], 0, &mut out)?;
            assert_eq!(m, 1);
            blocks = blocks + 1;
        }
        assert_eq!(blocks, n);
        assert_eq!(dec.win.len() as u64, want_cap);
        assert_eq!(dec.finish_reuse(&mut out)?, n);
        assert_eq!(out.len() as u64, n);
        for i in 0u64..n {
            assert_eq!(out[i as usize], ((i * 17 + 5) & 0xff) as u8);
        }
        // 2. An empty 0-byte frame while output budget remains keeps the allocated window intact.
        let empty_sized: [u8; 13] = [
            0x28, 0xb5, 0x2f, 0xfd, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
        ];
        dec.push(&empty_sized, &mut out)?;
        assert_eq!(dec.win.len() as u64, want_cap);
        assert_eq!(dec.finish_reuse(&mut out)?, n);
        // 3. Unsized frame capped by max_out keeps its window while rem_out shrinks 3 -> 2 -> 1,
        // then releases it to 0 once a subsequent block observes rem_out == 0.
        let three_raw: [u8; 18] = [
            0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x00, 0x08, 0x00, 0x00, 0x61, 0x08, 0x00, 0x00, 0x62,
            0x09, 0x00, 0x00, 0x63,
        ];
        let cap3: u64 = grow_target(3, 3);
        let mut dec2: Decoder = Decoder::with_options(DecodeOptions {
            max_out: 3,
            max_window: 0,
            reject_large_window: false,
        });
        let mut out2: Vec<u8> = Vec::new();
        let mut at2: u64 = 0;
        while at2 < 18 {
            let c2: u64 = dec2.step(&three_raw[at2 as usize..18])?;
            assert!(c2 > 0);
            at2 = at2 + c2;
            assert_eq!(dec2.win.len() as u64, cap3);
            let (_, m2) = dec2.push_bounded(&[], 0, &mut out2)?;
            assert_eq!(m2, 1);
        }
        assert!(out2.len() == 3 && out2[0] == 0x61 && out2[1] == 0x62 && out2[2] == 0x63);
        let empty_raw: [u8; 9] = [0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x00, 0x01, 0x00, 0x00];
        dec2.push(&empty_raw, &mut out2)?;
        assert_eq!(dec2.win.len() as u64, 0);
        assert_eq!(dec2.pending(0).len() as u64, 0);
        assert_eq!(dec2.finish_reuse(&mut out2)?, 3);
        // 4. Growing from a smaller linear frame to a slightly larger one allocates the exact target
        // without doubling past it, and a trailing smaller frame keeps that capacity.
        let small_2: [u8; 11] = [
            0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x02, 0x11, 0x00, 0x00, 0x68, 0x69,
        ];
        let rle_1200: [u8; 11] = [
            0x28, 0xb5, 0x2f, 0xfd, 0x60, 0xb0, 0x03, 0x83, 0x25, 0x00, 0x2a,
        ];
        let cap1200: u64 = grow_target(1_200, 1_200);
        let mut dec3: Decoder = Decoder::with_options(DecodeOptions {
            max_out: 4_096,
            max_window: 0,
            reject_large_window: false,
        });
        let mut out3: Vec<u8> = Vec::new();
        dec3.push(&small_2, &mut out3)?;
        assert_eq!(dec3.win.len() as u64, grow_target(2, 2));
        dec3.push(&wire, &mut out3)?;
        assert_eq!(dec3.win.len() as u64, want_cap);
        dec3.push(&rle_1200, &mut out3)?;
        assert_eq!(dec3.win.len() as u64, cap1200);
        dec3.push(&small_2, &mut out3)?;
        assert_eq!(dec3.win.len() as u64, cap1200);
        assert_eq!(dec3.finish_reuse(&mut out3)?, n + 1_204);
        Ok(())
    });
}

pub(crate) fn audit_lin_push_hdr(wire: &mut Vec<u8>, wd: u8, content_size: Option<u64>) {
    for &b in [0x28u8, 0xb5u8, 0x2fu8, 0xfdu8].iter() {
        wire.push(b);
    }
    match content_size {
        Some(sz) => {
            wire.push(0x80);
            wire.push(wd);
            put(wire, sz, 4);
        }
        None => {
            wire.push(0x00);
            wire.push(wd);
        }
    }
}

pub(crate) fn audit_lin_push_rle(
    wire: &mut Vec<u8>,
    expected: &mut Vec<u8>,
    n: u64,
    byte: u8,
    last: u64,
) {
    put(wire, (n << 3u64) | 2 | last, 3);
    wire.push(byte);
    for _i in 0u64..n {
        expected.push(byte);
    }
}

pub(crate) fn audit_lin_push_raw_seq(
    wire: &mut Vec<u8>,
    expected: &mut Vec<u8>,
    n: u64,
    seed: u64,
    last: u64,
) {
    put(wire, (n << 3u64) | last, 3);
    for i in 0u64..n {
        let b: u8 = ((i * seed + 11) & 0xff) as u8;
        wire.push(b);
        expected.push(b);
    }
}

pub(crate) fn audit_lin_push_comp(wire: &mut Vec<u8>, payload: &[u8], last: u64) {
    put(wire, ((payload.len() as u64) << 3u64) | 4 | last, 3);
    wire.extend_from_slice(payload);
}

pub(crate) fn audit_lin_copy_match(out: &mut Vec<u8>, dist: u64, ml: u64) {
    for _i in 0u64..ml {
        let b: u8 = out[(out.len() as u64 - dist) as usize];
        out.push(b);
    }
}

pub(crate) fn audit_lin_push_huff_def12(payload: &mut Vec<u8>) {
    // 1-stream direct Huffman weights: 'a' (97) and 'b' (98) with weight 1 -> "abababababab".
    put(payload, 2 | (12u64 << 4u64) | (52u64 << 14u64), 3);
    payload.push(225);
    for _i in 0u64..48 {
        payload.push(0);
    }
    payload.push(1);
    payload.push(0x55);
    payload.push(0x15);
}

pub(crate) fn audit_lin_push_huff_rep12(payload: &mut Vec<u8>, b0: u8, b1: u8) {
    put(payload, 3 | (12u64 << 4u64) | (2u64 << 14u64), 3);
    payload.push(b0);
    payload.push(b1);
}

pub(crate) fn audit_lin_prefix(wd: u8, total: u64, content_size: Option<u64>) -> Vec<u8> {
    let mut wire: Vec<u8> = Vec::with_capacity((total + 32) as usize);
    audit_lin_push_hdr(&mut wire, wd, content_size);
    let mut rem: u64 = total;
    let mut seq: u64 = 0;
    while rem > 0 {
        let chunk: u64 = min_u64(rem, 4_096);
        put(&mut wire, chunk << 3u64, 3);
        for i in 0u64..chunk {
            wire.push((((seq + i) * 37 + 11) & 0xff) as u8);
        }
        seq = seq + chunk;
        rem = rem - chunk;
    }
    wire
}

pub(crate) fn audit_lin_run_err(wire: &[u8], max_out: u64, want: Option<Error>) -> (bool, u64) {
    let mut dec: Decoder = Decoder::with_options(DecodeOptions {
        max_out,
        max_window: 1_024,
        reject_large_window: false,
    });
    let mut out: Vec<u8> = Vec::new();
    let got: Option<Error> = match 'try_21: {
        match dec.push(wire, &mut out) {
            Ok(v) => v,
            Err(e) => break 'try_21 Err(e),
        };
        let _ = match dec.finish_reuse(&mut out) {
            Ok(v) => v,
            Err(e) => break 'try_21 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err),
    };
    let ok: bool = match got {
        Some(g) => match want {
            Some(w) => g == w,
            None => false,
        },
        None => match want {
            Some(_) => false,
            None => true,
        },
    };
    (ok, dec.window_slides())
}

#[test]
fn zstd_linear_decoder_amortizes_window_slides_on_thousands_of_tiny_blocks() {
    rt::testing::check(|| {
        // 16 KiB max_window with 128 KiB declared window (wd = 0x38) -> win_cap = 147,456.
        // Test 4,096 tiny blocks for each kind: 0 = 1B raw, 1 = 1B RLE, 2 = 1B 0-seq compressed,
        // 3 = 3B 1-seq compressed (minimum non-empty sequence block, dist = 4, ml = 3).
        let eff_win: u64 = 16_384;
        let blk_lim: u64 = 131_072;
        let want_win_len: u64 = eff_win + blk_lim + OUT_SLACK;
        for mode in 0u64..4 {
            let mut wire: Vec<u8> = Vec::with_capacity(32_768);
            let mut expected: Vec<u8> = Vec::with_capacity(155_648);
            audit_lin_push_hdr(&mut wire, 0x38, None);
            if mode == 3 {
                audit_lin_push_rle(&mut wire, &mut expected, 16_380, 0x41, 0);
                put(&mut wire, 4u64 << 3u64, 3);
                for &b in [0x51u8, 0x52u8, 0x53u8, 0x54u8].iter() {
                    wire.push(b);
                    expected.push(b);
                }
            } else {
                audit_lin_push_rle(&mut wire, &mut expected, eff_win, 0x41, 0);
            }
            // First 2,048 tiny blocks past eff_window must trigger 0 slides (eager sliding did 2,047).
            for i in 0u64..2_048 {
                let b: u8 = ((i * 13 + 7) & 0xff) as u8;
                if mode == 0 {
                    put(&mut wire, 1u64 << 3u64, 3);
                    wire.push(b);
                    expected.push(b);
                } else if mode == 1 {
                    audit_lin_push_rle(&mut wire, &mut expected, 1, b, 0);
                } else if mode == 2 {
                    let p: [u8; 3] = [0x08, b, 0x00];
                    audit_lin_push_comp(&mut wire, &p, 0);
                    expected.push(b);
                } else if i == 0 {
                    audit_lin_push_comp(&mut wire, &[0x00, 1, 0x54, 0, 2, 0, 7], 0);
                    audit_lin_copy_match(&mut expected, 4, 3);
                } else {
                    audit_lin_push_comp(&mut wire, &[0x00, 1, 0xfc, 7], 0);
                    audit_lin_copy_match(&mut expected, 4, 3);
                }
            }
            let mid1: u64 = wire.len() as u64;
            // Advance close to win_cap = 147,456 without sliding, then cross via 2,048 more tiny blocks.
            if mode == 3 {
                audit_lin_push_rle(&mut wire, &mut expected, 123_996, 0x43, 0);
                put(&mut wire, 4u64 << 3u64, 3);
                for &b in [0x61u8, 0x62u8, 0x63u8, 0x64u8].iter() {
                    wire.push(b);
                    expected.push(b);
                }
            } else {
                audit_lin_push_rle(&mut wire, &mut expected, 128_000, 0x42, 0);
            }
            let mid2: u64 = wire.len() as u64;
            for i in 0u64..2_048 {
                let last: u64 = if i == 2_047 { 1 } else { 0 };
                let b: u8 = ((i * 17 + 3) & 0xff) as u8;
                if mode == 0 {
                    put(&mut wire, (1u64 << 3u64) | last, 3);
                    wire.push(b);
                    expected.push(b);
                } else if mode == 1 {
                    audit_lin_push_rle(&mut wire, &mut expected, 1, b, last);
                } else if mode == 2 {
                    let p: [u8; 3] = [0x08, b, 0x00];
                    audit_lin_push_comp(&mut wire, &p, last);
                    expected.push(b);
                } else {
                    audit_lin_push_comp(&mut wire, &[0x00, 1, 0xfc, 7], last);
                    audit_lin_copy_match(&mut expected, 4, 3);
                }
            }
            let mut dec: Decoder = Decoder::with_options(DecodeOptions {
                max_out: u64::MAX,
                max_window: eff_win,
                reject_large_window: false,
            });
            let mut out: Vec<u8> = Vec::with_capacity(expected.len());
            let wv = &wire[..];
            dec.push(&wv[..mid1 as usize], &mut out)?;
            assert_eq!(dec.window_slides(), 0);
            dec.push(&wv[mid1 as usize..mid2 as usize], &mut out)?;
            assert_eq!(dec.window_slides(), 0);
            dec.push(&wv[mid2 as usize..wv.len()], &mut out)?;
            let slides: u64 = dec.window_slides();
            assert!(dec.eff_window == eff_win && dec.block_limit == blk_lim);
            assert!(slides == 1 && slides <= (expected.len() as u64 - eff_win) / blk_lim);
            assert_eq!(dec.win.len() as u64, want_win_len);
            assert_eq!(dec.finish(&mut out)?, expected.len() as u64);
            assert!(&out == &expected);
        }
        // Pure 1-byte raw stream across multiple block_limit spans (1 KiB window, 4 KiB declared).
        let mut wire2: Vec<u8> = Vec::with_capacity(36_100);
        let mut exp2: Vec<u8> = Vec::with_capacity(10_024);
        audit_lin_push_hdr(&mut wire2, 0x10, None);
        audit_lin_push_rle(&mut wire2, &mut exp2, 1_024, 0x30, 0);
        for i in 0u64..9_000 {
            let last: u64 = if i == 8_999 { 1 } else { 0 };
            let b: u8 = ((i * 29 + 1) & 0xff) as u8;
            put(&mut wire2, (1u64 << 3u64) | last, 3);
            wire2.push(b);
            exp2.push(b);
        }
        let mut dec2: Decoder = Decoder::with_options(DecodeOptions {
            max_out: u64::MAX,
            max_window: 1_024,
            reject_large_window: false,
        });
        let mut out2: Vec<u8> = Vec::with_capacity(exp2.len());
        dec2.push(&wire2, &mut out2)?;
        assert_eq!(dec2.window_slides(), 2);
        assert_eq!(dec2.win.len() as u64, 1_024 + 4_096 + OUT_SLACK);
        assert_eq!(dec2.finish(&mut out2)?, exp2.len() as u64);
        assert!(&out2 == &exp2);
        Ok(())
    });
}

#[test]
fn zstd_linear_compressed_overflow_slides_and_retries_keeping_repeat_offsets_and_tables() {
    rt::testing::check(|| {
        // 1 KiB max_window, 4 KiB declared (wd = 0x10) -> win_cap = 5,120.
        let mut wire: Vec<u8> = Vec::with_capacity(24_576);
        let mut expected: Vec<u8> = Vec::with_capacity(24_576);
        audit_lin_push_hdr(&mut wire, 0x10, None);
        audit_lin_push_raw_seq(&mut wire, &mut expected, 1_024, 37, 0);
        audit_lin_push_raw_seq(&mut wire, &mut expected, 4_040, 53, 0);
        // Block 3a: install Huffman ('a'/'b') and set (r0, r1, r2) = (24, 19, 15) (+21 B -> avail 35).
        let mut b3a: Vec<u8> = Vec::new();
        audit_lin_push_huff_def12(&mut b3a);
        for &b in [3u8, 0x54u8, 0u8, 4u8, 0u8, 107u8, 18u8].iter() {
            b3a.push(b);
        }
        audit_lin_push_comp(&mut wire, &b3a, 0);
        audit_lin_copy_match(&mut expected, 15, 3);
        audit_lin_copy_match(&mut expected, 19, 3);
        audit_lin_copy_match(&mut expected, 24, 3);
        for i in 0u64..12 {
            expected.push(if i % 2 == 0 { 97 } else { 98 });
        }
        // Block 3b: install custom FSE LL ([16, 16] = [16, 63]), RLE OF = 1, RLE ML = 7 (ml = 10).
        // 1 seq (ll = 0, d = r2 = 15) -> (r0, r1, r2) = (15, 24, 19) (+10 B -> avail 25).
        audit_lin_push_comp(&mut wire, &[0x00, 1, 0x94, 16, 63, 1, 7, 66], 0);
        audit_lin_copy_match(&mut expected, 15, 10);
        let cp0: u64 = wire.len() as u64;
        // Block 4: treeless Repeat Huffman (12 B <= avail 25) + Repeat FSE/RLE (0xfc), 3 seqs:
        // seq1 (ll=0, d=r2=19, ml=10), seq2 (ll=1, d=r1=15, ml=10), seq3 (ll=0, d=r0-1=14, ml=10).
        // seq3 overflows avail 25 after seq1/seq2 mutated r0..r2 -> slide 1, restore, retry (+42 B).
        let mut b4: Vec<u8> = Vec::new();
        audit_lin_push_huff_rep12(&mut b4, 0xaa, 0x1a);
        for &b in [3u8, 0xfcu8, 41u8, 4u8].iter() {
            b4.push(b);
        }
        audit_lin_push_comp(&mut wire, &b4, 0);
        audit_lin_copy_match(&mut expected, 19, 10);
        expected.push(98);
        audit_lin_copy_match(&mut expected, 15, 10);
        audit_lin_copy_match(&mut expected, 14, 10);
        for i in 1u64..12 {
            expected.push(if i % 2 == 0 { 98 } else { 97 });
        }
        let cp1: u64 = wire.len() as u64;
        // Block 5: subsequent Repeat Huffman + Repeat FSE block reuses updated r2 = 19 (+22 B).
        let mut b5: Vec<u8> = Vec::new();
        audit_lin_push_huff_rep12(&mut b5, 0x55, 0x15);
        for &b in [1u8, 0xfcu8, 66u8].iter() {
            b5.push(b);
        }
        audit_lin_push_comp(&mut wire, &b5, 0);
        audit_lin_copy_match(&mut expected, 19, 10);
        for i in 0u64..12 {
            expected.push(if i % 2 == 0 { 97 } else { 98 });
        }
        // Block 6: tail_lits overflow retry (avail = 20, seq emits 15 B, treeless tail is 12 B -> slide 2).
        audit_lin_push_raw_seq(&mut wire, &mut expected, 4_012, 41, 0);
        let mut b6: Vec<u8> = Vec::new();
        audit_lin_push_huff_rep12(&mut b6, 0xaa, 0x1a);
        for &b in [1u8, 0x54u8, 0u8, 2u8, 12u8, 7u8].iter() {
            b6.push(b);
        }
        audit_lin_push_comp(&mut wire, &b6, 0);
        audit_lin_copy_match(&mut expected, 4, 15);
        for i in 0u64..12 {
            expected.push(if i % 2 == 0 { 98 } else { 97 });
        }
        let cp2: u64 = wire.len() as u64;
        // Block 7: exact distance = eff_window (1,024) on retry proves history survived attempt 1.
        audit_lin_push_raw_seq(&mut wire, &mut expected, 4_049, 59, 0);
        audit_lin_push_comp(&mut wire, &[0x00, 2, 0x54, 0, 10, 16, 3, 12, 16], 0);
        audit_lin_copy_match(&mut expected, 1_024, 19);
        audit_lin_copy_match(&mut expected, 1_024, 19);
        let cp3: u64 = wire.len() as u64;
        // Block 8a/8b: at avail == 0, empty compressed block skips sliding; 1-seq block slides upfront.
        audit_lin_push_raw_seq(&mut wire, &mut expected, 4_058, 67, 0);
        audit_lin_push_comp(&mut wire, &[0x00, 0x00], 0);
        let cp3_empty: u64 = wire.len() as u64;
        audit_lin_push_comp(&mut wire, &[0x00, 1, 0x54, 0, 10, 0, 3, 4], 0);
        audit_lin_copy_match(&mut expected, 1_024, 3);
        let cp4: u64 = wire.len() as u64;
        // Block 9: upfront slide when hdr.lit_span.len (12) > avail (5) > 0 with Repeat Huffman.
        audit_lin_push_raw_seq(&mut wire, &mut expected, 4_088, 73, 0);
        let mut b9: Vec<u8> = Vec::new();
        audit_lin_push_huff_rep12(&mut b9, 0xaa, 0x1a);
        b9.push(0);
        audit_lin_push_comp(&mut wire, &b9, 1);
        for i in 0u64..12 {
            expected.push(if i % 2 == 0 { 98 } else { 97 });
        }
        let mut dec: Decoder = Decoder::with_options(DecodeOptions {
            max_out: u64::MAX,
            max_window: 1_024,
            reject_large_window: false,
        });
        let mut out: Vec<u8> = Vec::with_capacity(expected.len());
        let wv = &wire[..];
        dec.push(&wv[..cp0 as usize], &mut out)?;
        assert!(dec.base == 4_071 && dec.hist == 1_024 && dec.window_slides() == 0);
        dec.push(&wv[cp0 as usize..cp1 as usize], &mut out)?;
        assert_eq!(dec.window_slides(), 1);
        dec.push(&wv[cp1 as usize..cp2 as usize], &mut out)?;
        assert_eq!(dec.window_slides(), 2);
        dec.push(&wv[cp2 as usize..cp3 as usize], &mut out)?;
        assert_eq!(dec.window_slides(), 3);
        dec.push(&wv[cp3 as usize..cp3_empty as usize], &mut out)?;
        assert_eq!(dec.window_slides(), 3);
        dec.push(&wv[cp3_empty as usize..cp4 as usize], &mut out)?;
        assert_eq!(dec.window_slides(), 4);
        dec.push(&wv[cp4 as usize..wv.len()], &mut out)?;
        assert_eq!(dec.window_slides(), 5);
        assert_eq!(dec.win.len() as u64, 1_024 + 4_096 + OUT_SLACK);
        assert_eq!(dec.finish(&mut out)?, expected.len() as u64);
        assert!(&out == &expected);
        Ok(())
    });
}

#[test]
fn zstd_linear_deferred_compressed_errors_match_on_header_first_attempt_and_retry() {
    rt::testing::check(|| {
        // 1 KiB max_window, 4 KiB declared (wd = 0x10) -> win_cap = 5,120.
        // A 5,100-byte prefix leaves base = 4,076, hist = 1,024, avail = 20, slides = 0.
        let mut w1: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w1, &[197, 3, 0x41, 0x00], 1);
        let (ok1, s1) = audit_lin_run_err(&w1, 5_150, Some(Error::OutputTooLarge));
        assert!(ok1 && s1 == 0);
        let mut w2: Vec<u8> = audit_lin_prefix(0x10, 5_100, Some(5_150));
        audit_lin_push_comp(&mut w2, &[197, 3, 0x41, 0x00], 1);
        let (ok2, s2) = audit_lin_run_err(&w2, 10_000, Some(Error::Corrupt));
        assert!(ok2 && s2 == 0);
        let mut w3: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w3, &[29, 0, 1, 0x41, 0x00], 1);
        let (ok3, s3) = audit_lin_run_err(&w3, 20_000, Some(Error::Corrupt));
        assert!(ok3 && s3 == 0);
        // Zero-size compressed block, trailing byte on count = 0, distance = 0, distance > eff_window.
        let empty: &[u8] = &[];
        let mut w4: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w4, empty, 1);
        let (ok4, s4) = audit_lin_run_err(&w4, 20_000, Some(Error::Corrupt));
        assert!(ok4 && s4 == 0);
        let mut w5: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w5, &[0x00, 0x00, 0xff], 1);
        let (ok5, s5) = audit_lin_run_err(&w5, 20_000, Some(Error::Corrupt));
        assert!(ok5 && s5 == 0);
        let mut w6: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w6, &[0x00, 1, 0x54, 0, 1, 0, 3], 1);
        let (ok6, s6) = audit_lin_run_err(&w6, 20_000, Some(Error::Corrupt));
        assert!(ok6 && s6 == 0);
        let mut w7: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w7, &[0x00, 1, 0x54, 0, 10, 22, 4, 4], 1);
        let (ok7, s7) = audit_lin_run_err(&w7, 5_130, Some(Error::Corrupt));
        assert!(ok7 && s7 == 0);
        // Overflow attempt 1 (ml = 40 > avail 20), slide, then fail at room = 30 on retry.
        let mut w8: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w8, &[0x00, 1, 0x54, 0, 2, 34, 9], 1);
        let (ok8, s8) = audit_lin_run_err(&w8, 5_130, Some(Error::OutputTooLarge));
        assert!(ok8 && s8 == 1);
        let mut w9: Vec<u8> = audit_lin_prefix(0x10, 5_100, Some(5_130));
        audit_lin_push_comp(&mut w9, &[0x00, 1, 0x54, 0, 2, 34, 9], 1);
        let (ok9, s9) = audit_lin_run_err(&w9, 20_000, Some(Error::Corrupt));
        assert!(ok9 && s9 == 1);
        // Overflow attempt 1, slide, then exceed block_limit (2 * 2,051 = 4,102 > 4,096) at exact rem_out.
        let mut w10: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w10, &[0x00, 2, 0x54, 0, 2, 47, 0, 0, 0, 4], 1);
        let (ok10, s10) = audit_lin_run_err(&w10, 9_196, Some(Error::Corrupt));
        assert!(ok10 && s10 == 1);
        // Overflow attempt 1 (ml = 25 > avail 20), slide, then fail Corrupt on unconsumed trailing bit.
        let mut w11: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w11, &[0x00, 1, 0x54, 0, 2, 22, 0x08], 1);
        let (ok11, s11) = audit_lin_run_err(&w11, 20_000, Some(Error::Corrupt));
        assert!(ok11 && s11 == 1);
        // Attempt 1 hits ll > avail (OutputTooLarge), slides, retry hits distance = 1,025 (Corrupt).
        let mut w12: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(
            &mut w12,
            &[0x10, 0x77, 0x78, 2, 0x54, 1, 10, 16, 4, 12, 16],
            1,
        );
        let (ok12, s12) = audit_lin_run_err(&w12, 5_130, Some(Error::Corrupt));
        assert!(ok12 && s12 == 1);
        // Upfront slide (lit_size = 25 > avail 20, total 35 > room 30): unsized vs sized mapping.
        let mut w13: Vec<u8> = audit_lin_prefix(0x10, 5_100, None);
        audit_lin_push_comp(&mut w13, &[201, 0x42, 1, 0x54, 0, 2, 7, 4], 1);
        let (ok13, s13) = audit_lin_run_err(&w13, 5_130, Some(Error::OutputTooLarge));
        assert!(ok13 && s13 == 1);
        let mut w14: Vec<u8> = audit_lin_prefix(0x10, 5_100, Some(5_130));
        audit_lin_push_comp(&mut w14, &[201, 0x42, 1, 0x54, 0, 2, 7, 4], 1);
        let (ok14, s14) = audit_lin_run_err(&w14, 20_000, Some(Error::Corrupt));
        assert!(ok14 && s14 == 1);
        // Exact avail == 0 and room == 0: empty compressed succeeds without sliding; 1B fails OutputTooLarge.
        let mut w15: Vec<u8> = audit_lin_prefix(0x10, 5_120, None);
        audit_lin_push_comp(&mut w15, &[0x00, 0x00], 1);
        let (ok15, s15) = audit_lin_run_err(&w15, 5_120, None);
        assert!(ok15 && s15 == 0);
        let mut w16: Vec<u8> = audit_lin_prefix(0x10, 5_120, None);
        audit_lin_push_comp(&mut w16, &[0x08, 0x41, 0x00], 1);
        let (ok16, s16) = audit_lin_run_err(&w16, 5_120, Some(Error::OutputTooLarge));
        assert!(ok16 && s16 == 0);
        Ok(())
    });
}
