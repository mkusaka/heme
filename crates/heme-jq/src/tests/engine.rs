//! `apps/bjq/engine_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

// bjq's engine contract: the scanner and framer that cut input into documents, the zero-DOM fast
// paths that must answer like the general evaluator, the streaming and slurp roads, the owned
// update/fold writers, and the ceilings that turn runaway work into typed faults.
// --- Input scanning and framing ---
#[test]
fn unbalanced_or_empty_input_is_a_parse_error() {
    rt::testing::check(|| {
        assert!(matches!(fault_kind(".", "{\"a\":1"), FaultKind::Parse));
        assert!(matches!(fault_kind(".", "x"), FaultKind::Parse));
        assert!(matches!(fault_kind(".", ""), FaultKind::Parse));
        Ok(())
    });
}

#[test]
fn the_scanner_finds_each_document_s_end_and_enforces_delimiters() {
    rt::testing::check(|| {
        let text: Str = Str::lit("{\"a\":1}\n[1,2]  3");
        let bytes: Vec<u8> = text.as_bytes().to_vec();
        let data = &bytes[..];
        assert!(matches!(
            scan_value(data, 0, false),
            FeedResult::Value { consumed: 7, .. }
        ));
        assert!(matches!(
            scan_value(data, 8, false),
            FeedResult::Value { consumed: 5, .. }
        ));
        assert!(matches!(
            scan_value(data, 15, true),
            FeedResult::Value { consumed: 1, .. }
        ));
        assert!(matches!(scan_value(data, 15, false), FeedResult::NeedMore));
        let one: Vec<u8> = "1".as_bytes().to_vec();
        assert!(matches!(
            scan_value(&one, 0, true),
            FeedResult::Value { consumed: 1, .. }
        ));
        assert!(matches!(scan_value(&one, 0, false), FeedResult::NeedMore));
        // Fused literals and numbers must be refused, never split into two docs
        assert!(matches!(
            scan_value(b"truefalse", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"truefalse", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"true1", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"false-1", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"null.1", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"1true", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"1-2", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"01", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"1.", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"1e+", 0, true),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"true", 0, false),
            FeedResult::NeedMore
        ));
        assert!(matches!(
            scan_value(b"true", 0, true),
            FeedResult::Value { consumed: 4, .. }
        ));
        assert!(matches!(
            scan_value(b"tx", 0, false),
            FeedResult::Invalid { .. }
        ));
        // Vertical tab and form feed are NOT JSON whitespace
        let mut vt: Bytes = Bytes::new();
        rt::push_bytes(&mut vt, "true".as_bytes());
        rt::push_byte(&mut vt, 11);
        rt::push_bytes(&mut vt, "true".as_bytes());
        assert!(matches!(
            scan_value(&vt, 0, true),
            FeedResult::Invalid { .. }
        ));
        // Adjacent self-delimiting jq stream tokens ARE allowed
        assert!(matches!(
            scan_value(b"true{}", 0, false),
            FeedResult::Value { consumed: 4, .. }
        ));
        assert!(matches!(
            scan_value(b"true[]", 0, false),
            FeedResult::Value { consumed: 4, .. }
        ));
        assert!(matches!(
            scan_value(b"true\"a\"", 0, false),
            FeedResult::Value { consumed: 4, .. }
        ));
        assert!(matches!(
            scan_value(b"1{}", 0, false),
            FeedResult::Value { consumed: 1, .. }
        ));
        assert!(matches!(
            scan_value(b"1[]", 0, false),
            FeedResult::Value { consumed: 1, .. }
        ));
        assert!(matches!(
            scan_value(b"1\"a\"", 0, false),
            FeedResult::Value { consumed: 1, .. }
        ));
        Ok(())
    });
}

#[test]
fn bad_object_keys_fail_before_eof() {
    rt::testing::check(|| {
        assert!(matches!(
            scan_value(b"{1:2}", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"{foo:1}", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"{\"a\":1,}", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"{\"a\":1, 2:3}", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"{\"a\":1 \"b\":2}", 0, false),
            FeedResult::Invalid { .. }
        ));
        assert!(matches!(
            scan_value(b"{\"a\":\"\\x\"}", 0, false),
            FeedResult::Invalid { .. }
        ));
        Ok(())
    });
}

#[test]
fn the_framer_handles_cross_chunk_delimiters_surrogates_and_bounded_carry() {
    rt::testing::check(|| {
        {
            let _layer_5 = NoWriteStdio::provide();
            let _layer_6 = TestHost::provide();

            // 1. Cross-chunk scalar delimited by next value's opening brace (consumed == 0 path).
            let mut c1: Ctx = make_test_ctx(".")?;
            let mut cur1: Cursor = Cursor::new();
            rt::push_bytes(&mut cur1.buf, b"123");
            pump(&mut cur1, false, &mut c1)?;
            assert!(!cur1.framer.is_idle());
            rt::push_bytes(&mut cur1.buf, b"{\"a\":4}");
            pump(&mut cur1, true, &mut c1)?;
            assert!(cur1.framer.is_idle());
            assert_eq!(cur1.buf.len() as u64, 0);
            assert_eq!(
                &*bytes_to_str(&c1.out).unwrap_or_default(),
                "123\n{\"a\":4}\n"
            );
            // 2. Cross-chunk fused scalar "true" + "false" is rejected cleanly as Parse.
            let mut c2: Ctx = make_test_ctx(".")?;
            let mut cur2: Cursor = Cursor::new();
            rt::push_bytes(&mut cur2.buf, b"true");
            pump(&mut cur2, false, &mut c2)?;
            rt::push_bytes(&mut cur2.buf, b"false");
            let fk: FaultKind = match 'try_1: {
                match pump(&mut cur2, true, &mut c2) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(FaultKind::Usage)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => kind,
            };
            assert!(matches!(fk, FaultKind::Parse));
            // 3. Cross-chunk "tr" + "ue" + empty EOF flushes buffered scalar.
            let mut c3: Ctx = make_test_ctx(".")?;
            let mut cur3: Cursor = Cursor::new();
            rt::push_bytes(&mut cur3.buf, b"tr");
            pump(&mut cur3, false, &mut c3)?;
            rt::push_bytes(&mut cur3.buf, b"ue");
            pump(&mut cur3, false, &mut c3)?;
            pump(&mut cur3, true, &mut c3)?;
            assert!(cur3.framer.is_idle());
            assert_eq!(&*bytes_to_str(&c3.out).unwrap_or_default(), "true\n");
            // 4. Byte-by-byte UTF-8 and UTF-16 surrogate pair across chunk boundaries.
            let mut c4: Ctx = make_test_ctx(".s")?;
            let mut cur4: Cursor = Cursor::new();
            let surr: Vec<u8> = "{\"s\":\"café \\uD83D\\uDE00\"}\n".as_bytes().to_vec();
            let sb = &surr[..];
            for k in 0..sb.len() as u64 {
                rt::push_bytes(&mut cur4.buf, &sb[k as usize..(k + 1) as usize]);
                pump(&mut cur4, false, &mut c4)?;
            }
            pump(&mut cur4, true, &mut c4)?;
            assert_eq!(&*bytes_to_str(&c4.out).unwrap_or_default(), "\"café 😀\"\n");
            // 5. Bounded O(1) memory across 1,000 NDJSON records streamed in 64-byte chunks.
            let mut stream_in: Bytes = Bytes::new();
            for i in 0..1000u64 {
                rt::push_bytes(&mut stream_in, "{\"id\":".as_bytes());
                rt::push_bytes(&mut stream_in, u64_text(i).as_bytes());
                rt::push_bytes(&mut stream_in, ",\"v\":\"row\"}\n".as_bytes());
            }
            let raw = &stream_in[..];
            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("length"), vars)?;
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: true,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut c5: Ctx = make_ctx(ast, opts);
            let mut cur5: Cursor = Cursor::new();
            let mut off: u64 = 0;
            while off < raw.len() as u64 {
                let end: u64 = if off + 64 < raw.len() as u64 {
                    off + 64
                } else {
                    raw.len() as u64
                };
                rt::push_bytes(&mut cur5.buf, &raw[off as usize..end as usize]);
                pump(&mut cur5, false, &mut c5)?;
                assert_eq!(cur5.buf.len() as u64, 0);
                assert!(cur5.framer.buffered_len() <= 64);
                off = end;
            }
            pump(&mut cur5, true, &mut c5)?;
            slurped(&mut c5)?;
            assert!(cur5.framer.is_idle());
            assert_eq!(cur5.framer.buffered_len(), 0);
            assert_eq!(&*bytes_to_str(&c5.out).unwrap_or_default(), "1000\n");
            Ok(())
        }
    });
}

#[test]
fn a_parse_error_after_framed_documents_reports_its_own_line_and_column() {
    rt::testing::check(|| {
        {
            let _layer_8 = NoWriteStdio::provide();
            let _layer_9 = TestHost::provide();

            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("."), vars)?;
            // `sorted` keeps the byte fast paths down, so both earlier documents are framed by the
            // framer; the error's offset then has to be read against its stream position, not
            // against the tail the last chunk happened to leave.
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: true,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            let mut cur: Cursor = Cursor::new();
            rt::push_bytes(
                &mut cur.buf,
                &"{\"a\":1}\n{\"b\":2}\n[1,]".as_bytes().to_vec(),
            );
            match 'try_7: {
                match pump(&mut cur, true, &mut ctx) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                assert!(false);
                Ok(())
            } {
                Ok(()) => {}
                Err(Fault { kind, msg, .. }) => {
                    assert!(matches!(kind, FaultKind::Parse));
                    assert_eq!(&*msg, "Expected another array element at line 3, column 4");
                }
            };
            Ok(())
        }
    });
}

#[test]
fn deep_input_reaches_jq_s_10000_array_limit_and_refuses_the_next_container() {
    rt::testing::check(|| {
        let _layer_10 = rt::sys::MemFs::provide();

        let at = rt::str_concat(
            &rt::str_concat(&rt::text::repeat("[", 10000), "0"),
            &rt::text::repeat("]", 10000),
        );
        let (ok, value, diag) = cli_text(&at, &[Str::lit("-c"), Str::lit(".")])?;
        assert!(ok == 0 && value == rt::str_concat(&at, "\n") && diag == "");
        let (code, out, err) = cli_text(
            &rt::text(&[&"[", &at, &"]"]),
            &[Str::lit("-c"), Str::lit(".")],
        )?;
        assert!(
            code == 5
                && out == ""
                && err
                    == "jq: parse error: Exceeds depth limit for parsing at line 1, column 10001\n"
        );
        Ok(())
    });
}

#[test]
fn the_parsing_limit_counts_pending_object_keys_and_releases_them_between_siblings() {
    rt::testing::check(|| {
        let _layer_11 = rt::sys::MemFs::provide();

        let open = rt::text::repeat("{\"a\":", 5000);
        let close = rt::text::repeat("}", 5000);
        let row = rt::str_concat(&rt::str_concat(&open, "0"), &close);
        let (ok, lens, diag) = cli_text(
            &rt::text(&[&"[", &row, &",", &row, &"]"]),
            &[Str::lit("-c"), Str::lit("map(length)")],
        )?;
        assert!(ok == 0 && lens == "[1,1]\n" && diag == "");
        let past = rt::str_concat(&rt::str_concat(&open, "[]"), &close);
        let (code, out, err) = cli_text(&past, &[Str::lit("-c"), Str::lit(".")])?;
        assert!(code == 5 && out == "");
        assert_eq!(
            &*err,
            "jq: parse error: Exceeds depth limit for parsing at line 1, column 25001\n"
        );
        let (status, text, _) = cli_text(
            &past,
            &[Str::lit("-R"), Str::lit("try fromjson catch \"refused\"")],
        )?;
        assert!(status == 0 && text == "\"refused\"\n");
        Ok(())
    });
}

// --- Zero-DOM fast paths ---
#[test]
fn fast_scalars_require_strict_json_numbers_at_the_supplied_byte() {
    rt::testing::check(|| {
        let bad: Vec<Str> = vec![
            Str::new(),
            Str::lit(" 1"),
            Str::lit("+1"),
            Str::lit("-"),
            Str::lit("--1"),
            Str::lit("01"),
            Str::lit("-00"),
            Str::lit("00.1"),
            Str::lit(".5"),
            Str::lit("-.1"),
            Str::lit("1."),
            Str::lit("1.e3"),
            Str::lit("1e"),
            Str::lit("1e+"),
            Str::lit("1E-"),
            Str::lit("1e1.2"),
            Str::lit("1e2e3"),
            Str::lit("NaN"),
            Str::lit("Infinity"),
            Str::lit("0x1"),
            Str::lit("1-2"),
            Str::lit("1true"),
            Str::lit("1:"),
            Str::lit("truefalse"),
            Str::lit("null0"),
            Str::lit("false-1"),
        ];
        for token in bad.iter() {
            let mut clean = true;
            assert!(matches!(
                skip_scalar_fast(token.as_bytes(), 0, CleanTrack::Ignore, true, &mut clean),
                None
            ));
        }
        let mut clean = true;
        assert!(matches!(
            skip_scalar_fast(b"1", 1, CleanTrack::Track, true, &mut clean),
            None
        ));
        assert!(matches!(
            skip_scalar_fast(b"1", 2, CleanTrack::Track, true, &mut clean),
            None
        ));
        assert!(matches!(
            skip_scalar_fast(b"1\x0b", 0, CleanTrack::Track, true, &mut clean),
            None
        ));
        assert!(matches!(
            skip_scalar_fast(b"1\x0c", 0, CleanTrack::Track, true, &mut clean),
            None
        ));
        assert!(skip_scalar_fast(b"-0,", 0, CleanTrack::Track, false, &mut clean) == Some(2));
        assert!(skip_scalar_fast(b"[2.30]", 1, CleanTrack::Track, false, &mut clean) == Some(5));
        assert!(skip_scalar_fast(b"1}", 0, CleanTrack::Track, false, &mut clean) == Some(1));
        assert!(clean);
        Ok(())
    });
}

#[test]
fn fast_scalars_distinguish_a_partial_chunk_from_eof_and_adjacent_documents() {
    rt::testing::check(|| {
        let valid: Vec<Str> = vec![
            Str::lit("0"),
            Str::lit("-0"),
            Str::lit("1.20"),
            Str::lit("2E+03"),
            Str::lit("-1.23e-4"),
            Str::lit("123456789012345678901234567890"),
            Str::lit("1e9999999999999999999"),
            Str::lit("null"),
            Str::lit("true"),
            Str::lit("false"),
        ];
        for token in valid.iter() {
            let mut clean = true;
            assert!(matches!(
                skip_scalar_fast(token.as_bytes(), 0, CleanTrack::Ignore, false, &mut clean),
                None
            ));
            assert!(
                skip_scalar_fast(token.as_bytes(), 0, CleanTrack::Ignore, true, &mut clean)
                    == Some(token.len() as u64)
            );
            assert!(clean);
        }
        let mut clean = true;
        assert!(
            skip_scalar_fast(b" -2.5e+7{}", 1, CleanTrack::Track, false, &mut clean) == Some(8)
        );
        assert!(!clean);
        assert!(skip_scalar_fast(b"0[]", 0, CleanTrack::Ignore, false, &mut clean) == Some(1));
        assert!(
            skip_scalar_fast(b"true\"x\"", 0, CleanTrack::Ignore, false, &mut clean) == Some(4)
        );
        assert!(matches!(
            skip_scalar_fast(b"01{}", 0, CleanTrack::Ignore, false, &mut clean),
            None
        ));
        assert!(matches!(
            skip_scalar_fast(b"1e+[]", 0, CleanTrack::Ignore, false, &mut clean),
            None
        ));
        Ok(())
    });
}

#[test]
fn fast_scalars_only_flag_numbers_needing_jq_layout_when_tracking() {
    rt::testing::check(|| {
        let mut clean = true;
        assert!(skip_scalar_fast(b"0.000001 ", 0, CleanTrack::Track, false, &mut clean) == Some(8));
        assert!(clean);
        assert!(
            skip_scalar_fast(b"-0.0000001\n", 0, CleanTrack::Track, false, &mut clean) == Some(10)
        );
        assert!(!clean);
        clean = true;
        assert!(skip_scalar_fast(b"1E2", 0, CleanTrack::DupOnly, true, &mut clean) == Some(3));
        assert!(clean);
        assert!(skip_scalar_fast(b"1E2", 0, CleanTrack::Track, true, &mut clean) == Some(3));
        assert!(!clean);
        Ok(())
    });
}

#[test]
fn a_fast_path_can_capture_both_a_prefix_and_a_descendant_without_aliasing() {
    rt::testing::check(|| {
        let fmt = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let filter = "select(.user) | .user.id";
        let ast = parse_query(rt::owned(&filter), Vec::new())?;
        let Some(plan) = fast_plan_of(&ast, ast.root, fmt, EmitStyle::Json) else {
            return Err(runtime("missing plan").into());
        };
        assert_eq!(plan.slot_count, 2);
        let Some(parent) = find_trie_edge(b"user", 0, 4, &plan, plan.nodes[0]) else {
            return Err(runtime("missing prefix").into());
        };
        let Some(child) = parent.child else {
            return Err(runtime("missing child").into());
        };
        let Some(prefix) = parent.slot else {
            return Err(runtime("missing prefix slot").into());
        };
        let Some(leaf) = find_trie_edge(b"id", 0, 2, &plan, plan.nodes[child.raw as u64 as usize])
        else {
            return Err(runtime("missing leaf").into());
        };
        assert!(matches!(leaf.child, None));
        let Some(slot) = leaf.slot else {
            return Err(runtime("missing leaf slot").into());
        };
        assert!(slot != prefix);
        assert_eq!(parent.sub_mask, slot.bit());
        assert!(matches!(&plan.emit, EmitKind::SingleField(id) if *id == slot));
        let mut out = Bytes::new();
        let doc: &[u8] = b"{\"user\":{\"id\":1},\"user\":{\"other\":2}}";
        assert!(matches!(
            run_fast_plan(filter, doc, fmt, EmitStyle::Json, &mut out)?,
            StepOutcome::Emitted { truthy: false, .. }
        ));
        assert_eq!(&*bytes_to_str(&out).unwrap_or_default(), "null\n");
        Ok(())
    });
}

#[test]
fn fast_plans_use_all_64_slot_bits_reuse_a_full_slot_and_decline_a_65th() {
    rt::testing::check(|| {
        let mut b = new_builder();
        let mut mask: u64 = 0;
        for i in 0..MAX_FAST_SLOTS {
            let keys: Vec<Str> = vec![rt::text(&[&"key", &i])];
            let Some(slot) = intern_path(&mut b, &keys) else {
                return Err(runtime("missing slot").into());
            };
            assert_eq!((mask & slot.bit()), 0);
            mask |= slot.bit();
        }
        assert_eq!(mask, 0xffff_ffff_ffff_ffff);
        let first: Vec<Str> = vec![Str::lit("key0")];
        let Some(reused) = intern_path(&mut b, &first) else {
            return Err(runtime("slot not reused").into());
        };
        assert_eq!(reused.bit(), 1);
        let extra: Vec<Str> = vec![Str::lit("extra")];
        assert!(matches!(intern_path(&mut b, &extra), None));
        Ok(())
    });
}

#[test]
fn the_fast_path_recognises_a_plain_field_chain_and_nothing_else() {
    rt::testing::check(|| {
        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(Str::lit(".user.name"), vars)?;
        let root: NodeId = ast.root;
        match fast_path_of(&ast, root) {
            Some(path) => {
                assert_eq!(path.keys.len() as u64, 2);
                assert_eq!(&*path.keys[0], "user");
                assert_eq!(&*path.keys[1], "name");
            }
            None => return Err(runtime("a plain field chain should take the fast path").into()),
        }
        let vars2: Vec<Var> = Vec::new();
        let other: Ast = parse_query(Str::lit(".a | select(.b)"), vars2)?;
        let other_root: NodeId = other.root;
        assert!(matches!(fast_path_of(&other, other_root), None));
        Ok(())
    });
}

#[test]
fn the_byte_plan_emits_skips_and_falls_back_correctly() {
    rt::testing::check(|| {
        let fmt: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let doc: &[u8] = b"{\"user\":{\"name\":\"ada\",\"id\":7},\"x\":1}";
        let mut out1: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".user.name", doc, fmt, EmitStyle::Json, &mut out1)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&out1).unwrap_or_default(), "\"ada\"\n");
        let mut out2: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".user.name", doc, fmt, EmitStyle::Join, &mut out2)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&out2).unwrap_or_default(), "ada");
        // Escaped string: raw decodes via std.json.get_str; quoted falls back to evaluator
        let esc_doc: &[u8] = b"{\"a\":\"hi\\n\\u00e9\\ud83d\\ude00\"}";
        let mut out3: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".a", esc_doc, fmt, EmitStyle::Raw, &mut out3)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&out3).unwrap_or_default(), "hi\né😀\n");
        let mut out4: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".a", esc_doc, fmt, EmitStyle::Json, &mut out4)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&out4).unwrap_or_default(), "\"hi\\né😀\"\n");
        // Missing key and false/null truthiness
        let mut out5: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".nope", doc, fmt, EmitStyle::Json, &mut out5)?,
            StepOutcome::Emitted { truthy: false, .. }
        ));
        assert_eq!(&*bytes_to_str(&out5).unwrap_or_default(), "null\n");
        let mut out6: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(".f", b"{\"f\":false}", fmt, EmitStyle::Json, &mut out6)?,
            StepOutcome::Emitted { truthy: false, .. }
        ));
        assert_eq!(&*bytes_to_str(&out6).unwrap_or_default(), "false\n");
        // Duplicate key: last wins, even when nested path becomes missing
        let mut out7: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                ".a.b",
                b"{\"a\":{\"b\":1},\"a\":{\"c\":2}}",
                fmt,
                EmitStyle::Json,
                &mut out7
            )?,
            StepOutcome::Emitted { truthy: false, .. }
        ));
        assert_eq!(&*bytes_to_str(&out7).unwrap_or_default(), "null\n");
        // Escaped key, container value, exponent number all fall back
        assert!(!fast_accepts(".a", b"{\"\\u0061\":1}")?);
        assert!(!fast_accepts(".user", doc)?);
        assert!(!fast_accepts(".a", b"{\"a\":1e2}")?);
        Ok(())
    });
}

#[test]
fn the_byte_plan_rejects_invalid_utf_8_bad_commas_and_depth_129() {
    rt::testing::check(|| {
        // Trailing and missing commas, bad escapes, and bad tail after a non-matching select predicate
        assert!(!fast_accepts(".a", b"{\"a\":1,}")?);
        assert!(!fast_accepts(".a", b"{\"a\":1 \"b\":2}")?);
        assert!(!fast_accepts(".a", b"{\"a\":1,,\"b\":2}")?);
        assert!(!fast_accepts(".a", b"{,\"a\":1}")?);
        assert!(!fast_accepts(".a", b"{\"x\":[1,],\"a\":1}")?);
        assert!(!fast_accepts(".a", b"{\"x\":[1 2],\"a\":1}")?);
        assert!(!fast_accepts(".a", b"{\"a\":\"\\uZZZZ\"}")?);
        // A lone low surrogate decodes to U+FFFD; a high one that no low escape completes is jq's
        // surrogate-pair refusal. Whether a document with escapes takes the byte plan or the general
        // reader, both must agree.
        assert!(std_json_accepts(b"{\"a\":\"\\uDC00\"}"));
        assert!(bad_pair(b"{\"a\":\"\\uD800\"}").is_some());
        assert!(bad_pair(b"{\"a\":\"\\uD800\\u0041\"}").is_some());
        assert!(bad_pair(b"{\"a\":\"\\uD800\\uDC0Z\"}").is_some());
        assert!(bad_pair(b"{\"a\":\"\\uD80Z\"}").is_none());
        assert!(bad_pair(b"{\"a\":\"\\\\uD800\"}").is_none());
        assert!(!fast_accepts(
            "select(.status >= 400) | {id}",
            b"{\"status\":200,\"id\":1,\"bad\":[1,]}"
        )?);
        let mut vtab: Bytes = Bytes::new();
        rt::push_bytes(&mut vtab, "{\"status\":".as_bytes());
        rt::push_byte(&mut vtab, 0x0b);
        rt::push_bytes(&mut vtab, "200}".as_bytes());
        assert!(!fast_accepts("select(.status >= 400)", &vtab)?);
        let mut ff: Bytes = Bytes::new();
        rt::push_bytes(&mut ff, "{\"status\":".as_bytes());
        rt::push_byte(&mut ff, 0x0c);
        rt::push_bytes(&mut ff, "200}".as_bytes());
        assert!(!fast_accepts("select(.status >= 400)", &ff)?);
        let mut tvtab: Bytes = Bytes::new();
        rt::push_bytes(&mut tvtab, "{\"a\":200".as_bytes());
        rt::push_byte(&mut tvtab, 0x0b);
        rt::push_byte(&mut tvtab, 125);
        assert!(!fast_accepts(".a", &tvtab)?);
        // Invalid UTF-8 sequences rejected identically to std.json
        let bad_utf8s: [[u8; 2]; 4] = [[0x82, 0x80], [0xc0, 0x80], [0xf9, 0x80], [0xfc, 0x80]];
        for idx in 0..4u64 {
            let mut b: Bytes = Bytes::new();
            rt::push_bytes(&mut b, "{\"x\":\"".as_bytes());
            rt::push_byte(&mut b, bad_utf8s[idx as usize][0]);
            rt::push_byte(&mut b, bad_utf8s[idx as usize][1]);
            rt::push_bytes(&mut b, "\",\"a\":1}".as_bytes());
            assert!(!std_json_accepts(&b));
            assert!(!fast_accepts(".a", &b)?);
            assert!(!fast_accepts("select(.a == 1) | {a}", &b)?);
        }
        let mut bad_4: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_4, "{\"x\":\"".as_bytes());
        rt::push_byte(&mut bad_4, 0xf9);
        rt::push_byte(&mut bad_4, 0x88);
        rt::push_byte(&mut bad_4, 0x80);
        rt::push_byte(&mut bad_4, 0x80);
        rt::push_bytes(&mut bad_4, "\",\"a\":1}".as_bytes());
        assert!(!std_json_accepts(&bad_4));
        assert!(!fast_accepts(".a", &bad_4)?);
        let mut bad_surr: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_surr, "{\"a\":\"".as_bytes());
        rt::push_byte(&mut bad_surr, 0xed);
        rt::push_byte(&mut bad_surr, 0xa0);
        rt::push_byte(&mut bad_surr, 0x80);
        rt::push_bytes(&mut bad_surr, "\"}".as_bytes());
        assert!(!std_json_accepts(&bad_surr));
        assert!(!fast_accepts(".a", &bad_surr)?);
        // The fast byte scan follows MAX_FAST_DEPTH containers; a document nested past it is still
        // read by the general parser, which goes to std.json.MAX_VALUE_DEPTH (10,000, jq 1.7.1's
        // ceiling), so the fast paths only ever stand aside — they never refuse a document.
        let mut d128: Bytes = Bytes::new();
        rt::push_bytes(&mut d128, "{\"x\":".as_bytes());
        for i in 0..127u64 {
            rt::push_byte(&mut d128, 91);
        }
        rt::push_byte(&mut d128, 49);
        for i in 0..127u64 {
            rt::push_byte(&mut d128, 93);
        }
        rt::push_bytes(&mut d128, ",\"a\":7}".as_bytes());
        assert!(std_json_accepts(&d128));
        assert!(matches!(
            scan_value(&d128, 0, true),
            FeedResult::Value { .. }
        ));
        assert!(fast_accepts(".a", &d128)?);
        assert!(fast_accepts("select(.a == 7) | {a}", &d128)?);
        let mut d129: Bytes = Bytes::new();
        rt::push_bytes(&mut d129, "{\"x\":".as_bytes());
        for i in 0..128u64 {
            rt::push_byte(&mut d129, 91);
        }
        rt::push_byte(&mut d129, 49);
        for i in 0..128u64 {
            rt::push_byte(&mut d129, 93);
        }
        rt::push_bytes(&mut d129, ",\"a\":7}".as_bytes());
        // The framer and the fast scan still refuse depth 129: both default to std.json.MAX_DEPTH
        // (128), the ceiling every shared-stack caller keeps.
        assert!(!std_json_accepts(&d129));
        assert!(matches!(
            scan_value(&d129, 0, true),
            FeedResult::Invalid {
                reason: FramerError::MaxDepth,
                ..
            }
        ));
        assert!(!fast_accepts(".a", &d129)?);
        assert!(!fast_accepts("select(.a == 7) | {a}", &d129)?);
        // A reader told how much stack it has takes the same document: that is how bjq reads what
        // jq 1.7.1 reads, and how a run under `ulimit -Hs 8192` still refuses honestly.
        let d129v: rt::json::Value =
            rt::json::decode_value_bytes(&d129, rt::json::MAX_VALUE_DEPTH)?;
        assert!(matches!(d129v, rt::json::Value::Object { .. }));
        let d129w: rt::json::Value =
            rt::json::decode_value_bytes(&d129, 128).unwrap_or(rt::json::Value::Null);
        assert!(matches!(d129w, rt::json::Value::Null));
        Ok(())
    });
}

#[test]
fn the_byte_plan_projects_objects_respects_formatting_and_compares_numbers() {
    rt::testing::check(|| {
        let c_fmt: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let cs_fmt: Format = Format {
            compact: true,
            sorted: true,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let p_fmt: Format = Format {
            compact: false,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        // Duplicate keys (last-wins) in both predicate and nested object projection
        let dup: &[u8] = b"{\"status\":500,\"id\":1,\"path\":\"/old\",\"status\":404,\"id\":2,\"path\":\"/new\",\"ms\":12.5}";
        let mut o1: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status == 404) | {id, path, ms}",
                dup,
                c_fmt,
                EmitStyle::Json,
                &mut o1
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o1).unwrap_or_default(),
            "{\"id\":2,\"path\":\"/new\",\"ms\":12.5}\n"
        );
        let mut o2: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status == 500)",
                dup,
                c_fmt,
                EmitStyle::Json,
                &mut o2
            )?,
            StepOutcome::Skipped(..)
        ));
        assert_eq!(o2.len() as u64, 0);
        // Nested duplicate object resets previous sub-fields to null
        let ndup: &[u8] = b"{\"user\":{\"id\":1,\"name\":\"ada\"},\"user\":{\"id\":2}}";
        let mut o3: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "{id: .user.id, name: .user.name}",
                ndup,
                c_fmt,
                EmitStyle::Json,
                &mut o3
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o3).unwrap_or_default(),
            "{\"id\":2,\"name\":null}\n"
        );
        // Null intermediate yields null; non-object intermediate falls back
        let mut o4: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "{id: .user.id}",
                b"{\"user\":null}",
                c_fmt,
                EmitStyle::Json,
                &mut o4
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o4).unwrap_or_default(), "{\"id\":null}\n");
        assert!(!fast_accepts("{id: .user.id}", b"{\"user\":5}")?);
        // Missing keys become null; missing < number in jq order
        let mut o5: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status < 400) | {id, path, ms}",
                b"{\"id\":9}",
                c_fmt,
                EmitStyle::Json,
                &mut o5
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o5).unwrap_or_default(),
            "{\"id\":9,\"path\":null,\"ms\":null}\n"
        );
        let mut o6: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status >= 400)",
                b"{}",
                c_fmt,
                EmitStyle::Json,
                &mut o6
            )?,
            StepOutcome::Skipped(..)
        ));
        // -S sorted keys, pretty 2-space formatting, and -j no trailing newline
        let row: &[u8] = b"{\"id\":7,\"path\":\"/x\",\"ms\":3.5}";
        let mut o7: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan("{path, ms, id}", row, cs_fmt, EmitStyle::Json, &mut o7)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o7).unwrap_or_default(),
            "{\"id\":7,\"ms\":3.5,\"path\":\"/x\"}\n"
        );
        let mut o8: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan("{id, ms}", row, p_fmt, EmitStyle::Json, &mut o8)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o8).unwrap_or_default(),
            "{\n  \"id\": 7,\n  \"ms\": 3.5\n}\n"
        );
        let mut o9: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan("{id}", row, c_fmt, EmitStyle::Join, &mut o9)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o9).unwrap_or_default(), "{\"id\":7}");
        // -0 and int/float equality, negative literals, flipped comparisons, huge ints
        let mut o10: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.a == 0) | {a}",
                b"{\"a\":-0}",
                c_fmt,
                EmitStyle::Json,
                &mut o10
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o10).unwrap_or_default(), "{\"a\":-0}\n");
        let mut o11: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.a == 400) | {a}",
                b"{\"a\":400.0}",
                c_fmt,
                EmitStyle::Json,
                &mut o11
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o11).unwrap_or_default(), "{\"a\":400.0}\n");
        let mut o12: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.a == 400.0 and -5 > .b) | {a, b}",
                b"{\"a\":400,\"b\":-10}",
                c_fmt,
                EmitStyle::Json,
                &mut o12
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o12).unwrap_or_default(),
            "{\"a\":400,\"b\":-10}\n"
        );
        let mut o13: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.id > 9007199254740992) | {id}",
                b"{\"id\":9007199254740993}",
                c_fmt,
                EmitStyle::Json,
                &mut o13
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o13).unwrap_or_default(),
            "{\"id\":9007199254740993}\n"
        );
        assert_eq!(
            &*run_filter(".id > 9007199254740992", "{\"id\":9007199254740993}", true)?,
            "true"
        );
        // Escaped key, non-object row, scientific-notation output, and spaced WholeObject match fall back
        assert!(!fast_accepts(
            "select(.status >= 400) | {id}",
            b"{\"\\u0073tatus\":500,\"id\":1}"
        )?);
        assert!(!fast_accepts("{id}", b"[1,2,3]")?);
        assert!(!fast_accepts("{id}", b"null")?);
        assert!(!fast_accepts("{id}", b"42")?);
        assert!(!fast_accepts("{a}", b"{\"a\":1.10e2}")?);
        assert!(!fast_accepts(
            "select(.status >= 400)",
            b"{\"status\": 500}"
        )?);
        // Escaped string values re-encode canonically inline in projections and predicates
        let mut o14: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.path == \"a/b\") | {path}",
                b"{\"path\":\"a\\/b\"}",
                c_fmt,
                EmitStyle::Json,
                &mut o14
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o14).unwrap_or_default(),
            "{\"path\":\"a/b\"}\n"
        );
        // WholeObject fast copy on clean compact row; non-matching pretty row still skips zero-alloc
        let mut o15: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status >= 400)",
                b"{\"status\":503,\"ok\":false}",
                c_fmt,
                EmitStyle::Json,
                &mut o15
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(
            &*bytes_to_str(&o15).unwrap_or_default(),
            "{\"status\":503,\"ok\":false}\n"
        );
        let mut o16: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select(.status >= 400)",
                b"{\n  \"status\": 200\n}",
                p_fmt,
                EmitStyle::Json,
                &mut o16
            )?,
            StepOutcome::Skipped(..)
        ));
        // and / or / not / empty key / empty object / chained select
        let mut o17: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan(
                "select((.ok | not) or .ms > 50) | select(.id == 3) | {id}",
                b"{\"id\":3,\"ok\":true,\"ms\":99.5}",
                c_fmt,
                EmitStyle::Json,
                &mut o17
            )?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o17).unwrap_or_default(), "{\"id\":3}\n");
        let mut o18: Bytes = Bytes::new();
        assert!(matches!(
            run_fast_plan("{k: .\"\"}", b"{\"\":42}", c_fmt, EmitStyle::Json, &mut o18)?,
            StepOutcome::Emitted { truthy: true, .. }
        ));
        assert_eq!(&*bytes_to_str(&o18).unwrap_or_default(), "{\"k\":42}\n");
        Ok(())
    });
}

#[test]
fn the_document_fast_path_rejects_trailing_garbage_without_flushing() {
    rt::testing::check(|| {
        {
            let _layer_24 = NoWriteStdio::provide();
            let _layer_25 = TestHost::provide();

            // Small object with trailing garbage: output rolled back, produced/last_truthy untouched.
            let mut ctx: Ctx = make_test_ctx(".a")?;
            assert!(matches!(ctx.direct, DirectPlan::Fields(_)));
            rt::push_bytes(&mut ctx.out, "keep\n".as_bytes());
            let bad_small: Vec<u8> = "{\"a\":1} garbage".as_bytes().to_vec();
            let kind_small: FaultKind = match 'try_20: {
                match document(&mut ctx, &bad_small, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                Ok(FaultKind::Usage)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => kind,
            };
            assert!(matches!(kind_small, FaultKind::Parse));
            assert_eq!(&*bytes_to_str(&ctx.out).unwrap_or_default(), "keep\n");
            assert!(!ctx.produced);
            assert!(!ctx.last_truthy);
            // Oversized payload (>= std.io.STDOUT_BUFFER_BYTES) with trailing garbage must not flush stdout.
            let mut big: Bytes = Bytes::with_capacity((rt::io::STDOUT_BUFFER_BYTES + 64) as usize);
            rt::push_bytes(&mut big, "{\"a\":\"".as_bytes());
            for _ in 0..rt::io::STDOUT_BUFFER_BYTES {
                rt::push_byte(&mut big, 120);
            }
            rt::push_bytes(&mut big, "\"} trailing".as_bytes());
            let kind_big: FaultKind = match 'try_22: {
                match document(&mut ctx, &big, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                };
                Ok(FaultKind::Usage)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => kind,
            };
            assert!(matches!(kind_big, FaultKind::Parse));
            assert_eq!(&*bytes_to_str(&ctx.out).unwrap_or_default(), "keep\n");
            assert!(!ctx.produced);
            assert!(!ctx.last_truthy);
            // Skipped fast-path predicate with trailing garbage still fails parse cleanly.
            let mut sctx: Ctx = make_test_ctx("select(.a == 2)")?;
            assert!(matches!(sctx.direct, DirectPlan::Fields(_)));
            let kind_skip: FaultKind = match 'try_23: {
                match document(&mut sctx, &bad_small, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                Ok(FaultKind::Usage)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => kind,
            };
            assert!(matches!(kind_skip, FaultKind::Parse));
            assert_eq!(sctx.out.len() as u64, 0);
            assert!(!sctx.produced);
            // Valid trailing JSON whitespace succeeds and updates produced/last_truthy.
            let good: Vec<u8> = "{\"a\":1} \t\r\n".as_bytes().to_vec();
            document(&mut ctx, &good, true)?;
            assert_eq!(&*bytes_to_str(&ctx.out).unwrap_or_default(), "keep\n1\n");
            assert!(ctx.produced);
            assert!(ctx.last_truthy);
            Ok(())
        }
    });
}

#[test]
fn zero_dom_identity_preserves_jq_s_formatting() {
    rt::testing::check(|| {
        let _layer_31 = TestHost::provide();

        let raw_in: Str = Str::lit(
            "  { \"a\" : \"\\/\\u0041\\u000A\\ud83d\\ude00\" , \"u\" : \"café\" , \"n\" : 1.10 , \"e\" : 1.10e2 , \"e2\" : 1e-7 , \"empty\" : [ ] , \"obj\" : { } }  ",
        );
        let compact_out: Str = run_doc_with(
            ".",
            &raw_in,
            Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            EmitStyle::Json,
        )?;
        assert_eq!(
            &*compact_out,
            "{\"a\":\"/A\\n😀\",\"u\":\"café\",\"n\":1.10,\"e\":110,\"e2\":1E-7,\"empty\":[],\"obj\":{}}\n"
        );
        let pretty_out: Str = run_doc_with(
            ".",
            &raw_in,
            Format {
                compact: false,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            EmitStyle::Json,
        )?;
        assert_eq!(
            &*pretty_out,
            "{\n  \"a\": \"/A\\n😀\",\n  \"u\": \"café\",\n  \"n\": 1.10,\n  \"e\": 110,\n  \"e2\": 1E-7,\n  \"empty\": [],\n  \"obj\": {}\n}\n"
        );
        let sorted_out: Str = run_doc_with(
            ".",
            "{\"b\":1,\"a\":2}",
            Format {
                compact: true,
                sorted: true,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            EmitStyle::Json,
        )?;
        assert_eq!(&*sorted_out, "{\"a\":2,\"b\":1}\n");
        assert_eq!(
            &*run_doc_with(
                ".",
                "\"hi\\n\"",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Raw
            )?,
            "hi\n\n"
        );
        assert_eq!(
            &*run_doc_with(
                ".",
                "\"hi\"",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Join
            )?,
            "hi"
        );
        assert_eq!(
            &*run_doc_with(
                ".",
                "1e2",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "1E+2\n"
        );
        assert!(matches!(fault_kind(".", "{\"a\":1,}"), FaultKind::Parse));
        assert_eq!(
            &*run_filter(".", "{\"a\":\"\\udc00\"}", true)?,
            "{\"a\":\"�\"}"
        );
        assert!(matches!(
            fault_kind(".", "{\"a\":\"\\ud800\"}"),
            FaultKind::Parse
        ));
        let mut bad_utf8: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_utf8, "{\"a\":\"".as_bytes());
        rt::push_byte(&mut bad_utf8, 0xff);
        rt::push_bytes(&mut bad_utf8, "\"}".as_bytes());
        let mut ctx: Ctx = make_test_ctx(".")?;
        assert!(matches!(ctx.direct, DirectPlan::Identity(_)));
        {
            let _layer_26 = NoWriteStdio::provide();
            let _layer_27 = TestHost::provide();

            document(&mut ctx, &bad_utf8, true)?;
        }
        assert_eq!(
            &*bytes_to_str(&ctx.out).unwrap_or_default(),
            "{\"a\":\"�\"}\n"
        );
        let mut ctx2: Ctx = make_test_ctx(".")?;
        let fk_junk: FaultKind = {
            let _layer_29 = NoWriteStdio::provide();
            let _layer_30 = TestHost::provide();

            match 'try_28: {
                match document(&mut ctx2, b"{\"a\":1} junk", true) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                Ok(FaultKind::Usage)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => kind,
            }
        };
        assert!(matches!(fk_junk, FaultKind::Parse));
        assert_eq!(ctx2.out.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn zero_dom_array_plans_match_jq() {
    rt::testing::check(|| {
        let _layer_34 = TestHost::provide();

        let doc: Str = Str::lit(
            "{\"items\":[{\"name\":\"a\",\"active\":true,\"score\":1.10},{\"name\":\"b\",\"active\":false,\"score\":2.90},{\"name\":\"c\",\"active\":true,\"score\":null},{\"name\":\"d\",\"active\":true,\"score\":6}]}",
        );
        assert_eq!(
            &*run_doc_with(
                ".items[].name",
                &doc,
                Format {
                    compact: false,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Raw
            )?,
            "a\nb\nc\nd\n"
        );
        assert_eq!(
            &*run_doc_with(
                ".items[].name",
                &doc,
                Format {
                    compact: false,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "\"a\"\n\"b\"\n\"c\"\n\"d\"\n"
        );
        assert_eq!(
            &*run_doc_with(
                ".items[] | select(.active == true) | .score",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "1.10\nnull\n6\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | length",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "4\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[] | select(.active == true)] | length",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_with(
                ".items | map(select(.active == true)) | length",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | add",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "10\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[] | select(.active == true) | .score] | add",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "7.1\n"
        );
        let dup: Str =
            Str::lit("{\"items\":[{\"score\":99}],\"items\":[{\"score\":1.50},{\"score\":2.50}]}");
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | add",
                &dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "4\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | length",
                &dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "2\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | add",
                "{\"items\":[{\"score\":null},{\"score\":1.10}]}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "1.10\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | add",
                "{\"items\":[]}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "null\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].score] | length",
                "{\"items\":[]}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.items[].name] | add",
                &doc,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "\"abcd\"\n"
        );
        assert_eq!(
            &*run_doc_with(
                "[.[].x] | add",
                "[{\"x\":10},{\"x\":20}]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "30\n"
        );
        assert!(matches!(
            fault_kind(".items[].name", "{}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind("[.items[].score] | length", "{\"items\":[1]}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(
                "[.items[].score] | add",
                "{\"items\":[{\"score\":1},{\"score\":\"x\"}]}"
            ),
            FaultKind::Runtime
        ));
        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(Str::lit(".items[].name"), vars)?;
        let mut ctx: Ctx = make_ctx(
            ast,
            RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Raw,
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            },
        );
        assert!(matches!(ctx.direct, DirectPlan::Array(_)));
        {
            let _layer_32 = NoWriteStdio::provide();
            let _layer_33 = TestHost::provide();

            document(&mut ctx, b"{\"items\":[]}", true)?;
        }
        assert!(!ctx.produced);
        Ok(())
    });
}

#[test]
fn duplicate_keys_collapse_on_every_dom_path() {
    rt::testing::check(|| {
        let dup: &[u8] = b"{\"a\":1,\"b\":2,\"a\":3}";
        assert_eq!(
            &*run_doc_bytes(
                ".",
                dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "{\"a\":3,\"b\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "length",
                dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "2\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "keys",
                dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[\"a\",\"b\"]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "keys_unsorted",
                dup,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[\"a\",\"b\"]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "select(.a == 2)",
                b"{\"a\":1,\"a\":2}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "{\"a\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".",
                b"{\"a\":1,\"\\u0061\":2}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "{\"a\":2}\n"
        );
        // --argjson collapses duplicate keys on parse.
        let cli_args: Vec<Str> = vec![
            Str::lit("-n"),
            Str::lit("-c"),
            Str::lit("--argjson"),
            Str::lit("x"),
            Str::lit("{\"a\":1,\"b\":2,\"a\":3}"),
            Str::lit("$x"),
        ];
        let cli: Cli = {
            let _layer_35 = rt::sys::MemFs::provide();

            parse_args_from(&cli_args)?
        };
        let mut ast: Ast = parse_query(cli.filter.clone(), cli.vars)?;
        let out: Vec<Value> = {
            let _layer_36 = TestHost::provide();

            {
                let id = ast.root;
                eval(&mut ast, id, Value::Null)
            }?
        };
        assert_eq!(&*to_json_text(&out[0]), "{\"a\":3,\"b\":2}");
        // Wide object (> 16 keys) promotes DupScratch to packed open-addressing table and detects duplicates.
        let mut wide_b: Bytes = Bytes::new();
        rt::push_byte(&mut wide_b, b'{');
        for i in 0..40u64 {
            if i > 0 {
                rt::push_byte(&mut wide_b, b',');
            }
            rt::push_bytes(&mut wide_b, "\"k".as_bytes());
            rt::bytes::bytes_::push_u64(&mut wide_b, i);
            rt::push_bytes(&mut wide_b, "\":".as_bytes());
            rt::bytes::bytes_::push_u64(&mut wide_b, i);
        }
        rt::push_bytes(&mut wide_b, ",\"k0\":999}".as_bytes());
        assert_eq!(
            &*run_doc_bytes(
                "length",
                &wide_b,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "40\n"
        );
        // Zero-DOM radix sort/unique, add, and map fast paths.
        assert_eq!(
            &*run_doc_bytes(
                "sort",
                b"[3,-1,0,999999999999999999,-999999999999999999,2,-1]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[-999999999999999999,-1,-1,0,2,3,999999999999999999]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "unique",
                b"[3,-1,0,0,3,-1,2]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[-1,0,2,3]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "sort",
                b"[0,-0,1]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[0,-0,1]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "add",
                b"[1,null,2,3,4]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "10\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "map(.id)",
                b"[{\"id\":1},{\"id\":\"a\\nb\"},{}]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "[1,\"a\\nb\",null]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "map(.id)",
                b"[{\"id\":\"hi\"}]",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Raw
            )?,
            "[\"hi\"]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a",
                b"{\"a\":\"x\\u007fy\"}",
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            )?,
            "\"x\\u007fy\"\n"
        );
        Ok(())
    });
}

#[test]
fn t_0x7f_del_escapes_to_u007f_on_every_output_path_while_r_stays_raw() {
    rt::testing::check(|| {
        {
            let _layer_40 = TestHost::provide();

            assert_eq!(&*run_filter("\"\\u007f\"", "null", true)?, "\"\\u007f\"");
            let mut raw_str: Bytes = Bytes::new();
            rt::push_bytes(&mut raw_str, "\"a".as_bytes());
            rt::push_byte(&mut raw_str, 127);
            rt::push_bytes(&mut raw_str, "b\"".as_bytes());
            let raw_s: Str = bytes_to_str(&raw_str).unwrap_or_default();
            assert_eq!(
                &*run_doc_with(
                    ".",
                    &raw_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "\"a\\u007fb\"\n"
            );
            assert_eq!(
                &*run_doc_with(
                    ".",
                    &raw_s,
                    Format {
                        compact: false,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "\"a\\u007fb\"\n"
            );
            let mut raw_obj: Bytes = Bytes::new();
            rt::push_bytes(&mut raw_obj, "{\"k".as_bytes());
            rt::push_byte(&mut raw_obj, 127);
            rt::push_bytes(&mut raw_obj, "\":\"x".as_bytes());
            rt::push_byte(&mut raw_obj, 127);
            rt::push_bytes(&mut raw_obj, "y\",\"a\":\"p".as_bytes());
            rt::push_byte(&mut raw_obj, 127);
            rt::push_bytes(&mut raw_obj, "q\"}".as_bytes());
            let obj_s: Str = bytes_to_str(&raw_obj).unwrap_or_default();
            assert_eq!(
                &*run_doc_with(
                    ".",
                    &obj_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "{\"k\\u007f\":\"x\\u007fy\",\"a\":\"p\\u007fq\"}\n"
            );
            assert_eq!(
                &*run_doc_with(
                    ".a",
                    &obj_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "\"p\\u007fq\"\n"
            );
            assert_eq!(
                &*run_doc_with(
                    "{a:.a}",
                    &obj_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "{\"a\":\"p\\u007fq\"}\n"
            );
            let mut want_raw: Bytes = Bytes::new();
            rt::push_byte(&mut want_raw, b'p');
            rt::push_byte(&mut want_raw, 127);
            rt::push_bytes(&mut want_raw, "q\n".as_bytes());
            assert_eq!(
                &*run_doc_with(
                    ".a",
                    &obj_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Raw
                )?,
                &*bytes_to_str(&want_raw).unwrap_or_default()
            );
            // UTF-8 and standard escapes mixed with DEL.
            let mut mixed: Bytes = Bytes::new();
            rt::push_bytes(&mut mixed, "\"é".as_bytes());
            rt::push_byte(&mut mixed, 127);
            rt::push_bytes(&mut mixed, "\\\"\\n\"".as_bytes());
            let mixed_s: Str = bytes_to_str(&mixed).unwrap_or_default();
            assert_eq!(
                &*run_doc_with(
                    ".",
                    &mixed_s,
                    Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false
                    },
                    EmitStyle::Json
                )?,
                "\"é\\u007f\\\"\\n\"\n"
            );
            // Streaming pump escapes raw 0x7f even when split across read chunk boundaries.
            let mut frame_bytes: Bytes = Bytes::new();
            rt::push_bytes(&mut frame_bytes, "{\"a\":\"x".as_bytes());
            rt::push_byte(&mut frame_bytes, 127);
            rt::push_bytes(&mut frame_bytes, "y\"}\n".as_bytes());
            let raw_fb = &frame_bytes[..];
            {
                let _layer_38 = NoWriteStdio::provide();
                let _layer_39 = TestHost::provide();

                let mut cur: Cursor = Cursor::new();
                let mut ctx: Ctx = make_test_ctx(".")?;
                rt::push_bytes(&mut cur.buf, &raw_fb[..9]);
                pump(&mut cur, false, &mut ctx)?;
                rt::push_bytes(&mut cur.buf, &raw_fb[9..raw_fb.len()]);
                pump(&mut cur, true, &mut ctx)?;
                assert_eq!(
                    &*bytes_to_str(&ctx.out).unwrap_or_default(),
                    "{\"a\":\"x\\u007fy\"}\n"
                );
                // Second doc in a chunk containing 0x7f split into a clean follow-up chunk.
                let mut two_docs: Bytes = Bytes::new();
                rt::push_bytes(&mut two_docs, "{\"ok\":1}\n{\"b\":\"x".as_bytes());
                rt::push_byte(&mut two_docs, 127);
                rt::push_bytes(&mut two_docs, "y\"}\n".as_bytes());
                let td = &two_docs[..];
                let mut cur2: Cursor = Cursor::new();
                let mut ctx2: Ctx = make_test_ctx(".")?;
                rt::push_bytes(&mut cur2.buf, &td[..18]);
                pump(&mut cur2, false, &mut ctx2)?;
                rt::push_bytes(&mut cur2.buf, &td[18..td.len()]);
                pump(&mut cur2, true, &mut ctx2)?;
                assert_eq!(
                    &*bytes_to_str(&ctx2.out).unwrap_or_default(),
                    "{\"ok\":1}\n{\"b\":\"x\\u007fy\"}\n"
                );
                Ok(())
            }
        }
    });
}

// --- Slurp streaming ---
#[test]
fn chunked_pumping_handles_every_split_boundary_on_both_roads() {
    rt::testing::check(|| {
        {
            let _layer_44 = NoWriteStdio::provide();
            let _layer_45 = TestHost::provide();

            let payload: Vec<u8> =
                "  {\"a\":1,\"s\":\"café\"}\n{\"a\":2,\"s\":\"hi\"}{\"a\":3,\"s\":\"ok\"}  \n"
                    .as_bytes()
                    .to_vec();
            let raw = &payload[..];
            let steps: [u64; 3] = [1, 3, 7];
            for si in 0..3u64 {
                let step: u64 = steps[si as usize];
                // Fast path: `.a`
                let mut cf: Ctx = make_test_ctx(".a")?;
                let mut curf: Cursor = Cursor::new();
                let mut at: u64 = 0;
                while at < raw.len() as u64 {
                    let end: u64 = if at + step < raw.len() as u64 {
                        at + step
                    } else {
                        raw.len() as u64
                    };
                    rt::push_bytes(&mut curf.buf, &raw[at as usize..end as usize]);
                    pump(&mut curf, false, &mut cf)?;
                    at = end;
                }
                pump(&mut curf, true, &mut cf)?;
                assert_eq!(&*bytes_to_str(&cf.out).unwrap_or_default(), "1\n2\n3\n");
                // Fallback path: `.a + 10`
                let mut cb: Ctx = make_test_ctx(".a + 10")?;
                let mut curb: Cursor = Cursor::new();
                let mut at2: u64 = 0;
                while at2 < raw.len() as u64 {
                    let end: u64 = if at2 + step < raw.len() as u64 {
                        at2 + step
                    } else {
                        raw.len() as u64
                    };
                    rt::push_bytes(&mut curb.buf, &raw[at2 as usize..end as usize]);
                    pump(&mut curb, false, &mut cb)?;
                    at2 = end;
                }
                pump(&mut curb, true, &mut cb)?;
                assert_eq!(&*bytes_to_str(&cb.out).unwrap_or_default(), "11\n12\n13\n");
            }
            Ok(())
        }
    });
}

#[test]
fn slurp_folds_match_whole_array_semantics() {
    rt::testing::check(|| {
        {
            let _layer_46 = TestHost::provide();

            let rows: Str = Str::lit(
                "{\"a\":1,\"b\":10,\"status\":200}\n{\"a\":2,\"b\":20,\"status\":404}\n{\"a\":1,\"b\":30,\"status\":500}\n{\"a\":3,\"b\":10,\"status\":200}\n",
            );
            // Core slurp aggregations (with and without tail pipes / identity wrappers).
            assert_eq!(
                &*run_slurp_stream("map(select(.status>=400)) | length", &rows)?,
                "2\n"
            );
            assert_eq!(
                &*run_slurp_stream("map(select(.status>=400)) | length | . * 3", &rows)?,
                "6\n"
            );
            assert_eq!(
                &*run_slurp_stream("map(select(.status>=400))", &rows)?,
                "[{\"a\":2,\"b\":20,\"status\":404},{\"a\":1,\"b\":30,\"status\":500}]\n"
            );
            assert_eq!(
                &*run_slurp_stream("[.[] | .status] | unique | length", &rows)?,
                "3\n"
            );
            assert_eq!(
                &*run_slurp_stream("[.[] | .status] | unique", &rows)?,
                "[200,404,500]\n"
            );
            assert_eq!(
                &*run_slurp_stream("[. | .[] | . | .status] | unique | length", &rows)?,
                "3\n"
            );
            assert_eq!(
                &*run_slurp_stream("[.[]? | .status] | unique", &rows)?,
                "[200,404,500]\n"
            );
            assert_eq!(&*run_slurp_stream("length", &rows)?, "4\n");
            assert_eq!(&*run_slurp_stream("[.[]] | length", &rows)?, "4\n");
            assert_eq!(&*run_slurp_stream(". | . | length", &rows)?, "4\n");
            // Empty slurp input.
            assert_eq!(&*run_slurp_stream("length", "")?, "0\n");
            assert_eq!(
                &*run_slurp_stream("map(select(.status>=400)) | length", "")?,
                "0\n"
            );
            assert_eq!(
                &*run_slurp_stream("[.[] | .status] | unique | length", "")?,
                "0\n"
            );
            assert_eq!(&*run_slurp_stream("[.[]] | length", "")?, "0\n");
            assert_eq!(&*run_slurp_stream("map(.a)", "")?, "[]\n");
            assert_eq!(&*run_slurp_stream("[.[] | .a]", "")?, "[]\n");
            // Multi-output, comma ordering, and Hold fallbacks.
            assert_eq!(
                &*run_slurp_stream("[.[] | .a, .b] | unique", &rows)?,
                "[1,2,3,10,20,30]\n"
            );
            assert_eq!(
                &*run_slurp_stream("[(.[] | .a), (.[] | .b)]", &rows)?,
                "[1,2,1,3,10,20,30,10]\n"
            );
            assert_eq!(&*run_slurp_stream("map(empty) | length", &rows)?, "0\n");
            assert_eq!(
                &*run_slurp_stream("map(select(true, true)) | length", &rows)?,
                "8\n"
            );
            assert_eq!(
                &*run_slurp_stream("map(select(false, true, 1) | .a)", &rows)?,
                "[1,1,2,2,1,1,3,3]\n"
            );
            assert_eq!(
                &*run_slurp_stream("map(.a), map(.b)", &rows)?,
                "[1,2,1,3]\n[10,20,30,10]\n"
            );
            assert_eq!(&*run_slurp_stream("[.]", "1\n2\n")?, "[[1,2]]\n");
            assert_eq!(&*run_slurp_stream(". | .", "1\n2\n")?, "[1,2]\n");
            // Nested `.[] | .[]` and optional inner iteration.
            assert_eq!(
                &*run_slurp_stream("[.[] | .[] | . * 10] | unique", "[3,1]\n[2,1]\n[4]\n")?,
                "[10,20,30,40]\n"
            );
            assert_eq!(
                &*run_slurp_stream("[.[] | .[]?] | length", "[1,2]\n42\n[3]\n")?,
                "3\n"
            );
            assert_eq!(
                &*run_slurp_stream(
                    "map(.[] | .x) | length",
                    "[{\"x\":1},{\"x\":2}]\n[{\"x\":3}]\n"
                )?,
                "3\n"
            );
            // Numeric & duplicate-key ordering in zero-alloc value_cmp / unique.
            assert_eq!(
                &*run_slurp_stream("unique", "0\n-0\n1\n1.0\n-2\n-10\n2\n")?,
                "[-10,-2,0,1,2]\n"
            );
            assert_eq!(
                &*run_slurp_stream(
                    "unique",
                    "9007199254740993\n9007199254740992\n9007199254740993\n"
                )?,
                "[9007199254740992,9007199254740993]\n"
            );
            assert_eq!(
                &*run_slurp_stream(
                    "unique | length",
                    "{\"a\":1,\"a\":2}\n{\"a\":2}\n{\"a\":1}\n"
                )?,
                "2\n"
            );
            assert_eq!(&*run_filter(". | unique", "[3,1,2,1]", true)?, "[1,2,3]");
            assert_eq!(&*run_filter(". | reverse", "[1,2,3]", true)?, "[3,2,1]");
            // Short-circuit select skips RHS error; genuine runtime & parse errors abort without stdout.
            assert_eq!(
                &*run_slurp_stream("map(select(.a > 0) | (1/0)) | length", "{\"a\":0}\n")?,
                "0\n"
            );
            assert!(matches!(
                slurp_fault_kind("map(.a) | length", "{\"a\":1}\n42\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("[.[] | .a] | unique | length", "{\"a\":1}\n42\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("map(select(.a > 0)) | length", "{\"a\":1}\n42\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("map(select(.a > 0) | (1/0)) | length", "{\"a\":1}\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("map(.a) | length", "{\"a\":1}\n{bad\n"),
                FaultKind::Parse
            ));
            assert!(matches!(
                slurp_fault_kind(
                    "[.[] | .status] | unique | length",
                    "{\"status\":200}\n{bad\n"
                ),
                FaultKind::Parse
            ));
            assert!(matches!(
                slurp_fault_kind("length", "{\"status\":200}\n{bad\n"),
                FaultKind::Parse
            ));
            Ok(())
        }
    });
}

#[test]
fn slurp_defers_runtime_faults_so_missing_files_and_trailing_parse_errors_win() {
    rt::testing::check(|| {
        {
            let _layer_54 = TestHost::provide();

            // 1. Runtime error followed by trailing invalid JSON -> Parse error (both MapInto and MapCount).
            let p_map: Fault = slurp_fault("map(.a)", "\"hi\"\n{bad\n");
            assert!(matches!(p_map.kind, FaultKind::Parse) && p_map.code() == 5);
            let p_cnt: Fault = slurp_fault("map(.a) | length", "\"hi\"\n{bad\n");
            assert!(matches!(p_cnt.kind, FaultKind::Parse) && p_cnt.code() == 5);
            let p_arr: Fault = slurp_fault("[.[] | .a] | unique", "\"hi\"\n{bad\n");
            assert!(matches!(p_arr.kind, FaultKind::Parse) && p_arr.code() == 5);
            let p_acnt: Fault = slurp_fault("[.[] | .a] | length", "\"hi\"\n{bad\n");
            assert!(matches!(p_acnt.kind, FaultKind::Parse) && p_acnt.code() == 5);
            // 2. Clean inputs with runtime error -> Runtime error (exit 5), preserving the FIRST error.
            let r_map: Fault = slurp_fault("map(.a)", "\"hi\"\n");
            assert!(matches!(r_map.kind, FaultKind::Runtime) && r_map.code() == 5);
            let r_cnt: Fault = slurp_fault("map(.a) | length", "\"hi\"\n");
            assert!(matches!(r_cnt.kind, FaultKind::Runtime) && r_cnt.code() == 5);
            let r_first: Fault = slurp_fault("map(.a)", "42\n\"hi\"\n");
            assert!(
                matches!(r_first.kind, FaultKind::Runtime)
                    && r_first.msg == "Cannot index number with string (\"a\")"
            );
            let r_first_cnt: Fault = slurp_fault("map(.a) | length", "42\n\"hi\"\n");
            assert!(
                matches!(r_first_cnt.kind, FaultKind::Runtime)
                    && r_first_cnt.msg == "Cannot index number with string (\"a\")"
            );
            // Empty tail still surfaces deferred map fault (jq: `map(.a) | empty` exits 5).
            let r_tail: Fault = slurp_fault("map(.a) | empty", "\"hi\"\n");
            assert!(matches!(r_tail.kind, FaultKind::Runtime) && r_tail.code() == 5);
            // 3. Multi-file: runtime fault in first file + missing second file -> Io error (exit 2!).
            {
                let _layer_49 = rt::sys::SystemEnv::provide();
                let _layer_50 = rt::sys::SystemFs::provide();

                let dir: Str = fresh_dir("slurp_err")?;
                let end_47__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_47: {
                    rt::Flow::Value({
                        let str_path: Str = rt::path::join(&dir, "str.json");
                        let missing_path: Str = rt::path::join(&dir, "missing.json");
                        let bad_path: Str = rt::path::join(&dir, "bad.json");
                        match rt::sys::fs::write(&str_path, &"\"hi\"\n".as_bytes().to_vec()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_47 rt::Flow::Return(Err(e.into())),
                        };
                        match rt::sys::fs::write(&bad_path, &"{bad\n".as_bytes().to_vec()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_47 rt::Flow::Return(Err(e.into())),
                        };
                        let f_io_map: Fault = slurp_files_fault(
                            "map(.a)",
                            &vec![str_path.clone(), missing_path.clone()],
                        );
                        assert!(matches!(f_io_map.kind, FaultKind::Io) && f_io_map.code() == 2);
                        let f_io_cnt: Fault = slurp_files_fault(
                            "map(.a) | length",
                            &vec![str_path.clone(), missing_path.clone()],
                        );
                        assert!(matches!(f_io_cnt.kind, FaultKind::Io) && f_io_cnt.code() == 2);
                        let f_bad_map: Fault =
                            slurp_files_fault("map(.a)", &vec![str_path.clone(), bad_path.clone()]);
                        assert!(
                            matches!(f_bad_map.kind, FaultKind::Parse) && f_bad_map.code() == 5
                        );
                        let f_ok_map: Fault = slurp_files_fault("map(.a)", &vec![str_path.clone()]);
                        assert!(
                            matches!(f_ok_map.kind, FaultKind::Runtime) && f_ok_map.code() == 5
                        );
                    })
                };
                {
                    let _ok: bool = match 'try_48: {
                        match rt::sys::fs::remove_tree(&dir) {
                            Ok(v) => v,
                            Err(e) => break 'try_48 Err(e),
                        };
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => false,
                    };
                }
                match end_47__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            // 4. Buffered outputs in MapInto are dropped once a runtime fault is latched (O(1) memory).
            {
                let _layer_52 = NoWriteStdio::provide();
                let _layer_53 = TestHost::provide();

                let vars: Vec<Var> = Vec::new();
                let ast: Ast = parse_query(Str::lit("map(.a)"), vars)?;
                let opts: RunOptions = RunOptions {
                    fmt: Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false,
                    },
                    style: EmitStyle::Json,
                    slurp: true,
                    unbuffered: false,
                    depth_cap: MAX_DOCUMENT_DEPTH,
                };
                let mut ctx: Ctx = make_ctx(ast, opts);
                let payload: Vec<u8> = "{\"a\":1}\n{\"a\":2}\n\"boom\"\n{\"a\":3}\n"
                    .as_bytes()
                    .to_vec();
                let mut cur: Cursor = Cursor::new();
                rt::push_bytes(&mut cur.buf, &payload);
                pump(&mut cur, true, &mut ctx)?;
                assert_eq!(ctx.held.len() as u64, 0);
                let fin: FaultKind = match 'try_51: {
                    match slurped(&mut ctx) {
                        Ok(v) => v,
                        Err(e) => break 'try_51 Err(e),
                    };
                    Ok(FaultKind::Usage)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, .. }) => kind,
                };
                assert!(matches!(fin, FaultKind::Runtime));
                Ok(())
            }
        }
    });
}

#[test]
fn slurp_zero_dom_paths_handle_empty_input_pretty_json_chunks_and_errors() {
    rt::testing::check(|| {
        {
            let _layer_66 = TestHost::provide();

            // 1. Empty & whitespace-only inputs across Hold, Count, Nth, Last, MapCount, MapInto.
            for &empty_in in ["", "   \n\t\r\n  "].iter() {
                assert_eq!(&*run_slurp_stream(".", empty_in)?, "[]\n");
                assert_eq!(&*run_slurp_stream("length", empty_in)?, "0\n");
                assert_eq!(&*run_slurp_stream("map(.) | length", empty_in)?, "0\n");
                assert_eq!(&*run_slurp_stream(".[0]", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream(".[5]", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream(".[-1]", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream("first", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream("last", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream(".[0] | .id", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream("last | .id", empty_in)?, "null\n");
                assert_eq!(&*run_slurp_stream("map(.id) | length", empty_in)?, "0\n");
                assert_eq!(&*run_slurp_stream("[.[] | .x]", empty_in)?, "[]\n");
            }
            // 2. Trailing newlines, missing trailing newline, unspaced adjacent scalars, and 1-byte chunking.
            assert_eq!(&*run_slurp_stream("length", "42")?, "1\n");
            assert_eq!(&*run_slurp_stream(".[0]", "42")?, "42\n");
            assert_eq!(&*run_slurp_stream(".[-1]", "42\n\n")?, "42\n");
            let adj: Str = Str::lit("123\"hi\"{\"a\":1}{\"a\":2}true[1,2]");
            assert_eq!(&*run_slurp_stream("length", &adj)?, "6\n");
            assert_eq!(&*run_slurp_stream(".[0]", &adj)?, "123\n");
            assert_eq!(&*run_slurp_stream(".[1]", &adj)?, "\"hi\"\n");
            assert_eq!(&*run_slurp_stream(".[2] | .a", &adj)?, "1\n");
            assert_eq!(&*run_slurp_stream(".[-1]", &adj)?, "[1,2]\n");
            assert_eq!(&*run_slurp_stream(".[-2]", &adj)?, "true\n");
            assert_eq!(&*run_slurp_stream(".[6]", &adj)?, "null\n");
            assert_eq!(
                &*run_slurp_stream(".[9223372036854775807]", &adj)?,
                "null\n"
            );
            let split_num: Vec<u8> = "12345\n67890".as_bytes().to_vec();
            assert_eq!(&*run_slurp_chunked("length", &split_num, 1)?, "2\n");
            assert_eq!(&*run_slurp_chunked(".[0]", &split_num, 1)?, "12345\n");
            assert_eq!(&*run_slurp_chunked(".[-1]", &split_num, 1)?, "67890\n");
            assert_eq!(&*run_slurp_chunked("first", &split_num, 2)?, "12345\n");
            assert_eq!(&*run_slurp_chunked("last", &split_num, 2)?, "67890\n");
            // 3. Multi-line pretty JSON, escapes, UTF-8, duplicate keys, nested null override, and 7-byte splits.
            let pretty: Str = Str::lit(
                "{\n  \"id\": 1,\n  \"x\": 10,\n  \"x\": 20,\n  \"u\": { \"id\": 7 },\n  \"name\": \"café\"\r\n}\n{\n  \"id\": 2,\n  \"\\u0078\": 30,\n  \"u\": { \"id\": 8 },\n  \"u\": null\n}\n{\n  \"id\": 3,\n  \"status\": 500\n}",
            );
            let pretty_bs: Vec<u8> = pretty.as_bytes().to_vec();
            for &step in [7u64, 64u64, 1024u64].iter() {
                assert_eq!(&*run_slurp_chunked("length", &pretty_bs, step)?, "3\n");
                assert_eq!(&*run_slurp_chunked(".[0] | .x", &pretty_bs, step)?, "20\n");
                assert_eq!(
                    &*run_slurp_chunked(".[0] | .name", &pretty_bs, step)?,
                    "\"café\"\n"
                );
                assert_eq!(&*run_slurp_chunked(".[1] | .x", &pretty_bs, step)?, "30\n");
                assert_eq!(&*run_slurp_chunked(".[-1] | .id", &pretty_bs, step)?, "3\n");
                assert_eq!(&*run_slurp_chunked("first | .id", &pretty_bs, step)?, "1\n");
                assert_eq!(
                    &*run_slurp_chunked("last | .status", &pretty_bs, step)?,
                    "500\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("map(.id) | length", &pretty_bs, step)?,
                    "3\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("map(.) | length", &pretty_bs, step)?,
                    "3\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("[.[] | .x]", &pretty_bs, step)?,
                    "[20,30,null]\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("[.[] | .u.id]", &pretty_bs, step)?,
                    "[7,null,null]\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("map(select(.status>=400)) | length", &pretty_bs, step)?,
                    "1\n"
                );
                assert_eq!(
                    &*run_slurp_chunked("map(select(.status>=400))", &pretty_bs, step)?,
                    "[{\"id\":3,\"status\":500}]\n"
                );
            }
            // 4. Large stream (1,500 objects across multiple 64 KiB read chunks).
            let mut big: Bytes = Bytes::with_capacity(96000);
            for i in 0..1500u64 {
                let st: u64 = if i % 10 == 0 { 500 } else { 200 };
                rt::push_bytes(&mut big, "{\"id\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(i).as_bytes());
                rt::push_bytes(&mut big, ",\"x\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(i % 10).as_bytes());
                rt::push_bytes(&mut big, ",\"status\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(st).as_bytes());
                rt::push_bytes(
                    &mut big,
                    ",\"pad\":\"abcdefghijklmnopqrstuvwxyz0123456789\"}\n".as_bytes(),
                );
            }
            let bv = &big[..];
            assert_eq!(&*run_slurp_chunked("length", bv, 4096)?, "1500\n");
            assert_eq!(&*run_slurp_chunked(".[0] | .id", bv, 4096)?, "0\n");
            assert_eq!(&*run_slurp_chunked(".[749] | .id", bv, 4096)?, "749\n");
            assert_eq!(&*run_slurp_chunked(".[1499] | .id", bv, 4096)?, "1499\n");
            assert_eq!(&*run_slurp_chunked(".[1500]", bv, 4096)?, "null\n");
            assert_eq!(&*run_slurp_chunked(".[-1] | .id", bv, 4096)?, "1499\n");
            assert_eq!(
                &*run_slurp_chunked("map(.id) | length", bv, 4096)?,
                "1500\n"
            );
            assert_eq!(
                &*run_slurp_chunked("[.[] | .x] | length", bv, 4096)?,
                "1500\n"
            );
            assert_eq!(
                &*run_slurp_chunked("map(select(.status>=400)) | length", bv, 4096)?,
                "150\n"
            );
            // A skipped slurp row must still validate every escape.
            assert_eq!(
                &*run_slurp_stream(".[1].s", "{\"id\":1}\n{\"id\":2,\"s\":\"\\uDC00\"}\n")?,
                "\"\u{fffd}\"\n"
            );
            for &q in ["length", ".[0]", "first", ".[1].s", "map(.id) | length"].iter() {
                assert!(matches!(
                    slurp_fault_kind(q, "{\"id\":1}\n{\"id\":2,\"s\":\"\\uD800\"}\n"),
                    FaultKind::Parse
                ));
            }
            for &q in [
                "length",
                ".[0]",
                ".[-1]",
                "first",
                "last",
                "map(.id) | length",
                "[.[] | .x]",
                "map(select(.status>=400))",
            ]
            .iter()
            {
                assert!(matches!(
                    slurp_fault_kind(q, "{\"id\":1}\n{bad\n"),
                    FaultKind::Parse
                ));
                let bad_utf8: Vec<u8> = vec![
                    123, 34, 105, 100, 34, 58, 49, 125, 10, 123, 34, 107, 34, 58, 34, 0xff, 34,
                    125, 10,
                ];
                // jq repairs invalid bytes in string data, including a skipped row.
                let repaired = run_slurp_chunked(q, &bad_utf8, 64)?;
                assert_eq!(
                    &*repaired,
                    &*run_slurp_stream(q, "{\"id\":1}\n{\"k\":\"�\"}\n")?
                );
            }
            assert!(matches!(
                slurp_fault_kind(".[0] | .a", "42\n{bad\n"),
                FaultKind::Parse
            ));
            assert!(matches!(
                slurp_fault_kind(".[0] | .a", "42\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("map(.u.id) | length", "{\"u\":{\"id\":1}}\n{\"u\":42}\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("[.[] | .u.id]", "{\"u\":{\"id\":1}}\n{\"u\":42}\n"),
                FaultKind::Runtime
            ));
            assert!(matches!(
                slurp_fault_kind("map(.u.id) | length", "{\"u\":42}\n{bad\n"),
                FaultKind::Parse
            ));
            // 6. O(1) held buffer bound on Nth (<= 1) and Count/Last (0) across large stream.
            {
                let _layer_61 = NoWriteStdio::provide();
                let _layer_62 = TestHost::provide();

                for &q in ["length", ".[-1]", ".[749]"].iter() {
                    let vars: Vec<Var> = Vec::new();
                    let ast: Ast = parse_query(rt::owned(&q), vars)?;
                    let opts: RunOptions = RunOptions {
                        fmt: Format {
                            compact: true,
                            sorted: false,
                            zero: false,
                            indent: 2,
                            tab: false,
                            ascii: false,
                            color: false,
                            seq: false,
                        },
                        style: EmitStyle::Json,
                        slurp: true,
                        unbuffered: false,
                        depth_cap: MAX_DOCUMENT_DEPTH,
                    };
                    let mut ctx: Ctx = make_ctx(ast, opts);
                    let mut cur: Cursor = Cursor::new();
                    rt::push_bytes(&mut cur.buf, bv);
                    pump(&mut cur, true, &mut ctx)?;
                    if q == ".[749]" {
                        assert_eq!(ctx.held.len() as u64, 1);
                    } else {
                        assert_eq!(ctx.held.len() as u64, 0);
                    }
                }
            }
            // 7. Direct document() call with trailing garbage under slurp rejects without passing.
            {
                let _layer_64 = NoWriteStdio::provide();
                let _layer_65 = TestHost::provide();

                let vars: Vec<Var> = Vec::new();
                let ast: Ast = parse_query(Str::lit("length"), vars)?;
                let opts: RunOptions = RunOptions {
                    fmt: Format {
                        compact: true,
                        sorted: false,
                        zero: false,
                        indent: 2,
                        tab: false,
                        ascii: false,
                        color: false,
                        seq: false,
                    },
                    style: EmitStyle::Json,
                    slurp: true,
                    unbuffered: false,
                    depth_cap: MAX_DOCUMENT_DEPTH,
                };
                let mut ctx: Ctx = make_ctx(ast, opts);
                let junk: Vec<u8> = "{\"a\":1} {\"b\":2}".as_bytes().to_vec();
                let dk: FaultKind = match 'try_63: {
                    match document(&mut ctx, &junk, true) {
                        Ok(v) => v,
                        Err(e) => break 'try_63 Err(e),
                    };
                    Ok(FaultKind::Usage)
                } {
                    Ok(v) => v,
                    Err(Fault { kind, .. }) => kind,
                };
                assert!(matches!(dk, FaultKind::Parse));
                Ok(())
            }
        }
    });
}

// --- Fold and keyed-update roads ---
#[test]
fn a_fallback_rewrite_inside_a_keyed_reduce_clears_the_stale_key_index() {
    rt::testing::check(|| {
        // The key reads the document (`length | tostring | .[0:0]` is always `""`), which keeps the
        // whole update on the shared-key-index road instead of the one-member keyed road.
        // `.["0","zz"] |= empty` names two members, which the owned writer does not plan, so that
        // step goes through the general writer and drops `"0"`: every surviving member slides down
        // one position. The next step writes `"1"` through the index; a stale position would bump
        // `"2"` instead, and a shorter object would read past its end.
        let q: Str = Str::lit(
            "reduce range(30) as \u{24}k ({}; .[((if \u{24}k == 20 then (\"0\",\"zz\") elif \u{24}k == 21 then \"1\" else (\u{24}k|tostring) end) + (length|tostring|.[0:0]))] |= (if \u{24}k == 20 then empty elif . == null then 1 else . + 1 end))",
        );
        assert_eq!(
            &*run_filter(&q, "null", true)?,
            "{\"1\":2,\"2\":1,\"3\":1,\"4\":1,\"5\":1,\"6\":1,\"7\":1,\"8\":1,\"9\":1,\"10\":1,\"11\":1,\"12\":1,\"13\":1,\"14\":1,\"15\":1,\"16\":1,\"17\":1,\"18\":1,\"19\":1,\"22\":1,\"23\":1,\"24\":1,\"25\":1,\"26\":1,\"27\":1,\"28\":1,\"29\":1}"
        );
        Ok(())
    });
}

#[test]
fn a_keyed_reduce_carries_null_past_an_empty_right_side() {
    rt::testing::check(|| {
        // jq: an update that makes no value leaves the accumulator `null`, and the next step builds
        // on it instead of ending the fold.
        assert_eq!(
            &*run_filter(
                "reduce range(3) as \u{24}k ({}; .[\u{24}k|tostring] = (\u{24}k | select(. != 1)))",
                "null",
                true
            )?,
            "{\"2\":2}"
        );
        assert_eq!(
            &*run_filter(
                "reduce range(4) as \u{24}k ({}; .[\u{24}k|tostring] = (\u{24}k | select(. != 2)))",
                "null",
                true
            )?,
            "{\"3\":3}"
        );
        assert_eq!(
            &*run_filter(
                "reduce range(2) as \u{24}k ({}; .[\u{24}k] = (1|empty))",
                "null",
                true
            )?,
            "null"
        );
        assert_eq!(
            &*run_filter(
                "reduce (1,2) as \u{24}k ({}; .[\u{24}k] += (1|empty))",
                "null",
                true
            )?,
            "null"
        );
        // An empty member list names no path, so the document is left alone (`{} | .[empty] = 1`).
        assert_eq!(
            &*run_filter(
                "reduce range(3) as \u{24}k ({}; .[(\u{24}k|tostring) | select(false)] = \u{24}k)",
                "null",
                true
            )?,
            "{}"
        );
        // The last value the right side makes is the one that lands.
        assert_eq!(
            &*run_filter(
                "reduce range(2) as \u{24}k ({}; .[\u{24}k|tostring] = (if \u{24}k == 0 then (1,2) else 3 end))",
                "null",
                true
            )?,
            "{\"0\":2,\"1\":3}"
        );
        Ok(())
    });
}

#[test]
fn keyed_assignment_reads_its_right_side_and_names_its_member_in_jq_s_order() {
    rt::testing::check(|| {
        // `=`/`op=` read the right side before they name the member, so a key filter that would
        // fault is never run when the right side makes no value...
        assert_eq!(
            &*run_filter(
                "reduce (1,2) as \u{24}k ({}; .[(\u{24}k | if . == 1 then error(\"key\") else tostring end)] = (1|empty))",
                "null",
                true
            )?,
            "null"
        );
        // ...and when both sides fault, the right side is the one that surfaces.
        match 'try_67: {
            let _ = match run_filter(
                "reduce (1,2) as \u{24}k ({}; .[(\u{24}k | error(\"key\"))] = (1|error(\"rhs\")))",
                "null",
                true,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "rhs");
            }
        };
        // `|=` names the member first, so an empty member list never runs the filter.
        assert_eq!(
            &*run_filter(
                "reduce range(3) as \u{24}k ({}; .[(\u{24}k|tostring) | select(false)] |= (1|error(\"boom\")))",
                "null",
                true
            )?,
            "{}"
        );
        Ok(())
    });
}

#[test]
fn an_owned_assignment_reads_its_right_side_before_it_names_the_path() {
    rt::testing::check(|| {
        // The owned writer plans `.[$k]` by running the key filter, so `=`/`op=` read the right
        // side first: an `empty` right side makes nothing and a faulting one is the fault that
        // surfaces, even when the key filter would fault too.
        assert_eq!(&*run_filter(".[error(\"key\")] = empty", "{}", true)?, "");
        assert_eq!(&*run_filter(".[error(\"key\")] = empty", "[]", true)?, "");
        assert_eq!(&*run_filter(".[error(\"key\")] += empty", "{}", true)?, "");
        match 'try_68: {
            let _ = match run_filter(".[error(\"key\")] = error(\"rhs\")", "{}", true) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "rhs");
            }
        };
        match 'try_69: {
            let _ = match run_filter(".[error(\"key\")] += error(\"rhs\")", "{}", true) {
                Ok(v) => v,
                Err(e) => break 'try_69 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "rhs");
            }
        };
        // `reduce` carries `null` past the empty update, and `foreach` emits nothing for one.
        assert_eq!(
            &*run_filter(
                "reduce range(1) as \u{24}k ({}; .[error(\"key\")] = empty)",
                "null",
                true
            )?,
            "null"
        );
        assert_eq!(
            &*run_filter(
                "reduce range(1) as \u{24}k ([]; .[error(\"key\")] = empty)",
                "null",
                true
            )?,
            "null"
        );
        assert_eq!(
            &*run_filter(
                "foreach (1,2) as \u{24}x ({}; .[error(\"key\")] = empty)",
                "null",
                true
            )?,
            ""
        );
        match 'try_70: {
            let _ = match run_filter(
                "foreach (1,2) as \u{24}x ({}; .[error(\"key\")] = error(\"rhs\"))",
                "null",
                true,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_70 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "rhs");
            }
        };
        Ok(())
    });
}

#[test]
fn a_keyed_op_runs_every_right_side_value_and_keeps_the_last() {
    rt::testing::check(|| {
        // `+=` with a generator applies every value in order; an earlier one that cannot be added
        // faults as jq does instead of being skipped in favour of the last.
        match 'try_71: {
            let _ = match run_filter(
                "reduce range(1) as \u{24}k ({\"a\":10}; .a += (\"bad\",2))",
                "null",
                true,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_71 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "number (10) and string (\"bad\") cannot be added");
            }
        };
        match 'try_72: {
            let _ = match run_filter(
                "reduce range(1) as \u{24}k ({\"a\":10}; .a += (2,\"bad\"))",
                "null",
                true,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_72 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "number (10) and string (\"bad\") cannot be added");
            }
        };
        // Each value combines with the member's old value, never with the one before it, and
        // `reduce` keeps the last: `10 + 2`, then `12 + 2`.
        assert_eq!(
            &*run_filter(
                "reduce range(1) as \u{24}k ({\"a\":10}; .a += (1,2))",
                "null",
                true
            )?,
            "{\"a\":12}"
        );
        assert_eq!(
            &*run_filter(
                "reduce range(2) as \u{24}k ({\"a\":10}; .a += (1,2))",
                "null",
                true
            )?,
            "{\"a\":14}"
        );
        Ok(())
    });
}

#[test]
fn reduce_nesting_is_o_n_and_keeps_multi_reference_value_semantics() {
    rt::testing::check(|| {
        {
            let _layer_73 = TestHost::provide();

            let stack_bytes: u64 = ensure_stack();
            assert_eq!(
                &*run_filter_deep(
                    "reduce range(10000) as \u{24}i (null; [.]) | length",
                    "null",
                    true,
                    stack_bytes
                )?,
                "1"
            );
        }
        // Multi-reference accumulator `[., .]` must still clone cleanly without losing either copy.
        assert_eq!(
            &*run_filter("reduce range(4) as \u{24}i (1; [., .])", "null", true)?,
            "[[[[1,1],[1,1]],[[1,1],[1,1]]],[[[1,1],[1,1]],[[1,1],[1,1]]]]"
        );
        // `foreach` nesting stays correct as well.
        assert_eq!(
            &*run_filter(
                "foreach range(3) as \u{24}i (null; [.]; length)",
                "null",
                true
            )?,
            "1\n1\n1"
        );
        Ok(())
    });
}

/// Folds that build one value from `N` items, and what each gives for 2,000 of them.
pub(crate) const FOLDS: [(&str, &str); 18] = [
    (
        r"reduce range(N) as $i ([]; . + [$i]) | [length, .[0], .[-1]]",
        "[2000,0,1999]",
    ),
    (
        r#"foreach range(N) as $i ({}; .["k\($i)"] = $i; empty)"#,
        "",
    ),
    (
        r#"[foreach range(N) as $i ({}; .["k\($i)"] = $i; length)] | last"#,
        "2000",
    ),
    (
        r"[foreach range(N) as $i ([]; .[$i] = $i; length)] | last",
        "2000",
    ),
    (
        r#"[foreach range(N) as $i ({}; .["k\($i)"] = (.k0 // 0) + $i; length)] | last"#,
        "2000",
    ),
    (
        r#"[foreach range(N) as $i ({}; .["k\($i)"] = $i; {n: length})] | last"#,
        r#"{"n":2000}"#,
    ),
    (
        r#"[foreach range(N) as $i ({}; .["k\($i)"] = (. | length); length)] | last"#,
        "2000",
    ),
    (
        r#"[foreach range(N) as $i ({a:{}}; .a["k\($i)"] = $i; .a | length)] | last"#,
        "2000",
    ),
    (
        r#"reduce range(N) as $i ({}; .["k\($i)"] = (. | length)) | length"#,
        "2000",
    ),
    (
        r#"def outer(g): def a: g; def b: a; [foreach range(N) as $i ({}; .["k\($i)"] = $i; b)] | last; outer(length)"#,
        "2000",
    ),
    (
        r#"def step($i): .["k\($i)"] = $i; [foreach range(N) as $i ({}; step($i); {n: length})] | last"#,
        r#"{"n":2000}"#,
    ),
    (
        r#"def step(f): .["k\(f)"] = f; [foreach range(N) as $i ({}; step($i); {n: length})] | last"#,
        r#"{"n":2000}"#,
    ),
    (
        r#"def inner($k; $v): .[$k] = $v; def outer($i): inner("k\($i)"; $i); [foreach range(N) as $i ({}; outer($i); {n: length})] | last"#,
        r#"{"n":2000}"#,
    ),
    (
        r#"def s1($i): .["a\($i)"] = $i; def s2($i): .n = ($i + 1); reduce range(N) as $i ({}; s1($i) | s2($i)) | [length, .n]"#,
        "[2001,2000]",
    ),
    (
        r#"def step($i): "k\($i)" as $k | .[$k] = $i; reduce range(N) as $i ({}; step($i)) | length"#,
        "2000",
    ),
    (
        r#"def step($i): (.["k\($i)"] = $i)?; reduce range(N) as $i ({}; step($i)) | length"#,
        "2000",
    ),
    (
        r#"def bucket: .a.b; reduce range(N) as $i ({}; (bucket | .["k\($i)"]) = $i) | .a.b | length"#,
        "2000",
    ),
    (
        r#"def step($i): .["k\($i)"] = $i | if $i >= 32 then del(.["k\($i - 32)"]) else . end; reduce range(N) as $i ({}; step($i)) | length"#,
        "32",
    ),
];

pub(crate) fn run_fold(fold: &str, items: &str, streamed: bool) -> Result<Str, Fault> {
    let filter = rt::text::replace(fold, "range(N)", &rt::text(&[&"range(", &items, &")"]));
    if streamed {
        run_stream(&filter, "null", None)
    } else {
        run_filter(&filter, "null", true)
    }
}

/// What `fold` gives, and how many heap bytes that takes. Over 2,000 items, none here needs more than
/// 34,000 allocations.
pub(crate) fn run_counted(fold: &str, items: &str, streamed: bool) -> Result<(Str, u64), Fault> {
    let _budget = AllocBudget::new(100_000);
    let before = rt::perf::heap_bytes();
    let out = run_fold(fold, items, streamed)?;
    Ok((out, rt::perf::heap_bytes() - before))
}

#[test]
fn a_fold_over_twice_the_items_takes_twice_the_memory() {
    rt::testing::check(|| {
        for (fold, answer) in FOLDS.iter() {
            for &streamed in [false, true].iter() {
                let (_, once) = run_counted(fold, "1000", streamed)?;
                let (out, twice) = run_counted(fold, "2000", streamed)?;
                assert!(
                    out == *answer,
                    "{}",
                    rt::text(&[
                        &fold,
                        &" (streamed: ",
                        &streamed,
                        &") gave ",
                        &out,
                        &", not ",
                        &answer
                    ])
                );
                // Copying a value that grows at every step would take four times the memory.
                assert!(
                    twice < once * 3,
                    "{}",
                    rt::text(&[
                        &fold,
                        &" (streamed: ",
                        &streamed,
                        &") took ",
                        &once,
                        &" bytes, then ",
                        &twice
                    ])
                );
            }
        }
        Ok(())
    });
}

/// None of the 17 growing folds takes more than 100 million steps over 8,000 items, and the
/// deleting fold finishes under 200 million. A fold whose every step searches the other keys takes
/// over 550 million.
pub(crate) fn run_8k(fold: &str) -> Result<Str, Fault> {
    let _steps = rt::steps::StepBudget::new(250_000_000);
    run_fold(fold, "8000", fold.contains("foreach"))
}

#[test]
fn a_fold_finds_each_key_it_reads_or_writes_without_searching_the_others() {
    rt::testing::check(|| {
        // `@budget(max_steps)` aborts via a trap without returning a `Fault` or running `defer`, so
        // neither `try/catch` nor `defer` can print on failure only. The test runner captures and hides
        // stderr on passing runs unless `--show-output` is passed; on a trap in a default
        // (non-`--release`) test run, the last `dbg` line just before the trap report names the fold
        // that ran out of steps.
        for (fold, _) in FOLDS.iter() {
            let _ = run_8k(&rt::owned(&fold))?;
        }
        Ok(())
    });
}

#[test]
fn a_streamed_foreach_keeps_jq_s_values_on_every_update_shape() {
    rt::testing::check(|| {
        // `jq 1.7`'s answers for the same queries, on the road that now moves its state: a keyed
        // `+=`, `|=` on a member that exists, an update that makes no value (it emits nothing and
        // carries `null` on), a `null` seed, and a `foreach` nested in the source of another.
        assert_eq!(
            &*run_stream(
                "foreach range(4) as \u{24}i ({}; .[\u{22}k\u{5c}(\u{24}i % 2)\u{22}] += 1; .[\u{22}k0\u{22}])",
                "null",
                None
            )?,
            "1\n1\n2\n2"
        );
        assert_eq!(
            &*run_stream(
                "foreach range(3) as \u{24}i ({\u{22}a\u{22}:0}; .a |= (. + 1); .a)",
                "null",
                None
            )?,
            "1\n2\n3"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(3) as \u{24}i ({}; .[(\u{24}i|tostring)] = (\u{24}i | select(. != 1)))]",
                "null",
                None
            )?,
            "[{\u{22}0\u{22}:0},{\u{22}2\u{22}:2}]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(3) as \u{24}i ({}; .[(\u{24}i|tostring)] = \u{24}i)]",
                "null",
                None
            )?,
            "[{\u{22}0\u{22}:0},{\u{22}0\u{22}:0,\u{22}1\u{22}:1},{\u{22}0\u{22}:0,\u{22}1\u{22}:1,\u{22}2\u{22}:2}]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(2) as \u{24}i (null; .[(\u{24}i|tostring)] = \u{24}i)]",
                "null",
                None
            )?,
            "[{\u{22}0\u{22}:0},{\u{22}0\u{22}:0,\u{22}1\u{22}:1}]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach (foreach range(2) as \u{24}j (0; . + \u{24}j)) as \u{24}i (0; . + \u{24}i + 1)]",
                "null",
                None
            )?,
            "[1,3]"
        );
        Ok(())
    });
}

#[test]
fn a_streamed_foreach_keeps_the_general_writer_s_answers_for_a_non_object_seed() {
    rt::testing::check(|| {
        // The keyed road starts only from an object, as `reduce_one_into` does: a `null` seed and a
        // string seed keep the general writer's jq answers, including its fault. jq 1.7 printed each
        // byte below for the same query.
        assert_eq!(
            &*run_stream(
                "[foreach range(2) as \u{24}i (null; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; empty)]",
                "null",
                None
            )?,
            "[]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(2) as \u{24}i (null; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; .)]",
                "null",
                None
            )?,
            "[{\u{22}k0\u{22}:0},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1}]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(1) as \u{24}i (null; .a |= empty; .)]",
                "null",
                None
            )?,
            "[null]"
        );
        assert_eq!(
            &*run_stream(
                "[foreach range(2) as \u{24}i ({\u{22}a\u{22}:0}; .a |= (. + 1); empty)]",
                "null",
                None
            )?,
            "[]"
        );
        match 'try_77: {
            let _ = match run_stream(
                "[foreach range(2) as \u{24}i (\u{22}s\u{22}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; empty)]",
                "null",
                None,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_77 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert!(msg.contains("Cannot index"));
            }
        };
        Ok(())
    });
}

#[test]
fn owned_updates_and_group_by_keep_the_in_place_fast_path() {
    rt::testing::check(|| {
        // These are whole nodes: the evaluator moves the array instead of cloning it, and a
        // successful run never takes the streaming walker.
        assert_eq!(
            &*run_filter(
                "[range(0; 100000)] | .[] |= . + 1 | .[0] + .[99999]",
                "null",
                true
            )?,
            "100001"
        );
        assert_eq!(
            &*run_filter("[range(0; 2000)] | group_by(. % 3) | length", "null", true)?,
            "3"
        );
        assert_eq!(
            &*run_filter("[range(0; 1000)] | .[] |= . * 2 | add", "null", true)?,
            "999000"
        );
        {
            let _layer_78 = rt::sys::MemFs::provide();
            let _layer_79 = TestHost::provide();

            let (scode, sout, _) = cli_text(
                "[1]\n[2]\n",
                &[Str::lit("-s"), Str::lit("-c"), Str::lit(".[] |= . + [7]")],
            )?;
            assert!(scode == 0 && sout == "[[1,7],[2,7]]\n");
            Ok(())
        }
    });
}

// --- Performance and memory ceilings ---
#[test]
fn large_from_entries_objects_stay_linear_and_keep_their_order() {
    rt::testing::check(|| {
        let mut json_arr: Bytes = Bytes::new();
        rt::push_byte(&mut json_arr, 91);
        for i in 0..500u64 {
            if i > 0 {
                rt::push_byte(&mut json_arr, 44);
            }
            rt::push_bytes(&mut json_arr, "{\"key\":\"k".as_bytes());
            rt::bytes::bytes_::push_u64(&mut json_arr, i);
            rt::push_bytes(&mut json_arr, "\",\"value\":".as_bytes());
            rt::bytes::bytes_::push_u64(&mut json_arr, i);
            rt::push_byte(&mut json_arr, 125);
        }
        // Overwrite an early key and check it updates in place without duplicating.
        rt::push_bytes(
            &mut json_arr,
            ",{\"key\":\"k3\",\"value\":9999}]".as_bytes(),
        );
        let s: Str = bytes_to_str(&json_arr).unwrap_or_else(|_| Str::lit("[]"));
        assert_eq!(&*run_filter("from_entries | length", &s, true)?, "500");
        assert_eq!(&*run_filter("from_entries | .k3", &s, true)?, "9999");
        assert_eq!(
            &*run_filter("from_entries | keys_unsorted | .[3]", &s, true)?,
            "\"k3\""
        );
        assert_eq!(
            &*run_filter(
                "from_entries | . + {\"k499\": 7777, \"k500\": 500} | length",
                &s,
                true
            )?,
            "501"
        );
        assert_eq!(
            &*run_filter("from_entries | . * {\"k10\": 42} | .k10", &s, true)?,
            "42"
        );
        Ok(())
    });
}

// A one-value slurp pipeline moves the held array instead of cloning it.
#[test]
fn slurp_pipelines_that_make_one_value_move_the_held_array_instead_of_cloning_it() {
    rt::testing::check(|| {
        {
            let _layer_82 = TestHost::provide();

            // Every query below is one `-s` pipeline: it can make at most one value, so the held array is
            // evaluated in place. jq 1.7's bytes for the same input are the expected strings.
            let rows: Str = Str::lit(
                "{\"k\":\"b\",\"n\":1,\"a\":2,\"b\":1}\n{\"k\":\"a\",\"n\":2,\"a\":1,\"b\":2}\n{\"k\":\"b\",\"n\":3,\"a\":1,\"b\":1}\n{\"k\":\"a\",\"n\":4,\"a\":1,\"b\":2}\n",
            );
            assert_eq!(
                &*run_slurp_stream("group_by(.k) | map(map(.n))", &rows)?,
                "[[2,4],[1,3]]\n"
            );
            assert_eq!(
                &*run_slurp_stream("sort_by(.k) | map(.n)", &rows)?,
                "[2,4,1,3]\n"
            );
            assert_eq!(
                &*run_slurp_stream("sort_by([.a, .b]) | map(.n)", &rows)?,
                "[3,2,4,1]\n"
            );
            assert_eq!(
                &*run_slurp_stream("sort_by([.a, .b]) | map(.n)", &rows)?,
                &*run_slurp_stream("sort_by(.a, .b) | map(.n)", &rows)?
            );
            assert_eq!(
                &*run_slurp_stream("unique_by([.a, .b]) | length", &rows)?,
                "3\n"
            );
            // jq's total order: null < false < true < number < string < array < object.
            let mixed: Str = Str::lit(
                "{\"v\":{}}\n{\"v\":[]}\n{\"v\":\"x\"}\n{\"v\":1}\n{\"v\":true}\n{\"v\":false}\n{\"v\":null}\n",
            );
            assert_eq!(
                &*run_slurp_stream("sort_by(.v) | map(.v | type)", &mixed)?,
                "[\"null\",\"boolean\",\"boolean\",\"number\",\"string\",\"array\",\"object\"]\n"
            );
            // Empty held array: both orders make an empty array, and `length` is 0.
            assert_eq!(&*run_slurp_stream("group_by(.k)", "")?, "[]\n");
            assert_eq!(&*run_slurp_stream("group_by(.k) | length", "")?, "0\n");
            assert_eq!(&*run_slurp_stream("sort_by(.ms) | length", "")?, "0\n");
            assert_eq!(
                &*run_slurp_stream("sort_by([.a, .b]) | length", " \n\t")?,
                "0\n"
            );
            // 20,000 records: stable order on equal keys, groups in key order, and multi-key sort.
            let mut big: Bytes = Bytes::with_capacity(1_000_000);
            for i in 0..20000u64 {
                rt::push_bytes(&mut big, "{\"k\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(i % 3).as_bytes());
                rt::push_bytes(&mut big, ",\"ms\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(i % 7).as_bytes());
                rt::push_bytes(&mut big, ",\"n\":".as_bytes());
                rt::push_bytes(&mut big, u64_text(i).as_bytes());
                rt::push_bytes(&mut big, "}\n".as_bytes());
            }
            let bv = &big[..];
            assert_eq!(
                &*run_slurp_chunked("group_by(.k) | map(length)", bv, 65536)?,
                "[6667,6667,6666]\n"
            );
            assert_eq!(
                &*run_slurp_chunked("sort_by(.k) | map(.n) | .[0:6]", bv, 65536)?,
                "[0,3,6,9,12,15]\n"
            );
            assert_eq!(
                &*run_slurp_chunked("sort_by([.k, .ms]) | map(.n) | .[0:8]", bv, 65536)?,
                "[0,21,42,63,84,105,126,147]\n"
            );
            assert_eq!(
                &*run_slurp_chunked("sort_by(.ms) | length", bv, 65536)?,
                "20000\n"
            );
            assert_eq!(
                &*run_slurp_chunked("group_by([.k, .ms]) | map(length) | add", bv, 65536)?,
                "20000\n"
            );
            // The same held array read in 4 KiB pieces makes the same bytes as one 64 KiB piece.
            let q: Str = Str::lit("sort_by([.k, .ms]) | map(.n) | .[0:12]");
            assert_eq!(
                &*run_slurp_chunked(&q, bv, 4096)?,
                &*run_slurp_chunked(&q, bv, 65536)?
            );
            // The walker used to clone the held array and every element: ~3.0 KB per record. Moving the
            // array in place costs the parsed values only (~0.9 KB per record), well under this ceiling.
            let h0: u64 = rt::perf::heap_bytes();
            assert_eq!(
                &*run_slurp_chunked("group_by(.k) | length", bv, 65536)?,
                "3\n"
            );
            let h1: u64 = rt::perf::heap_bytes();
            assert!((if h1 >= h0 { h1 - h0 } else { 0 }) < 30_000_000);
            let s0: u64 = rt::perf::heap_bytes();
            assert_eq!(
                &*run_slurp_chunked("sort_by([.k, .ms]) | length", bv, 65536)?,
                "20000\n"
            );
            let s1: u64 = rt::perf::heap_bytes();
            assert!((if s1 >= s0 { s1 - s0 } else { 0 }) < 30_000_000);
            Ok(())
        }
    });
}

// --- Depth and recursion guards ---
#[test]
fn the_recursion_cap_is_computed_from_the_real_stack_bytes() {
    rt::testing::check(|| {
        // 8 MiB — the fixed-platform default and what `ulimit -Hs 8192` leaves — holds 179
        // evaluator frames; only a genuinely larger limit reaches MAX_CALL_DEPTH.
        assert_eq!(call_depth_cap(8_388_608), 179);
        assert_eq!(call_depth_cap(0), 179);
        assert_eq!(call_depth_cap(1_048_576), 1);
        assert_eq!(call_depth_cap(1_048_576 + 40_960 * 10), 10);
        assert_eq!(call_depth_cap(268_435_456), 4096);
        // A cap from an 8 MiB budget is a typed fault, never the guard page.
        assert!(matches!(
            fault_kind_deep(
                "def f(\u{24}n): if \u{24}n <= 0 then 0 else 1 + f(\u{24}n - 1) end; 0 | f(1000)",
                "null",
                DEFAULT_STACK_BYTES
            ),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn a_caught_fault_leaves_no_recursion_depth_behind() {
    rt::testing::check(|| {
        // Every one of these 300 iterations enters a user call that faults and is caught. If
        // `ast.depth` leaked on the error path the 257th would report "recursion limit exceeded".
        assert_eq!(
            &*run_filter(
                "[range(300) | try (def f: error(\"e\"); f) catch \"ok\"] | length",
                "null",
                true
            )?,
            "300"
        );
        assert_eq!(
            &*run_filter(
                "[range(300) | try (def g(\u{24}x): error(\u{24}x); g(\"e\")) catch \"ok\"] | length",
                "null",
                true
            )?,
            "300"
        );
        assert_eq!(
            &*run_filter(
                "def f: error(\"e\"); [range(300) | try f catch \"ok\"] | length",
                "null",
                true
            )?,
            "300"
        );
        Ok(())
    });
}

#[test]
fn crash_guards_idempotent_deep_predicates_wrap_cap_repeat_cap_and_utf_8_keywords() {
    rt::testing::check(|| {
        // Consecutive ? deduplicates to a single Node.Try so long chains never blow the stack.
        let q_try: Str = rt::str_concat("(1/0)", &rt::text::repeat("?", 500));
        assert_eq!(&*run_filter(&q_try, "null", true)?, "");
        // Deep and/or/not predicate chains bail out of compile_pred at MAX_PRED_DEPTH and evaluate iteratively.
        let mut q_and: Str = Str::lit("select(.a == 1");
        let mut q_or: Str = Str::lit("select(.a == 2");
        let mut q_not: Str = Str::lit("select(.a");
        for _ in 0..200u64 {
            q_and.push_str(" and .a == 1");
            q_or.push_str(" or .a == 2");
            q_not.push_str(" | not");
        }
        q_and.push_str(")");
        q_or.push_str(")");
        q_not.push_str(")");
        let ast_and: Ast = parse_query(q_and.clone(), Vec::new())?;
        assert!(matches!(
            fast_plan_of(
                &ast_and,
                ast_and.root,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            ),
            None
        ));
        assert_eq!(&*run_filter(&q_and, "{\"a\":1}", true)?, "{\"a\":1}");
        assert_eq!(&*run_filter(&q_or, "{\"a\":1}", true)?, "");
        assert_eq!(&*run_filter(&q_not, "{\"a\":1}", true)?, "{\"a\":1}");
        // Deep field chain (> MAX_DEPTH) refuses fast path without blowing trie depth.
        let deep_path: Str = rt::text::repeat(".a", 140);
        let ast_dp: Ast = parse_query(deep_path.clone(), Vec::new())?;
        assert!(matches!(
            fast_plan_of(
                &ast_dp,
                ast_dp.root,
                Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false
                },
                EmitStyle::Json
            ),
            None
        ));
        assert!(matches!(
            fault_kind(&deep_path, "{\"a\":1}"),
            FaultKind::Runtime
        ));
        // Container constructor cap blocks pathological `1 | [.] | [.] | ...` value nesting.
        let ok_wrap: Str = rt::str_concat("1", &rt::text::repeat(" | [.]", 512));
        let bad_wrap: Str = rt::str_concat("1", &rt::text::repeat(" | [.]", 513));
        assert_eq!(run_filter(&ok_wrap, "null", true)?.len() as u64, 1025);
        assert!(matches!(
            fault_kind(&bad_wrap, "null"),
            FaultKind::Compile(_)
        ));
        // String repeat limit matches jq 1.7 INT32_MAX ceiling.
        assert!(matches!(
            fault_kind("\"a\" * 2147483648", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind("\"ab\" * 1073741824", "null"),
            FaultKind::Runtime
        ));
        // Multi-byte UTF-8 never traps utf8_boundary in Parser.at_word.
        assert!(matches!(fault_kind("é", "null"), FaultKind::Compile(_)));
        assert!(matches!(fault_kind("😀", "null"), FaultKind::Compile(_)));
        assert!(matches!(fault_kind(".é", "null"), FaultKind::Compile(_)));
        assert_eq!(
            &*run_filter("\"é\" | try .a catch \"ok\"", "null", true)?,
            "\"ok\""
        );
        Ok(())
    });
}

/// Runs the zero-DOM byte plan over `data` when `filter` has one, else `Fallback`.
pub(crate) fn run_fast_plan(
    filter: &str,
    data: &[u8],
    fmt: Format,
    style: EmitStyle,
    out: &mut Bytes,
) -> Result<StepOutcome, Fault> {
    let vars: Vec<Var> = Vec::new();
    let ast: Ast = parse_query(rt::owned(&filter), vars)?;
    let root: NodeId = ast.root;
    let plan: FastPlan = match fast_plan_of(&ast, root, fmt, style) {
        Some(value) => value,
        None => return Ok(StepOutcome::Fallback),
    };
    let at: u64 = skip_json_space(data, 0);
    if at >= data.len() as u64 || data[at as usize] != 123 {
        return Ok(StepOutcome::Fallback);
    }
    let mut slots: Vec<Span> = make_slots(plan.slot_count);
    let mut dup: DupScratch = make_dup_scratch();
    let outcome = fast_plan_at_mode(
        out, &mut slots, &mut dup, data, at, &plan, fmt, style, false,
    );
    match outcome {
        StepOutcome::Emitted { end, truthy } => {
            if skip_json_space(data, end) == data.len() as u64 {
                Ok(StepOutcome::Emitted { end, truthy })
            } else {
                Ok(StepOutcome::Fallback)
            }
        }
        StepOutcome::Skipped(end) => {
            if skip_json_space(data, end) == data.len() as u64 {
                Ok(StepOutcome::Skipped(end))
            } else {
                Ok(StepOutcome::Fallback)
            }
        }
        StepOutcome::Fallback => Ok(StepOutcome::Fallback),
    }
}

/// Whether the byte plan accepts `data` as one complete document.
pub(crate) fn fast_accepts(filter: &str, data: &[u8]) -> Result<bool, Fault> {
    let mut out: Bytes = Bytes::new();
    Ok(!matches!(
        run_fast_plan(
            filter,
            data,
            Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false
            },
            EmitStyle::Json,
            &mut out
        )?,
        StepOutcome::Fallback
    ))
}

/// Feeds `data[at..]` to a fresh framer and reports what it found.
pub(crate) fn scan_value(data: &[u8], at: u64, complete: bool) -> FeedResult {
    let mut f: Framer = rt::Framer::new();
    f.feed_eof(&data[at as usize..data.len()], complete)
}

/// Whether std.json reads `data` as one document.
pub(crate) fn std_json_accepts(data: &[u8]) -> bool {
    match 'try_84: {
        let _ = match rt::json::decode_bytes::<rt::json::Value>(data) {
            Ok(v) => v,
            Err(e) => break 'try_84 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Bad { .. }) => false,
    }
}

/// Runs `filter` in slurp mode over in-memory `input`, returning the rendered bytes.
pub(crate) fn run_slurp_stream(filter: &str, input: &str) -> Result<Str, Fault> {
    {
        let _layer_85 = NoWriteStdio::provide();
        let _layer_86 = TestHost::provide();

        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(rt::owned(&filter), vars)?;
        let opts: RunOptions = RunOptions {
            fmt: Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            style: EmitStyle::Json,
            slurp: true,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        };
        let mut ctx: Ctx = make_ctx(ast, opts);
        let bytes: Vec<u8> = input.as_bytes().to_vec();
        let mut cur: Cursor = Cursor::new();
        rt::push_bytes(&mut cur.buf, &bytes);
        pump(&mut cur, true, &mut ctx)?;
        slurped(&mut ctx)?;
        Ok(bytes_to_str(&ctx.out).unwrap_or_default())
    }
}

/// The fault kind a slurp run raises, or `Usage` when it succeeds.
pub(crate) fn slurp_fault_kind(filter: &str, input: &str) -> FaultKind {
    match 'try_87: {
        let _ = match run_slurp_stream(filter, input) {
            Ok(v) => v,
            Err(e) => break 'try_87 Err(e),
        };
        Ok(FaultKind::Usage)
    } {
        Ok(v) => v,
        Err(Fault { kind, .. }) => kind,
    }
}

/// The typed fault a slurp run raises; the test compares its kind, message and code.
pub(crate) fn slurp_fault(filter: &str, input: &str) -> Fault {
    match 'try_88: {
        let _ = match run_slurp_stream(filter, input) {
            Ok(v) => v,
            Err(e) => break 'try_88 Err(e),
        };
        Ok(usage())
    } {
        Ok(v) => v,
        Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
    }
}

/// The typed fault a multi-file slurp run raises.
pub(crate) fn slurp_files_fault(filter: &str, paths: &Vec<Str>) -> Fault {
    {
        let _layer_91 = NoWriteStdio::provide();
        let _layer_92 = TestHost::provide();

        match 'try_89: {
            let vars: Vec<Var> = Vec::new();
            let ast: Ast = match parse_query(rt::owned(&filter), vars) {
                Ok(v) => v,
                Err(e) => break 'try_89 Err(e),
            };
            let opts: RunOptions = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: true,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            for i in 0..paths.len() as u64 {
                let mut cur: Cursor = Cursor::new();
                match read_file(
                    &rt::OsPath::from_str(&paths[i as usize]),
                    &mut cur,
                    &mut ctx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_89 Err(e),
                };
            }
            match slurped(&mut ctx) {
                Ok(v) => v,
                Err(e) => break 'try_89 Err(e),
            };
            Ok(usage())
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Fault { kind, msg, path },
        }
    }
}

/// `run_slurp_stream` with `input` fed in `chunk`-byte pieces, pinning chunk boundaries.
pub(crate) fn run_slurp_chunked(filter: &str, input: &[u8], chunk: u64) -> Result<Str, Fault> {
    {
        let _layer_94 = NoWriteStdio::provide();
        let _layer_95 = TestHost::provide();

        let vars: Vec<Var> = Vec::new();
        let ast: Ast = parse_query(rt::owned(&filter), vars)?;
        let opts: RunOptions = RunOptions {
            fmt: Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            style: EmitStyle::Json,
            slurp: true,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        };
        let mut ctx: Ctx = make_ctx(ast, opts);
        let mut cur: Cursor = Cursor::new();
        let mut i: u64 = 0;
        while i < input.len() as u64 {
            let end: u64 = if i + chunk < input.len() as u64 {
                i + chunk
            } else {
                input.len() as u64
            };
            rt::push_bytes(&mut cur.buf, &input[i as usize..end as usize]);
            pump(&mut cur, false, &mut ctx)?;
            i = end;
        }
        pump(&mut cur, true, &mut ctx)?;
        slurped(&mut ctx)?;
        Ok(bytes_to_str(&ctx.out).unwrap_or_default())
    }
}

/// Runs `filter` over one document through the document pipeline, rendering with `fmt`/`style`.
pub(crate) fn run_doc_with(
    filter: &str,
    doc: &str,
    fmt: Format,
    style: EmitStyle,
) -> Result<Str, Fault> {
    run_doc_bytes(filter, doc.as_bytes(), fmt, style)
}

/// Runs `filter` through the streaming evaluator (the road a top-level `foreach` takes).
pub(crate) fn run_stream(filter: &str, input: &str, stop: Option<u64>) -> Result<Str, Fault> {
    let vars: Vec<Var> = Vec::new();
    let mut ast: Ast = parse_query_for_stack(rt::owned(&filter), vars, DEFAULT_STACK_BYTES)?;
    let root: NodeId = ast.root;
    let value: Value = match decode_strict_str(input) {
        Ok(v) => v,
        Err(Bad { .. }) => return Err(parse_fault("invalid JSON")),
    };
    let mut results: Vec<Value> = Vec::new();
    let end_96__ = 'defer_96: {
        {
            let _layer_97 = TestHost::provide();

            match eval_limited_buf(&mut ast, root, &value, stop, &mut results) {
                Ok(v) => v,
                Err(e) => break 'defer_96 Err(e),
            }
        }
        let mut out: Bytes = Bytes::with_capacity(128);
        let fmt: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        for i in 0..results.len() as u64 {
            if i > 0 {
                rt::push_byte(&mut out, 10);
            }
            render(&clone_value(&results[i as usize]), fmt, 0, &mut out);
        }
        Ok(bytes_to_str(&out).unwrap_or_default())
    };
    drain_buf_iter(&mut results);
    end_96__
}

#[test]
fn counting_a_selection_preserves_alternative_values_and_skips_the_unused_branch() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "[.[] | select(.a // true)] | length",
                "[{}, {\"a\":false}, {\"a\":0}]",
                true
            )?,
            "3"
        );
        assert_eq!(
            &*run_filter("[select(. // true)] | length", "null", true)?,
            "1"
        );
        assert_eq!(
            &*run_filter("[select(. // error(\"unused\"))] | length", "3", true)?,
            "1"
        );
        assert_eq!(
            &*run_filter("[select((false,true,2) // 0)] | length", "{}", true)?,
            "2"
        );
        Ok(())
    });
}

#[test]
fn a_streamed_fold_keeps_sibling_defs_apart_and_first_stops_it_before_a_later_branch_faults() {
    rt::testing::check(|| {
        // Sibling lexical defs capturing an outer filter parameter (including shadowing `length`).
        assert_eq!(
            &*run_stream(
                "def outer(g): [foreach range(3) as \u{24}i ({}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; g)]; outer(.)",
                "null",
                None
            )?,
            "[{\u{22}k0\u{22}:0},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1,\u{22}k2\u{22}:2}]"
        );
        assert_eq!(
            &*run_stream(
                "def outer(g): def a: g; def b: a; [foreach range(3) as \u{24}i ({}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; b)]; outer(.)",
                "null",
                None
            )?,
            "[{\u{22}k0\u{22}:0},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1,\u{22}k2\u{22}:2}]"
        );
        assert_eq!(
            &*run_stream(
                "def outer(g): def a: g; def length: a; [foreach range(3) as \u{24}i ({}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; length)]; outer(.)",
                "null",
                None
            )?,
            "[{\u{22}k0\u{22}:0},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1,\u{22}k2\u{22}:2}]"
        );
        // `first(...)` short-circuits generator branches inside `foreach` extract before later branches fault.
        assert_eq!(
            &*run_stream(
                "first(foreach (0, 1) as \u{24}i ({a: 1, b: \u{22}x\u{22}}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; (.a, .b) + 1))",
                "null",
                None
            )?,
            "2"
        );
        assert_eq!(
            &*run_stream(
                "first(foreach (0, 1) as \u{24}i ({a: 10}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; .[(\u{22}a\u{22}, 1)]))",
                "null",
                None
            )?,
            "10"
        );
        assert_eq!(
            &*run_stream(
                "first(foreach (0, 1) as \u{24}i ({a: 10}; .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; has(\u{22}a\u{22}, 1)))",
                "null",
                None
            )?,
            "true"
        );
        Ok(())
    });
}

#[test]
fn owned_user_def_evaluation_preserves_lexical_scoping_value_snapshot_aliasing_fault_rollback_and_late_errors()
 {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "{a: 0, b: {c: 1}} | def f(\u{24}snap; \u{24}i): .a = \u{24}i | .b.c = (\u{24}i + 1) | {now: ., snap: \u{24}snap}; f(.; 9)",
                "null",
                true
            )?,
            "{\u{22}now\u{22}:{\u{22}a\u{22}:9,\u{22}b\u{22}:{\u{22}c\u{22}:10}},\u{22}snap\u{22}:{\u{22}a\u{22}:0,\u{22}b\u{22}:{\u{22}c\u{22}:1}}}"
        );
        assert_eq!(
            &*run_filter(
                "{a: {b: {k0: 0}}} | . as \u{24}root | .a.b as \u{24}sb | def step(\u{24}i): .a.b[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; (reduce range(1, 10) as \u{24}i (.; step(\u{24}i))) as \u{24}end | [(\u{24}root.a.b | length), (\u{24}sb | length), (\u{24}end.a.b | length)]",
                "null",
                true
            )?,
            "[1,1,10]"
        );
        assert_eq!(
            &*run_filter(
                "{} | def outer(\u{24}x): def apply(f): 999 as \u{24}x | f; apply(.[\u{22}k\u{5c}(\u{24}x)\u{22}] = \u{24}x); outer(42)",
                "null",
                true
            )?,
            "{\u{22}k42\u{22}:42}"
        );
        assert_eq!(
            &*run_filter(
                "def a(\u{24}i): .[\u{22}a\u{5c}(\u{24}i)\u{22}] = \u{24}i; def b(\u{24}i): def a(\u{24}j): .[\u{22}s\u{5c}(\u{24}j)\u{22}] = (\u{24}j * 10); a(\u{24}i); def c(\u{24}i): a(\u{24}i); reduce range(2) as \u{24}i ({}; b(\u{24}i) | c(\u{24}i))",
                "null",
                true
            )?,
            "{\u{22}s0\u{22}:0,\u{22}a0\u{22}:0,\u{22}s1\u{22}:10,\u{22}a1\u{22}:1}"
        );
        assert_eq!(
            &*run_filter(
                "{a: 1} | def sn(\u{24}k): .[\u{24}k] = .; sn(\u{22}s1\u{22}) | sn(\u{22}s2\u{22}) | [.a, .s1.a, .s2.s1.a]",
                "null",
                true
            )?,
            "[1,1,1]"
        );
        assert_eq!(
            &*run_stream(
                "def step(\u{24}i): .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i; [foreach range(3) as \u{24}i ({}; step(\u{24}i); .)]",
                "null",
                None
            )?,
            "[{\u{22}k0\u{22}:0},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1},{\u{22}k0\u{22}:0,\u{22}k1\u{22}:1,\u{22}k2\u{22}:2}]"
        );
        assert_eq!(
            &*run_filter(
                "{a: {x: 1}} | def bad: (.a.x = 99 | .a.y = (1/0)); [(try bad catch \u{22}caught\u{22}), (try (bad // .) catch .)]",
                "null",
                true
            )?,
            "[\u{22}caught\u{22},\u{22}number (1) and number (0) cannot be divided because the divisor is zero\u{22}]"
        );
        assert_eq!(
            &*run_filter(
                "def step(\u{24}i): if \u{24}i == 19999 then error(\u{22}late-\u{5c}(length)\u{22}) else .[\u{22}k\u{5c}(\u{24}i)\u{22}] = \u{24}i end; try (reduce range(20000) as \u{24}i ({}; step(\u{24}i))) catch .",
                "null",
                true
            )?,
            "\u{22}late-19999\u{22}"
        );
        Ok(())
    });
}

#[test]
fn integer_sort_group_by_and_streaming_with_entries_preserve_jq_semantics() {
    rt::testing::check(|| {
        // Mixed literal and computed integers >= 32 items preserve stability and literal-zero negation.
        assert_eq!(
            &*run_filter(
                "[range(40) | -.] | sort | [length, first, last, (last | -.)]",
                "null",
                true
            )?,
            "[40,-39,0,0]"
        );
        assert_eq!(
            &*run_filter(
                "([range(32) | 1] + [0, (0 + 0)]) | sort | [(.[0] | -.), (.[1] | -.)]",
                "null",
                true
            )?,
            "[0,-0]"
        );
        assert_eq!(
            &*run_filter(
                "([range(32) | 1] + [(0 + 0), 0]) | sort | [(.[0] | -.), (.[1] | -.)]",
                "null",
                true
            )?,
            "[-0,0]"
        );
        assert_eq!(
            &*run_filter(
                "([range(32) | 1] + [9007199254740993, (9007199254740992 + 0)]) | unique | length",
                "null",
                true
            )?,
            "2"
        );
        // Counting/radix int keys for group_by, unique_by, sort_by, plus fallback to empty/decimal keys.
        assert_eq!(
            &*run_filter(
                "[range(100)] | group_by(. % 3) | map([length, first, last])",
                "null",
                true
            )?,
            "[[34,0,99],[33,1,97],[33,2,98]]"
        );
        assert_eq!(
            &*run_filter("[range(100)] | unique_by(. % 4)", "null", true)?,
            "[0,1,2,3]"
        );
        assert_eq!(
            &*run_filter("[range(64)] | sort_by(-.) | [first, last]", "null", true)?,
            "[63,0]"
        );
        assert_eq!(
            &*run_filter(
                "[range(40)] | group_by(if . == 20 then empty else . % 2 end) | map(length)",
                "null",
                true
            )?,
            "[1,19,20]"
        );
        assert_eq!(
            &*run_filter(
                "([range(32) | . + 10] + [5, 5.00000000000000000001]) | unique_by(.) | length",
                "null",
                true
            )?,
            "34"
        );
        assert_eq!(
            &*run_filter(
                "([range(32) | . + 10] + [(2 + 3), 5.00000000000000000001]) | unique_by(.) | length",
                "null",
                true
            )?,
            "33"
        );
        // Wide-span (> 65536 and > 2^32) integer keys stay sorted and stable.
        assert_eq!(
            &*run_filter(
                "[range(40) | . * 100000] | reverse | sort_by(.) | [first, last]",
                "null",
                true
            )?,
            "[0,3900000]"
        );
        assert_eq!(
            &*run_filter(
                "[range(40) | . * 10000000000] | reverse | group_by(.) | [length, first[0], last[0]]",
                "null",
                true
            )?,
            "[40,0,390000000000]"
        );
        assert_eq!(
            &*run_filter(
                "([range(40) | . * 10000000000] + [0, (0 + 0)]) | reverse | sort | [length, (.[0] | -.), (.[1] | -.), last]",
                "null",
                true
            )?,
            "[42,-0,0,390000000000]"
        );
        assert_eq!(
            &*run_filter(
                "([range(40) | . * 10000000000] + [10000000000]) | unique | length",
                "null",
                true
            )?,
            "40"
        );
        // Streaming with_entries, direct `.value` update, deferred from_entries error, and depth guard.
        assert_eq!(
            &*run_filter("with_entries(.value += 1)", "{\"a\":1,\"\":2}", true)?,
            "{\"a\":2,\"\":3}"
        );
        assert_eq!(
            &*run_filter(
                "with_entries(.value //= 9)",
                "{\"a\":null,\"b\":false,\"c\":2}",
                true
            )?,
            "{\"a\":9,\"b\":9,\"c\":2}"
        );
        assert_eq!(
            &*run_filter("with_entries(.value |= empty)", "{\"a\":1}", true)?,
            "{\"a\":null}"
        );
        assert_eq!(
            &*run_filter("with_entries(.value += empty)", "{\"a\":1}", true)?,
            "{}"
        );
        assert_eq!(
            &*run_filter("with_entries(.value += (1/0))", "{}", true)?,
            "{}"
        );
        // FreshLabel RHS must run per entry (not hoisted), matching unfused `to_entries | map(f) | from_entries`.
        let lbl = ".value = (1 | label \u{24}x | try break \u{24}x catch .)";
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"with_entries(", &lbl, &")"]),
                "{\"a\":0,\"b\":0}",
                true
            )?,
            "{\"a\":{\"__jq\":0},\"b\":{\"__jq\":1}}"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"with_entries(", &lbl, &")"]),
                "{\"a\":0,\"b\":0}",
                true
            )?,
            &*run_filter(
                &rt::text(&[&"to_entries | map(", &lbl, &") | from_entries"]),
                "{\"a\":0,\"b\":0}",
                true
            )?
        );
        // Deep compound assignment with an EnvVar RHS enters the direct branch and borrows the existing slot.
        assert_eq!(
            &*run_filter(
                "[2] as \u{24}x | {a: (null | setpath([range(65530)|0]; 1))} | with_entries(.value += \u{24}x) | .a | length",
                "null",
                true
            )?,
            "2"
        );
        // Trailing empty `[]` at MAX_TREE_DEPTH matches unfused `to_entries | map(...) | from_entries`.
        assert_eq!(
            &*run_filter(
                "{a: 1} | with_entries(.value = (null | setpath([range(65534)|0]; []))) | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "{a: 1} | with_entries(.value |= (null | setpath([range(65534)|0]; []))) | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "{a: 1} | with_entries({key: .key, value: (null | setpath([range(65534)|0]; []))}) | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "try (with_entries(if .key == \"a\" then 5 else error(\"boom\") end)) catch .",
                "{\"a\":1,\"b\":2}",
                true
            )?,
            "\"boom\""
        );
        assert_eq!(
            &*r2_msg(
                "{a: 1} | with_entries({key: .key, value: (null | setpath([range(65535)|0]; 1))})",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "try ({a: 1, b: 2} | with_entries(if .key == \"a\" then {key: \"a\", value: (null | setpath([range(65535)|0]; 1))} else error(\"boom\") end)) catch .",
                "null",
                true
            )?,
            "\"boom\""
        );
        assert_eq!(
            &*run_filter(
                "try ({a: 1, b: 2} | with_entries(.value |= if . == 1 then (null | setpath([range(65535)|0]; 1)) else error(\"boom\") end)) catch .",
                "null",
                true
            )?,
            "\"boom\""
        );
        Ok(())
    });
}

#[test]
fn typed_option_u64_stream_stops_distinguish_some_0_some_2_and_none() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_stream("1, 2, 3, error(\u{22}stop\u{22})", "null", Some(0))?,
            ""
        );
        assert_eq!(
            &*run_stream("1, 2, 3, error(\u{22}stop\u{22})", "null", Some(2))?,
            "1\n2"
        );
        assert_eq!(&*run_stream("1, 2, 3", "null", None)?, "1\n2\n3");
        assert_eq!(&*run_stream("limit(0; repeat(1))", "null", None)?, "");
        assert_eq!(&*run_stream("limit(2; repeat(1))", "null", None)?, "1\n1");
        assert_eq!(
            &*run_stream("limit(infinite; 1, 2, 3)", "null", Some(2))?,
            "1\n2"
        );
        assert_eq!(
            &*run_stream("limit(infinite; 1, 2, 3)", "null", None)?,
            "1\n2\n3"
        );
        assert_eq!(&*run_stream("skip(infinite; 1, 2, 3)", "null", None)?, "");
        assert_eq!(&*run_stream("nth(infinite; 1, 2, 3)", "null", None)?, "");
        assert_eq!(
            &*run_filter("[path(limit(infinite; .a, .b))]", "{\"a\":1,\"b\":2}", true)?,
            "[[\"a\"],[\"b\"]]"
        );
        assert_eq!(
            &*run_filter("[path(skip(infinite; .a, .b))]", "{\"a\":1,\"b\":2}", true)?,
            "[]"
        );
        assert_eq!(
            &*run_filter("[path(nth(infinite; .a, .b))]", "{\"a\":1,\"b\":2}", true)?,
            "[]"
        );
        Ok(())
    });
}

#[test]
fn deep_recursive_generators_bounded_repeat_and_exact_integer_range_sinks() {
    rt::testing::check(|| {
        // Both tail-recursive and bracketed recursive generators exceed the 8 MiB native-stack cap.
        assert_eq!(
            &*run_filter(
                "def upto(\u{24}m): if . < \u{24}m then ., (. + 1 | upto(\u{24}m)) end; 0 | [upto(8192)] | [length, first, last]",
                "null",
                true
            )?,
            "[8193,0,8192]"
        );
        assert_eq!(
            &*run_filter(
                "def pyr(\u{24}m): def rec: if . < \u{24}m then ., (. + 1 | rec), . end; rec; 0 | [pyr(10000)] | [length, .[0], .[10000], .[-1]]",
                "null",
                true
            )?,
            "[20001,0,10000,0]"
        );
        assert_eq!(
            &*run_filter(
                "def down(\u{24}n): if \u{24}n <= 0 then 0 else down(\u{24}n - 1) end; [down(10000), (0 | down(10000))]",
                "null",
                true
            )?,
            "[0,0]"
        );
        // Container-reading recursion stays borrowed instead of cloning at each level.
        assert_eq!(
            &*run_filter(
                "def leaves: if type == \"array\" then .[] | leaves else . end; null | setpath([range(40)|0]; [range(100)]) | [leaves] | length",
                "null",
                true
            )?,
            "100"
        );
        // Bounded repeat past MAX_LOOP_STEPS succeeds; silent, nested-limit, and unbounded loops still fault.
        assert_eq!(
            &*run_filter("[limit(1048576; repeat(1))] | length", "null", true)?,
            "1048576"
        );
        assert_eq!(
            &*run_filter(
                "[limit(1000005; repeat(1) | . + 1)] | [length, last]",
                "null",
                true
            )?,
            "[1000005,2]"
        );
        assert!(matches!(
            fault_kind_deep("[limit(1; repeat(empty))]", "null", DEFAULT_STACK_BYTES),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind_deep(
                "[limit(1; repeat(limit(1; 1) | empty))]",
                "null",
                DEFAULT_STACK_BYTES
            ),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind_deep(
                "[limit(1; def f: (limit(1; 1) | empty), f; f)]",
                "null",
                DEFAULT_STACK_BYTES
            ),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind_deep("[nth(infinite; repeat(1))]", "null", DEFAULT_STACK_BYTES),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind_deep("def f: 1, f; last(f)", "null", DEFAULT_STACK_BYTES),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind_deep("def f: 1, f; [f] | length", "null", DEFAULT_STACK_BYTES),
            FaultKind::Runtime
        ));
        // Exact integer range sinks preserve literal-zero first element and guard u64 count overflow.
        assert_eq!(
            &*run_filter(
                "[last(range(0; 1)) | -., (last(range(0; 5)))]",
                "null",
                true
            )?,
            "[0,4]"
        );
        assert_eq!(
            &*run_filter(
                "[last(range(10; 0; -3)), ([range(10; 0; -3)] | length)]",
                "null",
                true
            )?,
            "[1,4]"
        );
        assert_eq!(&*run_filter("last(range(0; 0))", "null", true)?, "");
        assert_eq!(
            &*run_filter(
                "try ([range(18447) | range(999999999999999)] | length) catch .",
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        assert_eq!(
            &*run_filter("last(range(18447) | range(999999999999999))", "null", true)?,
            "999999999999998"
        );
        assert_eq!(
            &*run_filter(
                "last((range(18447) | range(999999999999999)), limit(2; 5, 7, 9))",
                "null",
                true
            )?,
            "7"
        );
        assert_eq!(
            &*run_filter(
                "last((range(18447) | range(999999999999999)), try limit(5; 1, error(\"x\")))",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "try ([range(2049) | limit(9007199254740991; repeat(1))] | length) catch .",
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        assert_eq!(
            &*run_filter(
                "try ([range(2049)] | map(limit(9007199254740991; repeat(1))) | length) catch .",
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        Ok(())
    });
}

#[test]
fn trampoline_bounds_call_chain_depth_keeps_nested_containers_borrowed_and_guards_slurp_limit_overflow()
 {
    rt::testing::check(|| {
        // Wide shallow branching generator (2^20 - 1 = 1,048,575 calls, depth 20) succeeds both unbounded and bounded.
        let wide =
            "def f(\u{24}n): if \u{24}n <= 0 then . else f(\u{24}n - 1), f(\u{24}n - 1) end; ";
        assert_eq!(
            &*run_filter(&rt::text(&[&wide, &"0 | [f(19)] | length"]), "null", true)?,
            "524288"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&wide, &"0 | first(f(19) | select(. == 2))"]),
                "null",
                true
            )?,
            ""
        );
        // Progress in a left sibling branch resets the deferred right sibling's depth even after a nested call.
        assert_eq!(
            &*run_filter(
                "def b: empty; def a: 1, b; def f: a, f; [limit(1000005; f)] | length",
                "null",
                true
            )?,
            "1000005"
        );
        // Nested container-reading calls, bracketed/chained pure accesses, and dot-reading commas avoid cloning.
        assert_eq!(
            &*run_filter(
                "def walk0: if type == \"array\" and length == 1 then .[0] | walk0 else .[] end; def go: setpath([range(40)|0]; [range(100)]) | walk0; [go] | length",
                "null",
                true
            )?,
            "100"
        );
        assert_eq!(
            &*run_filter(
                "def h: if . == null then empty else .v, (.next | h) end; def main: reduce range(40) as \u{24}i (null; {v: \u{24}i, next: .}) | h; [main] | [length, first, last]",
                "null",
                true
            )?,
            "[40,39,0]"
        );
        assert_eq!(
            &*run_filter(
                "def p: {a: {b: [10, 20]}} | (.a.b | (.[1], length)); [p]",
                "null",
                true
            )?,
            "[20,2]"
        );
        assert_eq!(
            &*run_filter(
                "def q: {a: {b: [10, 20]}} | ((.a.b | length) | ., . + 1); [q]",
                "null",
                true
            )?,
            "[2,3]"
        );
        // Near-u64::MAX limit sub-sink stops at rem + 1, preserves prefix count, and drops trailing error/break payloads.
        let near_max = "(range(18446) | range(999999999999999)), range(744073709570060)";
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"try ([",
                    &near_max,
                    &", (label \u{24}out | limit(5; 1, 2, break \u{24}out))] | length) catch ."
                ]),
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"try ([",
                    &near_max,
                    &", limit(5; 1, 2, error(\"x\"))] | length) catch ."
                ]),
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"try ([",
                    &near_max,
                    &", limit(9007199254740991; repeat(1) | . + 1)] | length) catch ."
                ]),
                "null",
                true
            )?,
            "\"array length overflow\""
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"[",
                    &near_max,
                    &", (try limit(5; 1, 2) catch empty)] | length"
                ]),
                "null",
                true
            )?,
            "18446744073709551615"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"[", &near_max, &", (try range(10) catch empty)] | length"]),
                "null",
                true
            )?,
            "18446744073709551615"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"try ([",
                    &near_max,
                    &", limit(5; 1, error(\"x\"))] | length) catch ."
                ]),
                "null",
                true
            )?,
            "\"x\""
        );
        // Slurped MapCount guards u64 overflow, preserves parse-error precedence, and keeps exact > 2^53 counts and -0.
        let sf = slurp_fault(
            "map(range(10000) | range(999999999999999)) | length",
            "null\nnull\n",
        );
        assert!(matches!(sf.kind, FaultKind::Runtime) && sf.msg == "array length overflow");
        assert!(matches!(
            slurp_fault_kind(
                "map(range(10000) | range(999999999999999)) | length",
                "null\nnull\n{bad\n"
            ),
            FaultKind::Parse
        ));
        assert_eq!(
            &*run_slurp_stream("map(range(11) | range(999999999999999)) | length", "null\n")?,
            "10999999999999989\n"
        );
        assert_eq!(&*run_slurp_stream("map(empty) | length | -.", "")?, "-0\n");
        Ok(())
    });
}
