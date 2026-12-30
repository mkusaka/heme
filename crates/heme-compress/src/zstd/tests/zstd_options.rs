//! `pkg/zstd/zstd_options_tests.blood`.
#[allow(unused_imports)]
use super::tests_zstd::*;
#[allow(unused_imports)]
use super::tests_zstd_decode_audit::*;
#[allow(unused_imports)]
use super::tests_zstd_dict::*;
use super::*;

pub(crate) fn budget_compress_scratch_options(
    input: &[u8],
    options: EncodeOptions,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let _budget = AllocBudget::new(0);
    compress_options_with_scratch_into(input, options, scratch, out)
}

pub(crate) fn pattern_bytes(len: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(len as usize);
    for i in 0..len {
        out.push(((i * 31 + (i >> 5u64) * 7) % 29) as u8);
    }
    out
}

pub(crate) fn assert_frame_roundtrip(
    frame: &[u8],
    want: &[u8],
    want_ck: bool,
    want_cs: Option<u64>,
    want_single: bool,
    want_window: u64,
) -> Result<(), Error> {
    let (info, scanned) = scan_frame(frame)?;
    assert_eq!(scanned, frame.len() as u64);
    assert!(info.has_checksum == want_ck);
    assert!(info.content_size == want_cs);
    assert!(info.single_segment == want_single);
    assert_eq!(info.window, want_window);
    let dec = decompress(frame, want.len() as u64)?;
    assert!(&dec == want);
    Ok(())
}

#[test]
fn zstd_compress_options_with_scratch_into_checksum_gating_parity_and_prefix() {
    rt::testing::check(|| {
        let mut sc = CompressScratch::new();
        let empty: Vec<u8> = Vec::new();
        let tiny: Vec<u8> = vec![1, 2, 3, 4, 5];
        let uniform: Vec<u8> = vec![0x5a; 4_096];
        let single = pattern_bytes(8_192);
        let multi = pattern_bytes(BLOCK_MAX + 5_000);
        let inputs: Vec<Vec<u8>> = vec![empty, tiny, uniform, single, multi];
        for inp in inputs.iter() {
            let view = inp;
            let ref_ck = compress(view);
            let mut with_ck: Vec<u8> = vec![0xaa, 0xbb];
            let ck_options = EncodeOptions {
                window_log: ONESHOT_WINDOW_LOG,
                checksum: true,
                content_size: Some(view.len() as u64),
            };
            let n_ck = compress_options_with_scratch_into(view, ck_options, &mut sc, &mut with_ck);
            assert_eq!(n_ck, ref_ck.len() as u64);
            assert!(&(&with_ck)[..2] == &[0xaa, 0xbb]);
            assert!(&(&with_ck)[2..with_ck.len()] == &ref_ck);
            let mut no_ck: Vec<u8> = Vec::new();
            let nock_options = EncodeOptions {
                window_log: ONESHOT_WINDOW_LOG,
                checksum: false,
                content_size: Some(view.len() as u64),
            };
            let n_nock =
                compress_options_with_scratch_into(view, nock_options, &mut sc, &mut no_ck);
            assert_eq!(n_nock, no_ck.len() as u64);
            assert_eq!(no_ck.len() as u64 + 4, ref_ck.len() as u64);
            // Same bytes as the checksummed frame except the descriptor checksum bit (0x04) and the
            // omitted 4-byte XXH64 trailer.
            assert_eq!(no_ck[4], (ref_ck[4] ^ 4));
            assert!(&(&no_ck)[5..no_ck.len()] == &(&ref_ck)[5..ref_ck.len() - 4]);
            assert_frame_roundtrip(
                &no_ck,
                view,
                false,
                Some(view.len() as u64),
                true,
                view.len() as u64,
            )?;
        }
        Ok(())
    });
}

#[test]
fn zstd_compress_options_with_scratch_into_window_log_clamp_block_max_and_content_size() {
    rt::testing::check(|| {
        let mut sc = CompressScratch::new();
        // Small windows (10 => 1 KiB, 12 => 4 KiB) split both uniform (RLE) and patterned inputs into
        // blocks <= 1 << wl so `scan_frame` and `decompress` accept them without exceeding block_limit.
        for &wl in [10u64, 12u64].iter() {
            let win = 1u64 << wl;
            let uni: Vec<u8> = vec![0x3c; (win * 2 + 17) as usize];
            let pat = pattern_bytes(win * 3 + 123);
            for sample in [uni, pat].iter() {
                let v = sample;
                for &ck in [false, true].iter() {
                    let mut out: Vec<u8> = Vec::new();
                    let options = EncodeOptions {
                        window_log: wl,
                        checksum: ck,
                        content_size: Some(v.len() as u64),
                    };
                    let _ = compress_options_with_scratch_into(v, options, &mut sc, &mut out);
                    assert_frame_roundtrip(&out, v, ck, Some(v.len() as u64), false, win)?;
                    // Verify multiple blocks were emitted (first block is not `last`).
                    let hdr = inspect_frame_header(&out)?;
                    let bh = parse_block_header(&(&out)[hdr.header_len as usize..out.len()], win)?;
                    assert!(!bh.last && bh.size <= win);
                }
            }
            // Exact `1 << wl` uniform input stays single-segment and single RLE block.
            let exact: Vec<u8> = vec![0x77; win as usize];
            let mut exact_out: Vec<u8> = Vec::new();
            let exact_options = EncodeOptions {
                window_log: wl,
                checksum: false,
                content_size: Some(win),
            };
            let _ =
                compress_options_with_scratch_into(&exact, exact_options, &mut sc, &mut exact_out);
            assert_frame_roundtrip(&exact_out, &exact, false, Some(win), true, win)?;
        }
        // Out-of-range `window_log` clamps to `MIN_WINDOW_LOG..=MAX_ENCODE_WINDOW_LOG` (10..=23)
        // before `write_frame_header`, and `content_size: .None` omits FCS and Single_Segment_Flag.
        let probe = pattern_bytes(2_048);
        let clamp_cases: [(u64, u64); 5] = [
            (0, 1u64 << MIN_WINDOW_LOG),
            (9, 1u64 << MIN_WINDOW_LOG),
            (23, 1u64 << MAX_ENCODE_WINDOW_LOG),
            (24, 1u64 << MAX_ENCODE_WINDOW_LOG),
            (99, 1u64 << MAX_ENCODE_WINDOW_LOG),
        ];
        for &(req_wl, want_win) in clamp_cases.iter() {
            let mut out: Vec<u8> = Vec::new();
            let options = EncodeOptions {
                window_log: req_wl,
                checksum: false,
                content_size: None,
            };
            let _ = compress_options_with_scratch_into(&probe, options, &mut sc, &mut out);
            assert_frame_roundtrip(&out, &probe, false, None, false, want_win)?;
        }
        // Mismatched `content_size: .Some(n)` is normalized to `.Some(input.len())`.
        for &wrong in [0u64, 1u64, probe.len() as u64 + 999, u64::MAX].iter() {
            let mut out: Vec<u8> = Vec::new();
            let options = EncodeOptions {
                window_log: ONESHOT_WINDOW_LOG,
                checksum: false,
                content_size: Some(wrong),
            };
            let _ = compress_options_with_scratch_into(&probe, options, &mut sc, &mut out);
            assert_frame_roundtrip(
                &out,
                &probe,
                false,
                Some(probe.len() as u64),
                true,
                probe.len() as u64,
            )?;
        }
        // Warm calls perform zero heap allocations once `scratch` and `out` fit.
        let warm_in = pattern_bytes(16_384);
        let mut warm_out: Vec<u8> = Vec::with_capacity(warm_in.len() + 256);
        let mut warm_sc = CompressScratch::new();
        let warm_options = EncodeOptions {
            window_log: ONESHOT_WINDOW_LOG,
            checksum: false,
            content_size: Some(warm_in.len() as u64),
        };
        let first =
            compress_options_with_scratch_into(&warm_in, warm_options, &mut warm_sc, &mut warm_out);
        assert!(first > 0);
        for _ in 0u64..3 {
            warm_out.clear();
            let got = budget_compress_scratch_options(
                &warm_in,
                warm_options,
                &mut warm_sc,
                &mut warm_out,
            );
            assert_eq!(got, first);
        }
        Ok(())
    });
}

pub(crate) fn repeated_phrase_at(total_len: u64, dist: u64, phrase_len: u64) -> Vec<u8> {
    let mut out = rt::rand::stream_bytes(0x9e37_79b9_7f4a_7c15, total_len);
    for i in 0..phrase_len {
        out[(dist + i) as usize] = out[i as usize];
    }
    out
}

#[test]
fn zstd_compress_options_with_scratch_into_rejects_back_references_past_1_window_log() {
    rt::testing::check(|| {
        let mut sc = CompressScratch::new();
        let phrase_len: u64 = 256;
        for &wl in [10u64, 12u64].iter() {
            let win = 1u64 << wl;
            let total = win + 1 + phrase_len + 32;
            let at_win = repeated_phrase_at(total, win, phrase_len);
            let past_win = repeated_phrase_at(total, win + 1, phrase_len);
            let opts = EncodeOptions {
                window_log: wl,
                checksum: false,
                content_size: Some(total),
            };
            let wider = EncodeOptions {
                window_log: wl + 1,
                checksum: false,
                content_size: Some(total),
            };
            let mut out_at: Vec<u8> = Vec::new();
            let mut out_past: Vec<u8> = Vec::new();
            let mut out_wider: Vec<u8> = Vec::new();
            let _ = compress_options_with_scratch_into(&at_win, opts, &mut sc, &mut out_at);
            let _ = compress_options_with_scratch_into(&past_win, opts, &mut sc, &mut out_past);
            let _ = compress_options_with_scratch_into(&past_win, wider, &mut sc, &mut out_wider);
            assert_frame_roundtrip(&out_at, &at_win, false, Some(total), false, win)?;
            assert_frame_roundtrip(&out_past, &past_win, false, Some(total), false, win)?;
            assert_frame_roundtrip(&out_wider, &past_win, false, Some(total), true, total)?;
            // Distance `win` matches and beats raw-block storage; distance `win + 1` is rejected under
            // `wl` (even though the same input matches under `wl + 1`).
            assert!(out_at.len() as u64 + 128 < out_past.len() as u64);
            assert!(out_wider.len() as u64 + 128 < out_past.len() as u64);
            assert!(out_past.len() as u64 >= total);
        }
        Ok(())
    });
}
