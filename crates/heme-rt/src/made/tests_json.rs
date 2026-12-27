//! Translated from `std.tests.json`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json_tests.blood
#[test]
#[cfg(test)]
fn stop_at_and_skip_ws_match_bytewise_scans_across_all_256_bytes_lanes_and_newline_tails() {
    rt::testing::check(|| {
        let mut w = rt::json_tests::make_b(&rt::json_tests::rep("a", 16));
        for lane in 0u64..8 {
            for b in 0u64..256 {
                let byte = b as u8;
                for k in 0u64..16 {
                    w[k as usize] = if k == lane { byte } else { b'a' };
                }
                assert_eq!(
                    rt::json::stop_at(&w, 0),
                    (if rt::json_tests::ref_stop(byte) {
                        lane
                    } else {
                        16
                    })
                );
                for k in 0u64..16 {
                    w[k as usize] = if k == 8 + lane { byte } else { 0x7f };
                }
                assert_eq!(
                    rt::json::stop_at(&w, 0),
                    (if rt::json_tests::ref_stop(byte) {
                        8 + lane
                    } else {
                        16
                    })
                );
            }
        }
        assert_eq!(rt::json::stop_at(&w, 16), 16);
        assert_eq!(rt::json::stop_at(&w, 20), 16);
        w[13] = b'"';
        assert_eq!(rt::json::stop_at(&w, 11), 13);
        for sp in 0u64..41 {
            let s = rt::json_tests::rep(" ", sp);
            for pad in 0u64..35 {
                assert_eq!(
                    rt::json::skip_ws(
                        rt::text(&[&"\n", &s, &"{", &rt::json_tests::rep("x", pad)]).as_bytes(),
                        0
                    ),
                    1 + sp
                );
            }
            for &ctrl in [0x00u8, 0x01, 0x0b, 0x1f].iter() {
                assert_eq!(
                    rt::json::skip_ws(
                        &rt::json_tests::wrap_b(
                            &rt::text(&[&"\n", &s]),
                            ctrl,
                            &rt::json_tests::rep(" ", 32)
                        ),
                        0
                    ),
                    1 + sp
                );
            }
            let mut mix = rt::json_tests::make_b("abc\n");
            for i in 0..sp {
                rt::push_byte(&mut mix, if i % 3 == 0 { b' ' } else { b'\t' });
            }
            for &stop in [0x0bu8, 0x0c, b'x', 0x80].iter() {
                assert_eq!(
                    rt::json::skip_ws(
                        &rt::json_tests::wrap_b(
                            &bytes_to_str(&mix)?,
                            stop,
                            &rt::json_tests::rep("\t", 32)
                        ),
                        3
                    ),
                    sp + 4
                );
            }
            assert_eq!(
                rt::json::skip_ws(
                    rt::text(&[&"\n", &s, &"\t\r\n   1", &rt::json_tests::rep("0", 32)]).as_bytes(),
                    0
                ),
                7 + sp
            );
            assert_eq!(
                rt::json::skip_ws(rt::text(&[&"\n", &s]).as_bytes(), 0),
                1 + sp
            );
        }
        assert_eq!(
            rt::json::skip_ws(
                &rt::json_tests::wrap_b("\n    ", 0x80, &rt::json_tests::rep(" ", 32)),
                0
            ),
            5
        );
        assert_eq!(rt::json::skip_ws(b"abc\n", 3), 4);
        Ok(())
    });
}

// std/json_tests.blood
#[test]
#[cfg(test)]
fn scanners_match_bytewise_references_on_random_byte_buffers_and_alignments() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let alpha: [u8; 16] = [
            b' ', b'\t', b'\n', b'\r', 0x00, 0x0b, 0x0c, 0x1f, b'"', b'\\', b'a', b'0', 0x7f, 0x80,
            0xc3, 0xff,
        ];
        for _ in 0u64..120 {
            let n = t.pick(96);
            let mut b = Bytes::with_capacity(n as usize);
            for _ in 0..n {
                rt::push_byte(&mut b, alpha[t.pick(alpha.len() as u64) as usize]);
            }
            let v = &b[..];
            let from = t.pick(n + 5);
            let mut ws = from;
            while ws < n && rt::json_tests::ref_ws(v[ws as usize]) {
                ws += 1;
            }
            let mut st = from.min(n);
            while st < n && !rt::json_tests::ref_stop(v[st as usize]) {
                st += 1;
            }
            let mut es = from.min(n);
            while es < n && !rt::json_tests::ref_esc(v[es as usize]) {
                es += 1;
            }
            assert_eq!(rt::json::skip_ws(v, from), ws);
            assert_eq!(rt::json::stop_at(v, from), st);
            assert_eq!(rt::json::find_escape(v, from), es);
            let mut at = from;
            let tok = rt::json::lex(v, &mut at);
            if ws >= n {
                assert!(matches!(tok, rt::json::Token::End));
                assert_eq!(at, ws);
            } else if matches!(tok, rt::json::Token::Other) {
                assert_eq!(at, ws);
            } else {
                assert!(at > ws);
                assert!(at <= n);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/json_tests.blood
#[test]
#[cfg(test)]
fn rfc_8259_whitespace_control_bytes_and_literal_boundaries_hold_across_decoders() {
    rt::testing::check(|| {
        assert_eq!(rt::json::skip_ws(&[32, 9, 10, 13, 32, 120], 0), 5);
        assert_eq!(rt::json::decode::<i64>(" \t\r\n42 \t\r\n")?, 42);
        assert_eq!(&*rt::json_tests::back("[1,\t2]")?, "[1,2]");
        for &b in rt::json_tests::BAD_WS.iter() {
            let ln = rt::json_tests::wrap_b("", b, "1");
            let tn = rt::json_tests::wrap_b("1", b, "");
            assert_eq!(rt::json::skip_ws(&ln, 0), 0);
            rt::json_tests::assert_refuse_lex(&ln);
            rt::json_tests::assert_refuse_lex(&tn);
            rt::json_tests::bad_from0::<i64>(&tn);
            rt::json_tests::bad_dec::<i64>(&ln);
            rt::json_tests::bad_dec::<u64>(&ln);
            rt::json_tests::bad_dec::<f64>(&ln);
            rt::json_tests::bad_dec::<Number>(&ln);
            rt::json_tests::bad_dec::<bool>(&rt::json_tests::wrap_b("", b, "true"));
            rt::json_tests::bad_dec::<Vec<i64>>(&rt::json_tests::wrap_b("[1,", b, "2]"));
            for (pre, post) in [
                (Str::new(), Str::lit("\"a\"")),
                (Str::lit("\"a\""), Str::new()),
            ]
            .iter()
            {
                rt::json_tests::bad_dec::<Str>(&rt::json_tests::wrap_b(pre, b, post));
            }
            for (pre, post) in [
                (Str::lit("1"), Str::new()),
                (Str::new(), Str::lit("1")),
                (Str::lit("[1,"), Str::lit("2]")),
                (Str::lit("{\"a\""), Str::lit(":1}")),
                (Str::lit("[true"), Str::lit("]")),
                (Str::lit("[null"), Str::lit("]")),
            ]
            .iter()
            {
                rt::json_tests::bad_dec::<Value>(&rt::json_tests::wrap_b(pre, b, post));
            }
        }
        for raw in [
            rt::json_tests::wrap_bs("", &[0xc2, 0xa0], "1"),
            rt::json_tests::wrap_bs("", &[0xef, 0xbb, 0xbf], "1"),
        ]
        .iter()
        {
            assert_eq!(rt::json::skip_ws(raw, 0), 0);
            rt::json_tests::assert_refuse_lex(raw);
        }
        for c in 0u64..32 {
            for raw in [
                rt::json_tests::wrap_b("\"a", c as u8, "b\""),
                rt::json_tests::wrap_b("\"\\", c as u8, "\""),
            ]
            .iter()
            {
                rt::json_tests::assert_refuse_lex(raw);
                rt::json_tests::bad_dec::<Str>(raw);
            }
        }
        let del_ok = rt::json::decode_bytes::<Str>(&rt::json_tests::wrap_b("\"a", 0x7f, "b\""))?;
        assert_eq!(del_ok.len() as u64, 3);
        assert_eq!(del_ok.as_bytes()[1], 0x7f);
        for &lit in [
            "truefalse",
            "true1",
            "false0",
            "nullx",
            "true\u{000b}",
            "false\u{000c}",
            "null\u{000b}",
        ]
        .iter()
        {
            rt::json_tests::assert_refuse_lex(lit.as_bytes());
        }
        for &lit in ["nullx", "null\u{000b}"].iter() {
            rt::json_tests::bad_from0::<Option<i64>>(lit.as_bytes());
        }
        for &d in rt::json_tests::OK_DELIMS.iter() {
            assert!(matches!(
                rt::json_tests::lex_at(&rt::json_tests::wrap_b("true", d, ""), 0, 4),
                rt::json::Token::True
            ));
        }
        Ok(())
    });
}

// std/json_tests.blood
#[test]
#[cfg(test)]
fn unescape_cutoff_stays_zero_alloc_for_n_23_and_preserves_nul_and_lone_surrogates() {
    rt::testing::check(|| {
        for (body, want, n, want_len, alloc) in [
            (
                rt::text(&[&rt::text::repeat("a", 21), &"\\n"]),
                rt::text(&[&rt::text::repeat("a", 21), &"\n"]),
                23u64,
                22u64,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&rt::text::repeat("b", 17), &"\\u0041"]),
                rt::text(&[&rt::text::repeat("b", 17), &"A"]),
                23,
                18,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&"\u{00e9}", &rt::text::repeat("c", 19), &"\\n"]),
                rt::text(&[&"\u{00e9}", &rt::text::repeat("c", 19), &"\n"]),
                23,
                22,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&rt::text::repeat("d", 22), &"\\n"]),
                rt::text(&[&rt::text::repeat("d", 22), &"\n"]),
                24,
                23,
                AllocCheck::Any,
            ),
            (
                rt::text(&[&rt::text::repeat("e", 24), &"\\n"]),
                rt::text(&[&rt::text::repeat("e", 24), &"\n"]),
                26,
                25,
                AllocCheck::Any,
            ),
            (
                Str::lit("\\u0000"),
                Str::lit("\u{0000}"),
                6,
                1,
                AllocCheck::Zero,
            ),
            (
                Str::lit("\\ud800"),
                Str::lit("\u{fffd}"),
                6,
                3,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&rt::text::repeat("f", 17), &"\\u0000"]),
                rt::text(&[&rt::text::repeat("f", 17), &"\u{0000}"]),
                23,
                18,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&rt::text::repeat("f", 17), &"\\ud800"]),
                rt::text(&[&rt::text::repeat("f", 17), &"\u{fffd}"]),
                23,
                20,
                AllocCheck::Zero,
            ),
            (
                rt::text(&[&rt::text::repeat("g", 18), &"\\u0000"]),
                rt::text(&[&rt::text::repeat("g", 18), &"\u{0000}"]),
                24,
                19,
                AllocCheck::Any,
            ),
            (
                rt::text(&[&rt::text::repeat("g", 18), &"\\ud800"]),
                rt::text(&[&rt::text::repeat("g", 18), &"\u{fffd}"]),
                24,
                21,
                AllocCheck::Any,
            ),
        ]
        .iter()
        {
            assert_eq!(body.len() as u64, *n);
            assert_eq!(want.len() as u64, *want_len);
            let doc = rt::json_tests::wrap_bs("\"", body.as_bytes(), "\"");
            if matches!(*alloc, AllocCheck::Zero) {
                assert!(rt::zero_alloc_get_str_ok(&doc, want.as_bytes()));
            } else {
                let mut at: u64 = 0;
                assert!(rt::bytes::eq(
                    rt::json::get_str(&doc, &mut at)?.as_bytes(),
                    want.as_bytes()
                ));
                assert_eq!(at, doc.len() as u64);
            }
        }
        Ok(())
    });
}

// std/json_tests.blood
#[test]
#[cfg(test)]
fn value_depth_ceiling_clamps_at_max_value_depth_and_digit_run_end_matches_every_byte() {
    rt::testing::check(|| {
        assert_eq!(rt::json::value_depth_ceiling(0), 0);
        assert_eq!(
            rt::json::value_depth_ceiling(rt::json::MAX_DEPTH),
            rt::json::MAX_DEPTH
        );
        assert_eq!(
            rt::json::value_depth_ceiling(rt::json::MAX_VALUE_DEPTH),
            rt::json::MAX_VALUE_DEPTH
        );
        assert_eq!(
            rt::json::value_depth_ceiling(rt::json::MAX_VALUE_DEPTH + 1),
            rt::json::MAX_VALUE_DEPTH
        );
        assert_eq!(
            rt::json::value_depth_ceiling(u64::MAX),
            rt::json::MAX_VALUE_DEPTH
        );
        let mut w = rt::text::repeat("9", 16).as_bytes().to_vec();
        for lane in 0u64..8 {
            for b in 0u64..256 {
                let byte = b as u8;
                for k in 0u64..16 {
                    w[k as usize] = if k == lane { byte } else { b'9' };
                }
                assert_eq!(
                    rt::json::digit_run_end(&w, 0),
                    (if byte >= b'0' && byte <= b'9' {
                        16
                    } else {
                        lane
                    })
                );
                for k in 0u64..16 {
                    w[k as usize] = if k == 8 + lane { byte } else { b'0' };
                }
                assert_eq!(
                    rt::json::digit_run_end(&w, 0),
                    (if byte >= b'0' && byte <= b'9' {
                        16
                    } else {
                        8 + lane
                    })
                );
            }
        }
        for k in 0u64..16 {
            w[k as usize] = b'5';
        }
        assert_eq!(rt::json::digit_run_end(&w, 12), 16);
        w[14] = b',';
        assert_eq!(rt::json::digit_run_end(&w, 12), 14);
        assert_eq!(rt::json::digit_run_end(&w, 16), 16);
        assert_eq!(rt::json::digit_run_end(&w, 25), 25);
        for &oob in [5u64, 100, u64::MAX].iter() {
            assert_eq!(rt::json::digit_run_end(b"null", oob), oob);
        }
        Ok(())
    });
}
