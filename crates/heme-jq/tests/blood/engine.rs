use crate::support::*;
use heme_jq::fast::Step;
use heme_jq::fast::plan::{Builder, Direct, Emit, FastPlan, MAX_SLOTS, path};
use heme_jq::fast::scan::{Dup, Track, WALK, skip_scalar, skip_val};
use heme_jq::json::PAIR_ERROR;
use heme_jq::stack::{DEFAULT_STACK_BYTES, call_depth_cap};
use heme_jq::stream::Cursor;
use heme_jq::write::FLUSH;

fn text(out: &[u8]) -> &str {
    std::str::from_utf8(out).unwrap()
}

/// Whether the reader refuses a document for a high surrogate without its low one.
fn bad_pair(d: &[u8]) -> Option<String> {
    let e = decode_strict_str(text(d)).err()?;
    e.msg.contains(PAIR_ERROR).then_some(e.msg)
}

fn run_fold(fold: &str, items: &str, streamed: bool) -> Result<String, Fault> {
    let filter = fold.replace("range(N)", &format!("range({items})"));
    if streamed {
        run_stream(filter, "null", None)
    } else {
        run_filter(filter, "null", true)
    }
}

/// What `fold` gives, and how many heap bytes that takes.
fn run_counted(fold: &str, items: &str, streamed: bool) -> Result<(String, usize), Fault> {
    let (bytes, count) = (heap_bytes(), heap_allocs());
    let out = run_fold(fold, items, streamed)?;
    assert!(heap_allocs() - count < 100_000);
    Ok((out, heap_bytes() - bytes))
}

fn cpu_seconds() -> f64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the pointer is valid for the call.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut t) };
    t.tv_sec as f64 + t.tv_nsec as f64 / 1e9
}

// bjq's engine contract: the scanner and framer that cut input into documents, the zero-DOM fast
// paths that must answer like the general evaluator, the streaming and slurp roads, the owned
// update/fold writers, and the ceilings that turn runaway work into typed faults.

// --- Input scanning and framing ---

#[test]
fn unbalanced_or_empty_input_is_a_parse_error() {
    big(|| {
        assert!(fault_kind(".", r#"{"a":1"#) == Kind::Parse);
        assert!(fault_kind(".", "x") == Kind::Parse);
        assert!(fault_kind(".", "") == Kind::Parse);
        Ok(())
    })
}

#[test]
fn the_scanner_finds_each_document_s_end_and_enforces_delimiters() {
    big(|| {
        let text = "{\"a\":1}\n[1,2]  3";
        let bytes = text.as_bytes();
        let data = bytes;
        assert!(scan_value(data, 0, false) == Scanned::Value(7));
        assert!(scan_value(data, 8, false) == Scanned::Value(5));
        assert!(scan_value(data, 15, true) == Scanned::Value(1));
        assert!(scan_value(data, 15, false) == Scanned::NeedMore);
        let one = "1".as_bytes();
        assert!(scan_value(one, 0, true) == Scanned::Value(1));
        assert!(scan_value(one, 0, false) == Scanned::NeedMore);

        // Fused literals and numbers must be refused, never split into two docs
        assert!(scan_value(b"truefalse", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"truefalse", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"true1", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"false-1", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"null.1", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"1true", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"1-2", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"01", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"1.", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"1e+", 0, true) == Scanned::Invalid);
        assert!(scan_value(b"true", 0, false) == Scanned::NeedMore);
        assert!(scan_value(b"true", 0, true) == Scanned::Value(4));
        assert!(scan_value(b"tx", 0, false) == Scanned::Invalid);

        // Vertical tab and form feed are NOT JSON whitespace
        let mut vt = vec![];
        vt.extend("true".bytes());
        vt.push(11);
        vt.extend("true".bytes());
        assert!(scan_value(&vt, 0, true) == Scanned::Invalid);

        // Adjacent self-delimiting jq stream tokens ARE allowed
        assert!(scan_value(b"true{}", 0, false) == Scanned::Value(4));
        assert!(scan_value(b"true[]", 0, false) == Scanned::Value(4));
        assert!(scan_value(b"true\"a\"", 0, false) == Scanned::Value(4));
        assert!(scan_value(b"1{}", 0, false) == Scanned::Value(1));
        assert!(scan_value(b"1[]", 0, false) == Scanned::Value(1));
        assert!(scan_value(b"1\"a\"", 0, false) == Scanned::Value(1));
        Ok(())
    })
}

#[test]
fn bad_object_keys_fail_before_eof() {
    big(|| {
        assert!(scan_value(b"{1:2}", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"{foo:1}", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"{\"a\":1,}", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"{\"a\":1, 2:3}", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"{\"a\":1 \"b\":2}", 0, false) == Scanned::Invalid);
        assert!(scan_value(b"{\"a\":\"\\x\"}", 0, false) == Scanned::Invalid);
        Ok(())
    })
}

#[test]
fn the_framer_handles_cross_chunk_delimiters_surrogates_and_bounded_carry() {
    big(|| {
        {
            // 1. Cross-chunk scalar delimited by next value's opening brace (consumed == 0 path).
            let mut c1 = make_test_ctx(".")?;
            let mut cur1 = Cursor::new();
            feed(&mut c1, &mut cur1, b"123".as_ref(), false)?;
            assert!(!cur1.b.rest().is_empty());
            feed(&mut c1, &mut cur1, b"{\"a\":4}".as_ref(), true)?;
            assert!(cur1.b.rest().is_empty());
            assert!(cur1.b.rest().is_empty());
            assert!(output(&c1) == "123\n{\"a\":4}\n");

            // 2. Cross-chunk fused scalar "true" + "false" is rejected cleanly as Parse.
            let mut c2 = make_test_ctx(".")?;
            let mut cur2 = Cursor::new();
            feed(&mut c2, &mut cur2, b"true".as_ref(), false)?;
            let fk = feed(&mut c2, &mut cur2, b"false", true).err().unwrap().kind;
            assert!(fk == Kind::Parse);

            // 3. Cross-chunk "tr" + "ue" + empty EOF flushes buffered scalar.
            let mut c3 = make_test_ctx(".")?;
            let mut cur3 = Cursor::new();
            feed(&mut c3, &mut cur3, b"tr".as_ref(), false)?;
            feed(&mut c3, &mut cur3, b"ue".as_ref(), false)?;
            feed(&mut c3, &mut cur3, b"", true)?;
            assert!(cur3.b.rest().is_empty());
            assert!(output(&c3) == "true\n");

            // 4. Byte-by-byte UTF-8 and UTF-16 surrogate pair across chunk boundaries.
            let mut c4 = make_test_ctx(".s")?;
            let mut cur4 = Cursor::new();
            let surr = "{\"s\":\"café \\uD83D\\uDE00\"}\n".as_bytes();
            let sb = surr;
            for k in 0..sb.len() {
                feed(&mut c4, &mut cur4, sb[k..k + 1].as_ref(), false)?;
            }
            feed(&mut c4, &mut cur4, b"", true)?;
            assert!(output(&c4) == "\"café 😀\"\n");

            // 5. Bounded O(1) memory across 1,000 NDJSON records streamed in 64-byte chunks.
            let mut stream_in = String::new();
            for i in 0..1000 {
                stream_in.push_str(r#"{"id":"#);
                stream_in.push_str(&(i).to_string());
                stream_in.push_str(",\"v\":\"row\"}\n");
            }
            let raw = stream_in;
            let mut c5 = make_ctx(parse_query("length")?, fmt(true, false), true);
            let mut cur5 = Cursor::new();
            let mut off = 0;
            while off < raw.len() {
                let end = if off + 64 < raw.len() {
                    off + 64
                } else {
                    raw.len()
                };
                feed(&mut c5, &mut cur5, raw[off..end].as_ref(), false)?;
                // One buffer takes the place of the chunk buffer and the framer.
                assert!(cur5.b.rest().len() <= 64);
                off = end;
            }
            feed(&mut c5, &mut cur5, b"", true)?;
            slurped(&mut c5)?;
            assert!(cur5.b.rest().is_empty());
            assert!(cur5.b.rest().is_empty());
            assert!(output(&c5) == "1000\n");
        }
        Ok(())
    })
}

#[test]
fn a_parse_error_after_framed_documents_reports_its_own_line_and_column() {
    big(|| {
        {
            let mut ctx = make_ctx(parse_query(".")?, fmt(true, true), false);
            let mut cur = Cursor::new();
            let f = feed(
                &mut ctx,
                &mut cur,
                "{\"a\":1}\n{\"b\":2}\n[1,]".as_bytes(),
                true,
            )
            .err()
            .unwrap();
            assert!(f.kind == Kind::Parse);
            assert!(f.msg == "Expected another array element at line 3, column 4");
        }
        Ok(())
    })
}

#[test]
fn deep_input_reaches_jq_s_10000_array_limit_and_refuses_the_next_container() {
    big(|| {
        {
            let at = repeat("[", 10000).concat("0").concat(repeat("]", 10000));
            let (ok, value, diag) = cli_text(&at, ["-c", "."])?;
            assert!(ok == 0 && value == at.concat("\n") && diag == "");
            let (code, out, err) = cli_text(&*format!("[{}]", at), ["-c", "."])?;
            assert!(
                code == 5
                    && out == ""
                    && err
                        == "jq: parse error: Exceeds depth limit for parsing at line 1, column 10001\n"
            );
        }
        Ok(())
    })
}

#[test]
fn the_parsing_limit_counts_pending_object_keys_and_releases_them_between_siblings() {
    big(|| {
        {
            let open = repeat(r#"{"a":"#, 5000);
            let close = repeat("}", 5000);
            let row = open.concat("0").concat(&close);
            let (ok, lens, diag) = cli_text(&*format!("[{},{}]", row, row), ["-c", "map(length)"])?;
            assert!(ok == 0 && lens == "[1,1]\n" && diag == "");
            let past = open.concat("[]").concat(&close);
            let (code, out, err) = cli_text(&past, ["-c", "."])?;
            assert!(code == 5 && out == "");
            assert!(
                err == "jq: parse error: Exceeds depth limit for parsing at line 1, column 25001\n"
            );
            let (status, text, _) = cli_text(past, ["-R", r#"try fromjson catch "refused""#])?;
            assert!(status == 0 && text == "\"refused\"\n");
        }
        Ok(())
    })
}

// --- Zero-DOM fast paths ---

#[test]
fn fast_scalars_require_strict_json_numbers_at_the_supplied_byte() {
    big(|| {
        let bad = [
            "",
            " 1",
            "+1",
            "-",
            "--1",
            "01",
            "-00",
            "00.1",
            ".5",
            "-.1",
            "1.",
            "1.e3",
            "1e",
            "1e+",
            "1E-",
            "1e1.2",
            "1e2e3",
            "NaN",
            "Infinity",
            "0x1",
            "1-2",
            "1true",
            "1:",
            "truefalse",
            "null0",
            "false-1",
        ];
        for token in bad {
            let mut clean = true;
            assert!(skip_scalar(token.as_ref(), 0, Track::Ignore, true, &mut clean).is_none());
        }
        let mut clean = true;
        assert!(skip_scalar(b"1".as_ref(), 1, Track::Clean, true, &mut clean).is_none());
        assert!(skip_scalar(b"1".as_ref(), 2, Track::Clean, true, &mut clean).is_none());
        assert!(skip_scalar(b"1\x0b".as_ref(), 0, Track::Clean, true, &mut clean).is_none());
        assert!(skip_scalar(b"1\x0c".as_ref(), 0, Track::Clean, true, &mut clean).is_none());
        assert!(skip_scalar(b"-0,".as_ref(), 0, Track::Clean, false, &mut clean) == Some(2));
        assert!(skip_scalar(b"[2.30]".as_ref(), 1, Track::Clean, false, &mut clean) == Some(5));
        assert!(skip_scalar(b"1}".as_ref(), 0, Track::Clean, false, &mut clean) == Some(1));
        assert!(clean);
        Ok(())
    })
}

#[test]
fn fast_scalars_distinguish_a_partial_chunk_from_eof_and_adjacent_documents() {
    big(|| {
        let valid = [
            "0",
            "-0",
            "1.20",
            "2E+03",
            "-1.23e-4",
            "123456789012345678901234567890",
            "1e9999999999999999999",
            "null",
            "true",
            "false",
        ];
        for token in valid {
            let mut clean = true;
            assert!(skip_scalar(token.as_ref(), 0, Track::Ignore, false, &mut clean).is_none());
            assert!(
                skip_scalar(token.as_ref(), 0, Track::Ignore, true, &mut clean)
                    == Some(token.len())
            );
            assert!(clean);
        }
        let mut clean = true;
        assert!(skip_scalar(b" -2.5e+7{}".as_ref(), 1, Track::Clean, false, &mut clean) == Some(8));
        assert!(!clean);
        assert!(skip_scalar(b"0[]".as_ref(), 0, Track::Ignore, false, &mut clean) == Some(1));
        assert!(skip_scalar(b"true\"x\"".as_ref(), 0, Track::Ignore, false, &mut clean) == Some(4));
        assert!(skip_scalar(b"01{}".as_ref(), 0, Track::Ignore, false, &mut clean).is_none());
        assert!(skip_scalar(b"1e+[]".as_ref(), 0, Track::Ignore, false, &mut clean).is_none());
        Ok(())
    })
}

#[test]
fn fast_scalars_only_flag_numbers_needing_jq_layout_when_tracking() {
    big(|| {
        let mut clean = true;
        assert!(skip_scalar(b"0.000001 ".as_ref(), 0, Track::Clean, false, &mut clean) == Some(8));
        assert!(clean);
        assert!(
            skip_scalar(b"-0.0000001\n".as_ref(), 0, Track::Clean, false, &mut clean) == Some(10)
        );
        assert!(!clean);
        clean = true;
        assert!(skip_scalar(b"1E2".as_ref(), 0, Track::Names, true, &mut clean) == Some(3));
        assert!(clean);
        assert!(skip_scalar(b"1E2".as_ref(), 0, Track::Clean, true, &mut clean) == Some(3));
        assert!(!clean);
        Ok(())
    })
}

#[test]
fn a_fast_path_can_capture_both_a_prefix_and_a_descendant_without_aliasing() {
    big(|| {
        let fmt = fmt(true, false);
        let filter = "select(.user) | .user.id";
        let ast = parse_query(filter)?;
        let plan = FastPlan::new(ast, ast.root, &fmt).expect("missing plan");
        assert!(plan.slots == 2);
        let find = |name: &str, node: usize| {
            plan.edges[plan.nodes[node].edges.clone()]
                .iter()
                .find(|e| e.name == name)
        };
        let parent = find("user", 0).expect("missing prefix");
        let child = parent.child.expect("missing child");
        let prefix = parent.slot.expect("missing prefix slot");
        let leaf = find("id", child).expect("missing leaf");
        assert!(leaf.child.is_none());
        let slot = leaf.slot.expect("missing leaf slot");
        assert!(slot != prefix);
        assert!(parent.below == 1 << slot);
        assert!(matches!(plan.emit, Emit::Field(id) if id == slot));
        let mut out = vec![];
        let doc = b"{\"user\":{\"id\":1},\"user\":{\"other\":2}}";
        assert!(matches!(
            run_fast_plan(filter, doc, fmt, Style::Json, &mut out)?,
            Some(Step::Emitted { truthy: false, .. })
        ));
        assert!(text(&out) == "null\n");
        Ok(())
    })
}

#[test]
fn fast_plans_use_all_64_slot_bits_reuse_a_full_slot_and_decline_a_65th() {
    big(|| {
        let mut b = Builder::new();
        let mut mask = 0u64;
        for i in 0..MAX_SLOTS {
            let slot = b.slot(&[&format!("key{i}")]).expect("missing slot");
            assert!(mask & (1 << slot) == 0);
            mask |= 1 << slot;
        }
        assert!(mask == 0xffff_ffff_ffff_ffff);
        assert!(b.slot(&["key0"]).expect("slot not reused") == 0);
        assert!(b.slot(&["extra"]).is_none());
        Ok(())
    })
}

#[test]
fn the_fast_path_recognises_a_plain_field_chain_and_nothing_else() {
    big(|| {
        let ast = parse_query(".user.name")?;
        let keys = path(ast, ast.root).expect("a plain field chain should take the fast path");
        assert!(keys == ["user", "name"]);
        let other = parse_query(".a | select(.b)")?;
        assert!(path(other, other.root).is_none());
        Ok(())
    })
}

#[test]
fn the_byte_plan_emits_skips_and_falls_back_correctly() {
    big(|| {
        let fmt = fmt(true, false);
        let doc = b"{\"user\":{\"name\":\"ada\",\"id\":7},\"x\":1}";
        let mut out1 = vec![];
        assert!(matches!(
            run_fast_plan(".user.name", doc, fmt, Style::Json, &mut out1)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&out1) == "\"ada\"\n");

        let mut out2 = vec![];
        assert!(matches!(
            run_fast_plan(".user.name", doc, fmt, Style::Join, &mut out2)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&out2) == "ada");

        // Escaped string: raw decodes via std.json.get_str; quoted falls back to evaluator
        let esc_doc = b"{\"a\":\"hi\\n\\u00e9\\ud83d\\ude00\"}";
        let mut out3 = vec![];
        assert!(matches!(
            run_fast_plan(".a", esc_doc, fmt, Style::Raw, &mut out3)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&out3) == "hi\né😀\n");

        let mut out4 = vec![];
        assert!(matches!(
            run_fast_plan(".a", esc_doc, fmt, Style::Json, &mut out4)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&out4) == "\"hi\\né😀\"\n");

        // Missing key and false/null truthiness
        let mut out5 = vec![];
        assert!(matches!(
            run_fast_plan(".nope", doc, fmt, Style::Json, &mut out5)?,
            Some(Step::Emitted { truthy: false, .. })
        ));
        assert!(text(&out5) == "null\n");

        let mut out6 = vec![];
        assert!(matches!(
            run_fast_plan(".f", b"{\"f\":false}", fmt, Style::Json, &mut out6)?,
            Some(Step::Emitted { truthy: false, .. })
        ));
        assert!(text(&out6) == "false\n");

        // Duplicate key: last wins, even when nested path becomes missing
        let mut out7 = vec![];
        assert!(matches!(
            run_fast_plan(
                ".a.b",
                b"{\"a\":{\"b\":1},\"a\":{\"c\":2}}",
                fmt,
                Style::Json,
                &mut out7
            )?,
            Some(Step::Emitted { truthy: false, .. })
        ));
        assert!(text(&out7) == "null\n");

        // Escaped key, container value, exponent number all fall back
        assert!(!fast_accepts(".a", b"{\"\\u0061\":1}")?);
        assert!(!fast_accepts(".user", doc)?);
        assert!(!fast_accepts(".a", b"{\"a\":1e2}")?);
        Ok(())
    })
}

#[test]
fn the_byte_plan_rejects_invalid_utf_8_bad_commas_and_depth_129() {
    big(|| {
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
        let mut vtab = vec![];
        vtab.extend(r#"{"status":"#.bytes());
        vtab.push(0x0bu8);
        vtab.extend("200}".bytes());
        assert!(!fast_accepts("select(.status >= 400)", &vtab)?);
        let mut ff = vec![];
        ff.extend(r#"{"status":"#.bytes());
        ff.push(0x0cu8);
        ff.extend("200}".bytes());
        assert!(!fast_accepts("select(.status >= 400)", &ff)?);
        let mut tvtab = vec![];
        tvtab.extend(r#"{"a":200"#.bytes());
        tvtab.push(0x0bu8);
        tvtab.push(125);
        assert!(!fast_accepts(".a", &tvtab)?);

        // Invalid UTF-8 sequences rejected identically to std.json
        let bad_utf8s = [[0x82, 0x80], [0xc0, 0x80], [0xf9, 0x80], [0xfcu8, 0x80]];
        for bad in bad_utf8s {
            let mut b = vec![];
            b.extend(r#"{"x":""#.bytes());
            b.push(bad[0]);
            b.push(bad[1]);
            b.extend(r#"","a":1}"#.bytes());
            assert!(!std_json_accepts(&b));
            assert!(!fast_accepts(".a", &b)?);
            assert!(!fast_accepts("select(.a == 1) | {a}", &b)?);
        }
        let mut bad_4 = vec![];
        bad_4.extend(r#"{"x":""#.bytes());
        bad_4.push(0xf9);
        bad_4.push(0x88);
        bad_4.push(0x80);
        bad_4.push(0x80);
        bad_4.extend(r#"","a":1}"#.bytes());
        assert!(!std_json_accepts(&bad_4));
        assert!(!fast_accepts(".a", &bad_4)?);

        let mut bad_surr = vec![];
        bad_surr.extend(r#"{"a":""#.bytes());
        bad_surr.push(0xedu8);
        bad_surr.push(0xa0);
        bad_surr.push(0x80);
        bad_surr.extend("\"}".bytes());
        assert!(!std_json_accepts(&bad_surr));
        assert!(!fast_accepts(".a", &bad_surr)?);

        // The fast byte scan follows MAX_FAST_DEPTH containers; a document nested past it is still
        // read by the general parser, which goes to std.json.MAX_VALUE_DEPTH (10,000, jq 1.7.1's
        // ceiling), so the fast paths only ever stand aside — they never refuse a document.
        let mut d128 = vec![];
        d128.extend(r#"{"x":"#.bytes());
        for _i in 0..127 {
            d128.push(91)
        }
        d128.push(49);
        for _i in 0..127 {
            d128.push(93)
        }
        d128.extend(r#","a":7}"#.bytes());
        assert!(std_json_accepts(&d128));
        assert!(matches!(scan_value(&d128, 0, true), Scanned::Value(_)));
        assert!(fast_accepts(".a", &d128)?);
        assert!(fast_accepts("select(.a == 7) | {a}", &d128)?);

        let mut d129 = vec![];
        d129.extend(r#"{"x":"#.bytes());
        for _i in 0..128 {
            d129.push(91)
        }
        d129.push(49);
        for _i in 0..128 {
            d129.push(93)
        }
        d129.extend(r#","a":7}"#.bytes());
        // The fast scan refuses depth 129. The strict reader has one limit, jq's 10,000, where the
        // original's shared parser also has a default of 128 for other programs.
        assert!(
            skip_val(
                &d129,
                0,
                0,
                Track::Clean,
                &mut WALK.clone(),
                &mut Dup::default()
            )
            .is_none()
        );
        assert!(!fast_accepts(".a", &d129)?);
        assert!(!fast_accepts("select(.a == 7) | {a}", &d129)?);
        // A reader told how much stack it has takes the same document: that is how bjq reads what
        // jq 1.7.1 reads, and how a run under `ulimit -Hs 8192` still refuses honestly.
        let value = decode_strict_str(std::str::from_utf8(&d129).unwrap())?;
        assert!(matches!(value, Value::Obj(_)));
        Ok(())
    })
}

#[test]
fn the_byte_plan_projects_objects_respects_formatting_and_compares_numbers() {
    big(|| {
        let c_fmt = fmt(true, false);
        let cs_fmt = fmt(true, true);
        let p_fmt = fmt(false, false);

        // Duplicate keys (last-wins) in both predicate and nested object projection
        let dup = b"{\"status\":500,\"id\":1,\"path\":\"/old\",\"status\":404,\"id\":2,\"path\":\"/new\",\"ms\":12.5}";
        let mut o1 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.status == 404) | {id, path, ms}",
                dup,
                c_fmt,
                Style::Json,
                &mut o1
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o1) == "{\"id\":2,\"path\":\"/new\",\"ms\":12.5}\n");

        let mut o2 = vec![];
        assert!(matches!(
            run_fast_plan("select(.status == 500)", dup, c_fmt, Style::Json, &mut o2)?,
            Some(Step::Skipped { .. })
        ));
        assert!(o2.is_empty());

        // Nested duplicate object resets previous sub-fields to null
        let ndup = b"{\"user\":{\"id\":1,\"name\":\"ada\"},\"user\":{\"id\":2}}";
        let mut o3 = vec![];
        assert!(matches!(
            run_fast_plan(
                "{id: .user.id, name: .user.name}",
                ndup,
                c_fmt,
                Style::Json,
                &mut o3
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o3) == "{\"id\":2,\"name\":null}\n");

        // Null intermediate yields null; non-object intermediate falls back
        let mut o4 = vec![];
        assert!(matches!(
            run_fast_plan(
                "{id: .user.id}",
                b"{\"user\":null}",
                c_fmt,
                Style::Json,
                &mut o4
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o4) == "{\"id\":null}\n");
        assert!(!fast_accepts("{id: .user.id}", b"{\"user\":5}")?);

        // Missing keys become null; missing < number in jq order
        let mut o5 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.status < 400) | {id, path, ms}",
                b"{\"id\":9}",
                c_fmt,
                Style::Json,
                &mut o5
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o5) == "{\"id\":9,\"path\":null,\"ms\":null}\n");

        let mut o6 = vec![];
        assert!(matches!(
            run_fast_plan("select(.status >= 400)", b"{}", c_fmt, Style::Json, &mut o6)?,
            Some(Step::Skipped { .. })
        ));

        // -S sorted keys, pretty 2-space formatting, and -j no trailing newline
        let row = b"{\"id\":7,\"path\":\"/x\",\"ms\":3.5}";
        let mut o7 = vec![];
        assert!(matches!(
            run_fast_plan("{path, ms, id}", row, cs_fmt, Style::Json, &mut o7)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o7) == "{\"id\":7,\"ms\":3.5,\"path\":\"/x\"}\n");

        let mut o8 = vec![];
        assert!(matches!(
            run_fast_plan("{id, ms}", row, p_fmt, Style::Json, &mut o8)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o8) == "{\n  \"id\": 7,\n  \"ms\": 3.5\n}\n");

        let mut o9 = vec![];
        assert!(matches!(
            run_fast_plan("{id}", row, c_fmt, Style::Join, &mut o9)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o9) == r#"{"id":7}"#);

        // -0 and int/float equality, negative literals, flipped comparisons, huge ints
        let mut o10 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.a == 0) | {a}",
                b"{\"a\":-0}",
                c_fmt,
                Style::Json,
                &mut o10
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o10) == "{\"a\":-0}\n");

        let mut o11 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.a == 400) | {a}",
                b"{\"a\":400.0}",
                c_fmt,
                Style::Json,
                &mut o11
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o11) == "{\"a\":400.0}\n");

        let mut o12 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.a == 400.0 and -5 > .b) | {a, b}",
                b"{\"a\":400,\"b\":-10}",
                c_fmt,
                Style::Json,
                &mut o12
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o12) == "{\"a\":400,\"b\":-10}\n");

        let mut o13 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.id > 9007199254740992) | {id}",
                b"{\"id\":9007199254740993}",
                c_fmt,
                Style::Json,
                &mut o13
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o13) == "{\"id\":9007199254740993}\n");
        assert!(
            run_filter(".id > 9007199254740992", r#"{"id":9007199254740993}"#, true)? == "true"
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
        let mut o14 = vec![];
        assert!(matches!(
            run_fast_plan(
                r#"select(.path == "a/b") | {path}"#,
                b"{\"path\":\"a\\/b\"}",
                c_fmt,
                Style::Json,
                &mut o14
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o14) == "{\"path\":\"a/b\"}\n");

        // WholeObject fast copy on clean compact row; non-matching pretty row still skips zero-alloc
        let mut o15 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.status >= 400)",
                b"{\"status\":503,\"ok\":false}",
                c_fmt,
                Style::Json,
                &mut o15
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o15) == "{\"status\":503,\"ok\":false}\n");

        let mut o16 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select(.status >= 400)",
                b"{\n  \"status\": 200\n}",
                p_fmt,
                Style::Json,
                &mut o16
            )?,
            Some(Step::Skipped { .. })
        ));

        // and / or / not / empty key / empty object / chained select
        let mut o17 = vec![];
        assert!(matches!(
            run_fast_plan(
                "select((.ok | not) or .ms > 50) | select(.id == 3) | {id}",
                b"{\"id\":3,\"ok\":true,\"ms\":99.5}",
                c_fmt,
                Style::Json,
                &mut o17
            )?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o17) == "{\"id\":3}\n");

        let mut o18 = vec![];
        assert!(matches!(
            run_fast_plan(r#"{k: .""}"#, b"{\"\":42}", c_fmt, Style::Json, &mut o18)?,
            Some(Step::Emitted { truthy: true, .. })
        ));
        assert!(text(&o18) == "{\"k\":42}\n");
        Ok(())
    })
}

#[test]
fn the_document_fast_path_rejects_trailing_garbage_without_flushing() {
    big(|| {
        {
            // Small object with trailing garbage: output rolled back, produced/last_truthy untouched.
            let mut ctx = make_test_ctx(".a")?;
            assert!(matches!(ctx.direct, Direct::Fields { .. }));
            ctx.out.buf.extend(b"keep\n");
            let bad_small = r#"{"a":1} garbage"#.as_bytes();
            let kind_small = document(&mut ctx, bad_small).err().unwrap().kind;
            assert!(kind_small == Kind::Parse);
            assert!(output(&ctx) == "keep\n");
            assert!(!ctx.out.produced);
            assert!(!ctx.out.truthy);

            // Oversized payload (>= FLUSH) with trailing garbage must not flush stdout.
            let mut big = String::with_capacity(FLUSH + 64);
            big.push_str(r#"{"a":""#);
            for _ in 0..FLUSH {
                big.push('x')
            }
            big.push_str("\"} trailing");
            let kind_big = document(&mut ctx, big.as_ref()).err().unwrap().kind;
            assert!(kind_big == Kind::Parse);
            assert!(output(&ctx) == "keep\n");
            assert!(!ctx.out.produced);
            assert!(!ctx.out.truthy);

            // Skipped fast-path predicate with trailing garbage still fails parse cleanly.
            let mut sctx = make_test_ctx("select(.a == 2)")?;
            assert!(matches!(sctx.direct, Direct::Fields { .. }));
            let kind_skip = document(&mut sctx, bad_small).err().unwrap().kind;
            assert!(kind_skip == Kind::Parse);
            assert!(sctx.out.buf.is_empty());
            assert!(!sctx.out.produced);

            // Valid trailing JSON whitespace succeeds and updates produced/last_truthy.
            let good = "{\"a\":1} \t\r\n".as_bytes();
            document(&mut ctx, good)?;
            assert!(output(&ctx) == "keep\n1\n");
            assert!(ctx.out.produced);
            assert!(ctx.out.truthy);
        }
        Ok(())
    })
}

#[test]
fn zero_dom_identity_preserves_jq_s_formatting() {
    big(|| {
        {
            let raw_in = r#"  { "a" : "\/\u0041\u000A\ud83d\ude00" , "u" : "café" , "n" : 1.10 , "e" : 1.10e2 , "e2" : 1e-7 , "empty" : [ ] , "obj" : { } }  "#;
            let compact_out = run_doc_with(".", raw_in, fmt(true, false), Style::Json)?;
            assert!(
                compact_out
                    == "{\"a\":\"/A\\n😀\",\"u\":\"café\",\"n\":1.10,\"e\":110,\"e2\":1E-7,\"empty\":[],\"obj\":{}}\n"
            );
            let pretty_out = run_doc_with(".", raw_in, fmt(false, false), Style::Json)?;
            assert!(
                pretty_out
                    == "{\n  \"a\": \"/A\\n😀\",\n  \"u\": \"café\",\n  \"n\": 1.10,\n  \"e\": 110,\n  \"e2\": 1E-7,\n  \"empty\": [],\n  \"obj\": {}\n}\n"
            );
            let sorted_out = run_doc_with(".", r#"{"b":1,"a":2}"#, fmt(true, true), Style::Json)?;
            assert!(sorted_out == "{\"a\":2,\"b\":1}\n");
            assert!(run_doc_with(".", r#""hi\n""#, fmt(true, false), Style::Raw)? == "hi\n\n");
            assert!(run_doc_with(".", r#""hi""#, fmt(true, false), Style::Join)? == "hi");
            assert!(run_doc_with(".", "1e2", fmt(true, false), Style::Json)? == "1E+2\n");
            assert!(fault_kind(".", r#"{"a":1,}"#) == Kind::Parse);
            assert!(run_filter(".", r#"{"a":"\udc00"}"#, true)? == r#"{"a":"�"}"#);
            assert!(fault_kind(".", r#"{"a":"\ud800"}"#) == Kind::Parse);
            let mut bad_utf8 = vec![];
            bad_utf8.extend(r#"{"a":""#.bytes());
            bad_utf8.push(0xffu8);
            bad_utf8.extend("\"}".bytes());
            let mut ctx = make_test_ctx(".")?;
            assert!(matches!(ctx.direct, Direct::Identity { .. }));
            document(&mut ctx, bad_utf8.as_ref())?;
            assert!(output(&ctx) == "{\"a\":\"�\"}\n");
            let mut ctx2 = make_test_ctx(".")?;
            let fk_junk = document(&mut ctx2, b"{\"a\":1} junk").err().unwrap().kind;
            assert!(fk_junk == Kind::Parse);
            assert!(ctx2.out.buf.is_empty());
        }
        Ok(())
    })
}

#[test]
fn zero_dom_array_plans_match_jq() {
    big(|| {
        {
            let doc = r#"{"items":[{"name":"a","active":true,"score":1.10},{"name":"b","active":false,"score":2.90},{"name":"c","active":true,"score":null},{"name":"d","active":true,"score":6}]}"#;
            assert!(
                run_doc_with(".items[].name", doc, fmt(false, false), Style::Raw)?
                    == "a\nb\nc\nd\n"
            );
            assert!(
                run_doc_with(".items[].name", doc, fmt(false, false), Style::Json)?
                    == "\"a\"\n\"b\"\n\"c\"\n\"d\"\n"
            );
            assert!(
                run_doc_with(
                    ".items[] | select(.active == true) | .score",
                    doc,
                    fmt(true, false),
                    Style::Json
                )? == "1.10\nnull\n6\n"
            );
            assert!(
                run_doc_with(
                    "[.items[].score] | length",
                    doc,
                    fmt(true, false),
                    Style::Json
                )? == "4\n"
            );
            assert!(
                run_doc_with(
                    "[.items[] | select(.active == true)] | length",
                    doc,
                    fmt(true, false),
                    Style::Json
                )? == "3\n"
            );
            assert!(
                run_doc_with(
                    ".items | map(select(.active == true)) | length",
                    doc,
                    fmt(true, false),
                    Style::Json
                )? == "3\n"
            );
            assert!(
                run_doc_with("[.items[].score] | add", doc, fmt(true, false), Style::Json)?
                    == "10\n"
            );
            assert!(
                run_doc_with(
                    "[.items[] | select(.active == true) | .score] | add",
                    doc,
                    fmt(true, false),
                    Style::Json
                )? == "7.1\n"
            );
            let dup = r#"{"items":[{"score":99}],"items":[{"score":1.50},{"score":2.50}]}"#;
            assert!(
                run_doc_with("[.items[].score] | add", dup, fmt(true, false), Style::Json)?
                    == "4\n"
            );
            assert!(
                run_doc_with(
                    "[.items[].score] | length",
                    dup,
                    fmt(true, false),
                    Style::Json
                )? == "2\n"
            );
            assert!(
                run_doc_with(
                    "[.items[].score] | add",
                    r#"{"items":[{"score":null},{"score":1.10}]}"#,
                    fmt(true, false),
                    Style::Json
                )? == "1.10\n"
            );
            assert!(
                run_doc_with(
                    "[.items[].score] | add",
                    r#"{"items":[]}"#,
                    fmt(true, false),
                    Style::Json
                )? == "null\n"
            );
            assert!(
                run_doc_with(
                    "[.items[].score] | length",
                    r#"{"items":[]}"#,
                    fmt(true, false),
                    Style::Json
                )? == "0\n"
            );
            assert!(
                run_doc_with("[.items[].name] | add", doc, fmt(true, false), Style::Json)?
                    == "\"abcd\"\n"
            );
            assert!(
                run_doc_with(
                    "[.[].x] | add",
                    r#"[{"x":10},{"x":20}]"#,
                    fmt(true, false),
                    Style::Json
                )? == "30\n"
            );
            assert!(fault_kind(".items[].name", "{}") == Kind::Runtime);
            assert!(fault_kind("[.items[].score] | length", r#"{"items":[1]}"#) == Kind::Runtime);
            assert!(
                fault_kind(
                    "[.items[].score] | add",
                    r#"{"items":[{"score":1},{"score":"x"}]}"#
                ) == Kind::Runtime
            );
            let raw = Format {
                style: Style::Raw,
                ..fmt(true, false)
            };
            let mut ctx = make_ctx(parse_query(".items[].name")?, raw, false);
            assert!(matches!(ctx.direct, Direct::Array { .. }));
            document(&mut ctx, b"{\"items\":[]}".as_ref())?;
            assert!(!ctx.out.produced);
        }
        Ok(())
    })
}

#[test]
fn duplicate_keys_collapse_on_every_dom_path() {
    big(|| {
        let dup = b"{\"a\":1,\"b\":2,\"a\":3}";
        assert!(run_doc_bytes(".", dup, fmt(true, false), Style::Json)? == "{\"a\":3,\"b\":2}\n");
        assert!(run_doc_bytes("length", dup, fmt(true, false), Style::Json)? == "2\n");
        assert!(run_doc_bytes("keys", dup, fmt(true, false), Style::Json)? == "[\"a\",\"b\"]\n");
        assert!(
            run_doc_bytes("keys_unsorted", dup, fmt(true, false), Style::Json)?
                == "[\"a\",\"b\"]\n"
        );
        assert!(
            run_doc_bytes(
                "select(.a == 2)",
                b"{\"a\":1,\"a\":2}",
                fmt(true, false),
                Style::Json
            )? == "{\"a\":2}\n"
        );
        assert!(
            run_doc_bytes(
                ".",
                b"{\"a\":1,\"\\u0061\":2}",
                fmt(true, false),
                Style::Json
            )? == "{\"a\":2}\n"
        );

        // --argjson collapses duplicate keys on parse.
        let cli_args = ["-n", "-c", "--argjson", "x", r#"{"a":1,"b":2,"a":3}"#, "$x"];
        let cli = parse_args_from(cli_args)?;
        let ast = parse_with(&cli.filter.unwrap(), cli.vars)?;
        assert!(to_json_text(&eval(ast, Value::Null)?[0]) == r#"{"a":3,"b":2}"#);

        // Wide object (> 16 keys) promotes DupScratch to packed open-addressing table and detects duplicates.
        let mut wide_b = String::new();
        wide_b.push('{');
        for i in 0..40 {
            if i > 0 {
                wide_b.push(',')
            }
            wide_b.push_str("\"k");
            wide_b.push_str(&(i).to_string());
            wide_b.push_str("\":");
            wide_b.push_str(&(i).to_string());
        }
        wide_b.push_str(r#","k0":999}"#);
        assert!(run_doc_bytes("length", wide_b, fmt(true, false), Style::Json)? == "40\n");

        // Zero-DOM radix sort/unique, add, and map fast paths.
        assert!(
            run_doc_bytes(
                "sort",
                b"[3,-1,0,999999999999999999,-999999999999999999,2,-1]",
                fmt(true, false),
                Style::Json
            )? == "[-999999999999999999,-1,-1,0,2,3,999999999999999999]\n"
        );
        assert!(
            run_doc_bytes(
                "unique",
                b"[3,-1,0,0,3,-1,2]",
                fmt(true, false),
                Style::Json
            )? == "[-1,0,2,3]\n"
        );
        assert!(run_doc_bytes("sort", b"[0,-0,1]", fmt(true, false), Style::Json)? == "[0,-0,1]\n");
        assert!(run_doc_bytes("add", b"[1,null,2,3,4]", fmt(true, false), Style::Json)? == "10\n");
        assert!(
            run_doc_bytes(
                "map(.id)",
                b"[{\"id\":1},{\"id\":\"a\\nb\"},{}]",
                fmt(true, false),
                Style::Json
            )? == "[1,\"a\\nb\",null]\n"
        );
        assert!(
            run_doc_bytes(
                "map(.id)",
                b"[{\"id\":\"hi\"}]",
                fmt(true, false),
                Style::Raw
            )? == "[\"hi\"]\n"
        );
        assert!(
            run_doc_bytes(
                ".a",
                b"{\"a\":\"x\\u007fy\"}",
                fmt(true, false),
                Style::Json
            )? == "\"x\\u007fy\"\n"
        );
        Ok(())
    })
}

#[test]
fn t_0x7f_del_escapes_to_u007f_on_every_output_path_while_r_stays_raw() {
    big(|| {
        {
            assert!(run_filter(r#""\u007f""#, "null", true)? == r#""\u007f""#);
            let mut raw_str = vec![];
            raw_str.extend("\"a".bytes());
            raw_str.push(127);
            raw_str.extend("b\"".bytes());
            let raw_s = text(&raw_str);
            assert!(run_doc_with(".", raw_s, fmt(true, false), Style::Json)? == "\"a\\u007fb\"\n");
            assert!(run_doc_with(".", raw_s, fmt(false, false), Style::Json)? == "\"a\\u007fb\"\n");

            let mut raw_obj = vec![];
            raw_obj.extend("{\"k".bytes());
            raw_obj.push(127);
            raw_obj.extend(r#"":"x"#.bytes());
            raw_obj.push(127);
            raw_obj.extend(r#"y","a":"p"#.bytes());
            raw_obj.push(127);
            raw_obj.extend("q\"}".bytes());
            let obj_s = text(&raw_obj);
            assert!(
                run_doc_with(".", obj_s, fmt(true, false), Style::Json)?
                    == "{\"k\\u007f\":\"x\\u007fy\",\"a\":\"p\\u007fq\"}\n"
            );
            assert!(run_doc_with(".a", obj_s, fmt(true, false), Style::Json)? == "\"p\\u007fq\"\n");
            assert!(
                run_doc_with("{a:.a}", obj_s, fmt(true, false), Style::Json)?
                    == "{\"a\":\"p\\u007fq\"}\n"
            );
            let mut want_raw = vec![];
            want_raw.push(b'p');
            want_raw.push(127);
            want_raw.extend("q\n".bytes());
            assert!(run_doc_with(".a", obj_s, fmt(true, false), Style::Raw)? == text(&want_raw));

            // UTF-8 and standard escapes mixed with DEL.
            let mut mixed = vec![];
            mixed.extend("\"é".bytes());
            mixed.push(127);
            mixed.extend(r#"\"\n""#.bytes());
            let mixed_s = text(&mixed);
            assert!(
                run_doc_with(".", mixed_s, fmt(true, false), Style::Json)?
                    == "\"é\\u007f\\\"\\n\"\n"
            );

            // Streaming pump escapes raw 0x7f even when split across read chunk boundaries.
            let mut frame_bytes = vec![];
            frame_bytes.extend(r#"{"a":"x"#.bytes());
            frame_bytes.push(127);
            frame_bytes.extend("y\"}\n".bytes());
            let raw_fb = frame_bytes;
            {
                let mut cur = Cursor::new();
                let mut ctx = make_test_ctx(".")?;
                feed(&mut ctx, &mut cur, raw_fb[0..9].as_ref(), false)?;
                feed(&mut ctx, &mut cur, raw_fb[9..raw_fb.len()].as_ref(), true)?;
                assert!(output(&ctx) == "{\"a\":\"x\\u007fy\"}\n");

                // Second doc in a chunk containing 0x7f split into a clean follow-up chunk.
                let mut two_docs = vec![];
                two_docs.extend("{\"ok\":1}\n{\"b\":\"x".bytes());
                two_docs.push(127);
                two_docs.extend("y\"}\n".bytes());
                let td = two_docs;
                let mut cur2 = Cursor::new();
                let mut ctx2 = make_test_ctx(".")?;
                feed(&mut ctx2, &mut cur2, td[0..18].as_ref(), false)?;
                feed(&mut ctx2, &mut cur2, td[18..td.len()].as_ref(), true)?;
                assert!(output(&ctx2) == "{\"ok\":1}\n{\"b\":\"x\\u007fy\"}\n");
            }
        }
        Ok(())
    })
}

// --- Slurp streaming ---

#[test]
fn chunked_pumping_handles_every_split_boundary_on_both_roads() {
    big(|| {
        {
            let payload =
                "  {\"a\":1,\"s\":\"café\"}\n{\"a\":2,\"s\":\"hi\"}{\"a\":3,\"s\":\"ok\"}  \n"
                    .as_bytes();
            let raw = payload;
            for step in [1, 3, 7] {
                // Fast path: `.a`
                let mut cf = make_test_ctx(".a")?;
                let mut curf = Cursor::new();
                let mut at = 0;
                while at < raw.len() {
                    let end = if at + step < raw.len() {
                        at + step
                    } else {
                        raw.len()
                    };
                    feed(&mut cf, &mut curf, raw[at..end].as_ref(), false)?;
                    at = end;
                }
                feed(&mut cf, &mut curf, b"", true)?;
                assert!(output(&cf) == "1\n2\n3\n");

                // Fallback path: `.a + 10`
                let mut cb = make_test_ctx(".a + 10")?;
                let mut curb = Cursor::new();
                let mut at2 = 0;
                while at2 < raw.len() {
                    let end = if at2 + step < raw.len() {
                        at2 + step
                    } else {
                        raw.len()
                    };
                    feed(&mut cb, &mut curb, raw[at2..end].as_ref(), false)?;
                    at2 = end;
                }
                feed(&mut cb, &mut curb, b"", true)?;
                assert!(output(&cb) == "11\n12\n13\n");
            }
        }
        Ok(())
    })
}

#[test]
fn slurp_folds_match_whole_array_semantics() {
    big(|| {
        {
            let rows = "{\"a\":1,\"b\":10,\"status\":200}\n{\"a\":2,\"b\":20,\"status\":404}\n{\"a\":1,\"b\":30,\"status\":500}\n{\"a\":3,\"b\":10,\"status\":200}\n";

            // Core slurp aggregations (with and without tail pipes / identity wrappers).
            assert!(run_slurp_stream("map(select(.status>=400)) | length", rows)? == "2\n");
            assert!(run_slurp_stream("map(select(.status>=400)) | length | . * 3", rows)? == "6\n");
            assert!(
                run_slurp_stream("map(select(.status>=400))", rows)?
                    == "[{\"a\":2,\"b\":20,\"status\":404},{\"a\":1,\"b\":30,\"status\":500}]\n"
            );
            assert!(run_slurp_stream("[.[] | .status] | unique | length", rows)? == "3\n");
            assert!(run_slurp_stream("[.[] | .status] | unique", rows)? == "[200,404,500]\n");
            assert!(run_slurp_stream("[. | .[] | . | .status] | unique | length", rows)? == "3\n");
            assert!(run_slurp_stream("[.[]? | .status] | unique", rows)? == "[200,404,500]\n");
            assert!(run_slurp_stream("length", rows)? == "4\n");
            assert!(run_slurp_stream("[.[]] | length", rows)? == "4\n");
            assert!(run_slurp_stream(". | . | length", rows)? == "4\n");

            // Empty slurp input.
            assert!(run_slurp_stream("length", "")? == "0\n");
            assert!(run_slurp_stream("map(select(.status>=400)) | length", "")? == "0\n");
            assert!(run_slurp_stream("[.[] | .status] | unique | length", "")? == "0\n");
            assert!(run_slurp_stream("[.[]] | length", "")? == "0\n");
            assert!(run_slurp_stream("map(.a)", "")? == "[]\n");
            assert!(run_slurp_stream("[.[] | .a]", "")? == "[]\n");

            // Multi-output, comma ordering, and Hold fallbacks.
            assert!(run_slurp_stream("[.[] | .a, .b] | unique", rows)? == "[1,2,3,10,20,30]\n");
            assert!(
                run_slurp_stream("[(.[] | .a), (.[] | .b)]", rows)? == "[1,2,1,3,10,20,30,10]\n"
            );
            assert!(run_slurp_stream("map(empty) | length", rows)? == "0\n");
            assert!(run_slurp_stream("map(select(true, true)) | length", rows)? == "8\n");
            assert!(
                run_slurp_stream("map(select(false, true, 1) | .a)", rows)?
                    == "[1,1,2,2,1,1,3,3]\n"
            );
            assert!(run_slurp_stream("map(.a), map(.b)", rows)? == "[1,2,1,3]\n[10,20,30,10]\n");
            assert!(run_slurp_stream("[.]", "1\n2\n")? == "[[1,2]]\n");
            assert!(run_slurp_stream(". | .", "1\n2\n")? == "[1,2]\n");

            // Nested `.[] | .[]` and optional inner iteration.
            assert!(
                run_slurp_stream("[.[] | .[] | . * 10] | unique", "[3,1]\n[2,1]\n[4]\n")?
                    == "[10,20,30,40]\n"
            );
            assert!(run_slurp_stream("[.[] | .[]?] | length", "[1,2]\n42\n[3]\n")? == "3\n");
            assert!(
                run_slurp_stream(
                    "map(.[] | .x) | length",
                    "[{\"x\":1},{\"x\":2}]\n[{\"x\":3}]\n"
                )? == "3\n"
            );

            // Numeric & duplicate-key ordering in zero-alloc value_cmp / unique.
            assert!(
                run_slurp_stream("unique", "0\n-0\n1\n1.0\n-2\n-10\n2\n")? == "[-10,-2,0,1,2]\n"
            );
            assert!(
                run_slurp_stream(
                    "unique",
                    "9007199254740993\n9007199254740992\n9007199254740993\n"
                )? == "[9007199254740992,9007199254740993]\n"
            );
            assert!(
                run_slurp_stream(
                    "unique | length",
                    "{\"a\":1,\"a\":2}\n{\"a\":2}\n{\"a\":1}\n"
                )? == "2\n"
            );
            assert!(run_filter(". | unique", "[3,1,2,1]", true)? == "[1,2,3]");
            assert!(run_filter(". | reverse", "[1,2,3]", true)? == "[3,2,1]");

            // Short-circuit select skips RHS error; genuine runtime & parse errors abort without stdout.
            assert!(
                run_slurp_stream("map(select(.a > 0) | (1/0)) | length", "{\"a\":0}\n")? == "0\n"
            );
            assert!(slurp_fault_kind("map(.a) | length", "{\"a\":1}\n42\n") == Kind::Runtime);
            assert!(
                slurp_fault_kind("[.[] | .a] | unique | length", "{\"a\":1}\n42\n")
                    == Kind::Runtime
            );
            assert!(
                slurp_fault_kind("map(select(.a > 0)) | length", "{\"a\":1}\n42\n")
                    == Kind::Runtime
            );
            assert!(
                slurp_fault_kind("map(select(.a > 0) | (1/0)) | length", "{\"a\":1}\n")
                    == Kind::Runtime
            );
            assert!(slurp_fault_kind("map(.a) | length", "{\"a\":1}\n{bad\n") == Kind::Parse);
            assert!(
                slurp_fault_kind(
                    "[.[] | .status] | unique | length",
                    "{\"status\":200}\n{bad\n"
                ) == Kind::Parse
            );
            assert!(slurp_fault_kind("length", "{\"status\":200}\n{bad\n") == Kind::Parse);
        }
        Ok(())
    })
}

#[test]
fn slurp_defers_runtime_faults_so_missing_files_and_trailing_parse_errors_win() {
    big(|| {
        {
            // 1. Runtime error followed by trailing invalid JSON -> Parse error (both MapInto and MapCount).
            let p_map = slurp_fault("map(.a)", "\"hi\"\n{bad\n");
            assert!((p_map.kind == Kind::Parse) && p_map.code() == 5);
            let p_cnt = slurp_fault("map(.a) | length", "\"hi\"\n{bad\n");
            assert!((p_cnt.kind == Kind::Parse) && p_cnt.code() == 5);
            let p_arr = slurp_fault("[.[] | .a] | unique", "\"hi\"\n{bad\n");
            assert!((p_arr.kind == Kind::Parse) && p_arr.code() == 5);
            let p_acnt = slurp_fault("[.[] | .a] | length", "\"hi\"\n{bad\n");
            assert!((p_acnt.kind == Kind::Parse) && p_acnt.code() == 5);

            // 2. Clean inputs with runtime error -> Runtime error (exit 5), preserving the FIRST error.
            let r_map = slurp_fault("map(.a)", "\"hi\"\n");
            assert!((r_map.kind == Kind::Runtime) && r_map.code() == 5);
            let r_cnt = slurp_fault("map(.a) | length", "\"hi\"\n");
            assert!((r_cnt.kind == Kind::Runtime) && r_cnt.code() == 5);
            let r_first = slurp_fault("map(.a)", "42\n\"hi\"\n");
            assert!(
                (r_first.kind == Kind::Runtime)
                    && r_first.msg == r#"Cannot index number with string ("a")"#
            );
            let r_first_cnt = slurp_fault("map(.a) | length", "42\n\"hi\"\n");
            assert!(
                (r_first_cnt.kind == Kind::Runtime)
                    && r_first_cnt.msg == r#"Cannot index number with string ("a")"#
            );
            // Empty tail still surfaces deferred map fault (jq: `map(.a) | empty` exits 5).
            let r_tail = slurp_fault("map(.a) | empty", "\"hi\"\n");
            assert!((r_tail.kind == Kind::Runtime) && r_tail.code() == 5);

            // 3. Multi-file: runtime fault in first file + missing second file -> Io error (exit 2!).
            {
                let td = tempfile::Builder::new().prefix("bjq_slurp_err").tempdir()?;
                let str_path = &*td.path().join("str.json");
                let missing_path = &*td.path().join("missing.json");
                let bad_path = &*td.path().join("bad.json");
                std::fs::write(str_path, "\"hi\"\n")?;
                std::fs::write(bad_path, "{bad\n")?;

                let f_io_map = slurp_files_fault("map(.a)", &[str_path, missing_path]);
                assert!((f_io_map.kind == Kind::Io) && f_io_map.code() == 2);
                let f_io_cnt = slurp_files_fault("map(.a) | length", &[str_path, missing_path]);
                assert!((f_io_cnt.kind == Kind::Io) && f_io_cnt.code() == 2);
                let f_bad_map = slurp_files_fault("map(.a)", &[str_path, bad_path]);
                assert!((f_bad_map.kind == Kind::Parse) && f_bad_map.code() == 5);
                let f_ok_map = slurp_files_fault("map(.a)", &[str_path]);
                assert!((f_ok_map.kind == Kind::Runtime) && f_ok_map.code() == 5);
            }

            // 4. Buffered outputs in MapInto are dropped once a runtime fault is latched (O(1) memory).
            {
                let mut ctx = make_ctx(parse_query("map(.a)")?, fmt(true, false), true);
                let payload = "{\"a\":1}\n{\"a\":2}\n\"boom\"\n{\"a\":3}\n".as_bytes();
                let mut cur = Cursor::new();
                feed(&mut ctx, &mut cur, payload, true)?;
                assert!(ctx.fold.held() == 0);
                let fin = slurped(&mut ctx).err().unwrap().kind;
                assert!(fin == Kind::Runtime);
            }
        }
        Ok(())
    })
}

#[test]
fn slurp_zero_dom_paths_handle_empty_input_pretty_json_chunks_and_errors() {
    big(|| {
        {
            // 1. Empty & whitespace-only inputs across Hold, Count, Nth, Last, MapCount, MapInto.
            for empty_in in ["", "   \n\t\r\n  "] {
                assert!(run_slurp_stream(".", empty_in)? == "[]\n");
                assert!(run_slurp_stream("length", empty_in)? == "0\n");
                assert!(run_slurp_stream("map(.) | length", empty_in)? == "0\n");
                assert!(run_slurp_stream(".[0]", empty_in)? == "null\n");
                assert!(run_slurp_stream(".[5]", empty_in)? == "null\n");
                assert!(run_slurp_stream(".[-1]", empty_in)? == "null\n");
                assert!(run_slurp_stream("first", empty_in)? == "null\n");
                assert!(run_slurp_stream("last", empty_in)? == "null\n");
                assert!(run_slurp_stream(".[0] | .id", empty_in)? == "null\n");
                assert!(run_slurp_stream("last | .id", empty_in)? == "null\n");
                assert!(run_slurp_stream("map(.id) | length", empty_in)? == "0\n");
                assert!(run_slurp_stream("[.[] | .x]", empty_in)? == "[]\n");
            }

            // 2. Trailing newlines, missing trailing newline, unspaced adjacent scalars, and 1-byte chunking.
            assert!(run_slurp_stream("length", "42")? == "1\n");
            assert!(run_slurp_stream(".[0]", "42")? == "42\n");
            assert!(run_slurp_stream(".[-1]", "42\n\n")? == "42\n");
            let adj = r#"123"hi"{"a":1}{"a":2}true[1,2]"#;
            assert!(run_slurp_stream("length", adj)? == "6\n");
            assert!(run_slurp_stream(".[0]", adj)? == "123\n");
            assert!(run_slurp_stream(".[1]", adj)? == "\"hi\"\n");
            assert!(run_slurp_stream(".[2] | .a", adj)? == "1\n");
            assert!(run_slurp_stream(".[-1]", adj)? == "[1,2]\n");
            assert!(run_slurp_stream(".[-2]", adj)? == "true\n");
            assert!(run_slurp_stream(".[6]", adj)? == "null\n");
            assert!(run_slurp_stream(".[9223372036854775807]", adj)? == "null\n");
            let split_num = "12345\n67890".as_bytes();
            assert!(run_slurp_chunked("length", split_num, 1)? == "2\n");
            assert!(run_slurp_chunked(".[0]", split_num, 1)? == "12345\n");
            assert!(run_slurp_chunked(".[-1]", split_num, 1)? == "67890\n");
            assert!(run_slurp_chunked("first", split_num, 2)? == "12345\n");
            assert!(run_slurp_chunked("last", split_num, 2)? == "67890\n");

            // 3. Multi-line pretty JSON, escapes, UTF-8, duplicate keys, nested null override, and 7-byte splits.
            let pretty = "{\n  \"id\": 1,\n  \"x\": 10,\n  \"x\": 20,\n  \"u\": { \"id\": 7 },\n  \"name\": \"café\"\r\n}\n{\n  \"id\": 2,\n  \"\\u0078\": 30,\n  \"u\": { \"id\": 8 },\n  \"u\": null\n}\n{\n  \"id\": 3,\n  \"status\": 500\n}";
            let pretty_bs = pretty.as_bytes();
            for step in [7, 64, 1024] {
                assert!(run_slurp_chunked("length", pretty_bs, step)? == "3\n");
                assert!(run_slurp_chunked(".[0] | .x", pretty_bs, step)? == "20\n");
                assert!(run_slurp_chunked(".[0] | .name", pretty_bs, step)? == "\"café\"\n");
                assert!(run_slurp_chunked(".[1] | .x", pretty_bs, step)? == "30\n");
                assert!(run_slurp_chunked(".[-1] | .id", pretty_bs, step)? == "3\n");
                assert!(run_slurp_chunked("first | .id", pretty_bs, step)? == "1\n");
                assert!(run_slurp_chunked("last | .status", pretty_bs, step)? == "500\n");
                assert!(run_slurp_chunked("map(.id) | length", pretty_bs, step)? == "3\n");
                assert!(run_slurp_chunked("map(.) | length", pretty_bs, step)? == "3\n");
                assert!(run_slurp_chunked("[.[] | .x]", pretty_bs, step)? == "[20,30,null]\n");
                assert!(run_slurp_chunked("[.[] | .u.id]", pretty_bs, step)? == "[7,null,null]\n");
                assert!(
                    run_slurp_chunked("map(select(.status>=400)) | length", pretty_bs, step)?
                        == "1\n"
                );
                assert!(
                    run_slurp_chunked("map(select(.status>=400))", pretty_bs, step)?
                        == "[{\"id\":3,\"status\":500}]\n"
                );
            }

            // 4. Large stream (1,500 objects across multiple 64 KiB read chunks).
            let mut big = String::with_capacity(96000);
            for i in 0..1500 {
                let st = if i % 10 == 0 { 500 } else { 200 };
                big.push_str(r#"{"id":"#);
                big.push_str(&(i).to_string());
                big.push_str(r#","x":"#);
                big.push_str(&(i % 10).to_string());
                big.push_str(r#","status":"#);
                big.push_str(&(st).to_string());
                big.push_str(",\"pad\":\"abcdefghijklmnopqrstuvwxyz0123456789\"}\n");
            }
            let bv = &big;
            assert!(run_slurp_chunked("length", bv, 4096)? == "1500\n");
            assert!(run_slurp_chunked(".[0] | .id", bv, 4096)? == "0\n");
            assert!(run_slurp_chunked(".[749] | .id", bv, 4096)? == "749\n");
            assert!(run_slurp_chunked(".[1499] | .id", bv, 4096)? == "1499\n");
            assert!(run_slurp_chunked(".[1500]", bv, 4096)? == "null\n");
            assert!(run_slurp_chunked(".[-1] | .id", bv, 4096)? == "1499\n");
            assert!(run_slurp_chunked("map(.id) | length", bv, 4096)? == "1500\n");
            assert!(run_slurp_chunked("[.[] | .x] | length", bv, 4096)? == "1500\n");
            assert!(run_slurp_chunked("map(select(.status>=400)) | length", bv, 4096)? == "150\n");

            // A skipped slurp row must still validate every escape.
            assert!(
                run_slurp_stream(".[1].s", "{\"id\":1}\n{\"id\":2,\"s\":\"\\uDC00\"}\n")?
                    == "\"�\"\n"
            );
            for q in ["length", ".[0]", "first", ".[1].s", "map(.id) | length"] {
                assert!(
                    slurp_fault_kind(q, "{\"id\":1}\n{\"id\":2,\"s\":\"\\uD800\"}\n")
                        == Kind::Parse
                );
            }
            for q in [
                "length",
                ".[0]",
                ".[-1]",
                "first",
                "last",
                "map(.id) | length",
                "[.[] | .x]",
                "map(select(.status>=400))",
            ] {
                assert!(slurp_fault_kind(q, "{\"id\":1}\n{bad\n") == Kind::Parse);
                let bad_utf8 = [
                    123, 34, 105, 100, 34, 58, 49, 125, 10, 123, 34, 107, 34, 58, 34, 0xffu8, 34,
                    125, 10,
                ];
                // jq repairs invalid bytes in string data, including a skipped row.
                let repaired = run_slurp_chunked(q, bad_utf8, 64)?;
                assert!(repaired == run_slurp_stream(q, "{\"id\":1}\n{\"k\":\"�\"}\n")?);
            }
            assert!(slurp_fault_kind(".[0] | .a", "42\n{bad\n") == Kind::Parse);
            assert!(slurp_fault_kind(".[0] | .a", "42\n") == Kind::Runtime);
            assert!(
                slurp_fault_kind("map(.u.id) | length", "{\"u\":{\"id\":1}}\n{\"u\":42}\n")
                    == Kind::Runtime
            );
            assert!(
                slurp_fault_kind("[.[] | .u.id]", "{\"u\":{\"id\":1}}\n{\"u\":42}\n")
                    == Kind::Runtime
            );
            assert!(slurp_fault_kind("map(.u.id) | length", "{\"u\":42}\n{bad\n") == Kind::Parse);

            // 6. O(1) held buffer bound on Nth (<= 1) and Count/Last (0) across large stream.
            {
                for q in ["length", ".[-1]", ".[749]"] {
                    let mut ctx = make_ctx(parse_query(q)?, fmt(true, false), true);
                    let mut cur = Cursor::new();
                    feed(&mut ctx, &mut cur, bv.as_ref(), true)?;
                    assert!(ctx.fold.held() == usize::from(q == ".[749]"));
                }
            }

            // 7. Direct document() call with trailing garbage under slurp rejects without passing.
            {
                let mut ctx = make_ctx(parse_query("length")?, fmt(true, false), true);
                let junk = r#"{"a":1} {"b":2}"#.as_bytes();
                let dk = document(&mut ctx, junk).err().unwrap().kind;
                assert!(dk == Kind::Parse);
            }
        }
        Ok(())
    })
}

// --- Fold and keyed-update roads ---

#[test]
fn a_fallback_rewrite_inside_a_keyed_reduce_clears_the_stale_key_index() {
    big(|| {
        // The key reads the document (`length | tostring | .[0:0]` is always `""`), which keeps the
        // whole update on the shared-key-index road instead of the one-member keyed road.
        // `.["0","zz"] |= empty` names two members, which the owned writer does not plan, so that
        // step goes through the general writer and drops `"0"`: every surviving member slides down
        // one position. The next step writes `"1"` through the index; a stale position would bump
        // `"2"` instead, and a shorter object would read past its end.
        let q = r#"reduce range(30) as $k ({}; .[((if $k == 20 then ("0","zz") elif $k == 21 then "1" else ($k|tostring) end) + (length|tostring|.[0:0]))] |= (if $k == 20 then empty elif . == null then 1 else . + 1 end))"#;
        assert!(
            run_filter(q, "null", true)?
                == r#"{"1":2,"2":1,"3":1,"4":1,"5":1,"6":1,"7":1,"8":1,"9":1,"10":1,"11":1,"12":1,"13":1,"14":1,"15":1,"16":1,"17":1,"18":1,"19":1,"22":1,"23":1,"24":1,"25":1,"26":1,"27":1,"28":1,"29":1}"#
        );
        Ok(())
    })
}

#[test]
fn a_keyed_reduce_carries_null_past_an_empty_right_side() {
    big(|| {
        // jq: an update that makes no value leaves the accumulator `null`, and the next step builds
        // on it instead of ending the fold.
        assert!(
            run_filter(
                "reduce range(3) as $k ({}; .[$k|tostring] = ($k | select(. != 1)))",
                "null",
                true
            )? == r#"{"2":2}"#
        );
        assert!(
            run_filter(
                "reduce range(4) as $k ({}; .[$k|tostring] = ($k | select(. != 2)))",
                "null",
                true
            )? == r#"{"3":3}"#
        );
        assert!(
            run_filter(
                "reduce range(2) as $k ({}; .[$k] = (1|empty))",
                "null",
                true
            )? == "null"
        );
        assert!(run_filter("reduce (1,2) as $k ({}; .[$k] += (1|empty))", "null", true)? == "null");
        // An empty member list names no path, so the document is left alone (`{} | .[empty] = 1`).
        assert!(
            run_filter(
                "reduce range(3) as $k ({}; .[($k|tostring) | select(false)] = $k)",
                "null",
                true
            )? == "{}"
        );
        // The last value the right side makes is the one that lands.
        assert!(
            run_filter(
                "reduce range(2) as $k ({}; .[$k|tostring] = (if $k == 0 then (1,2) else 3 end))",
                "null",
                true
            )? == r#"{"0":2,"1":3}"#
        );
        Ok(())
    })
}

#[test]
fn keyed_assignment_reads_its_right_side_and_names_its_member_in_jq_s_order() {
    big(|| {
        // `=`/`op=` read the right side before they name the member, so a key filter that would
        // fault is never run when the right side makes no value...
        assert!(
            run_filter(
                r#"reduce (1,2) as $k ({}; .[($k | if . == 1 then error("key") else tostring end)] = (1|empty))"#,
                "null",
                true
            )? == "null"
        );
        // ...and when both sides fault, the right side is the one that surfaces.
        assert!(
            run_filter(
                r#"reduce (1,2) as $k ({}; .[($k | error("key"))] = (1|error("rhs")))"#,
                "null",
                true
            )
            .err()
            .unwrap()
            .msg == "rhs"
        );
        // `|=` names the member first, so an empty member list never runs the filter.
        assert!(
            run_filter(
                r#"reduce range(3) as $k ({}; .[($k|tostring) | select(false)] |= (1|error("boom")))"#,
                "null",
                true
            )? == "{}"
        );
        Ok(())
    })
}

#[test]
fn an_owned_assignment_reads_its_right_side_before_it_names_the_path() {
    big(|| {
        // The owned writer plans `.[$k]` by running the key filter, so `=`/`op=` read the right
        // side first: an `empty` right side makes nothing and a faulting one is the fault that
        // surfaces, even when the key filter would fault too.
        assert!(run_filter(r#".[error("key")] = empty"#, "{}", true)? == "");
        assert!(run_filter(r#".[error("key")] = empty"#, "[]", true)? == "");
        assert!(run_filter(r#".[error("key")] += empty"#, "{}", true)? == "");
        assert!(
            run_filter(r#".[error("key")] = error("rhs")"#, "{}", true)
                .err()
                .unwrap()
                .msg
                == "rhs"
        );
        assert!(
            run_filter(r#".[error("key")] += error("rhs")"#, "{}", true)
                .err()
                .unwrap()
                .msg
                == "rhs"
        );
        // `reduce` carries `null` past the empty update, and `foreach` emits nothing for one.
        assert!(
            run_filter(
                r#"reduce range(1) as $k ({}; .[error("key")] = empty)"#,
                "null",
                true
            )? == "null"
        );
        assert!(
            run_filter(
                r#"reduce range(1) as $k ([]; .[error("key")] = empty)"#,
                "null",
                true
            )? == "null"
        );
        assert!(
            run_filter(
                r#"foreach (1,2) as $x ({}; .[error("key")] = empty)"#,
                "null",
                true
            )? == ""
        );
        assert!(
            run_filter(
                r#"foreach (1,2) as $x ({}; .[error("key")] = error("rhs"))"#,
                "null",
                true
            )
            .err()
            .unwrap()
            .msg == "rhs"
        );
        Ok(())
    })
}

#[test]
fn a_keyed_op_runs_every_right_side_value_and_keeps_the_last() {
    big(|| {
        // `+=` with a generator applies every value in order; an earlier one that cannot be added
        // faults as jq does instead of being skipped in favour of the last.
        assert!(
            run_filter(
                r#"reduce range(1) as $k ({"a":10}; .a += ("bad",2))"#,
                "null",
                true
            )
            .err()
            .unwrap()
            .msg == r#"number (10) and string ("bad") cannot be added"#
        );
        assert!(
            run_filter(
                r#"reduce range(1) as $k ({"a":10}; .a += (2,"bad"))"#,
                "null",
                true
            )
            .err()
            .unwrap()
            .msg == r#"number (10) and string ("bad") cannot be added"#
        );
        // Each value combines with the member's old value, never with the one before it, and
        // `reduce` keeps the last: `10 + 2`, then `12 + 2`.
        assert!(
            run_filter(
                r#"reduce range(1) as $k ({"a":10}; .a += (1,2))"#,
                "null",
                true
            )? == r#"{"a":12}"#
        );
        assert!(
            run_filter(
                r#"reduce range(2) as $k ({"a":10}; .a += (1,2))"#,
                "null",
                true
            )? == r#"{"a":14}"#
        );
        Ok(())
    })
}

#[test]
fn reduce_nesting_is_o_n_and_keeps_multi_reference_value_semantics() {
    big(|| {
        {
            let stack_bytes = ensure_stack();
            assert!(
                run_filter_deep(
                    "reduce range(10000) as $i (null; [.]) | length",
                    "null",
                    true,
                    stack_bytes
                )? == "1"
            );
        }
        // Multi-reference accumulator `[., .]` must still clone cleanly without losing either copy.
        assert!(
            run_filter("reduce range(4) as $i (1; [., .])", "null", true)?
                == "[[[[1,1],[1,1]],[[1,1],[1,1]]],[[[1,1],[1,1]],[[1,1],[1,1]]]]"
        );
        // `foreach` nesting stays correct as well.
        assert!(
            run_filter("foreach range(3) as $i (null; [.]; length)", "null", true)? == "1\n1\n1"
        );
        Ok(())
    })
}

/// Folds that build one value from `N` items, and what each gives for 2,000 of them.
const FOLDS: [(&str, &str); 18] = [
    (
        "reduce range(N) as $i ([]; . + [$i]) | [length, .[0], .[-1]]",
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
        "[foreach range(N) as $i ([]; .[$i] = $i; length)] | last",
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
    // The step is a function: by value, by filter, nested, piped, with a bind, `?` and a path.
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
    // Deletes as it goes (holds at most 33 members), so the memory-ratio check won't show a
    // copy; the step budget still catches a non-allocating linear scan or tombstone buildup.
    (
        r#"def step($i): .["k\($i)"] = $i | if $i >= 32 then del(.["k\($i - 32)"]) else . end; reduce range(N) as $i ({}; step($i)) | length"#,
        "32",
    ),
];

#[test]
fn a_fold_over_twice_the_items_takes_twice_the_memory() {
    big(|| {
        for (fold, answer) in FOLDS {
            for streamed in [false, true] {
                let (_, once) = run_counted(fold, "1000", streamed)?;
                let (out, twice) = run_counted(fold, "2000", streamed)?;
                assert!(
                    out == answer,
                    "{} (streamed: {}) gave {}, not {}",
                    fold,
                    streamed,
                    out,
                    answer
                );
                // Copying a value that grows at every step would take four times the memory.
                assert!(
                    twice < once * 3,
                    "{} (streamed: {}) took {} bytes, then {}",
                    fold,
                    streamed,
                    once,
                    twice
                );
            }
        }
        Ok(())
    })
}

#[test]
fn a_fold_finds_each_key_it_reads_or_writes_without_searching_the_others() {
    big(|| {
        // The original limits interpreter steps for 8,000 items. CPU time stands in for them: four
        // times the items may take about four times as long, and a search in every step sixteen times.
        for (fold, _) in FOLDS {
            let best = |items: &str| -> Result<f64, Fault> {
                let mut best = f64::MAX;
                for _ in 0..3 {
                    let t = cpu_seconds();
                    run_fold(fold, items, fold.contains("foreach"))?;
                    best = best.min(cpu_seconds() - t);
                }
                Ok(best)
            };
            let (few, many) = (best("2000")?, best("8000")?);
            assert!(
                many < few * 9.0 + 0.01,
                "{fold}: {few} s for 2,000 items and {many} s for 8,000"
            );
        }
        Ok(())
    })
}

#[test]
fn a_streamed_foreach_keeps_jq_s_values_on_every_update_shape() {
    big(|| {
        // `jq 1.7`'s answers for the same queries, on the road that now moves its state: a keyed
        // `+=`, `|=` on a member that exists, an update that makes no value (it emits nothing and
        // carries `null` on), a `null` seed, and a `foreach` nested in the source of another.
        assert!(
            run_stream(
                r#"foreach range(4) as $i ({}; .["k\($i % 2)"] += 1; .["k0"])"#,
                "null",
                None
            )? == "1\n1\n2\n2"
        );
        assert!(
            run_stream(
                r#"foreach range(3) as $i ({"a":0}; .a |= (. + 1); .a)"#,
                "null",
                None
            )? == "1\n2\n3"
        );
        assert!(
            run_stream(
                "[foreach range(3) as $i ({}; .[($i|tostring)] = ($i | select(. != 1)))]",
                "null",
                None
            )? == r#"[{"0":0},{"2":2}]"#
        );
        assert!(
            run_stream(
                "[foreach range(3) as $i ({}; .[($i|tostring)] = $i)]",
                "null",
                None
            )? == r#"[{"0":0},{"0":0,"1":1},{"0":0,"1":1,"2":2}]"#
        );
        assert!(
            run_stream(
                "[foreach range(2) as $i (null; .[($i|tostring)] = $i)]",
                "null",
                None
            )? == r#"[{"0":0},{"0":0,"1":1}]"#
        );
        assert!(
            run_stream(
                "[foreach (foreach range(2) as $j (0; . + $j)) as $i (0; . + $i + 1)]",
                "null",
                None
            )? == "[1,3]"
        );
        Ok(())
    })
}

#[test]
fn a_streamed_foreach_keeps_the_general_writer_s_answers_for_a_non_object_seed() {
    big(|| {
        // The keyed road starts only from an object, as `reduce_one_into` does: a `null` seed and a
        // string seed keep the general writer's jq answers, including its fault. jq 1.7 printed each
        // byte below for the same query.
        assert!(
            run_stream(
                r#"[foreach range(2) as $i (null; .["k\($i)"] = $i; empty)]"#,
                "null",
                None
            )? == "[]"
        );
        assert!(
            run_stream(
                r#"[foreach range(2) as $i (null; .["k\($i)"] = $i; .)]"#,
                "null",
                None
            )? == r#"[{"k0":0},{"k0":0,"k1":1}]"#
        );
        assert!(
            run_stream(
                "[foreach range(1) as $i (null; .a |= empty; .)]",
                "null",
                None
            )? == "[null]"
        );
        assert!(
            run_stream(
                r#"[foreach range(2) as $i ({"a":0}; .a |= (. + 1); empty)]"#,
                "null",
                None
            )? == "[]"
        );
        let f = run_stream(
            r#"[foreach range(2) as $i ("s"; .["k\($i)"] = $i; empty)]"#,
            "null",
            None,
        )
        .err()
        .unwrap();
        assert!(f.msg.contains("Cannot index"));
        Ok(())
    })
}

#[test]
fn owned_updates_and_group_by_keep_the_in_place_fast_path() {
    big(|| {
        // These are whole nodes: the evaluator moves the array instead of cloning it, and a
        // successful run never takes the streaming walker.
        assert!(
            run_filter(
                "[range(0; 100000)] | .[] |= . + 1 | .[0] + .[99999]",
                "null",
                true
            )? == "100001"
        );
        assert!(run_filter("[range(0; 2000)] | group_by(. % 3) | length", "null", true)? == "3");
        assert!(run_filter("[range(0; 1000)] | .[] |= . * 2 | add", "null", true)? == "999000");
        {
            let (scode, sout, _) = cli_text("[1]\n[2]\n", ["-s", "-c", ".[] |= . + [7]"])?;
            assert!(scode == 0 && sout == "[[1,7],[2,7]]\n");
        }
        Ok(())
    })
}

// --- Performance and memory ceilings ---

#[test]
fn large_from_entries_objects_stay_linear_and_keep_their_order() {
    big(|| {
        let mut json_arr = String::new();
        json_arr.push('[');
        for i in 0..500 {
            if i > 0 {
                json_arr.push(',')
            }
            json_arr.push_str(r#"{"key":"k"#);
            json_arr.push_str(&(i).to_string());
            json_arr.push_str(r#"","value":"#);
            json_arr.push_str(&(i).to_string());
            json_arr.push('}');
        }
        // Overwrite an early key and check it updates in place without duplicating.
        json_arr.push_str(r#",{"key":"k3","value":9999}]"#);
        let s = &json_arr;
        assert!(run_filter("from_entries | length", s, true)? == "500");
        assert!(run_filter("from_entries | .k3", s, true)? == "9999");
        assert!(run_filter("from_entries | keys_unsorted | .[3]", s, true)? == r#""k3""#);
        assert!(
            run_filter(
                r#"from_entries | . + {"k499": 7777, "k500": 500} | length"#,
                s,
                true
            )? == "501"
        );
        assert!(run_filter(r#"from_entries | . * {"k10": 42} | .k10"#, s, true)? == "42");
        Ok(())
    })
}

// A one-value slurp pipeline moves the held array instead of cloning it.
#[test]
fn slurp_pipelines_that_make_one_value_move_the_held_array_instead_of_cloning_it() {
    big(|| {
        {
            // Every query below is one `-s` pipeline: it can make at most one value, so the held array is
            // evaluated in place. jq 1.7's bytes for the same input are the expected strings.
            let rows = "{\"k\":\"b\",\"n\":1,\"a\":2,\"b\":1}\n{\"k\":\"a\",\"n\":2,\"a\":1,\"b\":2}\n{\"k\":\"b\",\"n\":3,\"a\":1,\"b\":1}\n{\"k\":\"a\",\"n\":4,\"a\":1,\"b\":2}\n";
            assert!(run_slurp_stream("group_by(.k) | map(map(.n))", rows)? == "[[2,4],[1,3]]\n");
            assert!(run_slurp_stream("sort_by(.k) | map(.n)", rows)? == "[2,4,1,3]\n");
            assert!(run_slurp_stream("sort_by([.a, .b]) | map(.n)", rows)? == "[3,2,4,1]\n");
            assert!(
                run_slurp_stream("sort_by([.a, .b]) | map(.n)", rows)?
                    == run_slurp_stream("sort_by(.a, .b) | map(.n)", rows)?
            );
            assert!(run_slurp_stream("unique_by([.a, .b]) | length", rows)? == "3\n");

            // jq's total order: null < false < true < number < string < array < object.
            let mixed = "{\"v\":{}}\n{\"v\":[]}\n{\"v\":\"x\"}\n{\"v\":1}\n{\"v\":true}\n{\"v\":false}\n{\"v\":null}\n";
            assert!(
                run_slurp_stream("sort_by(.v) | map(.v | type)", mixed)?
                    == "[\"null\",\"boolean\",\"boolean\",\"number\",\"string\",\"array\",\"object\"]\n"
            );

            // Empty held array: both orders make an empty array, and `length` is 0.
            assert!(run_slurp_stream("group_by(.k)", "")? == "[]\n");
            assert!(run_slurp_stream("group_by(.k) | length", "")? == "0\n");
            assert!(run_slurp_stream("sort_by(.ms) | length", "")? == "0\n");
            assert!(run_slurp_stream("sort_by([.a, .b]) | length", " \n\t")? == "0\n");

            // 20,000 records: stable order on equal keys, groups in key order, and multi-key sort.
            let mut big = String::with_capacity(1_000_000);
            for i in 0..20000 {
                big.push_str(r#"{"k":"#);
                big.push_str(&(i % 3).to_string());
                big.push_str(r#","ms":"#);
                big.push_str(&(i % 7).to_string());
                big.push_str(r#","n":"#);
                big.push_str(&(i).to_string());
                big.push_str("}\n");
            }
            let bv = &big;
            assert!(
                run_slurp_chunked("group_by(.k) | map(length)", bv, 65536)? == "[6667,6667,6666]\n"
            );
            assert!(
                run_slurp_chunked("sort_by(.k) | map(.n) | .[0:6]", bv, 65536)?
                    == "[0,3,6,9,12,15]\n"
            );
            assert!(
                run_slurp_chunked("sort_by([.k, .ms]) | map(.n) | .[0:8]", bv, 65536)?
                    == "[0,21,42,63,84,105,126,147]\n"
            );
            assert!(run_slurp_chunked("sort_by(.ms) | length", bv, 65536)? == "20000\n");
            assert!(
                run_slurp_chunked("group_by([.k, .ms]) | map(length) | add", bv, 65536)?
                    == "20000\n"
            );
            // The same held array read in 4 KiB pieces makes the same bytes as one 64 KiB piece.
            let q = "sort_by([.k, .ms]) | map(.n) | .[0:12]";
            assert!(run_slurp_chunked(q, bv, 4096)? == run_slurp_chunked(q, bv, 65536)?);

            // The walker used to clone the held array and every element: ~3.0 KB per record. Moving the
            // array in place costs the parsed values only (~0.9 KB per record), well under this ceiling.
            // This port's values take 0.6 KB for each record.
            let h0 = heap_bytes();
            assert!(run_slurp_chunked("group_by(.k) | length", bv, 65536)? == "3\n");
            assert!(heap_bytes() - h0 < 30_000_000);
            let s0 = heap_bytes();
            assert!(run_slurp_chunked("sort_by([.k, .ms]) | length", bv, 65536)? == "20000\n");
            assert!(heap_bytes() - s0 < 30_000_000);
        }
        Ok(())
    })
}

// --- Depth and recursion guards ---

#[test]
fn the_recursion_cap_is_computed_from_the_real_stack_bytes() {
    big(|| {
        // 8 MiB — the fixed-platform default and what `ulimit -Hs 8192` leaves — holds 179
        // evaluator frames; only a genuinely larger limit reaches MAX_CALL_DEPTH.
        assert!(call_depth_cap(8_388_608) == 179);
        assert!(call_depth_cap(0) == 179);
        assert!(call_depth_cap(1_048_576) == 1);
        assert!(call_depth_cap(1_048_576 + 40_960 * 10) == 10);
        assert!(call_depth_cap(268_435_456) == 4096);
        // A cap from an 8 MiB budget is a typed fault, never the guard page.
        assert!(
            fault_kind_deep(
                "def f($n): if $n <= 0 then 0 else 1 + f($n - 1) end; 0 | f(1000)",
                "null",
                DEFAULT_STACK_BYTES,
            ) == Kind::Runtime
        );
        Ok(())
    })
}

#[test]
fn a_caught_fault_leaves_no_recursion_depth_behind() {
    big(|| {
        // Every one of these 300 iterations enters a user call that faults and is caught. If
        // `ast.depth` leaked on the error path the 257th would report "recursion limit exceeded".
        assert!(
            run_filter(
                r#"[range(300) | try (def f: error("e"); f) catch "ok"] | length"#,
                "null",
                true
            )? == "300"
        );
        assert!(
            run_filter(
                r#"[range(300) | try (def g($x): error($x); g("e")) catch "ok"] | length"#,
                "null",
                true
            )? == "300"
        );
        assert!(
            run_filter(
                r#"def f: error("e"); [range(300) | try f catch "ok"] | length"#,
                "null",
                true
            )? == "300"
        );
        Ok(())
    })
}

#[test]
fn crash_guards_idempotent_deep_predicates_wrap_cap_repeat_cap_and_utf_8_keywords() {
    big(|| {
        // Consecutive ? deduplicates to a single Node.Try so long chains never blow the stack.
        let q_try = "(1/0)".concat(repeat("?", 500));
        assert!(run_filter(q_try, "null", true)? == "");

        // Deep and/or/not predicate chains bail out of compile_pred at MAX_PRED_DEPTH and evaluate iteratively.
        let mut q_and = String::from("select(.a == 1");
        let mut q_or = String::from("select(.a == 2");
        let mut q_not = String::from("select(.a");
        for _ in 0..200 {
            q_and.push_str(" and .a == 1");
            q_or.push_str(" or .a == 2");
            q_not.push_str(" | not");
        }
        q_and.push(')');
        q_or.push(')');
        q_not.push(')');
        let ast_and = parse_query(&q_and)?;
        assert!(FastPlan::new(ast_and, ast_and.root, &fmt(true, false)).is_none());
        assert!(run_filter(q_and, r#"{"a":1}"#, true)? == r#"{"a":1}"#);
        assert!(run_filter(q_or, r#"{"a":1}"#, true)? == "");
        assert!(run_filter(q_not, r#"{"a":1}"#, true)? == r#"{"a":1}"#);

        // Deep field chain (> MAX_DEPTH) refuses fast path without blowing trie depth.
        let deep_path = repeat(".a", 140);
        let ast_dp = parse_query(&deep_path)?;
        assert!(FastPlan::new(ast_dp, ast_dp.root, &fmt(true, false)).is_none());
        assert!(fault_kind(deep_path, r#"{"a":1}"#) == Kind::Runtime);

        // Container constructor cap blocks pathological `1 | [.] | [.] | ...` value nesting.
        let ok_wrap = "1".concat(repeat(" | [.]", 512));
        let bad_wrap = "1".concat(repeat(" | [.]", 513));
        assert!(run_filter(ok_wrap, "null", true)?.len() == 1025);
        assert!(fault_kind(bad_wrap, "null") == Kind::Compile);

        // String repeat limit matches jq 1.7 INT32_MAX ceiling.
        assert!(fault_kind(r#""a" * 2147483648"#, "null") == Kind::Runtime);
        assert!(fault_kind(r#""ab" * 1073741824"#, "null") == Kind::Runtime);

        // Multi-byte UTF-8 never traps utf8_boundary in Parser.at_word.
        assert!(fault_kind("é", "null") == Kind::Compile);
        assert!(fault_kind("😀", "null") == Kind::Compile);
        assert!(fault_kind(".é", "null") == Kind::Compile);
        assert!(run_filter(r#""é" | try .a catch "ok""#, "null", true)? == r#""ok""#);
        Ok(())
    })
}

#[test]
fn counting_a_selection_preserves_alternative_values_and_skips_the_unused_branch() {
    big(|| {
        assert!(
            run_filter(
                "[.[] | select(.a // true)] | length",
                r#"[{}, {"a":false}, {"a":0}]"#,
                true
            )? == "3"
        );
        assert!(run_filter("[select(. // true)] | length", "null", true)? == "1");
        assert!(run_filter(r#"[select(. // error("unused"))] | length"#, "3", true)? == "1");
        assert!(run_filter("[select((false,true,2) // 0)] | length", "{}", true)? == "2");
        Ok(())
    })
}

#[test]
fn a_streamed_fold_keeps_sibling_defs_apart_and_first_stops_it_before_a_later_branch_faults() {
    big(|| {
        // Sibling lexical defs capturing an outer filter parameter (including shadowing `length`).
        assert!(
            run_stream(
                r#"def outer(g): [foreach range(3) as $i ({}; .["k\($i)"] = $i; g)]; outer(.)"#,
                "null",
                None
            )? == r#"[{"k0":0},{"k0":0,"k1":1},{"k0":0,"k1":1,"k2":2}]"#
        );
        assert!(
            run_stream(
                r#"def outer(g): def a: g; def b: a; [foreach range(3) as $i ({}; .["k\($i)"] = $i; b)]; outer(.)"#,
                "null",
                None,
            )? == r#"[{"k0":0},{"k0":0,"k1":1},{"k0":0,"k1":1,"k2":2}]"#
        );
        assert!(
            run_stream(
                r#"def outer(g): def a: g; def length: a; [foreach range(3) as $i ({}; .["k\($i)"] = $i; length)]; outer(.)"#,
                "null",
                None,
            )? == r#"[{"k0":0},{"k0":0,"k1":1},{"k0":0,"k1":1,"k2":2}]"#
        );

        // `first(...)` short-circuits generator branches inside `foreach` extract before later branches fault.
        assert!(
            run_stream(
                r#"first(foreach (0, 1) as $i ({a: 1, b: "x"}; .["k\($i)"] = $i; (.a, .b) + 1))"#,
                "null",
                None
            )? == "2"
        );
        assert!(
            run_stream(
                r#"first(foreach (0, 1) as $i ({a: 10}; .["k\($i)"] = $i; .[("a", 1)]))"#,
                "null",
                None
            )? == "10"
        );
        assert!(
            run_stream(
                r#"first(foreach (0, 1) as $i ({a: 10}; .["k\($i)"] = $i; has("a", 1)))"#,
                "null",
                None
            )? == "true"
        );
        Ok(())
    })
}

#[test]
fn owned_user_def_evaluation_preserves_lexical_scoping_value_snapshot_aliasing_fault_rollback_and_late_errors()
 {
    big(|| {
        assert!(
            run_filter(
                "{a: 0, b: {c: 1}} | def f($snap; $i): .a = $i | .b.c = ($i + 1) | {now: ., snap: $snap}; f(.; 9)",
                "null",
                true,
            )? == r#"{"now":{"a":9,"b":{"c":10}},"snap":{"a":0,"b":{"c":1}}}"#
        );
        assert!(
            run_filter(
                r#"{a: {b: {k0: 0}}} | . as $root | .a.b as $sb | def step($i): .a.b["k\($i)"] = $i; (reduce range(1, 10) as $i (.; step($i))) as $end | [($root.a.b | length), ($sb | length), ($end.a.b | length)]"#,
                "null",
                true,
            )? == "[1,1,10]"
        );
        assert!(
            run_filter(
                r#"{} | def outer($x): def apply(f): 999 as $x | f; apply(.["k\($x)"] = $x); outer(42)"#,
                "null",
                true,
            )? == r#"{"k42":42}"#
        );
        assert!(
            run_filter(
                r#"def a($i): .["a\($i)"] = $i; def b($i): def a($j): .["s\($j)"] = ($j * 10); a($i); def c($i): a($i); reduce range(2) as $i ({}; b($i) | c($i))"#,
                "null",
                true,
            )? == r#"{"s0":0,"a0":0,"s1":10,"a1":1}"#
        );
        assert!(
            run_filter(
                r#"{a: 1} | def sn($k): .[$k] = .; sn("s1") | sn("s2") | [.a, .s1.a, .s2.s1.a]"#,
                "null",
                true,
            )? == "[1,1,1]"
        );
        assert!(
            run_stream(
                r#"def step($i): .["k\($i)"] = $i; [foreach range(3) as $i ({}; step($i); .)]"#,
                "null",
                None,
            )? == r#"[{"k0":0},{"k0":0,"k1":1},{"k0":0,"k1":1,"k2":2}]"#
        );
        assert!(
            run_filter(
                r#"{a: {x: 1}} | def bad: (.a.x = 99 | .a.y = (1/0)); [(try bad catch "caught"), (try (bad // .) catch .)]"#,
                "null",
                true,
            )? == r#"["caught","number (1) and number (0) cannot be divided because the divisor is zero"]"#
        );
        assert!(
            run_filter(
                r#"def step($i): if $i == 19999 then error("late-\(length)") else .["k\($i)"] = $i end; try (reduce range(20000) as $i ({}; step($i))) catch ."#,
                "null",
                true,
            )? == r#""late-19999""#
        );
        Ok(())
    })
}

#[test]
fn typed_option_u64_stream_stops_distinguish_some_0_some_2_and_none() {
    big(|| {
        assert!(run_stream(r#"1, 2, 3, error("stop")"#, "null", Some(0))? == "");
        assert!(run_stream(r#"1, 2, 3, error("stop")"#, "null", Some(2))? == "1\n2");
        assert!(run_stream("1, 2, 3", "null", None)? == "1\n2\n3");
        assert!(run_stream("limit(0; repeat(1))", "null", None)? == "");
        assert!(run_stream("limit(2; repeat(1))", "null", None)? == "1\n1");
        assert!(run_stream("limit(infinite; 1, 2, 3)", "null", Some(2))? == "1\n2");
        assert!(run_stream("limit(infinite; 1, 2, 3)", "null", None)? == "1\n2\n3");
        assert!(run_stream("skip(infinite; 1, 2, 3)", "null", None)? == "");
        assert!(run_stream("nth(infinite; 1, 2, 3)", "null", None)? == "");
        assert!(
            run_filter("[path(limit(infinite; .a, .b))]", r#"{"a":1,"b":2}"#, true)?
                == r#"[["a"],["b"]]"#
        );
        assert!(run_filter("[path(skip(infinite; .a, .b))]", r#"{"a":1,"b":2}"#, true)? == "[]");
        assert!(run_filter("[path(nth(infinite; .a, .b))]", r#"{"a":1,"b":2}"#, true)? == "[]");
        Ok(())
    })
}
