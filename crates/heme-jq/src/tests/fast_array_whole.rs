//! `apps/bjq/fast_array_whole_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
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

#[test]
fn array_sums_keep_full_precision_decimals_on_the_direct_path() {
    rt::testing::check(|| {
        let filter = ".items | map(.ms) | add";
        let doc = r#"{"items":[{"ms":74.71787853793244},{},{"ms":null},{"ms":-7.47e1}]}"#;
        let want = run_filter(filter, doc, true)?;
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();

            let mut ctx = make_test_ctx(filter)?;
            assert!(direct_at(&mut ctx, doc.as_bytes(), 0, Boundary::Document)?.is_some());
            assert_eq!(&*bytes_to_str(&ctx.out)?, &*rt::text(&[&want, &"\n"]));
        }
        let tiny = *b"[9007199254740993,-9007199254740992,5e-324]";
        assert!(fast_arr_accepts("add", &tiny)?);
        assert_eq!(
            &*run_doc_bytes(
                "add",
                &tiny,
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
            "5e-324\n"
        );
        assert!(!fast_arr_accepts("add", b"[1,1e+]")?);
        assert!(!fast_arr_accepts("add", b"[1,1e309]")?);
        assert!(!fast_arr_accepts("add", b"[1e308,1e308]")?);
        Ok(())
    });
}

#[test]
fn whole_file_direct_read_2_word_swar_stop_at_rollback_and_relaxed_json_line_tracking_preserve_jq_parity()
 {
    rt::testing::check(|| {
        // 2-word SWAR stop_at boundary check (lengths 7..9, 15..17, plus escape/non-ASCII/control in word 2 with >= 16 bytes after opening quote).
        assert!(scan_ok(b"\"1234567\"") && scan_ok(b"\"12345678\"") && scan_ok(b"\"123456789\""));
        assert!(
            scan_ok(b"\"123456789012345\"")
                && scan_ok(b"\"1234567890123456\"")
                && scan_ok(b"\"12345678901234567\"")
        );
        assert!(
            scan_esc(b"\"12345678\\n9012345678\"") && scan_ok("\"12345678é012345678\"".as_bytes())
        );
        assert!(scan_bad(&[
            34, 97, 97, 97, 97, 97, 97, 97, 97, 97, 1, 98, 98, 98, 98, 98, 98, 98, 34
        ]));
        // Verify fast_array_at actually returns Fallback (and rolls back speculative output) on a late object field.
        {
            let _layer_2 = rt::sys::MemFs::provide();
            let _layer_3 = rt::sys::stdio::Capture::provide();
            let _layer_4 = TestHost::provide();

            let ast: Ast = parse_query(Str::lit(".items[].name"), Vec::new())?;
            let mut ctx: Ctx = make_ctx(
                ast,
                RunOptions {
                    fmt: Format {
                        compact: false,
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
            assert!(matches!(ctx.direct, DirectPlan::Array(..)));
            let late_doc: &[u8] = b"{\"items\":[{\"name\":\"item00001\"},{\"name\":{}}]}";
            assert!(direct_at(&mut ctx, late_doc, 0, Boundary::Document)?.is_none());
            assert_eq!(ctx.out.len() as u64, 0);
            let bad_sep: &[u8] = b"{\"items\":[{\"name\":\"item00001\"},;]}";
            assert!(direct_at(&mut ctx, bad_sep, 0, Boundary::Document)?.is_none());
            assert_eq!(ctx.out.len() as u64, 0);
        }
        {
            let _layer_10 = rt::sys::MemFs::provide();

            // Duplicate keys + > IN_CHUNK (64 KiB) body so cursor buffer capacity distinguishes streaming vs whole-file buffering.
            let mut big_b: Bytes = Bytes::with_capacity(80_000);
            rt::push_bytes(&mut big_b, "{\"items\":[".as_bytes());
            let mut want_b: Bytes = Bytes::with_capacity(16_000);
            for idx in 0u64..1500 {
                if idx > 0 {
                    rt::push_byte(&mut big_b, b',');
                }
                rt::push_bytes(
                    &mut big_b,
                    "{\"abcdefgh\":\"item00001\",\"abcdefgh\":\"item00002\"}".as_bytes(),
                );
                rt::push_bytes(&mut want_b, "item00002\n".as_bytes());
            }
            rt::push_bytes(&mut big_b, "]}".as_bytes());
            let body: Str = bytes_to_str(&big_b)?;
            let want: Str = bytes_to_str(&want_b)?;
            assert!(body.len() as u64 > IN_CHUNK);
            rt::sys::write_text("cap.json", &body)?;
            for &cap in [
                body.len() as u64 - 1,
                body.len() as u64,
                body.len() as u64 + 1,
            ]
            .iter()
            {
                {
                    let _layer_7 = rt::sys::stdio::Capture::provide();
                    let _layer_8 = TestHost::provide();

                    let ast: Ast = parse_query(Str::lit(".items[].abcdefgh"), Vec::new())?;
                    let mut ctx: Ctx = make_ctx(
                        ast,
                        RunOptions {
                            fmt: Format {
                                compact: false,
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
                    assert!(matches!(ctx.direct, DirectPlan::Array(..)));
                    let mut cur: Cursor = Cursor::with_depth(ctx.depth_cap);
                    read_file_with_caps(
                        &rt::OsPath::from_str("cap.json"),
                        &mut cur,
                        &mut ctx,
                        cap,
                        0,
                    )?;
                    if cap < body.len() as u64 {
                        assert_eq!(cur.buf.capacity() as u64, IN_CHUNK);
                    } else {
                        assert!(
                            cur.buf.capacity() as u64 >= body.len() as u64 + rt::sys::READ_SPARE
                        );
                    }
                    flush(&mut ctx)?;
                    assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want);
                }
            }
            // Late rollback after plain items: object-valued field forces fallback; output is emitted once (no duplicates).
            rt::sys::write_text(
                "late.json",
                "{\"items\":[{\"name\":\"item00001\"},{\"name\":{\"a\":1}},{\"name\":\"line\\ntwo\"},{}]}",
            )?;
            let (rc1, out1, err1) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit(".items[].name"),
                    Str::lit("late.json"),
                ],
            )?;
            assert!(
                rc1 == 0 && err1 == "" && out1 == "item00001\n{\n  \"a\": 1\n}\nline\ntwo\nnull\n"
            );
            // Malformed array separator after a valid plain item triggers fast_array_at rollback and zero partial stdout.
            rt::sys::write_text("bad.json", "{\"items\":[{\"name\":\"item00001\"},;]}")?;
            let (rc2, out2, _) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit(".items[].name"),
                    Str::lit("bad.json"),
                ],
            )?;
            assert!(rc2 != 0 && out2 == "");
            // BOM + multi-document NDJSON cleanly falls back from Boundary.Document to multi-doc framing.
            rt::sys::write_text(
                "nd.json",
                "\u{feff}{\"items\":[{\"name\":\"p\"}]}\n{\"items\":[{\"name\":\"q\"}]}\n",
            )?;
            let (rc3, out3, err3) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit(".items[].name"),
                    Str::lit("nd.json"),
                ],
            )?;
            assert!(rc3 == 0 && err3 == "" && out3 == "p\nq\n");
            // Raw control byte inside key matching an escaped filter key is rejected.
            rt::sys::write_text("ctrl.json", "[{\"a\nb\":\"x\"}]")?;
            let (rc4, _, _) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit(".[][\"a\\nb\"]"),
                    Str::lit("ctrl.json"),
                ],
            )?;
            assert!(rc4 != 0);
            // Whole-file direct plan (Identity) on many relaxed-JSON lines stays linear and keeps exact line/column.
            let mut nan_buf: Bytes = Bytes::with_capacity(1200);
            for _ in 0u64..200 {
                rt::push_bytes(&mut nan_buf, b"NaN\n");
            }
            rt::push_bytes(&mut nan_buf, b"  @\n");
            rt::sys::write_text("nan.json", &bytes_to_str(&nan_buf)?)?;
            // Compact Identity on multi-doc file keeps .Chunk framing (does not force .Document rollback).
            rt::sys::write_text("multi.json", "[1,2,3]\n{\"k\":4}\n")?;
            let (rcm, outm, errm) =
                cli_text("", &[Str::lit("-c"), Str::lit("."), Str::lit("multi.json")])?;
            assert!(rcm == 0 && errm == "" && outm == "[1,2,3]\n{\"k\":4}\n");
            let (rc5, _, err5) =
                cli_text("", &[Str::lit("-c"), Str::lit("."), Str::lit("nan.json")])?;
            assert!(
                rc5 != 0
                    && err5 == "jq: parse error: Invalid numeric literal at line 202, column 0\n"
            );
            Ok(())
        }
    });
}

#[test]
fn single_pass_pretty_identity_keys_length_array_direct_map_dupscratch_bounds_and_stream_fast_scan()
{
    rt::testing::check(|| {
        {
            let _layer_14 = rt::sys::MemFs::provide();

            // keys | length and keys_unsorted | length on containers, duplicates, and non-container errors.
            rt::sys::write_text("kl_arr.json", "[1,2,3,4]\n")?;
            rt::sys::write_text("kl_obj.json", "{\"a\":1,\"b\":2,\"a\":3}\n")?;
            rt::sys::write_text("kl_esc.json", "{\"a\\u0062\":1,\"ab\":2}\n")?;
            rt::sys::write_text("kl_str.json", "\"hello\"\n")?;
            let (r1, o1, e1) = cli_text("", &[Str::lit("keys | length"), Str::lit("kl_arr.json")])?;
            assert!(r1 == 0 && e1 == "" && o1 == "4\n");
            let (r2, o2, e2) = cli_text("", &[Str::lit("keys | length"), Str::lit("kl_obj.json")])?;
            assert!(r2 == 0 && e2 == "" && o2 == "2\n");
            let (r3, o3, e3) = cli_text(
                "",
                &[Str::lit("keys_unsorted | length"), Str::lit("kl_esc.json")],
            )?;
            assert!(r3 == 0 && e3 == "" && o3 == "1\n");
            let (r4, o4, e4) = cli_text("", &[Str::lit("keys | length"), Str::lit("kl_str.json")])?;
            assert!(r4 == 5 && o4 == "" && !e4.is_empty());
            // Complete root-array map/projection takes direct ArrayFastPlan and falls back cleanly on duplicates / multi-doc.
            rt::sys::write_text(
                "map_ok.json",
                "[{\"id\":1,\"score\":60},{\"id\":2,\"score\":10},{\"id\":3,\"score\":80}]\n",
            )?;
            rt::sys::write_text("map_dup.json", "[{\"id\":1,\"score\":60,\"id\":9}]\n")?;
            rt::sys::write_text("map_multi.json", "[{\"score\":60}]\n[{\"score\":70}]\n")?;
            let (m1, mo1, me1) = cli_text(
                "",
                &[
                    Str::lit("-c"),
                    Str::lit("map(select(.score > 50))"),
                    Str::lit("map_ok.json"),
                ],
            )?;
            assert!(
                m1 == 0
                    && me1 == ""
                    && mo1 == "[{\"id\":1,\"score\":60},{\"id\":3,\"score\":80}]\n"
            );
            let (m2, mo2, me2) = cli_text(
                "",
                &[
                    Str::lit("-c"),
                    Str::lit("[.[] | {id, score}]"),
                    Str::lit("map_dup.json"),
                ],
            )?;
            assert!(m2 == 0 && me2 == "" && mo2 == "[{\"id\":9,\"score\":60}]\n");
            let (m3, mo3, me3) = cli_text(
                "",
                &[
                    Str::lit("-c"),
                    Str::lit("map(select(.score > 50))"),
                    Str::lit("map_multi.json"),
                ],
            )?;
            assert!(m3 == 0 && me3 == "" && mo3 == "[{\"score\":60}]\n[{\"score\":70}]\n");
            // Single-pass pretty identity on multi-doc NDJSON, escaped duplicate keys, and wide (>16 key) objects + depth > 8 growth.
            rt::sys::write_text(
                "pretty_nd.jsonl",
                "{\"a\":1}\n{\"a\\u0062\":1,\"ab\":2}\n{\"ab\":1,\"a\\u0062\":2}\n",
            )?;
            let (p1, po1, pe1) = cli_text("", &[Str::lit("."), Str::lit("pretty_nd.jsonl")])?;
            assert!(
                p1 == 0
                    && pe1 == ""
                    && po1 == "{\n  \"a\": 1\n}\n{\n  \"ab\": 2\n}\n{\n  \"ab\": 2\n}\n"
            );
            let mut wide: Bytes = Bytes::new();
            rt::push_byte(&mut wide, b'{');
            for i in 0u64..18 {
                if i > 0 {
                    rt::push_byte(&mut wide, b',');
                }
                rt::push_bytes(&mut wide, "\"k".as_bytes());
                rt::bytes::bytes_::push_u64(&mut wide, i);
                rt::push_bytes(&mut wide, "\":".as_bytes());
                rt::bytes::bytes_::push_u64(&mut wide, i);
            }
            rt::push_bytes(&mut wide, ",\"k16\":99}\n".as_bytes());
            rt::sys::write_text("wide16.json", &bytes_to_str(&wide)?)?;
            let (w1, wo1, we1) = cli_text(
                "",
                &[Str::lit("-c"), Str::lit("length"), Str::lit("wide16.json")],
            )?;
            assert!(w1 == 0 && we1 == "" && wo1 == "18\n");
            let mut deep_b: Bytes = Bytes::new();
            for _ in 0u64..35 {
                rt::push_bytes(&mut deep_b, "{\"a\":".as_bytes());
            }
            rt::push_byte(&mut deep_b, b'1');
            for _ in 0u64..35 {
                rt::push_byte(&mut deep_b, b'}');
            }
            let deep_s: Str = bytes_to_str(&deep_b)?;
            rt::sys::write_text("deep35.json", &deep_s)?;
            let (d1, do1, de1) = cli_text(
                "",
                &[Str::lit("-c"), Str::lit("."), Str::lit("deep35.json")],
            )?;
            assert!(d1 == 0 && de1 == "" && do1 == rt::str_concat(&deep_s, "\n"));
            // --stream cached line tracking and fast token scan parity (via pull_results since TestHost.refill returns EOF).
            assert_eq!(
                &*pull_results(
                    "inputs | [input_line_number, .]",
                    "[1,2,3]\n[4]\n",
                    JsonMode::Events,
                    false
                )?,
                "[[1,[[0],1]],[1,[[1],2]],[1,[[2],3]],[1,[[2]]],[2,[[0],4]],[2,[[0]]]]"
            );
            assert_eq!(
                &*pull_results(
                    "inputs | [input_line_number, .]",
                    "[1,2]",
                    JsonMode::Events,
                    false
                )?,
                "[[0,[[0],1]],[0,[[1],2]],[0,[[1]]]]"
            );
            assert_eq!(
                &*pull_results(
                    "inputs",
                    "{\"a\":\"\",\"b\":true,\"c\":false,\"d\":null,\"e\":0}",
                    JsonMode::Events,
                    false
                )?,
                "[[[\"a\"],\"\"],[[\"b\"],true],[[\"c\"],false],[[\"d\"],null],[[\"e\"],0],[[\"e\"]]]"
            );
            Ok(())
        }
    });
}

#[test]
fn fast_template_pair_add_recurse_strings_set_path_group_hit_count_and_33_key_dup_parity() {
    rt::testing::check(|| {
        {
            let _layer_17 = rt::sys::MemFs::provide();

            // @csv, @tsv, and string interpolation (including null, missing, escape fallback, and container error).
            let rows = "[{\"id\":1,\"name\":\"a\",\"ok\":true},{\"id\":2,\"name\":null,\"ok\":false},{\"id\":-3}]\n";
            assert!(
                cli_text(
                    rows,
                    &[Str::lit("-r"), Str::lit(".[] | [.id, .name, .ok] | @csv")]
                )? == (0, Str::lit("1,\"a\",true\n2,,false\n-3,,\n"), Str::new())
            );
            assert!(
                cli_text(
                    rows,
                    &[Str::lit("-r"), Str::lit(".[] | [.id, .name] | @tsv")]
                )? == (0, Str::lit("1\ta\n2\t\n-3\t\n"), Str::new())
            );
            assert!(
                cli_text(
                    rows,
                    &[Str::lit("-r"), Str::lit(".[] | \"\\(.id): \\(.name)\"")]
                )? == (0, Str::lit("1: a\n2: null\n-3: null\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"id\":1,\"name\":\"q\\\"w\"}]\n",
                    &[Str::lit("-r"), Str::lit(".[] | [.id, .name] | @csv")]
                )? == (0, Str::lit("1,\"q\"\"w\"\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"id\":1,\"name\":\"x\\ny\\u00e9\\uD83D\\uDE00\"}]\n",
                    &[Str::lit("-r"), Str::lit(".[] | \"\\(.id)=\\(.name)\"")]
                )? == (0, Str::lit("1=x\nyé😀\n"), Str::new())
            );
            let (rc_csv_err, _, _) = cli_text(
                "[{\"id\":[1]}]\n",
                &[Str::lit("-r"), Str::lit(".[] | [.id] | @csv")],
            )?;
            assert_eq!(rc_csv_err, 5);
            // map(.a * .b) | add (empty, single, multi, minus-zero, and missing-key fallback error).
            assert!(
                cli_text("[]", &[Str::lit("map(.p * .q) | add")])?
                    == (0, Str::lit("null\n"), Str::new())
            );
            assert!(
                cli_text("[{\"p\":2.0,\"q\":3}]", &[Str::lit("map(.p * .q) | add")])?
                    == (0, Str::lit("6\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"p\":1.5,\"q\":2},{\"p\":-1,\"q\":4}]",
                    &[Str::lit("map(.p * .q) | add")]
                )? == (0, Str::lit("-1\n"), Str::new())
            );
            let (rc_mul_err, _, _) = cli_text("[{\"p\":1}]", &[Str::lit("map(.p * .q) | add")])?;
            assert_eq!(rc_mul_err, 5);
            // .. | strings (plain, escaped, duplicate-key fallback, empty -e exit 4, and scalar string).
            assert!(
                cli_text(
                    "{\"a\":\"x\",\"b\":[1,\"y\\nz\",{\"c\":\"w\"}]}",
                    &[Str::lit("-r"), Str::lit(".. | strings")]
                )? == (0, Str::lit("x\ny\nz\nw\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":\"old\",\"a\":\"new\"}",
                    &[Str::lit("-r"), Str::lit(".. | strings")]
                )? == (0, Str::lit("new\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[1,true,null]",
                    &[Str::lit("-re"), Str::lit(".. | strings")]
                )? == (4, Str::new(), Str::new())
            );
            assert!(
                cli_text("\"\"", &[Str::lit("-re"), Str::lit(".. | strings")])?
                    == (0, Str::lit("\n"), Str::new())
            );
            // .a.b.c = <lit> (existing, missing nested, empty object, duplicate key fallback, non-object fallback).
            assert!(
                cli_text(
                    "{\"a\":{\"b\":{\"c\":0,\"d\":2}},\"z\":[1,2]}",
                    &[Str::lit("-c"), Str::lit(".a.b.c = 1")]
                )? == (
                    0,
                    Str::lit("{\"a\":{\"b\":{\"c\":1,\"d\":2}},\"z\":[1,2]}\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text("{\"z\":1}", &[Str::lit("-c"), Str::lit(".a.b = \"hi\"")])?
                    == (0, Str::lit("{\"z\":1,\"a\":{\"b\":\"hi\"}}\n"), Str::new())
            );
            assert!(
                cli_text("{}", &[Str::lit("-c"), Str::lit(".a.b = true")])?
                    == (0, Str::lit("{\"a\":{\"b\":true}}\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":{\"c\":1,\"c\":2}}",
                    &[Str::lit("-c"), Str::lit(".a.c = 9")]
                )? == (0, Str::lit("{\"a\":{\"c\":9}}\n"), Str::new())
            );
            assert!(
                cli_text("{\"a\":null}", &[Str::lit("-c"), Str::lit(".a.b = 1")])?
                    == (0, Str::lit("{\"a\":{\"b\":1}}\n"), Str::new())
            );
            let (rc_set_err, _, _) =
                cli_text("{\"a\":1}", &[Str::lit("-c"), Str::lit(".a.b = 2")])?;
            assert_eq!(rc_set_err, 5);
            // group_by fast-hit path (existing groups, null/missing, predicate key fallback, and last-element fallback).
            let gs = "[{\"k\":\"a\",\"v\":1},{\"k\":\"b\",\"v\":2},{\"k\":\"a\",\"v\":3},{\"v\":4},{\"k\":null,\"v\":5}]";
            assert!(
                cli_text(
                    gs,
                    &[
                        Str::lit("-c"),
                        Str::lit("group_by(.k) | map({k:.[0].k,n:length})")
                    ]
                )? == (
                    0,
                    Str::lit(
                        "[{\"k\":null,\"n\":2},{\"k\":\"a\",\"n\":2},{\"k\":\"b\",\"n\":1}]\n"
                    ),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    gs,
                    &[Str::lit("-c"), Str::lit("group_by(.k) | map(.[-1].v)")]
                )? == (0, Str::lit("[5,3,2]\n"), Str::new())
            );
            assert!(
                cli_text(
                    gs,
                    &[
                        Str::lit("-c"),
                        Str::lit("group_by(select(.v > 1) | .k) | map(length)")
                    ]
                )? == (0, Str::lit("[1,2,1,1]\n"), Str::new())
            );
            // Fast streaming count (negatives, floats, -0, trailing comma error, -s length).
            assert!(
                cli_text("[-1,0,-0,2.5,-3.14,1e2]", &[Str::lit("length")])?
                    == (0, Str::lit("6\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":1}{\"b\":[2,3]}\"hi\"",
                    &[Str::lit("-s"), Str::lit("length")]
                )? == (0, Str::lit("3\n"), Str::new())
            );
            let (rc_len_err, _, _) = cli_text("[1,]", &[Str::lit("length")])?;
            assert_eq!(rc_len_err, 5);
            // 33-key object crosses DUP_SMALL_CAP=32 into HT, plus 8-byte prefix tie and NUL key ordering.
            let mut b33: Bytes = Bytes::new();
            rt::push_byte(&mut b33, b'{');
            for idx in 0u64..33 {
                if idx > 0 {
                    rt::push_byte(&mut b33, b',');
                }
                let k: u64 = 32 - idx;
                rt::push_bytes(&mut b33, "\"prefix00_".as_bytes());
                if k < 10 {
                    rt::push_byte(&mut b33, b'0');
                }
                rt::bytes::bytes_::push_u64(&mut b33, k);
                rt::push_bytes(&mut b33, "\":1".as_bytes());
            }
            rt::push_bytes(&mut b33, ",\"prefix00_17\":2}".as_bytes());
            assert!(
                cli_text(&bytes_to_str(&b33)?, &[Str::lit("length")])?
                    == (0, Str::lit("33\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":\"1\",\"ab\":\"2\",\"aa\":\"3\"}",
                    &[Str::lit("-c"), Str::lit("keys")]
                )? == (0, Str::lit("[\"a\",\"aa\",\"ab\"]\n"), Str::new())
            );
            // Adaptive low-selectivity select (35+ rows, <25% hit, plus duplicate key inside hit).
            let mut sb: Bytes = Bytes::new();
            for idx in 0u64..50 {
                if idx == 40 {
                    rt::push_bytes(
                        &mut sb,
                        "{\"s\":\"err\",\"s\":\"err\",\"i\":40}\n".as_bytes(),
                    );
                } else {
                    rt::push_bytes(&mut sb, "{\"s\":\"ok\",\"i\":".as_bytes());
                    rt::bytes::bytes_::push_u64(&mut sb, idx);
                    rt::push_bytes(&mut sb, "}\n".as_bytes());
                }
            }
            assert!(
                cli_text(
                    &bytes_to_str(&sb)?,
                    &[Str::lit("-c"), Str::lit("select(.s == \"err\")")]
                )? == (0, Str::lit("{\"s\":\"err\",\"i\":40}\n"), Str::new())
            );
            // map([.a] | @csv|@tsv) | length must reject container cells on the whole-file path (exit 5).
            rt::sys::write_text("bad_csv.json", "[{\"a\":[1]}]\n")?;
            let (rc_cnt_csv, _, _) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit("map([.a] | @csv) | length"),
                    Str::lit("bad_csv.json"),
                ],
            )?;
            assert_eq!(rc_cnt_csv, 5);
            let (rc_cnt_tsv, _, _) = cli_text(
                "",
                &[
                    Str::lit("-r"),
                    Str::lit("map([.a] | @tsv) | length"),
                    Str::lit("bad_csv.json"),
                ],
            )?;
            assert_eq!(rc_cnt_tsv, 5);
            let (rc_cnt_j, _, _) = cli_text(
                "",
                &[
                    Str::lit("-j"),
                    Str::lit("map([.a] | @csv) | length"),
                    Str::lit("bad_csv.json"),
                ],
            )?;
            assert_eq!(rc_cnt_j, 5);
            rt::sys::write_text("ok_csv.json", "[{\"a\":1},{\"a\":\"x\"}]\n")?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-r"),
                        Str::lit("map([.a] | @csv) | length"),
                        Str::lit("ok_csv.json")
                    ]
                )? == (0, Str::lit("2\n"), Str::new())
            );
            Ok(())
        }
    });
}

#[test]
fn fast_decimal_sort_by_key_sorted_identity_iterate_array_pair_type_recurse_setpath_and_simd_nl_parity()
 {
    rt::testing::check(|| {
        // SIMD newline counter across all AVX2 boundary lengths 0..66.
        for len in 0u64..67 {
            let mut buf: Bytes = Bytes::with_capacity(len as usize);
            let mut want: u64 = 0;
            for j in 0u64..len {
                let b: u8 = if j == 0 || j == 31 || j == 32 || j == 63 || j % 7 == 3 {
                    b'\n'
                } else {
                    b'a'
                };
                if b == b'\n' {
                    want += 1;
                }
                rt::push_byte(&mut buf, b);
            }
            assert_eq!(count_nl_fast(&buf), want);
        }
        {
            let _layer_22 = rt::sys::MemFs::provide();

            // Decimal sort & unique (whole-file path past SlurpPlan.Collect): -0/0, 1/1.0/1e0 stability, >7-digit ties, 1e309, >16382 exp fallback, multi-doc.
            rt::sys::write_text("s1.json", "[3,1,-2,0,-10]")?;
            assert!(
                cli_text("", &[Str::lit("-c"), Str::lit("sort"), Str::lit("s1.json")])?
                    == (0, Str::lit("[-10,-2,0,1,3]\n"), Str::new())
            );
            rt::sys::write_text(
                "s2.json",
                "[-0,0,1.0,1,1e0,1.0000002,1.0000001,-1.0000001,-1.0000002,1e309,1e20000,1e-20000]",
            )?;
            assert!(
                cli_text("", &[Str::lit("-c"), Str::lit("sort"), Str::lit("s2.json")])?
                    == (
                        0,
                        Str::lit(
                            "[-1.0000002,-1.0000001,-0,0,1E-20000,1.0,1,1,1.0000001,1.0000002,1E+309,1E+20000]\n"
                        ),
                        Str::new()
                    )
            );
            rt::sys::write_text("s3.json", "[0,-0,1.5,1.50,15e-1]")?;
            assert!(
                cli_text("", &[Str::lit("-c"), Str::lit("sort"), Str::lit("s3.json")])?
                    == (0, Str::lit("[0,-0,1.5,1.50,1.5]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[Str::lit("-c"), Str::lit("unique"), Str::lit("s3.json")]
                )? == (0, Str::lit("[0,1.5]\n"), Str::new())
            );
            // >32 elements sharing identical top40 prefix trigger the O(N log N) sort_by tie branch.
            let mut s4: Bytes = Bytes::new();
            rt::push_byte(&mut s4, b'[');
            for k in 0u64..40 {
                if k > 0 {
                    rt::push_byte(&mut s4, b',');
                }
                rt::push_bytes(&mut s4, "1.0000000".as_bytes());
                let d: u64 = 39 - k;
                if d < 10 {
                    rt::push_byte(&mut s4, b'0');
                }
                rt::bytes::bytes_::push_u64(&mut s4, d);
            }
            rt::push_byte(&mut s4, b']');
            rt::sys::write_text("s4.json", &bytes_to_str(&s4)?)?;
            let (rc_s4, out_s4, _) = cli_text(
                "",
                &[Str::lit("-c"), Str::lit("sort | .[0]"), Str::lit("s4.json")],
            )?;
            assert!(rc_s4 == 0 && out_s4 == "1.000000000\n");
            let (rc_s4b, out_s4b, _) =
                cli_text("", &[Str::lit("-c"), Str::lit("sort"), Str::lit("s4.json")])?;
            assert!(rc_s4b == 0 && out_s4b.len() > 400);
            rt::sys::write_text("s5.json", "[2,1] [4,3]")?;
            assert!(
                cli_text("", &[Str::lit("-c"), Str::lit("sort"), Str::lit("s5.json")])?
                    == (0, Str::lit("[1,2]\n[3,4]\n"), Str::new())
            );
            // sort_by / group_by (numeric, string, nested path, ties, empty, mixed/missing/dup/whitespace fallback).
            rt::sys::write_text(
                "bk1.json",
                "[{\"k\":2,\"i\":0},{\"k\":1.0,\"i\":1},{\"k\":1,\"i\":2},{\"k\":-3,\"i\":3}]",
            )?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("sort_by(.k)"),
                        Str::lit("bk1.json")
                    ]
                )? == (
                    0,
                    Str::lit(
                        "[{\"k\":-3,\"i\":3},{\"k\":1.0,\"i\":1},{\"k\":1,\"i\":2},{\"k\":2,\"i\":0}]\n"
                    ),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("group_by(.k)"),
                        Str::lit("bk1.json")
                    ]
                )? == (
                    0,
                    Str::lit(
                        "[[{\"k\":-3,\"i\":3}],[{\"k\":1.0,\"i\":1},{\"k\":1,\"i\":2}],[{\"k\":2,\"i\":0}]]\n"
                    ),
                    Str::new()
                )
            );
            rt::sys::write_text(
                "bk2.json",
                "[{\"u\":{\"c\":\"abcdefg2\"},\"i\":0},{\"u\":{\"c\":\"abcdefg1\"},\"i\":1},{\"u\":{\"c\":\"abcdefg1\"},\"i\":2}]",
            )?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("sort_by(.u.c)"),
                        Str::lit("bk2.json")
                    ]
                )? == (
                    0,
                    Str::lit(
                        "[{\"u\":{\"c\":\"abcdefg1\"},\"i\":1},{\"u\":{\"c\":\"abcdefg1\"},\"i\":2},{\"u\":{\"c\":\"abcdefg2\"},\"i\":0}]\n"
                    ),
                    Str::new()
                )
            );
            rt::sys::write_text("bk_mix.json", "[{\"k\":\"b\"},{\"k\":1},{},{\"k\":1}]")?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("sort_by(.k)"),
                        Str::lit("bk_mix.json")
                    ]
                )? == (
                    0,
                    Str::lit("[{},{\"k\":1},{\"k\":1},{\"k\":\"b\"}]\n"),
                    Str::new()
                )
            );
            rt::sys::write_text("bk_dup.json", "[{\"k\":2,\"k\":1},{\"k\":0}]")?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("sort_by(.k)"),
                        Str::lit("bk_dup.json")
                    ]
                )? == (0, Str::lit("[{\"k\":0},{\"k\":1}]\n"), Str::new())
            );
            rt::sys::write_text("bk_emp.json", "[]")?;
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("sort_by(.k)"),
                        Str::lit("bk_emp.json")
                    ]
                )? == (0, Str::lit("[]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("group_by(.k)"),
                        Str::lit("bk_emp.json")
                    ]
                )? == (0, Str::lit("[]\n"), Str::new())
            );
            // Compact sorted-keys identity (-cS .): nested, escaped values, dup/escaped-key fallback, 64 vs 65 keys, scalar.
            assert!(
                cli_text(
                    "{\"b\":{\"z\":1,\"a\":2},\"a\":[{\"y\":\"\\u0041\",\"x\":1e2}]}",
                    &[Str::lit("-cS"), Str::lit(".")]
                )? == (
                    0,
                    Str::lit("{\"a\":[{\"x\":1E+2,\"y\":\"A\"}],\"b\":{\"a\":2,\"z\":1}}\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    "{\"b\":1,\"a\":2,\"b\":3}",
                    &[Str::lit("-cS"), Str::lit(".")]
                )? == (0, Str::lit("{\"a\":2,\"b\":3}\n"), Str::new())
            );
            assert!(
                cli_text("{\"b\":1,\"\\u0061\":2}", &[Str::lit("-cS"), Str::lit(".")])?
                    == (0, Str::lit("{\"a\":2,\"b\":1}\n"), Str::new())
            );
            assert!(
                cli_text("\"hi\"", &[Str::lit("-rS"), Str::lit(".")])?
                    == (0, Str::lit("hi\n"), Str::new())
            );
            let mut w65: Bytes = Bytes::new();
            rt::push_byte(&mut w65, b'{');
            for k in 0u64..65 {
                if k > 0 {
                    rt::push_byte(&mut w65, b',');
                }
                rt::push_bytes(&mut w65, "\"k".as_bytes());
                let d: u64 = 64 - k;
                if d < 10 {
                    rt::push_byte(&mut w65, b'0');
                }
                rt::bytes::bytes_::push_u64(&mut w65, d);
                rt::push_bytes(&mut w65, "\":".as_bytes());
                rt::bytes::bytes_::push_u64(&mut w65, d);
            }
            rt::push_byte(&mut w65, b'}');
            assert_eq!(
                cli_text(&bytes_to_str(&w65)?, &[Str::lit("-cS"), Str::lit(".")])?.0,
                0
            );
            // Bare .[] streaming, | type, array construct, pair emit, and interpolation coexistence.
            rt::sys::write_text(
                "arr.json",
                "[{\"a\":2,\"b\":3,\"s\":\"hi\",\"o\":{\"x\":1}},{\"a\":0,\"b\":-1}]",
            )?;
            assert!(
                cli_text("", &[Str::lit("-c"), Str::lit(".[]"), Str::lit("arr.json")])?
                    == (
                        0,
                        Str::lit(
                            "{\"a\":2,\"b\":3,\"s\":\"hi\",\"o\":{\"x\":1}}\n{\"a\":0,\"b\":-1}\n"
                        ),
                        Str::new()
                    )
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-r"),
                        Str::lit(".[] | .s | type"),
                        Str::lit("arr.json")
                    ]
                )? == (0, Str::lit("string\nnull\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("map([.a, .b, .s, .missing, 9, null, true])"),
                        Str::lit("arr.json")
                    ]
                )? == (
                    0,
                    Str::lit("[[2,3,\"hi\",null,9,null,true],[0,-1,null,null,9,null,true]]\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("map(.a * .b)"),
                        Str::lit("arr.json")
                    ]
                )? == (0, Str::lit("[6,-0]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-c"),
                        Str::lit("map(.a + .b)"),
                        Str::lit("arr.json")
                    ]
                )? == (0, Str::lit("[5,-1]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-r"),
                        Str::lit(".[] | \"\\(.a):\\(.b)\""),
                        Str::lit("arr.json")
                    ]
                )? == (0, Str::lit("2:3\n0:-1\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":\"x\",\"b\":\"y\"}",
                    &[Str::lit("-c"), Str::lit(".a + .b")]
                )? == (0, Str::lit("\"xy\"\n"), Str::new())
            );
            let (rc_te, _, _) = cli_text("[1]", &[Str::lit("-r"), Str::lit(".[] | .a | type")])?;
            assert_eq!(rc_te, 5);
            // .. | numbers / booleans / nulls / scalars with -e truthiness and dup-key fallback.
            let rec = "{\"a\":1,\"b\":[1e2,true,false,null,\"s\"]}";
            assert!(
                cli_text(rec, &[Str::lit("-c"), Str::lit(".. | numbers")])?
                    == (0, Str::lit("1\n1E+2\n"), Str::new())
            );
            assert!(
                cli_text(rec, &[Str::lit("-ce"), Str::lit(".. | booleans")])?
                    == (1, Str::lit("true\nfalse\n"), Str::new())
            );
            assert!(
                cli_text(rec, &[Str::lit("-ce"), Str::lit(".. | nulls")])?
                    == (1, Str::lit("null\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":1,\"a\":2}",
                    &[Str::lit("-c"), Str::lit(".. | numbers")]
                )? == (0, Str::lit("2\n"), Str::new())
            );
            assert!(
                cli_text("42", &[Str::lit("-ce"), Str::lit(".. | numbers")])?
                    == (0, Str::lit("42\n"), Str::new())
            );
            assert!(
                cli_text("42", &[Str::lit("-ce"), Str::lit(".. | booleans")])?
                    == (4, Str::new(), Str::new())
            );
            // setpath fast path & fallbacks.
            assert!(
                cli_text(
                    "{\"a\":{\"b\":0,\"c\":2}}",
                    &[Str::lit("-c"), Str::lit("setpath([\"a\",\"b\"]; 7)")]
                )? == (0, Str::lit("{\"a\":{\"b\":7,\"c\":2}}\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{}",
                    &[Str::lit("-c"), Str::lit("setpath([\"a\",\"b\"]; \"ok\")")]
                )? == (0, Str::lit("{\"a\":{\"b\":\"ok\"}}\n"), Str::new())
            );
            assert!(
                cli_text("null", &[Str::lit("-c"), Str::lit("setpath([\"a\"]; 1)")])?
                    == (0, Str::lit("{\"a\":1}\n"), Str::new())
            );
            assert!(
                cli_text("{}", &[Str::lit("-c"), Str::lit("setpath([]; 1)")])?
                    == (0, Str::lit("1\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":null}",
                    &[Str::lit("-c"), Str::lit("setpath([\"a\",\"b\"]; 1)")]
                )? == (0, Str::lit("{\"a\":{\"b\":1}}\n"), Str::new())
            );
            // Integer fast arithmetic & range boundaries + escaped string canonicalization.
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit(
                            "[0 * -1, -1 * 0, -0 + 0, 9007199254740992 + 1, (range(3) | {i: ., s: (. * 2)})]"
                        )
                    ]
                )? == (
                    0,
                    Str::lit(
                        "[-0,-0,0,9007199254740992,{\"i\":0,\"s\":0},{\"i\":1,\"s\":2},{\"i\":2,\"s\":4}]\n"
                    ),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    "{\"t\":\"\\u0041\\/\\n\\u00e9\\uD83D\\uDE00\\u001f\"}",
                    &[Str::lit("-c"), Str::lit(".t")]
                )? == (0, Str::lit("\"A/\\né😀\\u001f\"\n"), Str::new())
            );
            // R2: MapCount rejects fallible Pair emits (with/without -s), compact map(.a * .b) stays direct,
            // fast_slurp_at count_only rejects Pair plans, terminal .Collect restricts owned dispatch to .Single,
            // and --unbuffered excludes DocFast.RecurseKind.
            assert_eq!(
                cli_text(
                    "[{\"a\":1,\"b\":\"x\"}]",
                    &[Str::lit("map(.a + .b) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(
                    "{\"a\":1,\"b\":\"x\"}",
                    &[Str::lit("-s"), Str::lit("map(.a + .b) | length")]
                )?
                .0,
                5
            );
            assert!(
                cli_text(
                    "[{\"a\":1,\"b\":\"x\"}]",
                    &[Str::lit("map(.a * .b) | length")]
                )? == (0, Str::lit("1\n"), Str::new())
            );
            assert_eq!(
                cli_text(
                    "[{\"a\":\"x\",\"b\":\"y\"}]",
                    &[Str::lit("map(.a * .b) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(
                    "[{\"a\":true,\"b\":2}]",
                    &[Str::lit("map(.a * .b) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text("{\"a\":true,\"b\":2}", &[Str::lit("map(.a * .b) | length")])?.0,
                5
            );
            assert_eq!(
                cli_text(
                    "{\"a\":true,\"b\":2}",
                    &[Str::lit("-s"), Str::lit("map(.a * .b) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(
                    "{\"a\":true,\"b\":2}",
                    &[Str::lit("-s"), Str::lit("map(.a + .b) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(
                    "[{\"a\":1,\"b\":\"x\"}]",
                    &[Str::lit("[.[] | .a - .b] | length")]
                )?
                .0,
                5
            );
            let cfmt = Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            };
            let p_arith = make_ctx(
                parse_query(Str::lit("map(.a * .b)"), Vec::new())?,
                RunOptions {
                    fmt: cfmt,
                    style: EmitStyle::Json,
                    slurp: false,
                    unbuffered: false,
                    depth_cap: MAX_DOCUMENT_DEPTH,
                },
            );
            assert!(matches!(p_arith.direct, DirectPlan::Array(..)));
            let p_cnt = make_ctx(
                parse_query(Str::lit("map(.a + .b) | length"), Vec::new())?,
                RunOptions {
                    fmt: cfmt,
                    style: EmitStyle::Json,
                    slurp: true,
                    unbuffered: false,
                    depth_cap: MAX_DOCUMENT_DEPTH,
                },
            );
            assert!(matches!(p_cnt.row_fast, None));
            let pair_ast = parse_query(Str::lit(".a + .b"), Vec::new())?;
            let Some(pair_fp) = fast_plan_of(&pair_ast, pair_ast.root, cfmt, EmitStyle::Json)
            else {
                return Err(runtime("missing pair plan").into());
            };
            let mut sl: Vec<Span> = make_slots(pair_fp.slot_count);
            let mut dp: DupScratch = make_dup_scratch();
            let mut cnt: u64 = 0;
            let mut held: Vec<Value> = Vec::new();
            let mut shallow: bool = true;
            assert!(
                matches!(
                    fast_slurp_at(
                        b"{\"a\":1,\"b\":\"x\"}",
                        0,
                        &pair_fp,
                        &mut sl,
                        &mut dp,
                        true,
                        &mut cnt,
                        &mut held,
                        &mut shallow
                    ),
                    None
                ) && cnt == 0
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit("[99, (try (range(1) | recurse(error(\"boom\"))) catch .)]")
                    ]
                )? == (0, Str::lit("[99,0,\"boom\"]\n"), Str::new())
            );
            assert!(
                cli_text(
                    rec,
                    &[
                        Str::lit("-c"),
                        Str::lit("--unbuffered"),
                        Str::lit(".. | numbers")
                    ]
                )? == (0, Str::lit("1\n1E+2\n"), Str::new())
            );
            assert!(matches!(
                direct_plan(
                    &parse_query(Str::lit(".. | numbers"), Vec::new())?,
                    RunOptions {
                        fmt: cfmt,
                        style: EmitStyle::Json,
                        slurp: false,
                        unbuffered: false,
                        depth_cap: MAX_DOCUMENT_DEPTH
                    }
                ),
                DirectPlan::Document(..)
            ));
            assert!(matches!(
                direct_plan(
                    &parse_query(Str::lit(".. | numbers"), Vec::new())?,
                    RunOptions {
                        fmt: cfmt,
                        style: EmitStyle::Json,
                        slurp: false,
                        unbuffered: true,
                        depth_cap: MAX_DOCUMENT_DEPTH
                    }
                ),
                DirectPlan::General
            ));
            // EditPath (Set/Del/Arith, single & per-elem), reduce sum, MapNum, FieldOp, pretty -S,
            // to_entries | from_entries object identity, and fast integer range (including -0 & UTF-8 guards).
            assert!(
                cli_text(
                    "{\"a\":1,\"tmp\":2,\"b\":3}",
                    &[Str::lit("-c"), Str::lit("del(.tmp)")]
                )? == (0, Str::lit("{\"a\":1,\"b\":3}\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"tmp\":1,\"a\":\"\\u0041\"}",
                    &[Str::lit("-c"), Str::lit("del(.tmp)")]
                )? == (0, Str::lit("{\"a\":\"A\"}\n"), Str::new())
            );
            assert!(
                cli_text("{\"tmp\":1}", &[Str::lit("-c"), Str::lit("del(.tmp)")])?
                    == (0, Str::lit("{}\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":{\"b\":1,\"c\":2}}",
                    &[Str::lit("-c"), Str::lit("del(.a.b)")]
                )? == (0, Str::lit("{\"a\":{\"c\":2}}\n"), Str::new())
            );
            assert!(
                cli_text("{\"a\":null}", &[Str::lit("-c"), Str::lit("del(.a.b)")])?
                    == (0, Str::lit("{\"a\":null}\n"), Str::new())
            );
            assert!(
                cli_text("{}", &[Str::lit("-c"), Str::lit("del(.a.b)")])?
                    == (0, Str::lit("{}\n"), Str::new())
            );
            assert_eq!(
                cli_text("{\"a\":1}", &[Str::lit("-c"), Str::lit("del(.a.b)")])?.0,
                5
            );
            assert!(
                cli_text(
                    "[{\"tmp\":1},{\"a\":2,\"tmp\":3},{}]",
                    &[Str::lit("-c"), Str::lit("map(del(.tmp))")]
                )? == (0, Str::lit("[{},{\"a\":2},{}]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":{\"b\":1}}]",
                    &[Str::lit("-c"), Str::lit("del(.[].a.b)")]
                )? == (0, Str::lit("[{\"a\":{}}]\n"), Str::new())
            );
            assert!(
                cli_text("{}", &[Str::lit("-c"), Str::lit(".x += 1")])?
                    == (0, Str::lit("{\"x\":1}\n"), Str::new())
            );
            assert!(
                cli_text("{}", &[Str::lit("-c"), Str::lit(".x += 1.0")])?
                    == (0, Str::lit("{\"x\":1.0}\n"), Str::new())
            );
            assert!(
                cli_text("{\"x\":null}", &[Str::lit("-c"), Str::lit(".x += 1")])?
                    == (0, Str::lit("{\"x\":1}\n"), Str::new())
            );
            assert!(
                cli_text("{\"x\":-0}", &[Str::lit("-c"), Str::lit(".x += 1")])?
                    == (0, Str::lit("{\"x\":1}\n"), Str::new())
            );
            assert!(
                cli_text("{\"x\":-3}", &[Str::lit("-c"), Str::lit(".x *= 0")])?
                    == (0, Str::lit("{\"x\":-0}\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"x\":9007199254740992}",
                    &[Str::lit("-c"), Str::lit(".x += 1")]
                )? == (0, Str::lit("{\"x\":9007199254740992}\n"), Str::new())
            );
            assert_eq!(cli_text("{}", &[Str::lit("-c"), Str::lit(".x -= 1")])?.0, 5);
            assert_eq!(
                cli_text("{\"x\":\"s\"}", &[Str::lit("-c"), Str::lit(".x += 1")])?.0,
                5
            );
            assert!(
                cli_text(
                    "[{\"s\":1},{\"s\":2.5}]",
                    &[Str::lit("-c"), Str::lit(".[].s += 1")]
                )? == (0, Str::lit("[{\"s\":2},{\"s\":3.5}]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"s\":4}]",
                    &[Str::lit("-c"), Str::lit("map(.s |= . * 2)")]
                )? == (0, Str::lit("[{\"s\":8}]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("0\n"), Str::new())
            );
            assert_eq!(
                cli_text(
                    "[]",
                    &[
                        Str::lit("-ce"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )?
                .0,
                0
            );
            assert!(
                cli_text(
                    "[]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0.0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("0.0\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[1.0]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("1\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[-0,-0]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("0\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[null,1,2.5]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("3.5\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":1,\"b\":2}",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x)")
                    ]
                )? == (0, Str::lit("3\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"v\":2},{},{\"v\":3}]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + \u{24}x.v)")
                    ]
                )? == (0, Str::lit("5\n"), Str::new())
            );
            assert!(
                cli_text("[1,-0,1.5]", &[Str::lit("-c"), Str::lit("map(. + 1)")])?
                    == (0, Str::lit("[2,1,2.5]\n"), Str::new())
            );
            assert!(
                cli_text("[0,-0,-3]", &[Str::lit("-c"), Str::lit("map(. * -2)")])?
                    == (0, Str::lit("[-0,0,6]\n"), Str::new())
            );
            assert!(
                cli_text("[-3,0,2]", &[Str::lit("-c"), Str::lit("map(. * 0)")])?
                    == (0, Str::lit("[-0,0,0]\n"), Str::new())
            );
            assert!(
                cli_text("[1,2,3]", &[Str::lit("-c"), Str::lit(".[] |= . + 1")])?
                    == (0, Str::lit("[2,3,4]\n"), Str::new())
            );
            assert!(
                cli_text("[1,2]", &[Str::lit("-c"), Str::lit(".[] += 10")])?
                    == (0, Str::lit("[11,12]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"a\":1,\"b\":2}",
                    &[Str::lit("-c"), Str::lit(".[] |= . + 1")]
                )? == (0, Str::lit("{\"a\":2,\"b\":3}\n"), Str::new())
            );
            assert!(
                cli_text("[]", &[Str::lit("-ce"), Str::lit(".[] | . + 1")])?
                    == (4, Str::new(), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":\"AbC\",\"b\":1},{\"a\":\"caf\\u00e9\"},{\"a\":\"CAFé\"}]",
                    &[Str::lit("-r"), Str::lit(".[].a | ascii_downcase")]
                )? == (0, Str::lit("abc\ncafé\ncafé\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":\"abC\"}]",
                    &[Str::lit("-c"), Str::lit(".[].a | ascii_upcase")]
                )? == (0, Str::lit("\"ABC\"\n"), Str::new())
            );
            assert_eq!(
                cli_text(
                    "[{\"a\":1}]",
                    &[Str::lit("map(.a | ascii_downcase) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(
                    "{\"a\":1}",
                    &[
                        Str::lit("-s"),
                        Str::lit("map(.a | ascii_downcase) | length")
                    ]
                )?
                .0,
                5
            );
            assert!(
                cli_text(
                    "[{\"a\":\"café\"}]",
                    &[Str::lit("-c"), Str::lit(".[].a | length")]
                )? == (0, Str::lit("4\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":\"hi\\n\\\"x\\\\\"},{\"a\":\"\\u0041\"},{\"a\":null},{}]",
                    &[Str::lit("-c"), Str::lit(".[].a | tojson")]
                )? == (
                    0,
                    Str::lit(
                        "\"\\\"hi\\\\n\\\\\\\"x\\\\\\\\\\\"\"\n\"\\\"A\\\"\"\n\"null\"\n\"null\"\n"
                    ),
                    Str::new()
                )
            );
            assert!(
                cli_text("[{}]", &[Str::lit("-re"), Str::lit(".[].a | tojson")])?
                    == (0, Str::lit("null\n"), Str::new())
            );
            assert!(
                cli_text(
                    "{\"b\":[1,2],\"a\":{\"d\":{},\"c\":[]}}",
                    &[Str::lit("-S"), Str::lit(".")]
                )? == (
                    0,
                    Str::lit(
                        "{\n  \"a\": {\n    \"c\": [],\n    \"d\": {}\n  },\n  \"b\": [\n    1,\n    2\n  ]\n}\n"
                    ),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    "{\"b\":1,\"a\":2,\"\":null,\"f\":false}",
                    &[Str::lit("-c"), Str::lit("to_entries | from_entries")]
                )? == (
                    0,
                    Str::lit("{\"b\":1,\"a\":2,\"\":null,\"f\":false}\n"),
                    Str::new()
                )
            );
            assert_eq!(
                cli_text(
                    "[1,2]",
                    &[Str::lit("-c"), Str::lit("to_entries | from_entries")]
                )?
                .0,
                5
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit("range(-5; 5) | select(. % 3 == -2)")
                    ]
                )? == (0, Str::lit("-5\n-2\n"), Str::new())
            );
            assert!(
                cli_text("", &[Str::lit("-nc"), Str::lit("range(5; 0; -2)")])?
                    == (0, Str::lit("5\n3\n1\n"), Str::new())
            );
            assert!(
                cli_text("", &[Str::lit("-nc"), Str::lit("range(-3; 1) | . * 0")])?
                    == (0, Str::lit("-0\n-0\n-0\n0\n"), Str::new())
            );
            assert!(
                cli_text("", &[Str::lit("-nc"), Str::lit("range(0.0; 2)")])?
                    == (0, Str::lit("0.0\n1\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit("range(6) | select(. % 2 == 0) | . * 3")
                    ]
                )? == (0, Str::lit("0\n6\n12\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit("limit(2; range(100) | select(. % 3 != 0))")
                    ]
                )? == (0, Str::lit("1\n2\n"), Str::new())
            );
            assert_eq!(
                cli_text(
                    "",
                    &[Str::lit("-nc"), Str::lit("range(3) | select(. % 0 == 0)")]
                )?
                .0,
                5
            );
            assert!(matches!(
                direct_plan(
                    &parse_query(Str::lit(".[] | . + 1"), Vec::new())?,
                    RunOptions {
                        fmt: cfmt,
                        style: EmitStyle::Json,
                        slurp: false,
                        unbuffered: true,
                        depth_cap: MAX_DOCUMENT_DEPTH
                    }
                ),
                DirectPlan::General
            ));
            assert!(
                cli_text(
                    "[{\"a\":1,\"b\":10},{\"a\":0,\"b\":20}]",
                    &[
                        Str::lit("-ce"),
                        Str::lit("reduce .[] as \u{24}x (0; . + (\u{24}x | select(.a > 0) | .b))")
                    ]
                )? == (1, Str::lit("null\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":1,\"b\":10},{\"a\":0,\"b\":20},{\"a\":1,\"b\":5}]",
                    &[
                        Str::lit("-c"),
                        Str::lit("reduce .[] as \u{24}x (0; . + (\u{24}x | select(.a > 0) | .b))")
                    ]
                )? == (0, Str::lit("5\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[{\"a\":0,\"b\":20}]",
                    &[
                        Str::lit("-ce"),
                        Str::lit("reduce .[] as \u{24}x (0; . + (\u{24}x | select(.a > 0) | .b))")
                    ]
                )? == (1, Str::lit("null\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[0,1,2,-1]",
                    &[
                        Str::lit("-c"),
                        Str::lit("--argjson"),
                        Str::lit("r"),
                        Str::lit("-0"),
                        Str::lit("map(. * \u{24}r)")
                    ]
                )? == (0, Str::lit("[-0,-0,-0,0]\n"), Str::new())
            );
            assert!(
                cli_text(
                    "[0,1]",
                    &[
                        Str::lit("-c"),
                        Str::lit("--argjson"),
                        Str::lit("r"),
                        Str::lit("-0"),
                        Str::lit(".[] | . * \u{24}r")
                    ]
                )? == (0, Str::lit("-0\n-0\n"), Str::new())
            );
            assert!(
                cli_text(
                    "",
                    &[
                        Str::lit("-nc"),
                        Str::lit("--argjson"),
                        Str::lit("r"),
                        Str::lit("-0"),
                        Str::lit("range(3) | . * \u{24}r")
                    ]
                )? == (0, Str::lit("-0\n-0\n-0\n"), Str::new())
            );
            Ok(())
        }
    });
}

#[test]
fn direct_object_and_array_projections_stream_arithmetic_comparisons_and_fallback_chains() {
    rt::testing::check(|| {
        let q = r#"{id: .id, mod3: (.id % 3), big: (.id > 10), kind: (.values // .meta // .data // "none" | type)}"#;
        let cfmt = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let opts = RunOptions {
            fmt: cfmt,
            style: EmitStyle::Json,
            slurp: false,
            unbuffered: false,
            depth_cap: MAX_DOCUMENT_DEPTH,
        };
        assert!(matches!(
            direct_plan(&parse_query(rt::owned(&q), Vec::new())?, opts),
            DirectPlan::Fields(_)
        ));
        // Statically un-emittable modulo literals stay on the general plan instead of falling back per row.
        for &bad_mod in ["{r: (.a % 2.0)}", "{r: (2.5 % .a)}", "{r: (.a % 0)}"].iter() {
            assert!(matches!(
                direct_plan(&parse_query(rt::owned(&bad_mod), Vec::new())?, opts),
                DirectPlan::General
            ));
        }
        assert!(matches!(
            direct_plan(&parse_query(Str::lit("{r: (0 % .a)}"), Vec::new())?, opts),
            DirectPlan::Fields(_)
        ));
        assert!(matches!(
            direct_plan(&parse_query(Str::lit("{r: (1 % .a)}"), Vec::new())?, opts),
            DirectPlan::Fields(_)
        ));
        {
            let _layer_24 = rt::sys::MemFs::provide();

            let rows = r#"{"id":1,"meta":{"s":1},"data":"v"}
{"id":2,"values":[1,2]}
{"id":-7,"data":"abc"}
{"id":11,"values":false,"meta":null}
{"id":12,"values":[1],"values":null,"data":0}
{"id":13,"values":true}
"#;
            let want = r#"{"id":1,"mod3":1,"big":false,"kind":"object"}
{"id":2,"mod3":2,"big":false,"kind":"array"}
{"id":-7,"mod3":-1,"big":false,"kind":"string"}
{"id":11,"mod3":2,"big":true,"kind":"string"}
{"id":12,"mod3":0,"big":true,"kind":"number"}
{"id":13,"mod3":1,"big":true,"kind":"boolean"}
"#;
            assert!(
                cli_text(rows, &[Str::lit("-c"), rt::owned(&q)])?
                    == (0, rt::owned(&want), Str::new())
            );
            // Flipped operands, negative divisor, float/null/zero-divisor fallbacks, and sorted keys.
            assert!(
                cli_text(
                    r#"{"a":7}"#,
                    &[
                        Str::lit("-c"),
                        Str::lit("{r: (.a % -3), f: (10 % .a), lt: (5 < .a), s: (10 - .a)}")
                    ]
                )? == (
                    0,
                    Str::lit("{\"r\":1,\"f\":3,\"lt\":true,\"s\":3}\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text(r#"{"a":5.9}"#, &[Str::lit("-c"), Str::lit("{r: (.a % 2)}")])?
                    == (0, Str::lit("{\"r\":1}\n"), Str::new())
            );
            assert!(
                cli_text(r#"{"a":-0}"#, &[Str::lit("-c"), Str::lit("{r: (.a % 3)}")])?
                    == (0, Str::lit("{\"r\":0}\n"), Str::new())
            );
            assert_eq!(
                cli_text(r#"{"a":1}"#, &[Str::lit("-c"), Str::lit("{r: (.a % 0)}")])?.0,
                5
            );
            assert_eq!(
                cli_text(r"{}", &[Str::lit("-c"), Str::lit("{r: (.a % 3)}")])?.0,
                5
            );
            assert_eq!(
                cli_text(r#"{"a":"x"}"#, &[Str::lit("-c"), Str::lit("{r: (.a + 1)}")])?.0,
                5
            );
            assert!(
                cli_text(
                    r"{}",
                    &[
                        Str::lit("-c"),
                        Str::lit("{r: (.a + 2), c: (.a < 0), t: (.a | type)}")
                    ]
                )? == (
                    0,
                    Str::lit("{\"r\":2,\"c\":true,\"t\":\"null\"}\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    r#"{"a":5}"#,
                    &[Str::lit("-cS"), Str::lit("{z: (.a % 2), a: (.a == 5)}")]
                )? == (0, Str::lit("{\"a\":true,\"z\":1}\n"), Str::new())
            );
            // Fallback value semantics: trailing false/null preserved, short-circuit, container fallback, and arrays.
            assert!(
                cli_text(
                    r#"{"a":null,"b":false}"#,
                    &[
                        Str::lit("-c"),
                        Str::lit("{v: (.a // .b), t: (.a // .b | type)}")
                    ]
                )? == (0, Str::lit("{\"v\":false,\"t\":\"boolean\"}\n"), Str::new())
            );
            assert!(
                cli_text(
                    r#"{"a":false}"#,
                    &[
                        Str::lit("-c"),
                        Str::lit(
                            "{v: (.a // null), t: (.a // null | type), k: (.a // false // 9)}"
                        )
                    ]
                )? == (
                    0,
                    Str::lit("{\"v\":null,\"t\":\"null\",\"k\":9}\n"),
                    Str::new()
                )
            );
            assert!(
                cli_text(
                    r#"{"a":1,"b":5}"#,
                    &[Str::lit("-c"), Str::lit("{v: (.a // .b.c)}")]
                )? == (0, Str::lit("{\"v\":1}\n"), Str::new())
            );
            assert!(
                cli_text(
                    r#"{"a":[1,2]}"#,
                    &[Str::lit("-c"), Str::lit("{v: (.a // 0)}")]
                )? == (0, Str::lit("{\"v\":[1,2]}\n"), Str::new())
            );
            assert!(
                cli_text(
                    r#"{"a":null}"#,
                    &[Str::lit("-c"), Str::lit("{v: (.a // true // (1 / 0))}")]
                )? == (0, Str::lit("{\"v\":true}\n"), Str::new())
            );
            assert!(
                cli_text(
                    r#"{"a":4,"b":"hi"}"#,
                    &[Str::lit("-c"), Str::lit("[.a % 3, .a >= 4, (.b | type)]")]
                )? == (0, Str::lit("[1,true,\"string\"]\n"), Str::new())
            );
            // Count-only array and slurp plans must not skip fallible arithmetic inside constructors.
            assert!(
                cli_text(r#"{"a":3}"#, &[Str::lit("-c"), Str::lit("{r: (0 % .a)}")])?
                    == (0, Str::lit("{\"r\":0}\n"), Str::new())
            );
            assert_eq!(
                cli_text(r#"[{"a":1}]"#, &[Str::lit("map({r: (.a % 0)}) | length")])?.0,
                5
            );
            assert_eq!(
                cli_text(
                    r#"{"a":1}"#,
                    &[Str::lit("-s"), Str::lit("map({r: (.a % 0)}) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(r#"[{"a":0}]"#, &[Str::lit("map({r: (1 % .a)}) | length")])?.0,
                5
            );
            assert_eq!(
                cli_text(
                    r#"{"a":0}"#,
                    &[Str::lit("-s"), Str::lit("map({r: (1 % .a)}) | length")]
                )?
                .0,
                5
            );
            assert_eq!(
                cli_text(r"[{}]", &[Str::lit("map({r: (.a - 1)}) | length")])?.0,
                5
            );
            assert!(
                cli_text(
                    r#"[{"a":1},{"a":2}]"#,
                    &[Str::lit("map({c: (.a > 1), t: (.a | type)}) | length")]
                )? == (0, Str::lit("2\n"), Str::new())
            );
            Ok(())
        }
    });
}

#[test]
fn fast_recurse_kind_at_stays_on_the_fast_path_past_max_loop_steps_values() {
    rt::testing::check(|| {
        let mut doc = Bytes::with_capacity((MAX_LOOP_STEPS * 2 + 1) as usize);
        rt::push_byte(&mut doc, b'[');
        for k in 0u64..MAX_LOOP_STEPS {
            if k > 0 {
                rt::push_byte(&mut doc, b',');
            }
            rt::push_byte(&mut doc, b'0');
        }
        rt::push_byte(&mut doc, b']');
        let data = &doc[..];
        let mut dup: DupScratch = make_dup_scratch();
        let mut out = Bytes::with_capacity((MAX_LOOP_STEPS * 2) as usize);
        let res = fast_recurse_kind_at(&mut out, &mut dup, data, 0, true, EmitStyle::Json, 4);
        assert!(
            matches!(res, StepOutcome::Emitted { end, truthy: true } if end == data.len() as u64)
        );
        assert_eq!(out.len() as u64, MAX_LOOP_STEPS * 2);
        let mut skip_out = Bytes::new();
        let skip_res =
            fast_recurse_kind_at(&mut skip_out, &mut dup, data, 0, true, EmitStyle::Json, 1);
        assert!(matches!(skip_res, StepOutcome::Skipped(end) if end == data.len() as u64));
        assert_eq!(skip_out.len() as u64, 0);
        Ok(())
    });
}
