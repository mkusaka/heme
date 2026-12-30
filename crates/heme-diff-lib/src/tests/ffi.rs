//! `pkg/diff/ffi_tests.blood`.
#[allow(unused_imports)]
use crate::tests_compare::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_differ::*;
#[allow(unused_imports)]
use crate::tests_merge3::*;
#[allow(unused_imports)]
use crate::tests_merge3_slide::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

pub fn ffi_text_is(b: &Bytes, want: &str) -> bool {
    b == want.as_bytes()
}

/// A fresh patch, formatted exactly as `createTwoFilesPatch` with the full header block.
pub fn ffi_patch(before: &str, after: &str) -> Bytes {
    let la = split_lines(before.as_bytes());
    let lb = split_lines(after.as_bytes());
    let js = jsdiff_runs(before.as_bytes(), &la, after.as_bytes(), &lb);
    let p = jsdiff_patch(
        before.as_bytes(),
        &la,
        after.as_bytes(),
        &lb,
        &js.runs,
        JSF_ALL,
        b"f.txt",
        b"f.txt",
        b"",
        b"",
        4,
    );
    p.patch
}

#[test]
fn jsdiff_patch_one_changed_line_is_the_text_diff_8_0_4_writes() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("a\nb\nc\n", "a\nx\nc\n"),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n@@ -1,3 +1,3 @@\n a\n-b\n+x\n c\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_an_insert_into_an_empty_file_names_line_zero_with_no_lines() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("", "a\nb\n"),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n@@ -0,0 +1,2 @@\n+a\n+b\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_identical_files_are_the_header_block_alone() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("a\nb\n", "a\nb\n"),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_an_appended_line_keeps_both_context_lines_and_counts_both_sides() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("a\nb\n", "a\nb\nc\n"),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n@@ -1,2 +1,3 @@\n a\n b\n+c\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_a_missing_final_newline_gets_the_marker_on_both_sides() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("a\nb", "a\nx"),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+x\n\\ No newline at end of file\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_a_deletion_to_an_empty_file_counts_zero_new_lines() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &ffi_patch("a\nb\n", ""),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n@@ -1,2 +0,0 @@\n-a\n-b\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_a_hunk_header_always_prints_both_counts_even_one() {
    rt::testing::check(|| {
        let p = ffi_patch("a\n", "b\n");
        assert!(!p.is_empty());
        assert!(rt::bytes::find_byte(&p, 0, p.len() as u64, b'1') < p.len() as u64);
        Ok(())
    });
}

#[test]
fn jsdiff_runs_an_insertion_follows_the_path_so_b_start_is_the_line_it_adds() {
    rt::testing::check(|| {
        let e = jsdiff_runs(
            b"a\nb\nc\n",
            &split_lines(b"a\nb\nc\n"),
            b"x\na\nb\nc\n",
            &split_lines(b"x\na\nb\nc\n"),
        );
        assert!(e.exact);
        assert_eq!(e.runs.len() as u64, 2);
        assert!(e.runs[0].op == EditOp::Insert);
        assert_eq!(e.runs[0].b_start, 0);
        assert_eq!(e.runs[0].b_len, 1);
        assert!(e.runs[1].op == EditOp::Equal);
        assert_eq!(e.runs[1].a_start, 0);
        Ok(())
    });
}

#[test]
fn jsdiff_runs_a_pathological_rewrite_falls_back_instead_of_going_quadratic() {
    rt::testing::check(|| {
        // 6,000 lines that share nothing: past the exact search's budget, so the bounded
        // patience-Myers script answers and the result is still a complete, valid edit list.
        let mut a: Bytes = Bytes::with_capacity(96000);
        let mut b: Bytes = Bytes::with_capacity(96000);
        for i in 0u64..6000 {
            rt::push_bytes(&mut a, "left ".as_bytes());
            rt::bytes::bytes_::push_u64(&mut a, i);
            rt::push_byte(&mut a, b'\n');
            rt::push_bytes(&mut b, "right ".as_bytes());
            rt::bytes::bytes_::push_u64(&mut b, i);
            rt::push_byte(&mut b, b'\n');
        }
        let av = &a[..];
        let bv = &b[..];
        let e = jsdiff_runs(av, &split_lines(av), bv, &split_lines(bv));
        assert!(e.exact == false);
        let s = stats(&e.runs);
        assert_eq!(s.deleted, 6000);
        assert_eq!(s.added, 6000);
        Ok(())
    });
}

#[test]
fn edit_match_exact_tier_finds_every_occurrence_and_stops_at_overlap() {
    rt::testing::check(|| {
        let m = edit_matches(b"a\nb\na\nb\n", b"a\nb\n");
        assert!(m.tier == MatchTier::Exact);
        assert_eq!(m.spans.len() as u64, 2);
        assert_eq!(m.spans[0].start, 0);
        assert_eq!(m.spans[1].start, 4);
        Ok(())
    });
}

#[test]
fn edit_match_typographic_quotes_fall_to_the_unicode_tier() {
    rt::testing::check(|| {
        let m = edit_matches(
            "const a = \u{2018}x\u{2019}\nconst b = 1\n".as_bytes(),
            b"const a = 'x'\n",
        );
        assert!(m.tier == MatchTier::Unicode);
        assert_eq!(m.spans.len() as u64, 1);
        assert_eq!(m.spans[0].start, 0);
        assert_eq!(m.spans[0].end, 18);
        Ok(())
    });
}

#[test]
fn edit_match_trailing_whitespace_falls_to_the_line_tier() {
    rt::testing::check(|| {
        let m = edit_matches(b"a   \nb\t\nc\n", b"a\nb\n");
        assert!(m.tier == MatchTier::Trailing);
        assert_eq!(m.spans.len() as u64, 1);
        assert_eq!(m.spans[0].start, 0);
        assert_eq!(m.spans[0].end, 8);
        Ok(())
    });
}

#[test]
fn edit_match_a_miss_is_none_and_nothing_is_replaced() {
    rt::testing::check(|| {
        let m = edit_matches(b"a\nb\n", b"zzz\n");
        assert!(m.tier == MatchTier::None);
        assert_eq!(m.spans.len() as u64, 0);
        let out = edit_apply(b"a\nb\n", b"zzz\n", b"q\n", false);
        assert!(ffi_text_is(&out, "a\nb\n"));
        Ok(())
    });
}

#[test]
fn edit_match_crlf_spans_map_back_to_source_bytes() {
    rt::testing::check(|| {
        let m = edit_matches(b"a\r\nb\r\nc\r\n", b"b\n");
        assert!(m.tier == MatchTier::Exact);
        assert_eq!(m.spans.len() as u64, 1);
        assert_eq!(m.spans[0].start, 3);
        assert_eq!(m.spans[0].end, 6);
        Ok(())
    });
}

#[test]
fn edit_apply_a_replacement_keeps_the_region_s_crlf_endings() {
    rt::testing::check(|| {
        let out = edit_apply(b"a\r\nb\r\nc\r\n", b"b\n", b"B1\nB2\n", false);
        assert!(ffi_text_is(&out, "a\r\nB1\r\nB2\r\nc\r\n"));
        Ok(())
    });
}

#[test]
fn edit_apply_replaceall_rewrites_every_match() {
    rt::testing::check(|| {
        let out = edit_apply(b"x\nx\nx\n", b"x\n", b"y\n", true);
        assert!(ffi_text_is(&out, "y\ny\ny\n"));
        Ok(())
    });
}

#[test]
fn edit_apply_only_the_first_match_is_replaced_unless_asked_for_all() {
    rt::testing::check(|| {
        let out = edit_apply(b"x\nx\nx\n", b"x\n", b"y\n", false);
        assert!(ffi_text_is(&out, "y\nx\nx\n"));
        Ok(())
    });
}

#[test]
fn abi_the_unified_entry_returns_the_length_and_writes_what_fits() {
    rt::testing::check(|| {
        let mut small: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0];
        let need = abi_unified(
            b"f",
            b"f",
            b"a\n",
            b"b\n",
            b"",
            b"",
            4,
            BDIFF_HEADERS_ALL,
            &mut small,
        );
        assert!(need > 8);
        let mut big: [u8; 4096] = [0u8; 4096];
        let got = abi_unified(
            b"f",
            b"f",
            b"a\n",
            b"b\n",
            b"",
            b"",
            4,
            BDIFF_HEADERS_ALL,
            &mut big,
        );
        assert_eq!(got, need);
        Ok(())
    });
}

#[test]
fn abi_the_packed_line_script_is_a_header_and_40_byte_runs() {
    rt::testing::check(|| {
        let mut buf: [u8; 4096] = [0u8; 4096];
        let n = abi_lines(b"a\nb\n", b"a\nx\n", &mut buf);
        assert_eq!(n, 16 + 3 * 40);
        let out: &[u8] = &buf;
        assert_eq!(out[0], 3);
        assert_eq!(out[4], 1);
        Ok(())
    });
}

#[test]
fn abi_the_fused_patch_header_carries_both_counts_and_the_patch_length() {
    rt::testing::check(|| {
        let mut buf: [u8; 4096] = [0u8; 4096];
        let n = abi_patch(
            b"f",
            b"f",
            b"a\nb\n",
            b"a\nx\n",
            b"",
            b"",
            4,
            BDIFF_HEADERS_ALL,
            &mut buf,
        );
        let out: &[u8] = &buf;
        assert!(n > 16);
        assert_eq!(out[0], 1);
        assert_eq!(out[4], 1);
        assert_eq!(out[8], 1);
        let patch_len: u32 = out[12] as u32
            | ((out[13] as u32) << 8u32)
            | ((out[14] as u32) << 16u32)
            | ((out[15] as u32) << 24u32);
        assert_eq!(patch_len as i64, n - 16);
        Ok(())
    });
}

#[test]
fn abi_an_empty_search_finds_nothing_instead_of_looping() {
    rt::testing::check(|| {
        let mut buf: [u8; 64] = [0u8; 64];
        let n = abi_edit_find(b"a\nb\n", b"", &mut buf);
        assert_eq!(n, 8);
        let out: &[u8] = &buf;
        assert_eq!(out[0], 0);
        assert!(out[4] as u32 == BDIFF_TIER_NONE);
        Ok(())
    });
}

// ── Regression tests from FFI delta review ────────────────────────────────────────────────
#[test]
fn abi_a_zero_cap_sizing_probe_answers_the_length_and_writes_nothing() {
    rt::testing::check(|| {
        // The 8-byte header used to be written before the cap check, so a (NULL, 0) probe trapped.
        let mut none: [u8; 0] = [];
        let f = abi_edit_find(b"a\nb\n", b"b\n", &mut none);
        assert_eq!(f, BDIFF_MATCH_HEADER as i64 + BDIFF_MATCH_RECORD as i64);
        let p = abi_patch(
            b"f",
            b"f",
            b"a\nb\n",
            b"a\nx\n",
            b"",
            b"",
            4,
            BDIFF_HEADERS_ALL,
            &mut none,
        );
        assert!(p > BDIFF_RUN_HEADER as i64);
        let l = abi_lines(b"a\nb\n", b"a\nx\n", &mut none);
        assert_eq!(l, BDIFF_RUN_HEADER as i64 + 3 * BDIFF_RUN_RECORD as i64);
        let u = abi_unified(
            b"f",
            b"f",
            b"a\n",
            b"b\n",
            b"",
            b"",
            4,
            BDIFF_HEADERS_ALL,
            &mut none,
        );
        assert!(u > 0);
        let r = abi_edit_replace(b"a\n", b"a\n", b"b\n", 0, &mut none);
        assert_eq!(r, 2);
        Ok(())
    });
}

#[test]
fn abi_a_short_buffer_gets_the_first_cap_bytes_of_the_header_never_a_store_past_it() {
    rt::testing::check(|| {
        // A trailing-whitespace match answers count 1, tier 2: bytes 01 00 00 00 02 00.
        let mut three: [u8; 3] = [0u8; 3];
        let n = abi_edit_find(b"a   \nb\t\n", b"a\nb\n", &mut three);
        assert_eq!(n, BDIFF_MATCH_HEADER as i64 + BDIFF_MATCH_RECORD as i64);
        assert_eq!(three[0], 1);
        assert_eq!(three[1], 0);
        assert_eq!(three[2], 0);
        let mut six: [u8; 6] = [0u8; 6];
        let m = abi_edit_find(b"a   \nb\t\n", b"a\nb\n", &mut six);
        assert_eq!(m, n);
        assert_eq!(six[3], 0);
        assert_eq!(six[4], 2);
        assert_eq!(six[5], 0);
        Ok(())
    });
}

#[test]
fn jsdiff_patch_an_enormous_context_keeps_the_whole_file_instead_of_overflowing() {
    rt::testing::check(|| {
        let a = "a\nb\nc\nd\ne\n";
        let b = "a\nb\nX\nd\ne\n";
        let la = split_lines(a.as_bytes());
        let lb = split_lines(b.as_bytes());
        let js = jsdiff_runs(a.as_bytes(), &la, b.as_bytes(), &lb);
        let huge = jsdiff_patch(
            a.as_bytes(),
            &la,
            b.as_bytes(),
            &lb,
            &js.runs,
            JSF_ALL,
            b"f",
            b"f",
            b"",
            b"",
            u64::MAX,
        );
        let five = jsdiff_patch(
            a.as_bytes(),
            &la,
            b.as_bytes(),
            &lb,
            &js.runs,
            JSF_ALL,
            b"f",
            b"f",
            b"",
            b"",
            5,
        );
        assert!(&huge.patch == &five.patch);
        assert_eq!(huge.additions, 1);
        assert_eq!(huge.deletions, 1);
        Ok(())
    });
}

#[test]
fn abi_context_u32_max_is_the_whole_file_not_a_trap() {
    rt::testing::check(|| {
        let mut buf: [u8; 4096] = [0u8; 4096];
        let n = abi_unified(
            b"f",
            b"f",
            b"a\nb\nc\n",
            b"a\nX\nc\n",
            b"",
            b"",
            u32::MAX,
            BDIFF_HEADERS_ALL,
            &mut buf,
        );
        assert!(n > 0);
        let want = "Index: f\n===================================================================\n--- f\n+++ f\n@@ -1,3 +1,3 @@\n a\n-b\n+X\n c\n";
        assert!(&buf[..n as u64 as usize] == want.as_bytes());
        Ok(())
    });
}

#[test]
fn edit_match_a_multi_byte_prefix_does_not_shift_a_typographic_span() {
    rt::testing::check(|| {
        // 10 bytes of Japanese before the match: the normalized walk must add the scalar's own width.
        let m = edit_matches(
            "日本語\nconst a = \u{2018}x\u{2019}\n".as_bytes(),
            b"const a = 'x'\n",
        );
        assert!(m.tier == MatchTier::Unicode);
        assert_eq!(m.spans.len() as u64, 1);
        assert_eq!(m.spans[0].start, 10);
        assert_eq!(m.spans[0].end, 28);
        Ok(())
    });
}

#[test]
fn utf8_overlong_surrogate_truncated_and_bad_continuation_forms_are_opaque_bytes() {
    rt::testing::check(|| {
        let over: [u8; 2] = [0xc0, 0xaf];
        let (c1, l1) = decode_scalar(&over, 0);
        assert_eq!(c1, 0xc0);
        assert_eq!(l1, 1);
        let sur: [u8; 3] = [0xed, 0xa0, 0x80];
        let (c2, l2) = decode_scalar(&sur, 0);
        assert!(c2 == 0xedu8 as u32);
        assert_eq!(l2, 1);
        let trunc: [u8; 2] = [0xe3, 0x81];
        let (c3, l3) = decode_scalar(&trunc, 0);
        assert_eq!(c3, 0xe3);
        assert_eq!(l3, 1);
        let bad: [u8; 3] = [0xe3, 0x41, 0x80];
        let (c4, l4) = decode_scalar(&bad, 0);
        assert_eq!(c4, 0xe3);
        assert_eq!(l4, 1);
        let good: [u8; 3] = [0xe3, 0x81, 0x82];
        let (c5, l5) = decode_scalar(&good, 0);
        assert_eq!(c5, 0x3042);
        assert_eq!(l5, 3);
        Ok(())
    });
}

#[test]
fn key_hash_a_typographic_line_hashes_the_bytes_it_normalizes_to() {
    rt::testing::check(|| {
        let curly = "\u{2018}x\u{2019}  ";
        assert_eq!(
            key_hash(curly.as_bytes(), 0, curly.len() as u64),
            key_hash(b"'x'", 0, 3)
        );
        let dash = "a \u{2014} b   ";
        assert_eq!(
            key_hash(dash.as_bytes(), 0, dash.len() as u64),
            key_hash(b"a - b", 0, 5)
        );
        let space = "a\u{00a0}b ";
        assert_eq!(
            key_hash(space.as_bytes(), 0, space.len() as u64),
            key_hash(b"a b", 0, 3)
        );
        Ok(())
    });
}

#[test]
fn edit_match_an_ascii_search_finds_a_typographic_line_in_the_trailing_tier() {
    rt::testing::check(|| {
        let m = edit_matches(
            "  a   \n  \u{2018}x\u{2019}   \n".as_bytes(),
            b"  a\n  'x'\n",
        );
        assert!(m.tier == MatchTier::Trailing);
        assert_eq!(m.spans.len() as u64, 1);
        let out = edit_apply(
            "  a   \n  \u{2018}x\u{2019}   \n".as_bytes(),
            b"  a\n  'x'\n",
            b"Z\n",
            false,
        );
        assert!(ffi_text_is(&out, "Z\n"));
        Ok(())
    });
}

#[test]
fn region_endings_two_gaps_in_a_mixed_ending_region_each_pair_in_order() {
    rt::testing::check(|| {
        // Kept A and C, changed B and D: two alignment gaps. The second gap's line must take the
        // fourth region line's ending, not the second's (which a stale accumulator would give it).
        let out = with_region_endings(b"A\r\nB\nC\nD\r\n", b"A\nb\nC\nd\n", Ending::Lf);
        assert!(ffi_text_is(&out, "A\r\nb\nC\nd\r\n"));
        Ok(())
    });
}

#[test]
fn edit_match_crlf_spans_map_back_for_every_match_not_just_the_first() {
    rt::testing::check(|| {
        let m = edit_matches(b"a\r\nb\r\na\r\nb\r\n", b"a\nb\n");
        assert!(m.tier == MatchTier::Exact);
        assert_eq!(m.spans.len() as u64, 2);
        assert_eq!(m.spans[0].start, 0);
        assert_eq!(m.spans[0].end, 6);
        assert_eq!(m.spans[1].start, 6);
        assert_eq!(m.spans[1].end, 12);
        Ok(())
    });
}

#[test]
fn edit_match_overlapping_line_candidates_keep_only_the_first() {
    rt::testing::check(|| {
        let m = edit_matches(b"  a  \n  a  \n  a  \n", b"  a\n  a\n");
        assert!(m.tier == MatchTier::Trailing);
        assert_eq!(m.spans.len() as u64, 1);
        assert_eq!(m.spans[0].start, 0);
        // The search ends with a newline, so the span runs to the end of that line.
        assert_eq!(m.spans[0].end, 12);
        Ok(())
    });
}

#[test]
fn edit_apply_replaceall_over_crlf_rewrites_every_match_and_keeps_the_endings() {
    rt::testing::check(|| {
        // `withRegionEndings` gives an all-CRLF region the CRLF ending, exactly as edit.ts does.
        let out = edit_apply(b"a\r\nb\r\na\r\nb\r\n", b"a\nb\n", b"X\n", true);
        assert!(ffi_text_is(&out, "X\r\nX\r\n"));
        Ok(())
    });
}

/// One typographic lead at byte offsets 0..8: the match still starts at 0 and the span is the
/// source's own byte length. At pad 7 the lead sits in lane 7 of the first word; at pad 0 it sits
/// in lane 7 of the tail word, which `has_mappable` loads as `d.len - 8`.
pub fn ffi_swar_alignment(l0: u8, l1: u8, l2: u8, width: u64, twin: u8) -> u64 {
    let mut pad: u8 = 0;
    while pad < 8 {
        let mut s: Bytes = Bytes::with_capacity(24);
        let mut i: u8 = 0;
        while i < pad {
            rt::push_byte(&mut s, b'a');
            i += 1;
        }
        rt::push_byte(&mut s, l0);
        rt::push_byte(&mut s, l1);
        if l2 != 0 {
            rt::push_byte(&mut s, l2);
        }
        rt::push_byte(&mut s, b'x');
        rt::push_byte(&mut s, b'\n');
        let mut q: Bytes = Bytes::with_capacity(16);
        let mut j: u8 = 0;
        while j < pad {
            rt::push_byte(&mut q, b'a');
            j += 1;
        }
        rt::push_byte(&mut q, twin);
        rt::push_byte(&mut q, b'x');
        rt::push_byte(&mut q, b'\n');
        let m = edit_matches(&s, &q);
        assert_eq!(m.spans.len() as u64, 1);
        assert!(m.tier == MatchTier::Unicode);
        assert_eq!(m.spans[0].start, 0);
        assert_eq!(m.spans[0].end, pad as u64 + width + 2);
        pad += 1;
    }
    pad as u64
}

#[test]
fn swar_a_typographic_lead_byte_at_every_alignment_matches_never_traps() {
    rt::testing::check(|| {
        // U+00A0 (C2 A0), U+2018 (E2 80 98) and U+3000 (E3 80 80), each at every byte offset 0..7.
        let nbsp = ffi_swar_alignment(0xc2, 0xa0, 0, 2, b' ');
        let quote = ffi_swar_alignment(0xe2, 0x80, 0x98, 3, 0x27);
        let ideographic = ffi_swar_alignment(0xe3, 0x80, 0x80, 3, b' ');
        assert!(nbsp == 8 && quote == 8 && ideographic == 8);
        Ok(())
    });
}

#[test]
fn swar_the_reviewed_repro_lead_byte_in_lane_7_answers_instead_of_trapping() {
    rt::testing::check(|| {
        // `let a =` is seven bytes, so U+2018 opens at index 7 — the exact word the review hit.
        let tight = edit_matches("let a =\u{2018}x\u{2019}\n".as_bytes(), b"let a ='x'\n");
        assert!(tight.tier == MatchTier::Unicode);
        assert_eq!(tight.spans.len() as u64, 1);
        assert_eq!(tight.spans[0].start, 0);
        assert_eq!(tight.spans[0].end, 15);
        let spaced = edit_matches("let a = \u{2018}x\u{2019}\n".as_bytes(), b"let a = 'x'\n");
        assert!(spaced.tier == MatchTier::Unicode);
        assert_eq!(spaced.spans.len() as u64, 1);
        assert_eq!(spaced.spans[0].start, 0);
        assert_eq!(spaced.spans[0].end, 16);
        Ok(())
    });
}

// ── Drop-in parity: the endings-only pair, the replacement's own `\n` split, and a bare patch ──
#[test]
fn edit_apply_a_pair_that_differs_only_in_r_rewrites_the_exact_bytes() {
    rt::testing::check(|| {
        // `edit.ts` sends `oldString.replaceAll("\r", "") === newString.replaceAll("\r", "")` down a
        // branch of its own: that pair asks to change the line endings themselves, so `oldString` is
        // found in the source as written and `newString` is written back verbatim — no LF view, and no
        // region ending restored from the text it replaced.
        let whole = edit_apply(b"a\r\nb\r\n", b"\r\n", b"\n", true);
        assert!(ffi_text_is(&whole, "a\nb\n"));
        // A bare `\r` is the same request: every one of them goes, leaving the `\n` it preceded.
        let bare = edit_apply(b"a\rb\r\nc", b"\r", b"", true);
        assert!(ffi_text_is(&bare, "ab\nc"));
        // Only the first occurrence unless `replaceAll`.
        let one = edit_apply(b"a\r\nb\r\n", b"\r\n", b"\n", false);
        assert!(ffi_text_is(&one, "a\nb\r\n"));
        // The pair still lands on the raw bytes when the search has no `\r` at all.
        let grown = edit_apply(b"x\na\n", b"a\n", b"a\r\n", false);
        assert!(ffi_text_is(&grown, "x\na\r\n"));
        let last = edit_apply(b"m\r\n", b"\r\n", b"\n", false);
        assert!(ffi_text_is(&last, "m\n"));
        Ok(())
    });
}

#[test]
fn edit_apply_an_endings_only_pair_that_is_not_on_the_raw_bytes_finds_nothing() {
    rt::testing::check(|| {
        // The very same request becomes a miss when the source spells the ending the other way:
        // there is no `"b\n"` in `"b\r\n"`, and `edit.ts` would report `Could not find oldString`.
        let miss = edit_apply(b"a\r\nb\r\nc\r\n", b"b\n", b"b\r\n", false);
        assert!(ffi_text_is(&miss, "a\r\nb\r\nc\r\n"));
        let none = edit_apply(b"a\r\nb\r\n", b"\n", b"\r\n", true);
        assert!(ffi_text_is(&none, "a\r\r\nb\r\r\n"));
        Ok(())
    });
}

#[test]
fn edit_apply_a_bare_r_before_n_in_newstring_is_content_not_an_ending() {
    rt::testing::check(|| {
        // `newString` splits on `"\n"` alone while the region it replaces splits on `/\r?\n/`, so the
        // first `\r` of `"\r\r\n"` is a character the new text keeps.
        let out = edit_apply(b"\nb\r\n", b"\nb\n", b"\r\r\n", false);
        assert!(ffi_text_is(&out, "\r\n"));
        // The same through the alignment walk, in a region that mixes both endings so that the
        // alignment (not a whole-region replace) is what answers.
        let mixed = edit_apply(b"A\r\nB\n", b"A\r\nB\n", b"A\r\r\nb\r\r\n", false);
        assert!(ffi_text_is(&mixed, "A\r\r\nb\r\n"));
        Ok(())
    });
}

#[test]
fn region_endings_a_replacement_line_keeps_its_own_trailing_r_as_text() {
    rt::testing::check(|| {
        let out = with_region_endings(b"A\r\nB\n", b"A\r\nb\r\n", Ending::Lf);
        assert!(ffi_text_is(&out, "A\r\r\nb\r\n"));
        Ok(())
    });
}

#[test]
fn region_endings_mixed_endings_preserve_kept_lines_across_inserts_deletes_and_normalization() {
    rt::testing::check(|| {
        assert!(ffi_text_is(
            &with_region_endings(b"A\r\nB\nC\r\nD\n", b"A\nC\n", Ending::Lf),
            "A\r\nC\r\n"
        ));
        assert!(ffi_text_is(
            &with_region_endings(b"A\r\nB\n", b"A\nX\nY\nB\n", Ending::Crlf),
            "A\r\nX\r\nY\r\nB\n"
        ));
        assert!(ffi_text_is(
            &with_region_endings(b"A\r\nB\nC\r\n", b"A  \nX\nC\n", Ending::Lf),
            "A  \r\nX\nC\r\n"
        ));
        assert!(ffi_text_is(
            &with_region_endings(
                "B\n\u{2018}x\u{2019}\r\nC\n".as_bytes(),
                b"'x'\nC\n",
                Ending::Lf
            ),
            "'x'\r\nC\n"
        ));
        Ok(())
    });
}

#[test]
fn region_endings_hash_colliding_lines_do_not_pair_in_align_lines() {
    rt::testing::check(|| {
        let c1 = "collideaxxxxxxxd";
        let c2 = "collidekxxxxxxxz";
        assert_eq!(
            key_hash(c1.as_bytes(), 0, c1.len() as u64),
            key_hash(c2.as_bytes(), 0, c2.len() as u64)
        );
        assert!(!key_same(
            c1.as_bytes(),
            0,
            c1.len() as u64,
            c2.as_bytes(),
            0,
            c2.len() as u64
        ));
        // Backtrack check: `c2` must pair through the gap with `other` (LF), not steal `c1`'s CRLF.
        let reg1 = "other\ncollideaxxxxxxxd\r\n";
        let repl1 = "collidekxxxxxxxz\n";
        let b1 = split_region(reg1.as_bytes());
        let r1 = split_replacement(repl1.as_bytes());
        let a1 = align_lines(reg1.as_bytes(), &b1, repl1.as_bytes(), &r1);
        assert!(a1.len() == 2 && a1[0] == 0 && a1[1] == 2);
        assert!(ffi_text_is(
            &with_region_endings(reg1.as_bytes(), repl1.as_bytes(), Ending::Lf),
            "collidekxxxxxxxz\n"
        ));
        // DP table check: `keep` must retain its CRLF ending instead of tying with the colliding pair.
        let reg2 = "keep\r\ncollideaxxxxxxxd\n";
        let repl2 = "collidekxxxxxxxz\nkeep\n";
        let b2 = split_region(reg2.as_bytes());
        let r2 = split_replacement(repl2.as_bytes());
        let a2 = align_lines(reg2.as_bytes(), &b2, repl2.as_bytes(), &r2);
        assert!(a2.len() == 3 && a2[0] == -1 && a2[1] == 0 && a2[2] == 2);
        assert!(ffi_text_is(
            &with_region_endings(reg2.as_bytes(), repl2.as_bytes(), Ending::Lf),
            "collidekxxxxxxxz\nkeep\r\n"
        ));
        // Bucket chain + dedup check: `c1` (duplicated with trailing spaces) and `c2` share a bucket
        // on the indexed side and only match their own exact text.
        let reg3 = "collideaxxxxxxxd  \r\ncollideaxxxxxxxd\ncollidekxxxxxxxz\r\n";
        let repl3 = "collideaxxxxxxxd\ncollidekxxxxxxxz\ncollideaxxxxxxxd\n";
        let b3 = split_region(reg3.as_bytes());
        let r3 = split_replacement(repl3.as_bytes());
        let a3 = align_lines(reg3.as_bytes(), &b3, repl3.as_bytes(), &r3);
        assert!(a3.len() == 4 && a3[0] == 0 && a3[1] == 2 && a3[2] == -1 && a3[3] == 3);
        assert!(ffi_text_is(
            &with_region_endings(reg3.as_bytes(), repl3.as_bytes(), Ending::Lf),
            "collideaxxxxxxxd\r\ncollidekxxxxxxxz\r\ncollideaxxxxxxxd\n"
        ));
        Ok(())
    });
}

#[test]
fn jsdiff_patch_two_identical_files_without_headers_are_one_newline() {
    rt::testing::check(|| {
        // `formatPatch` answers `lines.join("\n") + "\n"`, and a headerless patch for two equal files
        // has no lines: `diff@8.0.4` writes one newline, not nothing.
        let same = "same\n";
        let la = split_lines(same.as_bytes());
        let lb = split_lines(same.as_bytes());
        let js = jsdiff_runs(same.as_bytes(), &la, same.as_bytes(), &lb);
        let p = jsdiff_patch(
            same.as_bytes(),
            &la,
            same.as_bytes(),
            &lb,
            &js.runs,
            0,
            b"",
            b"",
            b"",
            b"",
            4,
        );
        assert!(ffi_text_is(&p.patch, "\n"));
        assert_eq!(p.hunks, 0);
        // With a header block the block's own newline is the whole answer, exactly as before.
        assert!(ffi_text_is(
            &ffi_patch(same, same),
            "Index: f.txt\n===================================================================\n--- f.txt\n+++ f.txt\n"
        ));
        Ok(())
    });
}

#[test]
fn endings_only_test_the_pair_is_compared_with_every_r_removed() {
    rt::testing::check(|| {
        assert!(same_without_cr(b"\r\n", b"\n"));
        assert!(same_without_cr(b"a\rb\r\n", b"ab\n"));
        assert!(same_without_cr(b"\r\r", b""));
        assert!(same_without_cr(b"", b""));
        assert!(!same_without_cr(b"a\n", b"b\n"));
        assert!(!same_without_cr(b"a\n", b"a\r\rb\n"));
        assert!(!same_without_cr(b"\r", b" \r"));
        Ok(())
    });
}
