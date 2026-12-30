//! `pkg/diff/compare_tests.blood`.
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_differ::*;
#[allow(unused_imports)]
use crate::tests_ffi::*;
#[allow(unused_imports)]
use crate::tests_merge3::*;
#[allow(unused_imports)]
use crate::tests_merge3_slide::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_patch_crlf::*;
use crate::*;

#[test]
fn context_changes_the_last_legal_alignment_of_an_ambiguous_trailing_blank() {
    rt::testing::check(|| {
        let a = "x\n\nA\n\n";
        let b = "x\n\n\nA\n\n\n";
        let zero = format_unified(a.as_bytes(), b.as_bytes(), "A", "B", 0);
        let one = format_unified(a.as_bytes(), b.as_bytes(), "A", "B", 1);
        assert!(&zero == b"--- A\n+++ B\n@@ -2,0 +3 @@\n+\n@@ -3,0 +5 @@\n+\n");
        assert!(&one == b"--- A\n+++ B\n@@ -2,3 +2,5 @@\n \n+\n A\n \n+\n");
        let all = format_unified(a.as_bytes(), b.as_bytes(), "A", "B", u64::MAX);
        let rebuilt = apply_unified(a.as_bytes(), &all)?;
        assert!(&rebuilt == b.as_bytes());
        Ok(())
    });
}

#[test]
fn a_lone_frequent_line_inside_a_rewrite_is_noise_unless_minimal_was_requested() {
    rt::testing::check(|| {
        let a = "x\nx\nx\na\ny\ny\ny\n";
        let b = "a\na\na\na\na\na\na\na\n";
        let standard = compare(
            a.as_bytes(),
            b.as_bytes(),
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            0,
        );
        let minimal = compare(
            a.as_bytes(),
            b.as_bytes(),
            Options {
                algorithm: Algorithm::Minimal,
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
            },
            0,
        );
        assert_eq!(standard.visible_stats(a.as_bytes(), b.as_bytes()).equal, 0);
        assert_eq!(minimal.visible_stats(a.as_bytes(), b.as_bytes()).equal, 1);
        Ok(())
    });
}

/// A small independent, quadratic longest-common-subsequence oracle.
pub(crate) fn lcs_length(a: &[u8], b: &[u8]) -> u64 {
    let x = split_lines(a);
    let y = split_lines(b);
    let mut row: Vec<u64> = vec![0u64; (y.len() + 1) as usize];
    for i in 0..x.len() {
        let mut previous: u64 = 0;
        for j in 0..y.len() {
            let above = row[(j + 1) as usize];
            row[(j + 1) as usize] = if x.same(a, i, &y, b, j) {
                previous + 1
            } else {
                row[j as usize].max(above)
            };
            previous = above;
        }
    }
    row[y.len() as usize]
}

#[test]
fn minimal_crossings_agree_with_lcs_on_skewed_rectangles_and_duplicate_lines() {
    rt::testing::check(|| {
        let mut ctx_mask: u64 = 0;
        let proof = rt::testing::property(
            "diff_minimal_matches_lcs",
            0x6469_6666_0001,
            160,
            |t: &mut Tape| {
                let max_b: u64 = t.uint_span(1, 53);
                let ctx: u64 = t.pick(8);
                ctx_mask |= 1u64 << ctx;
                let a = gen_doc_tape(t, 47, 3, DocStyle::Plain);
                let b = gen_doc_tape(t, max_b, 3, DocStyle::Plain);
                let c = compare(
                    &a,
                    &b,
                    Options {
                        algorithm: Algorithm::Minimal,
                        space: Space::Exact,
                        ignore_case: false,
                        ignore_blank: false,
                    },
                    ctx,
                );
                let got: u64 = c.visible_stats(&a, &b).equal;
                let want: u64 = lcs_length(&a, &b);
                t.show("ctx", ctx);
                t.show("got", got);
                t.show("want", want);
                got == want
            },
        );
        let () = proof;
        assert_eq!(ctx_mask, 0xFF);
        Ok(())
    });
}

#[test]
fn unified_suppressed_empty_context_round_trips_and_still_requires_real_base_lines() {
    rt::testing::check(|| {
        let a = "one\n\nold\n\nend\n";
        let b = "one\n\nnew\n\nend\n";
        let c = compare(
            a.as_bytes(),
            b.as_bytes(),
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let mut at: u64 = 0;
        let Some(h) = c.next(a.as_bytes(), b.as_bytes(), 3, &mut at) else {
            assert!(false);
            return Ok(());
        };
        let mut writer = Unified {
            step: 0,
            rows: Rows {
                done: 0,
                offset: 0,
                column: 0,
            },
        };
        let mut patch = Bytes::new();
        assert!(writer.push(
            &mut patch,
            a.as_bytes(),
            b.as_bytes(),
            &c,
            h,
            0,
            Presentation {
                suppress_blank_empty: true,
                color: false,
                expand_tabs: false,
                initial_tab: false
            },
            u64::MAX
        ));
        assert!(&patch == b"@@ -1,5 +1,5 @@\n one\n\n-old\n+new\n\n end\n");
        let applied = apply_unified(a.as_bytes(), &patch)?;
        assert!(&applied == b.as_bytes());
        assert!(matches!(
            apply_unified(b"one\nx\nold\n\nend\n", &patch),
            Err(_)
        ));
        assert!(matches!(
            apply_unified(a.as_bytes(), b"@@ -1,2 +1,2 @@\n one\n"),
            Err(_)
        ));
        assert!(matches!(
            apply_unified(
                a.as_bytes(),
                b"@@ -1,2 +1,2 @@\n one\n\n\\ No newline at end of file\n"
            ),
            Err(_)
        ));
        Ok(())
    });
}

#[test]
fn a_one_byte_drain_can_stop_inside_a_colored_line_but_never_repeat_a_leader_or_lose_an_eof_marker()
{
    rt::testing::check(|| {
        let a = "a\nx\tbbb\rA\nend";
        let b = "a\nnew\trow\nother";
        let c = compare(
            a.as_bytes(),
            b.as_bytes(),
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            1,
        );
        let mut at: u64 = 0;
        let Some(h) = c.next(a.as_bytes(), b.as_bytes(), 1, &mut at) else {
            assert!(false);
            return Ok(());
        };
        let mut writer = Unified {
            step: 0,
            rows: Rows {
                done: 0,
                offset: 0,
                column: 0,
            },
        };
        let mut chunk = Bytes::new();
        let mut all = Bytes::new();
        let p = Presentation {
            color: true,
            expand_tabs: true,
            initial_tab: false,
            suppress_blank_empty: false,
        };
        loop {
            let done = writer.push(&mut chunk, a.as_bytes(), b.as_bytes(), &c, h, 0, p, 1);
            assert!(!chunk.is_empty() && chunk.len() < 64);
            rt::push_bytes(&mut all, &chunk);
            chunk.clear();
            if done {
                break;
            }
            assert!(all.len() < 256);
        }
        assert!(&all == b"\x1b[36m@@ -1,3 +1,3 @@\x1b[0m\n a\n\x1b[31m-x       bbb\rA\x1b[0m\n\x1b[31m-end\x1b[0m\n\\ No newline at end of file\n\x1b[32m+new     row\x1b[0m\n\x1b[32m+other\x1b[0m\n\\ No newline at end of file\n");
        assert!(matches!(
            c.next(a.as_bytes(), b.as_bytes(), 1, &mut at),
            None
        ));
        Ok(())
    });
}

#[test]
fn patience_anchoring_keeps_unmoved_lines_on_a_large_moved_block_instead_of_replacing_the_middle() {
    rt::testing::check(|| {
        // 5000 unique lines with a 400-line block moved from [1000..1400) to after line 3800.
        let n: u64 = 5000;
        let mut a = Bytes::with_capacity((n * 24) as usize);
        let mut b = Bytes::with_capacity((n * 24) as usize);
        for i in 0..n {
            rt::push_bytes(
                &mut a,
                rt::text(&[&"unique_row_", &i, &"_payload\n"]).as_bytes(),
            );
        }
        for i in 0u64..1000 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"unique_row_", &i, &"_payload\n"]).as_bytes(),
            );
        }
        for i in 1400u64..3800 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"unique_row_", &i, &"_payload\n"]).as_bytes(),
            );
        }
        for i in 1000u64..1400 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"unique_row_", &i, &"_payload\n"]).as_bytes(),
            );
        }
        for i in 3800..n {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"unique_row_", &i, &"_payload\n"]).as_bytes(),
            );
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let stats = c.visible_stats(&a, &b);
        assert!(stats.equal == n - 400 && stats.added == 400 && stats.deleted == 400);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let rebuilt = apply_unified(&a, &patch)?;
        assert!(&rebuilt == &b);
        Ok(())
    });
}

#[test]
fn histogram_sub_box_splitting_aligns_a_moved_block_even_when_zero_lines_are_unique() {
    rt::testing::check(|| {
        // Every line appears twice in both files (zero unique lines -> Patience finds 0 anchors ->
        // Histogram splits around low-occurrence runs instead of quadratic Myers / full replacement).
        let mut a = Bytes::with_capacity(32768);
        let mut b = Bytes::with_capacity(32768);
        // Build 300 pairs (600 lines): [0..100), [100..200), [200..300) repeated twice, then move [100..160).
        for rep in 0u64..2 {
            for i in 0u64..300 {
                rt::push_bytes(
                    &mut a,
                    rt::text(&[&"dup_token_line_", &i, &"_body\n"]).as_bytes(),
                );
            }
            let _ = rep;
        }
        for i in 0u64..100 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"dup_token_line_", &i, &"_body\n"]).as_bytes(),
            );
        }
        for i in 160u64..300 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"dup_token_line_", &i, &"_body\n"]).as_bytes(),
            );
        }
        for i in 100u64..160 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"dup_token_line_", &i, &"_body\n"]).as_bytes(),
            );
        }
        for i in 0u64..300 {
            rt::push_bytes(
                &mut b,
                rt::text(&[&"dup_token_line_", &i, &"_body\n"]).as_bytes(),
            );
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let stats = c.visible_stats(&a, &b);
        assert!(stats.equal == 540 && stats.added == 60 && stats.deleted == 60);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let rebuilt = apply_unified(&a, &patch)?;
        assert!(&rebuilt == &b);
        Ok(())
    });
}

#[test]
fn sync_range_handles_scattered_edits_and_missing_trailing_newline_across_4096_lines() {
    rt::testing::check(|| {
        let n: u64 = 4500;
        let mut a = Bytes::with_capacity((n * 24) as usize);
        let mut b = Bytes::with_capacity((n * 24) as usize);
        for i in 0..n {
            let nl = if i + 1 == n { "" } else { "\n" };
            rt::push_bytes(
                &mut a,
                rt::text(&[&"line_", &i, &"_content_data", &nl]).as_bytes(),
            );
            if i == 100 || i == 2200 || i == 4300 {
                rt::push_bytes(
                    &mut b,
                    rt::text(&[&"line_", &i, &"_EDITED_data\n"]).as_bytes(),
                );
                rt::push_bytes(
                    &mut b,
                    rt::text(&[&"line_", &i, &"_EXTRA_row\n"]).as_bytes(),
                );
            } else if i == 1500 {
            } else if i + 1 == n {
                rt::push_bytes(
                    &mut b,
                    rt::text(&[&"line_", &i, &"_content_data\n"]).as_bytes(),
                );
            } else {
                rt::push_bytes(
                    &mut b,
                    rt::text(&[&"line_", &i, &"_content_data\n"]).as_bytes(),
                );
            }
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let stats = c.visible_stats(&a, &b);
        assert!(stats.deleted == 5 && stats.added == 7);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let rebuilt = apply_unified(&a, &patch)?;
        assert!(&rebuilt == &b);
        Ok(())
    });
}

#[test]
fn compare_pretrimmed_keeps_trailing_context_on_mid_file_pure_insertion_before_repeated_suffix() {
    rt::testing::check(|| {
        let mut a = Bytes::with_capacity(16384);
        let mut b = Bytes::with_capacity(16384);
        for i in 0u64..1600 {
            rt::push_bytes(&mut a, rt::text(&[&"u", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut b, rt::text(&[&"u", &i, &"\n"]).as_bytes());
        }
        rt::push_bytes(&mut a, "old\n".as_bytes());
        rt::push_bytes(&mut b, "new\n".as_bytes());
        for i in 1601u64..1650 {
            rt::push_bytes(&mut a, rt::text(&[&"u", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut b, rt::text(&[&"u", &i, &"\n"]).as_bytes());
        }
        for _ in 0u64..200 {
            rt::push_bytes(&mut a, "rep\n".as_bytes());
        }
        for _ in 0u64..227 {
            rt::push_bytes(&mut b, "rep\n".as_bytes());
        }
        for i in 0u64..200 {
            rt::push_bytes(&mut a, rt::text(&[&"v", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut b, rt::text(&[&"v", &i, &"\n"]).as_bytes());
        }
        for &alg in [Algorithm::Standard, Algorithm::Minimal].iter() {
            let opts = Options {
                algorithm: alg,
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
            };
            let w = window(&a, &b, context_gap(3));
            let aw = &(&a)[w.start as usize..w.a_end as usize];
            let bw = &(&b)[w.start as usize..w.b_end as usize];
            let c = compare_pretrimmed(aw, bw, opts, w, 3);
            let mut at: u64 = 0;
            let mut last = Section {
                from: 0,
                to: 0,
                a0: 0,
                a1: 0,
                b0: 0,
                b1: 0,
            };
            while let Some(h) = c.next(aw, bw, 3, &mut at) {
                last = h;
            }
            // Must have 3 leading AND 3 trailing context lines (never trail == 0 mid-file!).
            assert!(last.a1 - last.a0 == 6 && last.b1 - last.b0 == 33);
        }
        Ok(())
    });
}

#[test]
fn low_entropy_20k_line_file_with_a_moved_unique_or_rare_line_stays_close_to_minimal_edits() {
    rt::testing::check(|| {
        let toks: [Str; 5] = [
            Str::lit("x\n"),
            Str::lit("y\n"),
            Str::lit("{\n"),
            Str::lit("}\n"),
            Str::lit("return\n"),
        ];
        for &rare_count in [1u64, 2u64].iter() {
            let mut a = Bytes::with_capacity(65536);
            let mut b = Bytes::with_capacity(65536);
            let mut rng: Rng = rt::rand::seeded(123456789 + rare_count);
            let mut rows: Vec<u64> = Vec::with_capacity(20000);
            for _ in 0u64..20000 {
                rows.push(rng.below(5));
            }
            for i in 0u64..20000 {
                if i >= 10016 && i < 10016 + rare_count {
                    rt::push_bytes(&mut a, "rare_marker\n".as_bytes());
                } else {
                    rt::push_bytes(&mut a, toks[rows[i as usize] as usize].as_bytes());
                }
            }
            for i in 0u64..10 {
                rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
            }
            for _ in 0..rare_count {
                rt::push_bytes(&mut b, "rare_marker\n".as_bytes());
            }
            for k in 0u64..30 {
                rt::push_bytes(&mut b, toks[(k % 5) as usize].as_bytes());
            }
            for i in 10u64..20000 {
                rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
            }
            let c = compare(
                &a,
                &b,
                Options {
                    space: Space::Exact,
                    ignore_case: false,
                    ignore_blank: false,
                    algorithm: Algorithm::Standard,
                },
                3,
            );
            let stats = c.visible_stats(&a, &b);
            // Must NOT delete and re-add 10,000 lines for a single moved rare marker!
            assert!(stats.deleted < 200 && stats.added < 200);
            let patch = format_unified(&a, &b, "a", "b", 3);
            let rebuilt = apply_unified(&a, &patch)?;
            assert!(&rebuilt == &b);
        }
        Ok(())
    });
}

#[test]
fn histogram_skips_overflowed_64_low_entropy_tokens_so_a_20k_line_5_token_block_move_stays_exact() {
    rt::testing::check(|| {
        let toks: [Str; 5] = [
            Str::lit("x\n"),
            Str::lit("y\n"),
            Str::lit("{\n"),
            Str::lit("}\n"),
            Str::lit("return\n"),
        ];
        let mut a = Bytes::with_capacity(65536);
        let mut b = Bytes::with_capacity(65536);
        let mut rng: Rng = rt::rand::seeded(18000061);
        let mut rows: Vec<u64> = Vec::with_capacity(20000);
        for _ in 0u64..20000 {
            rows.push(rng.below(5));
        }
        for i in 0u64..20000 {
            rt::push_bytes(&mut a, toks[rows[i as usize] as usize].as_bytes());
        }
        // Move 525 lines from [16950..17475) to line 345 (exact shape that hit c == HIST_MAX_CHAIN + 1).
        for i in 0u64..345 {
            rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
        }
        for i in 16950u64..17475 {
            rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
        }
        for i in 345u64..16950 {
            rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
        }
        for i in 17475u64..20000 {
            rt::push_bytes(&mut b, toks[rows[i as usize] as usize].as_bytes());
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let stats = c.visible_stats(&a, &b);
        assert!(stats.deleted <= 550 && stats.added <= 550);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let rebuilt = apply_unified(&a, &patch)?;
        assert!(&rebuilt == &b);
        Ok(())
    });
}

#[test]
fn eight_moved_blocks_on_a_four_symbol_alphabet_do_not_lock_in_expensive_resync_jumps() {
    rt::testing::check(|| {
        // The shortest script changes 680 lines. Greedily following every
        // matching 32-line run used to change 2036 lines on the same pair.
        let mut seed: u64 = 119;
        let symbols: [Str; 4] = [
            Str::lit("a\n"),
            Str::lit("b\n"),
            Str::lit("c\n"),
            Str::lit("d\n"),
        ];
        let mut rows: Vec<u64> = Vec::with_capacity(2000);
        let mut a = Bytes::new();
        for _ in 0u64..2000 {
            // Iterate SplitMix64 (feeding output back as seed) to preserve the exact 680-line fixture.
            seed = rt::rand::splitmix_word(seed, 0);
            let sym: u64 = seed & 3;
            rows.push(sym);
            rt::push_bytes(&mut a, symbols[sym as usize].as_bytes());
        }
        for _ in 0u64..8 {
            seed = rt::rand::splitmix_word(seed, 0);
            let start = seed % 1901;
            seed = rt::rand::splitmix_word(seed, 0);
            let dest = seed % 1901;
            let block = rows[start as usize..(start + 100) as usize].to_vec();
            for _ in 0u64..100 {
                let _ = remove_at(&mut rows, start)?;
            }
            for i in 0u64..100 {
                insert_at(&mut rows, dest + i, block[i as usize])?;
            }
        }
        let mut b = Bytes::new();
        for &row in rows.iter() {
            rt::push_bytes(&mut b, symbols[row as usize].as_bytes());
        }
        let c = compare(
            &a,
            &b,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        let counts = c.visible_stats(&a, &b);
        assert!(counts.added + counts.deleted <= 800);
        let patch = format_unified(&a, &b, "a", "b", 3);
        let rebuilt = apply_unified(&a, &patch)?;
        assert!(&rebuilt == &b);
        Ok(())
    });
}

#[test]
fn compare_pretrimmed_resets_edge_horizons_when_they_exceed_slice_line_counts() {
    rt::testing::check(|| {
        let mut big_a = Bytes::new();
        let mut big_b = Bytes::new();
        for i in 0u64..30 {
            rt::push_bytes(&mut big_a, rt::text(&[&"p", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut big_b, rt::text(&[&"p", &i, &"\n"]).as_bytes());
        }
        rt::push_bytes(&mut big_a, "old\n".as_bytes());
        rt::push_bytes(&mut big_b, "new\n".as_bytes());
        for i in 0u64..30 {
            rt::push_bytes(&mut big_a, rt::text(&[&"s", &i, &"\n"]).as_bytes());
            rt::push_bytes(&mut big_b, rt::text(&[&"s", &i, &"\n"]).as_bytes());
        }
        let w = window(&big_a, &big_b, 20);
        assert!(w.lead == 20 && w.trail == 20);
        let c1 = compare_pretrimmed(
            b"x\n",
            b"y\n",
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            w,
            0,
        );
        let s1 = c1.visible_stats(b"x\n", b"y\n");
        assert!(c1.changed(b"x\n", b"y\n") && s1.deleted == 1 && s1.added == 1 && s1.equal == 0);
        let c2 = compare_pretrimmed(
            b"",
            b"",
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            w,
            0,
        );
        assert!(!c2.changed(b"", b""));
        let c3 = compare_pretrimmed(
            b"a\nb\n",
            b"a\nb\n",
            Options {
                space: Space::All,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            w,
            0,
        );
        let s3 = c3.visible_stats(b"a\nb\n", b"a\nb\n");
        assert!(!c3.changed(b"a\nb\n", b"a\nb\n") && s3.equal == 2);
        let huge = Window {
            start: 0,
            a_end: 0,
            b_end: 0,
            base: 0,
            lead: u64::MAX,
            trail: u64::MAX,
        };
        let c4 = compare_pretrimmed(
            b"x\n",
            b"y\n",
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            huge,
            0,
        );
        let s4 = c4.visible_stats(b"x\n", b"y\n");
        assert!(s4.deleted == 1 && s4.added == 1);
        Ok(())
    });
}

#[test]
fn compare_shares_prefix_and_suffix_starts_across_4_kib_edges_and_same_lines_handles_simd_boundaries()
 {
    rt::testing::check(|| {
        let mut a = Bytes::new();
        let mut b_short = Bytes::new();
        let mut b_del = Bytes::new();
        for i in 0..300u64 {
            let ln = rt::text(&[&"pref_line_", &i, &"_padding_text\n"]);
            rt::push_bytes(&mut a, ln.as_bytes());
            rt::push_bytes(&mut b_short, ln.as_bytes());
            rt::push_bytes(&mut b_del, ln.as_bytes());
        }
        rt::push_bytes(
            &mut a,
            "removed_long_middle_line_1\nremoved_long_middle_line_2\n".as_bytes(),
        );
        rt::push_bytes(&mut b_short, "x\n".as_bytes());
        for i in 0..300u64 {
            let ln = rt::text(&[&"suff_line_", &i, &"_padding_text\n"]);
            rt::push_bytes(&mut a, ln.as_bytes());
            rt::push_bytes(&mut b_short, ln.as_bytes());
            rt::push_bytes(&mut b_del, ln.as_bytes());
        }
        rt::push_bytes(&mut a, "tail_no_nl".as_bytes());
        rt::push_bytes(&mut b_short, "tail_no_nl".as_bytes());
        rt::push_bytes(&mut b_del, "tail_no_nl".as_bytes());
        let cs = compare(
            &a,
            &b_short,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        assert!(&cs.right == &split_starts(&b_short));
        assert!(&cs.left == &split_starts(&a));
        let cd = compare(
            &a,
            &b_del,
            Options {
                space: Space::Exact,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            3,
        );
        assert!(&cd.right == &split_starts(&b_del));
        let ci = compare(
            &a,
            &a,
            Options {
                space: Space::All,
                ignore_case: true,
                ignore_blank: false,
                algorithm: Algorithm::Standard,
            },
            u64::MAX,
        );
        assert!(!ci.changed(&a, &a) && &ci.right == &ci.left);
        assert!(same_lines(
            &a,
            &a,
            Options {
                space: Space::All,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(!same_lines(
            &a,
            &b_short,
            Options {
                space: Space::Trailing,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(same_lines(
            b"alpha\nbeta  \t\ngamma",
            b"alpha\nbeta\ngamma  ",
            Options {
                space: Space::Trailing,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(same_lines(
            b"ALPHA\nbeta   \n",
            b"alpha\nbeta\n",
            Options {
                space: Space::Trailing,
                ignore_case: true,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        assert!(same_lines(
            b"a  b\ncd\n",
            b"a b\ncd   \n",
            Options {
                space: Space::Change,
                ignore_case: false,
                ignore_blank: false,
                algorithm: Algorithm::Standard
            }
        ));
        Ok(())
    });
}
