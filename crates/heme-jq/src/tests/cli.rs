//! `apps/bjq/cli_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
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

// bjq's command-line contract: how arguments decode, which bytes each output mode writes, and
// what exit status a stream of documents produces. jq 1.7/1.8's own answers are the oracle.
// --- Argument parsing ---
#[test]
fn the_argument_parser_wires_every_flag_and_rejects_unknown_options() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::MemFs::provide();

            let mut a: Vec<Str> = Vec::new();
            a.push_grown(Str::lit("--compact-output"));
            a.push_grown(Str::lit("--raw-output"));
            a.push_grown(Str::lit("--sort-keys"));
            a.push_grown(Str::lit("--slurp"));
            a.push_grown(Str::lit("--null-input"));
            a.push_grown(Str::lit("--exit-status"));
            a.push_grown(Str::lit("--arg"));
            a.push_grown(Str::lit("who"));
            a.push_grown(Str::lit("ada"));
            a.push_grown(Str::lit("--argjson"));
            a.push_grown(Str::lit("n"));
            a.push_grown(Str::lit("42"));
            a.push_grown(Str::lit(".a"));
            a.push_grown(Str::lit("in.json"));
            let cli: Cli = parse_args_from(&a)?;
            assert!(
                cli.compact
                    && cli.raw
                    && !cli.join
                    && cli.sorted
                    && cli.slurp
                    && cli.null_input
                    && cli.exit_status
            );
            assert!(cli.have_filter && cli.filter == ".a");
            assert_eq!(cli.vars.len() as u64, 2);
            assert!(
                cli.files.len() == 1
                    && matches!(&cli.files[0], Input::File(path) if path.display_safe() == "in.json")
            );
            let mut j: Vec<Str> = Vec::new();
            j.push_grown(Str::lit("--join-output"));
            j.push_grown(Str::lit("--from-file"));
            j.push_grown(Str::lit("q.jq"));
            let clij: Cli = parse_args_from(&j)?;
            assert!(
                clij.join
                    && clij.raw
                    && clij.have_filter_file
                    && clij.filter_path.display_safe() == "q.jq"
            );
            let mut v: Vec<Str> = Vec::new();
            v.push_grown(Str::lit("-V"));
            assert!(matches!(parse_args_from(&v)?.show, Show::Version));
            // Empty -f argument still marks have_filter_file so it fails Io instead of silently running `.`
            let mut ef: Vec<Str> = Vec::new();
            ef.push_grown(Str::lit("-f"));
            ef.push_grown(Str::new());
            assert!(parse_args_from(&ef)?.have_filter_file);
            // Unknown --options fail usage (exit 2), while -- lets literal filters pass through
            let mut bad: Vec<Str> = Vec::new();
            bad.push_grown(Str::lit("--bogus"));
            let bad_rc: u8 = match 'try_1: {
                let _ = match parse_args_from(&bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => (Fault {
                    kind,
                    msg: Str::new(),
                    path: Str::new(),
                })
                .code(),
            };
            assert_eq!(bad_rc, 2);
            let mut bad_c: Vec<Str> = Vec::new();
            bad_c.push_grown(Str::lit("--compact"));
            let bad_c_rc: u8 = match 'try_2: {
                let _ = match parse_args_from(&bad_c) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Fault { kind, .. }) => (Fault {
                    kind,
                    msg: Str::new(),
                    path: Str::new(),
                })
                .code(),
            };
            assert_eq!(bad_c_rc, 2);
            let mut lit: Vec<Str> = Vec::new();
            lit.push_grown(Str::lit("--"));
            lit.push_grown(Str::lit("--1"));
            let clil: Cli = parse_args_from(&lit)?;
            assert!(clil.have_filter && clil.filter == "--1");
            let mut neg: Vec<Str> = Vec::new();
            neg.push_grown(Str::lit("-.a"));
            assert_eq!(&*parse_args_from(&neg)?.filter, "-.a");
            // Bundled short flags, help/version, inline/repeated -f, -f before flag-like name,
            // negative filter before flags, flag-like --arg values, and dangling -f.
            let help_a: Vec<Str> = vec![Str::lit("-h")];
            let help_b: Vec<Str> = vec![Str::lit("-ch")];
            assert!(matches!(parse_args_from(&help_a)?.show, Show::Help));
            assert!(matches!(parse_args_from(&help_b)?.show, Show::Help));
            let neg_c: Vec<Str> = vec![Str::lit("-.a"), Str::lit("-c"), Str::lit("in.json")];
            let cn: Cli = parse_args_from(&neg_c)?;
            assert!(
                cn.compact
                    && cn.filter == "-.a"
                    && cn.files.len() == 1
                    && matches!(&cn.files[0], Input::File(path) if path.display_safe() == "in.json")
            );
            let f_lit: Vec<Str> = vec![Str::lit("-cf"), Str::lit("--arg"), Str::lit("in.json")];
            let cfl: Cli = parse_args_from(&f_lit)?;
            assert!(
                cfl.compact
                    && cfl.have_filter_file
                    && cfl.filter_path.display_safe() == "--arg"
                    && cfl.files.len() == 1
            );
            let f_rep: Vec<Str> = vec![Str::lit("-fa.jq"), Str::lit("--from-file=b.jq")];
            assert_eq!(
                &*parse_args_from(&f_rep)?.filter_path.display_safe(),
                "b.jq"
            );
            let arg_h: Vec<Str> = vec![
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("-h"),
                Str::lit("--argjson"),
                Str::lit("n"),
                Str::lit("-42"),
                Str::lit("."),
            ];
            let cah: Cli = parse_args_from(&arg_h)?;
            assert!(matches!(cah.show, Show::Run) && cah.vars.len() == 2 && cah.filter == ".");
            let dangle: Vec<Str> = vec![Str::lit("."), Str::lit("-f")];
            let d_rc: u8 = match 'try_3: {
                let _ = match parse_args_from(&dangle) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(f) => f.code(),
            };
            assert_eq!(d_rc, 2);
            let bad_eq: Vec<Str> = vec![Str::lit("--compact-output=true")];
            let eq_rc: u8 = match 'try_4: {
                let _ = match parse_args_from(&bad_eq) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(f) => f.code(),
            };
            assert_eq!(eq_rc, 2);
            Ok(())
        }
    });
}

#[test]
fn a_repeated_arg_keeps_the_first_value_in_args_named_and_the_variable() {
    rt::testing::check(|| {
        let _layer_6 = rt::sys::MemFs::provide();

        let (code, out, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("[\u{24}x, \u{24}ARGS.named]"),
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("1"),
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("2"),
            ],
        )?;
        assert!(code == 0 && out == "[\"1\",{\"x\":\"1\"}]\n");
        Ok(())
    });
}

// --- Layout flags ---
#[test]
fn layout_flags_and_argument_parsing_errors_match_jq() {
    rt::testing::check(|| {
        // --indent reads like jq's: `-1` is a tab, `0` and `-0` are zero spaces, `+2` and `07` are
        // widths, and anything else -- a bare sign, a word, a width past 7, or a digit run long
        // enough to overflow -- is the same refusal (exit 2), never a tab and never a trap.
        assert!(matches!(parse_indent("4")?, Layout::Spaces(4)));
        assert!(matches!(parse_indent("+2")?, Layout::Spaces(2)));
        assert!(matches!(parse_indent("07")?, Layout::Spaces(7)));
        assert!(matches!(parse_indent("-1")?, Layout::Tabs));
        assert!(matches!(parse_indent("0")?, Layout::Spaces(0)));
        assert!(matches!(parse_indent("-0")?, Layout::Spaces(0)));
        for &bad in ["", "abc", "-", "+", "8", "-2", "999999999999999999999999"].iter() {
            match 'try_8: {
                let _ = match parse_indent(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                assert!(false);
                Ok(())
            } {
                Ok(()) => {}
                Err(Fault { kind, msg, .. }) => {
                    assert!(matches!(kind, FaultKind::Usage));
                    assert_eq!(&*msg, "--indent takes a number between -1 and 7");
                }
            };
        }
        // The flags reach the run's layout, in argv order: the last one given wins.
        {
            let _layer_12 = rt::sys::MemFs::provide();

            let cli4: Cli = parse_vec(&vec![Str::lit("--indent"), Str::lit("4"), Str::lit(".")])?;
            assert!(matches!(cli4.layout, Layout::Spaces(4)));
            let clit: Cli = parse_vec(&vec![Str::lit("--tab"), Str::lit(".")])?;
            assert!(matches!(clit.layout, Layout::Tabs));
            let cliff: Cli = parse_vec(&vec![Str::lit("--indent"), Str::lit("-1"), Str::lit(".")])?;
            assert!(matches!(cliff.layout, Layout::Tabs));
            let cli0: Cli = parse_vec(&vec![Str::lit("--indent"), Str::lit("0"), Str::lit(".")])?;
            assert!(matches!(cli0.layout, Layout::Spaces(0)));
            let cli_ti: Cli = parse_vec(&vec![
                Str::lit("--tab"),
                Str::lit("--indent"),
                Str::lit("4"),
                Str::lit("."),
            ])?;
            assert!(matches!(cli_ti.layout, Layout::Spaces(4)));
            let cli_it: Cli = parse_vec(&vec![
                Str::lit("--indent"),
                Str::lit("4"),
                Str::lit("--tab"),
                Str::lit("."),
            ])?;
            assert!(matches!(cli_it.layout, Layout::Tabs));
            // Four spaces and a tab per level, matching jq 1.7.
            let v: Value = decode_document(b"{\"a\":[1,2]}", MAX_DOCUMENT_DEPTH)?;
            let mut wide: Bytes = Bytes::new();
            render(
                &v,
                Format {
                    compact: false,
                    sorted: false,
                    indent: 4,
                    zero: false,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                0,
                &mut wide,
            );
            assert_eq!(
                &*bytes_to_str(&wide).unwrap_or_default(),
                "{\n    \"a\": [\n        1,\n        2\n    ]\n}"
            );
            let mut tabs: Bytes = Bytes::new();
            render(
                &v,
                Format {
                    compact: false,
                    sorted: false,
                    tab: true,
                    zero: false,
                    indent: 2,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                0,
                &mut tabs,
            );
            assert_eq!(
                &*bytes_to_str(&tabs).unwrap_or_default(),
                "{\n\t\"a\": [\n\t\t1,\n\t\t2\n\t]\n}"
            );
            // A refused flag names itself, and so does a flag left without its value.
            let flag_kind: FaultKind = match 'try_9: {
                let _ = match parse_vec(&vec![Str::lit("--foo"), Str::lit(".")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(FaultKind::Parse)
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, .. }) => {
                    assert_eq!(&*msg, "unknown flag '--foo'");
                    kind
                }
            };
            assert!(matches!(flag_kind, FaultKind::Usage));
            match 'try_10: {
                let _ = match parse_vec(&vec![Str::lit("--indent")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                assert!(false);
                Ok(())
            } {
                Ok(()) => {}
                Err(Fault { msg, .. }) => {
                    assert_eq!(&*msg, "flag '--indent' needs a value");
                }
            };
            match 'try_11: {
                let _ = match parse_vec(&vec![Str::lit("--indent="), Str::lit(".")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
                assert!(false);
                Ok(())
            } {
                Ok(()) => {}
                Err(Fault { msg, .. }) => {
                    assert_eq!(&*msg, "--indent takes a number between -1 and 7");
                }
            }
        }
        // A missing function is named the way jq names it, at the arity the source spells.
        let no_vars: Vec<Var> = Vec::new();
        match 'try_13: {
            let _ = match parse_query(Str::lit("nosuch_builtin(.)"), no_vars) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { kind, msg, .. }) => {
                assert!(matches!(kind, FaultKind::Compile(_)));
                assert_eq!(&*msg, "nosuch_builtin/1 is not defined");
            }
        };
        let no_vars2: Vec<Var> = Vec::new();
        match 'try_14: {
            let _ = match parse_query(Str::lit("nosuch"), no_vars2) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            assert!(false);
            Ok(())
        } {
            Ok(()) => {}
            Err(Fault { msg, .. }) => {
                assert_eq!(&*msg, "nosuch/0 is not defined");
            }
        };
        // A parse error points at its line and column, counted from the start of the input.
        {
            let _layer_16 = NoWriteStdio::provide();
            let _layer_17 = TestHost::provide();

            let vars: Vec<Var> = Vec::new();
            let ast: Ast = parse_query(Str::lit("."), vars)?;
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
                slurp: false,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx: Ctx = make_ctx(ast, opts);
            let mut cur: Cursor = Cursor::new();
            rt::push_bytes(&mut cur.buf, &"{\"a\":1}\n[1,]".as_bytes().to_vec());
            match 'try_15: {
                match pump(&mut cur, true, &mut ctx) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                assert!(false);
                Ok(())
            } {
                Ok(()) => {}
                Err(Fault { kind, msg, .. }) => {
                    assert!(matches!(kind, FaultKind::Parse));
                    assert_eq!(&*msg, "Expected another array element at line 2, column 4");
                }
            };
            Ok(())
        }
    });
}

#[test]
fn a_value_option_s_next_word_is_never_a_layout_flag() {
    rt::testing::check(|| {
        // `-f --tab` reads a filter whose file is named `--tab`; the layout keeps jq's two spaces.
        let short: Vec<Str> = vec![Str::lit("-f"), Str::lit("--tab"), Str::lit(".")];
        match parse_layout(&short)? {
            Layout::Spaces(width) => {
                assert_eq!(width, 2);
            }
            Layout::Tabs => {
                assert!(false);
            }
        }
        let long: Vec<Str> = vec![Str::lit("--from-file"), Str::lit("--tab"), Str::lit(".")];
        match parse_layout(&long)? {
            Layout::Spaces(width) => {
                assert_eq!(width, 2);
            }
            Layout::Tabs => {
                assert!(false);
            }
        }
        let bundle: Vec<Str> = vec![Str::lit("-nf"), Str::lit("--tab"), Str::lit(".")];
        match parse_layout(&bundle)? {
            Layout::Spaces(width) => {
                assert_eq!(width, 2);
            }
            Layout::Tabs => {
                assert!(false);
            }
        }
        // A value option after a real layout flag does not erase it, and vice versa.
        let after4: Vec<Str> = vec![
            Str::lit("--indent"),
            Str::lit("4"),
            Str::lit("-f"),
            Str::lit("--tab"),
        ];
        match parse_layout(&after4)? {
            Layout::Spaces(width) => {
                assert_eq!(width, 4);
            }
            Layout::Tabs => {
                assert!(false);
            }
        }
        let tabFirst: Vec<Str> = vec![Str::lit("--tab"), Str::lit("-f"), Str::lit("--indent")];
        assert!(matches!(parse_layout(&tabFirst)?, Layout::Tabs));
        // `--indent` as a value is skipped whole, so the `4` that follows is not read as its width.
        let hidden: Vec<Str> = vec![
            Str::lit("-f"),
            Str::lit("--indent"),
            Str::lit("4"),
            Str::lit("."),
        ];
        match parse_layout(&hidden)? {
            Layout::Spaces(width) => {
                {
                    assert_eq!(width, 2);
                };
                Ok(())
            }
            Layout::Tabs => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

#[test]
fn indent_0_writes_zero_indentation_lines_tab_indent_order_decides_and_bad_widths_exit_2() {
    rt::testing::check(|| {
        {
            let _layer_19 = rt::sys::MemFs::provide();

            let json: Str = Str::lit("{\"a\":[1],\"b\":2}");
            // jq's --indent 0 is a multi-line document with no indentation -- not -c's one line.
            let (c0, o0, _) =
                cli_text(&json, &[Str::lit("--indent"), Str::lit("0"), Str::lit(".")])?;
            assert!(c0 == 0 && o0 == "{\n\"a\": [\n1\n],\n\"b\": 2\n}\n");
            // ... and -c is still the one-line layout.
            let (cc, oc, _) = cli_text(
                &json,
                &[
                    Str::lit("-c"),
                    Str::lit("--indent"),
                    Str::lit("0"),
                    Str::lit("."),
                ],
            )?;
            assert!(cc == 0 && oc == "{\"a\":[1],\"b\":2}\n");
            let (c4, o4, _) =
                cli_text(&json, &[Str::lit("--indent"), Str::lit("4"), Str::lit(".")])?;
            assert!(c4 == 0 && o4 == "{\n    \"a\": [\n        1\n    ],\n    \"b\": 2\n}\n");
            // The last of --tab/--indent wins, in either order.
            let (_, ti, _) = cli_text(
                &json,
                &[
                    Str::lit("--tab"),
                    Str::lit("--indent"),
                    Str::lit("4"),
                    Str::lit("."),
                ],
            )?;
            assert_eq!(&*ti, &*o4);
            let (_, it, _) = cli_text(
                &json,
                &[
                    Str::lit("--indent"),
                    Str::lit("4"),
                    Str::lit("--tab"),
                    Str::lit("."),
                ],
            )?;
            assert_eq!(&*it, "{\n\t\"a\": [\n\t\t1\n\t],\n\t\"b\": 2\n}\n");
            let (_, zt, _) = cli_text(
                "[1]",
                &[
                    Str::lit("--tab"),
                    Str::lit("--indent"),
                    Str::lit("0"),
                    Str::lit("."),
                ],
            )?;
            assert_eq!(&*zt, "[\n1\n]\n");
            let (_, tz, _) = cli_text(
                "[1]",
                &[
                    Str::lit("--indent"),
                    Str::lit("0"),
                    Str::lit("--tab"),
                    Str::lit("."),
                ],
            )?;
            assert_eq!(&*tz, "[\n\t1\n]\n");
            // -0 is zero spaces (not a tab) and -1 is a tab.
            let (_, neg0, _) = cli_text(
                "[1]",
                &[Str::lit("--indent"), Str::lit("-0"), Str::lit(".")],
            )?;
            assert_eq!(&*neg0, "[\n1\n]\n");
            let (_, neg1, _) = cli_text(
                "[1]",
                &[Str::lit("--indent"), Str::lit("-1"), Str::lit(".")],
            )?;
            assert_eq!(&*neg1, "[\n\t1\n]\n");
            // A bare sign, a word, a width past 7 and an overflowing digit run are all exit 2 --
            // never a tab, never a trap.
            for &bad in ["-", "+", "abc", "8", "-2", "", "999999999999999999999999"].iter() {
                let (code, out, err) = cli_text(
                    "[1]",
                    &[Str::lit("--indent"), rt::owned(&bad), Str::lit(".")],
                )?;
                assert!(code == 2 && out == "");
                assert!(err.contains("--indent takes a number between -1 and 7"));
            }
            Ok(())
        }
    });
}

// --- Named bindings, files and BOM ---
#[test]
fn args_jsonargs_and_named_bindings_build_args_like_jq() {
    rt::testing::check(|| {
        let _layer_20 = rt::sys::MemFs::provide();

        let (acode, aout, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("\u{24}ARGS"),
                Str::lit("--args"),
                Str::lit("a"),
                Str::lit("b"),
            ],
        )?;
        assert!(acode == 0 && aout == "{\"positional\":[\"a\",\"b\"],\"named\":{}}\n");
        let (jcode, jout, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("\u{24}ARGS"),
                Str::lit("--jsonargs"),
                Str::lit("null"),
                Str::lit("[1]"),
            ],
        )?;
        assert!(jcode == 0 && jout == "{\"positional\":[null,[1]],\"named\":{}}\n");
        let (ncode, nout, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("\u{24}ARGS"),
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("hi"),
                Str::lit("--argjson"),
                Str::lit("n"),
                Str::lit("3"),
            ],
        )?;
        assert!(ncode == 0 && nout == "{\"positional\":[],\"named\":{\"x\":\"hi\",\"n\":3}}\n");
        let (mcode, mout, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("\u{24}ARGS.positional, \u{24}ARGS.named"),
                Str::lit("--args"),
                Str::lit("--arg"),
                Str::lit("v"),
                Str::lit("z"),
                Str::lit("p"),
                Str::lit("q"),
            ],
        )?;
        assert!(mcode == 0 && mout == "[\"p\",\"q\"]\n{\"v\":\"z\"}\n");
        Ok(())
    });
}

#[test]
fn slurpfile_and_rawfile_bind_parsed_values_and_whole_text() {
    rt::testing::check(|| {
        let _layer_21 = rt::sys::MemFs::provide();

        rt::sys::write_text("s.json", "1\n{\"x\":2}\n")?;
        rt::sys::write_text("t.txt", "x\ny")?;
        let (code, out, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("[\u{24}a, \u{24}r]"),
                Str::lit("--slurpfile"),
                Str::lit("a"),
                Str::lit("s.json"),
                Str::lit("--rawfile"),
                Str::lit("r"),
                Str::lit("t.txt"),
            ],
        )?;
        assert!(code == 0 && out == "[[1,{\"x\":2}],\"x\\ny\"]\n");
        let (acode, aout, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("-c"),
                Str::lit("\u{24}ARGS"),
                Str::lit("--slurpfile"),
                Str::lit("a"),
                Str::lit("s.json"),
            ],
        )?;
        assert!(acode == 0 && aout == "{\"positional\":[],\"named\":{\"a\":[1,{\"x\":2}]}}\n");
        let (miss_code, _, miss_err) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("--slurpfile"),
                Str::lit("a"),
                Str::lit("nope.json"),
                Str::lit("."),
            ],
        )?;
        assert!(miss_code == 2 && miss_err != "");
        let (raw_miss, _, raw_err) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("--rawfile"),
                Str::lit("r"),
                Str::lit("nope.txt"),
                Str::lit("."),
            ],
        )?;
        assert!(raw_miss == 2 && raw_err != "");
        Ok(())
    });
}

#[test]
fn slurpfile_and_argjson_strip_a_single_leading_bom() {
    rt::testing::check(|| {
        {
            let _layer_22 = rt::sys::MemFs::provide();

            let bom_one: Vec<u8> = vec![239, 187, 191, 49, 10];
            rt::sys::fs::write("/bom_one.json", &bom_one)?;
            let bom_empty: Vec<u8> = vec![239, 187, 191];
            rt::sys::fs::write("/bom_empty.json", &bom_empty)?;
            let bom_two: Vec<u8> = vec![239, 187, 191, 49, 10, 239, 187, 191, 50, 10];
            rt::sys::fs::write("/bom_two.json", &bom_two)?;
            let (c1, o1, e1) = cli_text(
                "",
                &[
                    Str::lit("-nc"),
                    Str::lit("--slurpfile"),
                    Str::lit("a"),
                    Str::lit("/bom_one.json"),
                    Str::lit("\u{24}a"),
                ],
            )?;
            assert!(c1 == 0 && o1 == "[1]\n" && e1 == "");
            let (c2, o2, e2) = cli_text(
                "",
                &[
                    Str::lit("-nc"),
                    Str::lit("--slurpfile"),
                    Str::lit("a"),
                    Str::lit("/bom_empty.json"),
                    Str::lit("\u{24}a"),
                ],
            )?;
            assert!(c2 == 0 && o2 == "[]\n" && e2 == "");
            let (c3, _, _) = cli_text(
                "",
                &[
                    Str::lit("-nc"),
                    Str::lit("--slurpfile"),
                    Str::lit("a"),
                    Str::lit("/bom_two.json"),
                    Str::lit("\u{24}a"),
                ],
            )?;
            assert_eq!(c3, 2);
            let (c4, o4, e4) = cli_text(
                "",
                &[
                    Str::lit("-nc"),
                    Str::lit("--argjson"),
                    Str::lit("a"),
                    Str::lit("\u{feff}1"),
                    Str::lit("\u{24}a"),
                ],
            )?;
            assert!(c4 == 0 && o4 == "1\n" && e4 == "");
            // `--rawfile` keeps the BOM bytes verbatim (matches jq).
            let (c5, o5, e5) = cli_text(
                "",
                &[
                    Str::lit("-nc"),
                    Str::lit("--rawfile"),
                    Str::lit("a"),
                    Str::lit("/bom_one.json"),
                    Str::lit("\u{24}a"),
                ],
            )?;
            assert!(c5 == 0 && o5 == "\"\u{feff}1\\n\"\n" && e5 == "");
            Ok(())
        }
    });
}

#[test]
fn cli_arg_argjson_and_e_track_variables_and_exit_status() {
    rt::testing::check(|| {
        let args1: Vec<Str> = vec![
            Str::lit("-c"),
            Str::lit("-e"),
            Str::lit("--arg"),
            Str::lit("name"),
            Str::lit("kit"),
            Str::lit("--argjson"),
            Str::lit("n"),
            Str::lit("41"),
            Str::lit("{who: $name, next: ($n + 1)}"),
        ];
        let cli1: Cli = {
            let _layer_23 = rt::sys::MemFs::provide();
            let _layer_24 = TestHost::provide();

            parse_args_from(&args1)?
        };
        assert!(cli1.compact && cli1.exit_status && cli1.vars.len() == 2);
        let mut ast1: Ast = parse_query(cli1.filter.clone(), cli1.vars)?;
        let root1: NodeId = ast1.root;
        let res1: Vec<Value> = {
            let _layer_25 = TestHost::provide();

            eval(&mut ast1, root1, Value::Null)?
        };
        let mut out1: Bytes = Bytes::new();
        render(
            &res1[0].clone(),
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
            0,
            &mut out1,
        );
        assert_eq!(
            &*bytes_to_str(&out1).unwrap_or_default(),
            "{\"who\":\"kit\",\"next\":42}"
        );
        // Bad --argjson fails as Usage (exit code 2); undefined var fails as Compile (exit code 3).
        let bad_aj: Vec<Str> = vec![
            Str::lit("--argjson"),
            Str::lit("x"),
            Str::lit("{bad"),
            Str::lit("."),
        ];
        let aj_code: u8 = match 'try_26: {
            let _ = {
                let _layer_27 = rt::sys::MemFs::provide();
                let _layer_28 = TestHost::provide();

                match parse_args_from(&bad_aj) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                }
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(f) => f.code(),
        };
        assert_eq!(aj_code, 2);
        let undef_code: u8 = match 'try_29: {
            let _ = match run_filter("$missing", "null", true) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(f) => f.code(),
        };
        assert_eq!(undef_code, 3);
        // Exit-status state on Ctx matches jq -e: truthy -> 0, false/null -> 1, empty -> 4.
        {
            let _layer_30 = NoWriteStdio::provide();
            let _layer_31 = TestHost::provide();

            let mut ct: Ctx = make_test_ctx(".x")?;
            let d_true: Vec<u8> = "{\"x\":1}".as_bytes().to_vec();
            document(&mut ct, &d_true, true)?;
            assert!(ct.produced && ct.last_truthy);
            let mut cf: Ctx = make_test_ctx(".x")?;
            let d_false: Vec<u8> = "{\"x\":false}".as_bytes().to_vec();
            document(&mut cf, &d_false, true)?;
            assert!(cf.produced && !cf.last_truthy);
            let mut cn: Ctx = make_test_ctx(".x")?;
            let d_null: Vec<u8> = "{\"x\":null}".as_bytes().to_vec();
            document(&mut cn, &d_null, true)?;
            assert!(cn.produced && !cn.last_truthy);
            let mut ce: Ctx = make_test_ctx("empty")?;
            document(&mut ce, &d_true, true)?;
            assert!(!ce.produced);
            Ok(())
        }
    });
}

#[test]
fn the_bom_gate_restarts_for_every_input_file() {
    rt::testing::check(|| {
        {
            let _layer_32 = rt::sys::MemFs::provide();

            // An empty File 1 settles nothing: File 2's leading BOM is still stripped like jq.
            rt::sys::write_text("empty.json", "")?;
            rt::sys::write_text("bom.json", "\u{feff}{\"a\":1}")?;
            let (code, out, _) = cli_text(
                "",
                &[
                    Str::lit("-c"),
                    Str::lit("."),
                    Str::lit("empty.json"),
                    Str::lit("bom.json"),
                ],
            )?;
            assert!(code == 0 && out == "{\"a\":1}\n");
            Ok(())
        }
    });
}

// --- Input modes and output flags ---
#[test]
fn v_names_bjq_0_1_2_and_e_reports_the_last_value_s_truth() {
    rt::testing::check(|| {
        {
            let _layer_34 = rt::sys::MemFs::provide();

            let (vcode, vout, verr) = cli_text("", &[Str::lit("-V")])?;
            assert!(
                vcode == 0
                    && vout == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n")
                    && verr == ""
            );
            let (shcode, shout, _) = cli_text("", &[Str::lit("--version")])?;
            assert!(shcode == 0 && shout == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n"));
            // Help, version, and build-configuration skip option payload decoding only for later arguments.
            let (va_c, va_o, va_e) = cli_text(
                "",
                &[
                    Str::lit("--version"),
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                ],
            )?;
            assert!(
                va_c == 0 && va_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n") && va_e == ""
            );
            let (vi_c, vi_o, vi_e) =
                cli_text("", &[Str::lit("-V"), Str::lit("--indent"), Str::lit("9")])?;
            assert!(
                vi_c == 0 && vi_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n") && vi_e == ""
            );
            let (vj_c, vj_o, vj_e) = cli_text(
                "",
                &[
                    Str::lit("--version"),
                    Str::lit("."),
                    Str::lit("--jsonargs"),
                    Str::lit("{"),
                ],
            )?;
            assert!(
                vj_c == 0 && vj_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n") && vj_e == ""
            );
            let (vs_c, vs_o, vs_e) = cli_text(
                "",
                &[
                    Str::lit("--version"),
                    Str::lit("--slurpfile"),
                    Str::lit("x"),
                    Str::lit("/nope"),
                ],
            )?;
            assert!(
                vs_c == 0 && vs_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n") && vs_e == ""
            );
            let (ha_c, ha_o, ha_e) = cli_text(
                "",
                &[
                    Str::lit("--help"),
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                ],
            )?;
            assert!(ha_c == 0 && ha_o.starts_with("hjq - ") && ha_e == "");
            let (hi_c, hi_o, hi_e) =
                cli_text("", &[Str::lit("-h"), Str::lit("--indent"), Str::lit("9")])?;
            assert!(hi_c == 0 && hi_o.starts_with("hjq - ") && hi_e == "");
            let (hr_c, hr_o, hr_e) = cli_text(
                "",
                &[
                    Str::lit("--help"),
                    Str::lit("--rawfile"),
                    Str::lit("x"),
                    Str::lit("/nope"),
                ],
            )?;
            assert!(hr_c == 0 && hr_o.starts_with("hjq - ") && hr_e == "");
            let (bc_c, bc_o, bc_e) = cli_text(
                "",
                &[
                    Str::lit("--build-configuration"),
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                    Str::lit("--indent"),
                    Str::lit("9"),
                ],
            )?;
            assert!(bc_c == 0 && bc_o == "hjq: Rust native\n" && bc_e == "");
            let (vd_c, vd_o, vd_e) = cli_text(
                "",
                &[
                    Str::lit("--arg"),
                    Str::lit("x"),
                    Str::lit("1"),
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                    Str::lit("--version"),
                ],
            )?;
            assert!(
                vd_c == 0 && vd_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n") && vd_e == ""
            );
            // Invalid flags or missing arg files before --version/--help/--build-configuration still fail (exit 2).
            let before_bad: Vec<Vec<Str>> = vec![
                vec![Str::lit("--indent"), Str::lit("9"), Str::lit("--version")],
                vec![Str::lit("--indent"), Str::lit("9"), Str::lit("-V")],
                vec![Str::lit("--indent"), Str::lit("9"), Str::lit("--help")],
                vec![Str::lit("--indent"), Str::lit("9"), Str::lit("-h")],
                vec![
                    Str::lit("--indent"),
                    Str::lit("9"),
                    Str::lit("--build-configuration"),
                ],
                vec![
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                    Str::lit("--version"),
                ],
                vec![
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                    Str::lit("--help"),
                ],
                vec![
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("{"),
                    Str::lit("--build-configuration"),
                ],
                vec![
                    Str::lit("."),
                    Str::lit("--jsonargs"),
                    Str::lit("{"),
                    Str::lit("--version"),
                ],
                vec![
                    Str::lit("."),
                    Str::lit("--jsonargs"),
                    Str::lit("{"),
                    Str::lit("--help"),
                ],
                vec![
                    Str::lit("--slurpfile"),
                    Str::lit("x"),
                    Str::lit("/nope"),
                    Str::lit("--version"),
                ],
                vec![
                    Str::lit("--rawfile"),
                    Str::lit("x"),
                    Str::lit("/nope"),
                    Str::lit("--help"),
                ],
            ];
            for bad_args in before_bad.iter() {
                let (rc, out, _) = cli_text("", bad_args)?;
                assert!(rc == 2 && out == "");
            }
            // First of --version/--help wins in argument order, matching jq.
            let (vh_c, vh_o, _) = cli_text("", &[Str::lit("--version"), Str::lit("--help")])?;
            assert!(vh_c == 0 && vh_o == concat!("hjq ", env!("CARGO_PKG_VERSION"), "\n"));
            let (hv_c, hv_o, _) = cli_text("", &[Str::lit("--help"), Str::lit("--version")])?;
            assert!(hv_c == 0 && hv_o.starts_with("hjq - "));
            let (t_code, _, _) = cli_text("", &[Str::lit("-n"), Str::lit("-e"), Str::lit("1")])?;
            assert_eq!(t_code, 0);
            let (z_code, _, _) = cli_text("", &[Str::lit("-n"), Str::lit("-e"), Str::lit("0")])?;
            assert_eq!(z_code, 0);
            let (f_code, _, _) =
                cli_text("", &[Str::lit("-n"), Str::lit("-e"), Str::lit("false")])?;
            assert_eq!(f_code, 1);
            let (n_code, _, _) = cli_text("", &[Str::lit("-n"), Str::lit("-e"), Str::lit("null")])?;
            assert_eq!(n_code, 1);
            let (e_code, _, _) =
                cli_text("", &[Str::lit("-n"), Str::lit("-e"), Str::lit("empty")])?;
            assert_eq!(e_code, 4);
            Ok(())
        }
    });
}

#[test]
fn r_reads_lines_keeps_cr_and_replaces_invalid_utf_8() {
    rt::testing::check(|| {
        let _layer_35 = rt::sys::MemFs::provide();

        let (code, out, _) = cli_text(
            "a\nb c\n\n",
            &[Str::lit("-R"), Str::lit("-c"), Str::lit(".")],
        )?;
        assert!(code == 0 && out == "\"a\"\n\"b c\"\n\"\"\n");
        let (scode, sout, _) = cli_text(
            "a\nb c\n\n",
            &[
                Str::lit("-R"),
                Str::lit("-s"),
                Str::lit("-c"),
                Str::lit("."),
            ],
        )?;
        assert!(scode == 0 && sout == "\"a\\nb c\\n\\n\"\n");
        let (_, cr_out, _) = cli_text(
            "a\r\nb\r\n",
            &[Str::lit("-R"), Str::lit("-c"), Str::lit(".")],
        )?;
        assert_eq!(&*cr_out, "\"a\\r\"\n\"b\\r\"\n");
        let (empty_code, empty_out, _) =
            cli_text("", &[Str::lit("-R"), Str::lit("-c"), Str::lit(".")])?;
        assert!(empty_code == 0 && empty_out == "");
        let (bad_code, bad_out) =
            cli_bytes(&[255, 10], &[Str::lit("-R"), Str::lit("-c"), Str::lit(".")]);
        assert!(bad_code == 0 && bad_out == vec![34, 239, 191, 189, 34, 10]);
        Ok(())
    });
}

#[test]
fn raw_output0_nul_terminates_values_and_refuses_a_nul_inside_one() {
    rt::testing::check(|| {
        let _layer_36 = rt::sys::MemFs::provide();

        let (code, out) = cli_bytes(b"\"a\"", &[Str::lit("--raw-output0"), Str::lit(".")]);
        assert!(code == 0 && out == vec![97, 0]);
        let (two_code, two_out) = cli_bytes(
            b"[\"a\",\"b\"]",
            &[Str::lit("--raw-output0"), Str::lit(".[]")],
        );
        assert!(two_code == 0 && two_out == vec![97, 0, 98, 0]);
        let (bad_code, bad_out) = cli_bytes(
            "\"a\\u0000b\"".as_bytes(),
            &[Str::lit("--raw-output0"), Str::lit(".")],
        );
        assert!(bad_code == 5 && bad_out.is_empty());
        Ok(())
    });
}

#[test]
fn csv_and_html_escape_nul_as_backslash_zero_for_raw_output0() {
    rt::testing::check(|| {
        let _layer_37 = rt::sys::MemFs::provide();

        let (hcode, hout) = cli_bytes(
            b"",
            &[
                Str::lit("-n"),
                Str::lit("--raw-output0"),
                Str::lit("[97,0,98] | implode | @html"),
            ],
        );
        assert_eq!(hcode, 0);
        assert!(hout == vec![97, 92, 48, 98, 0]);
        let (ccode, cout) = cli_bytes(
            b"",
            &[
                Str::lit("-n"),
                Str::lit("--raw-output0"),
                Str::lit("[[97,0,98] | implode] | @csv"),
            ],
        );
        assert_eq!(ccode, 0);
        assert!(cout == vec![34, 97, 92, 48, 98, 34, 0]);
        let interp = r#"@html "x\([97,0,98] | implode)y""#;
        let (icode, iout) = cli_bytes(
            b"",
            &[
                Str::lit("-n"),
                Str::lit("--raw-output0"),
                rt::owned(&interp),
            ],
        );
        assert_eq!(icode, 0);
        assert!(iout == vec![120, 97, 92, 48, 98, 121, 0]);
        let csv_in = r#"["a\"b","a\\b","\u0000\u0000"]"#;
        let (qcode, qout) = cli_bytes(
            csv_in.as_bytes(),
            &[Str::lit("--raw-output0"), Str::lit("@csv")],
        );
        assert_eq!(qcode, 0);
        let mut csv_want = r#""a""b","a\b","\0\0""#.as_bytes().to_vec();
        csv_want.push(0);
        assert!(qout == csv_want);
        let (ncode, nout, _) =
            cli_text(r#"{"a":"x\u0000y"}"#, &[Str::lit("-r"), Str::lit("@html")])?;
        assert_eq!(ncode, 0);
        assert_eq!(&*nout, "{&quot;a&quot;:&quot;x\\u0000y&quot;}\n");
        Ok(())
    });
}

#[test]
fn r_streams_across_files_s_map_keeps_its_fast_plan_and_args_is_protected() {
    rt::testing::check(|| {
        {
            let _layer_38 = rt::sys::MemFs::provide();

            rt::sys::write_text("f1.txt", "a\nb")?;
            rt::sys::write_text("f2.txt", "c\nd\n")?;
            // One stream across both files: the unterminated "b" joins the next file's "c".
            let (code, out, _) = cli_text(
                "",
                &[
                    Str::lit("-R"),
                    Str::lit("-c"),
                    Str::lit("."),
                    Str::lit("f1.txt"),
                    Str::lit("f2.txt"),
                ],
            )?;
            assert!(code == 0 && out == "\"a\"\n\"bc\"\n\"d\"\n");
            // -R -s concatenates every file into one string.
            let (scode, sout, _) = cli_text(
                "",
                &[
                    Str::lit("-R"),
                    Str::lit("-s"),
                    Str::lit("-c"),
                    Str::lit("."),
                    Str::lit("f1.txt"),
                    Str::lit("f2.txt"),
                ],
            )?;
            assert!(scode == 0 && sout == "\"a\\nbc\\nd\\n\"\n");
            let (lcode, lout, _) = cli_text(
                "",
                &[
                    Str::lit("-R"),
                    Str::lit("-s"),
                    Str::lit("-c"),
                    Str::lit("length"),
                    Str::lit("f1.txt"),
                    Str::lit("f2.txt"),
                ],
            )?;
            assert!(lcode == 0 && lout == "7\n");
            // `--arg ARGS` adds to ARGS.named but never replaces the built-in object.
            let (acode, aout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("\u{24}ARGS"),
                    Str::lit("--arg"),
                    Str::lit("ARGS"),
                    Str::lit("foo"),
                ],
            )?;
            assert!(acode == 0 && aout == "{\"positional\":[],\"named\":{\"ARGS\":\"foo\"}}\n");
            let (ncode, nout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("\u{24}ARGS.named.ARGS"),
                    Str::lit("--arg"),
                    Str::lit("ARGS"),
                    Str::lit("foo"),
                ],
            )?;
            assert!(ncode == 0 && nout == "\"foo\"\n");
            // Slurped folds keep answering through the streaming plan.
            let (mcode, mout, _) = cli_text(
                "{\"a\":1}{\"a\":2}",
                &[Str::lit("-s"), Str::lit("-c"), Str::lit("map(.a) | length")],
            )?;
            assert!(mcode == 0 && mout == "2\n");
            let (fcode, fout, _) = cli_text(
                "{\"a\":1}{\"a\":2}",
                &[Str::lit("-s"), Str::lit("-c"), Str::lit("[.[] | .a]")],
            )?;
            assert!(fcode == 0 && fout == "[1,2]\n");
            Ok(())
        }
    });
}

#[test]
fn raw_output0_keeps_its_nul_terminator_with_j_and_r() {
    rt::testing::check(|| {
        let _layer_39 = rt::sys::MemFs::provide();

        let text: Vec<u8> = "\"a\" \"b\"".as_bytes().to_vec();
        let (jcode, jout) = cli_bytes(
            &text,
            &[Str::lit("--raw-output0"), Str::lit("-j"), Str::lit(".")],
        );
        assert!(jcode == 0 && rt::text::from_utf8_lossy(&jout) == "a\u{0}b\u{0}");
        let (rcode, rout) = cli_bytes(
            &text,
            &[Str::lit("--raw-output0"), Str::lit("-r"), Str::lit(".")],
        );
        assert!(rcode == 0 && rt::text::from_utf8_lossy(&rout) == "a\u{0}b\u{0}");
        let (ccode, cout) = cli_bytes(&text, &[Str::lit("--raw-output0"), Str::lit(".")]);
        assert!(ccode == 0 && rt::text::from_utf8_lossy(&cout) == "a\u{0}b\u{0}");
        Ok(())
    });
}

#[test]
fn a_leading_utf_8_bom_is_stripped_once() {
    rt::testing::check(|| {
        {
            let _layer_40 = rt::sys::MemFs::provide();

            let (code, out, _) = cli_text("\u{feff}{\"a\":1}", &[Str::lit("-c"), Str::lit(".")])?;
            assert!(code == 0 && out == "{\"a\":1}\n");
            // Only the very start of the input: a BOM between documents is a parse error.
            let (mcode, mout, _) = cli_text(
                "{\"a\":1} \u{feff}{\"b\":2}",
                &[Str::lit("-c"), Str::lit(".")],
            )?;
            assert!(mcode == 5 && mout == "{\"a\":1}\n");
            // A lone EF prefix that ends the input is just an empty document.
            let (ecode, eout, _) = cli_text("\u{feff}", &[Str::lit("-c"), Str::lit(".")])?;
            assert!(ecode == 0 && eout == "");
            // -R is raw bytes: the BOM stays inside the line.
            let (rcode, rout, _) = cli_text(
                "\u{feff}a",
                &[Str::lit("-R"), Str::lit("-c"), Str::lit(".")],
            )?;
            assert!(rcode == 0 && rout == "\"\u{feff}a\"\n");
            Ok(())
        }
    });
}

// --- Document streams and exit status ---
#[test]
fn one_failing_document_does_not_abort_the_stream_and_the_last_document_decides() {
    rt::testing::check(|| {
        {
            let _layer_41 = rt::sys::MemFs::provide();
            let _layer_42 = TestHost::provide();

            // jq reports each failing document on stderr and still evaluates the next one.
            let (code, out, err) = cli_text("1 2 {\"a\":3}\n", &[Str::lit("-c"), Str::lit(".[]")])?;
            assert_eq!(code, 0);
            assert_eq!(&*out, "3\n");
            assert_eq!(
                &*err,
                "jq: error (at <stdin>:1): Cannot iterate over number (1)\njq: error (at <stdin>:1): Cannot iterate over number (2)\n"
            );
            // With -e the status is the same: the last document succeeded and made a value.
            let (ecode, eout, _) = cli_text(
                "1 2 {\"a\":3}\n",
                &[Str::lit("-c"), Str::lit("-e"), Str::lit(".[]")],
            )?;
            assert!(ecode == 0 && eout == "3\n");
            // A last document that fails keeps jq's 5, with or without -e.
            let (lcode, lout, _) = cli_text("{\"a\":3} 1\n", &[Str::lit("-c"), Str::lit(".[]")])?;
            assert!(lcode == 5 && lout == "3\n");
            let (lecode, _, _) = cli_text(
                "{\"a\":3} 1\n",
                &[Str::lit("-c"), Str::lit("-e"), Str::lit(".[]")],
            )?;
            assert_eq!(lecode, 5);
            // A last document that succeeds with no output clears the earlier error: 0 without -e,
            // 4 with it (jq's "no output at all").
            let (ncode, nout, _) = cli_text("1 []\n", &[Str::lit("-c"), Str::lit(".[]")])?;
            assert!(ncode == 0 && nout == "");
            let (necode, _, _) =
                cli_text("1 []\n", &[Str::lit("-c"), Str::lit("-e"), Str::lit(".[]")])?;
            assert_eq!(necode, 4);
            // Every document failing still ends at 5.
            let (acode, _, _) = cli_text("1 2 3\n", &[Str::lit("-c"), Str::lit(".[]")])?;
            assert_eq!(acode, 5);
            Ok(())
        }
    });
}

#[test]
fn a_fast_path_hit_clears_an_earlier_document_s_failure() {
    rt::testing::check(|| {
        {
            let _layer_43 = rt::sys::MemFs::provide();
            let _layer_44 = TestHost::provide();

            // doc 1 fails, doc 2 takes the fast path: the last document decides, so the exit is 0.
            let (acode, aout, aerr) =
                cli_text("1\n{\"a\":3}\n", &[Str::lit("-c"), Str::lit(".a")])?;
            assert!(acode == 0 && aout == "3\n");
            assert_eq!(
                &*aerr,
                "jq: error (at <stdin>:1): Cannot index number with string (\"a\")\n"
            );
            let (icode, iout, ierr) = cli_text("1 [3]\n", &[Str::lit("-c"), Str::lit(".[]")])?;
            assert!(icode == 0 && iout == "3\n");
            assert_eq!(
                &*ierr,
                "jq: error (at <stdin>:1): Cannot iterate over number (1)\n"
            );
            Ok(())
        }
    });
}

#[test]
fn an_uncaught_error_payload_never_leaks_into_the_next_document() {
    rt::testing::check(|| {
        {
            let _layer_45 = rt::sys::MemFs::provide();

            // doc 1's error({\"a\":1}) is reported and dropped; doc 2's internal 1/0 fault must
            // still hand `catch` its message string, not doc 1's object.
            let (code, out, err) = cli_text(
                "1\nnull\n",
                &[
                    Str::lit("-c"),
                    Str::lit("if . == 1 then error({\"a\":1}) else try (1/0) catch type end"),
                ],
            )?;
            assert!(code == 0 && out == "\"string\"\n");
            assert!(err != "");
            Ok(())
        }
    });
}

#[test]
fn a_fault_after_some_values_keeps_them_on_stdout() {
    rt::testing::check(|| {
        {
            let _layer_46 = rt::sys::MemFs::provide();

            let (ncode, nout, nerr) = cli_text("", &[Str::lit("-n"), Str::lit("1, (1/0)")])?;
            assert!(ncode == 5 && nout == "1\n" && nerr != "");
            let (ucode, uout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("--unbuffered"),
                    Str::lit("1, (1/0)"),
                ],
            )?;
            assert!(ucode == 5 && uout == "1\n");
            // A pipe's left side finishes first, then the error lands after its values.
            let (pcode, pout, _) = cli_text("7", &[Str::lit("-c"), Str::lit("., 2, (1/0)")])?;
            assert!(pcode == 5 && pout == "7\n2\n");
            // -s streams its one array's values too.
            let (scode, sout, _) = cli_text(
                "1 2",
                &[Str::lit("-s"), Str::lit("-c"), Str::lit(".[], (1/0)")],
            )?;
            assert!(scode == 5 && sout == "1\n2\n");
            Ok(())
        }
    });
}

#[test]
fn a_generator_fault_keeps_the_values_it_already_made() {
    rt::testing::check(|| {
        {
            let _layer_47 = rt::sys::MemFs::provide();

            // jq writes each top-level generator's values as it makes them, so the values before a
            // fault stay on stdout and the error still exits 5.
            let (ccode, cout, cerr) = cli_text(
                "",
                &[Str::lit("-n"), Str::lit("-c"), Str::lit("(1,(1/0)) | .")],
            )?;
            assert!(ccode == 5 && cout == "1\n" && cerr != "");
            let (rcode, rout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("range(3) | if .==2 then 1/0 else . end | .+10"),
                ],
            )?;
            assert!(rcode == 5 && rout == "10\n11\n");
            let (bcode, bout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("1 as $x | $x,(1/0)"),
                ],
            )?;
            assert!(bcode == 5 && bout == "1\n");
            let (dcode, dout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("def f: 1,(1/0); f"),
                ],
            )?;
            assert!(dcode == 5 && dout == "1\n");
            let (icode, iout, _) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit("if true then 1,(1/0) else 2 end"),
                ],
            )?;
            assert!(icode == 5 && iout == "1\n");
            // The same query over an input document, and one replay through the slurp array.
            let (pcode, pout, _) = cli_text("7", &[Str::lit("-c"), Str::lit("., 2, (1/0)")])?;
            assert!(pcode == 5 && pout == "7\n2\n");
            let (scode, sout, _) = cli_text(
                "1 2",
                &[Str::lit("-s"), Str::lit("-c"), Str::lit(".[], (1/0)")],
            )?;
            assert!(scode == 5 && sout == "1\n2\n");
            Ok(())
        }
    });
}

#[test]
fn a_faulting_document_forgets_e_s_witness() {
    rt::testing::check(|| {
        {
            let _layer_48 = rt::sys::MemFs::provide();

            // Doc 1 writes 1 and then faults; jq drops that witness, so doc 2 making nothing exits 4.
            let (ncode, nout, nerr) = cli_text(
                "1\n2\n",
                &[
                    Str::lit("-c"),
                    Str::lit("-e"),
                    Str::lit("if .==1 then 1, (1/0) else empty end"),
                ],
            )?;
            assert!(ncode == 4 && nout == "1\n" && nerr != "");
            // A later value restores the witness: 2 is truthy (0), false is 1.
            let (lcode, lout, _) = cli_text(
                "1\n2\n",
                &[
                    Str::lit("-c"),
                    Str::lit("-e"),
                    Str::lit("if .==1 then 1, (1/0) else 2 end"),
                ],
            )?;
            assert!(lcode == 0 && lout == "1\n2\n");
            let (fcode, fout, _) = cli_text(
                "1\n2\n",
                &[
                    Str::lit("-c"),
                    Str::lit("-e"),
                    Str::lit("if .==1 then 1, (1/0) else false end"),
                ],
            )?;
            assert!(fcode == 1 && fout == "1\nfalse\n");
            // Without -e the last document still succeeds, so a runtime error is not the status.
            let (pcode, pout, _) = cli_text(
                "1\n2\n",
                &[
                    Str::lit("-c"),
                    Str::lit("if .==1 then 1, (1/0) else empty end"),
                ],
            )?;
            assert!(pcode == 0 && pout == "1\n");
            // -R lines follow the same rule.
            let (rcode, rout, _) = cli_text(
                "1\n2\n",
                &[
                    Str::lit("-R"),
                    Str::lit("-e"),
                    Str::lit("if .==\"1\" then \"x\", (1/0) else empty end"),
                ],
            )?;
            assert!(rcode == 4 && rout == "\"x\"\n");
            Ok(())
        }
    });
}

#[test]
fn stdin_dash_literal_help_version_and_exit_codes_match_jq() {
    rt::testing::check(|| {
        {
            let _layer_49 = rt::sys::MemFs::provide();

            let stdin_cli: Cli = parse_vec(&vec![Str::lit("."), Str::lit("-")])?;
            assert!(stdin_cli.files.len() == 1 && matches!(stdin_cli.files[0], Input::Stdin));
            let lit_cli: Cli = parse_vec(&vec![Str::lit("."), Str::lit("--"), Str::lit("-")])?;
            assert!(
                lit_cli.files.len() == 1
                    && matches!(&lit_cli.files[0], Input::File(path) if path.display_safe() == "-")
            );
            let both_cli: Cli = parse_vec(&vec![
                Str::lit("."),
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-"),
            ])?;
            assert_eq!(both_cli.files.len() as u64, 2);
            assert!(matches!(both_cli.files[0], Input::Stdin));
            assert!(matches!(&both_cli.files[1], Input::File(path) if path.display_safe() == "-"));
            let ff_cli: Cli = parse_vec(&vec![
                Str::lit("-f"),
                Str::lit("q.jq"),
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-"),
            ])?;
            assert!(ff_cli.have_filter_file && ff_cli.files.len() == 2);
            assert!(matches!(ff_cli.files[0], Input::Stdin));
            assert!(matches!(&ff_cli.files[1], Input::File(path) if path.display_safe() == "-"));
            let all_lit: Cli = parse_vec(&vec![Str::lit("--"), Str::lit("."), Str::lit("-")])?;
            assert!(all_lit.filter == "." && all_lit.files.len() == 1);
            assert!(matches!(&all_lit.files[0], Input::File(path) if path.display_safe() == "-"));
            assert!(matches!(parse_vec(&vec![Str::lit("-h")])?.show, Show::Help));
            assert!(matches!(
                parse_vec(&vec![Str::lit("--help")])?.show,
                Show::Help
            ));
            assert!(matches!(
                parse_vec(&vec![Str::lit("-V")])?.show,
                Show::Version
            ));
            assert!(matches!(
                parse_vec(&vec![Str::lit("--version")])?.show,
                Show::Version
            ));
            let dash_h: Cli = parse_vec(&vec![Str::lit("--"), Str::lit("-h")])?;
            assert!(matches!(dash_h.show, Show::Run) && dash_h.filter == "-h");
            let dash_v: Cli = parse_vec(&vec![Str::lit("--"), Str::lit("--version")])?;
            assert!(matches!(dash_v.show, Show::Run) && dash_v.filter == "--version");
            let (dv_c, dv_o, _) = cli_text("", &[Str::lit("--"), Str::lit("--version")])?;
            assert!(dv_c == 3 && dv_o == "");
        }
        {
            let _layer_51 = rt::sys::SystemEnv::provide();
            let _layer_52 = rt::sys::SystemFs::provide();
            let _layer_53 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("cli")?;
            let end_50__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_50: {
                rt::Flow::Value({
                    let ok_file: Str = rt::text(&[&dir, &"/ok.json"]);
                    let sub_dir: Str = rt::text(&[&dir, &"/sub"]);
                    let nul_filter: Str = rt::text(&[&dir, &"/nul.jq"]);
                    match rt::sys::fs::write(&ok_file, &"{\"a\":1}\n".as_bytes().to_vec()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_50 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::make_dir_all(&sub_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_50 rt::Flow::Return(Err(e.into())),
                    };
                    let raw_nul: Vec<u8> = vec![46, 0, 120];
                    match rt::sys::fs::write(&nul_filter, &raw_nul) {
                        Ok(v) => v,
                        Err(e) => break 'defer_50 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(exec_vec(&vec![Str::lit("-h")]), 0);
                    assert_eq!(exec_vec(&vec![Str::lit("-V")]), 0);
                    assert_eq!(exec_vec(&vec![Str::lit("."), Str::lit("-")]), 0);
                    assert_eq!(
                        exec_vec(&vec![Str::lit("-e"), Str::lit("."), Str::lit("-")]),
                        4
                    );
                    assert_eq!(exec_vec(&vec![Str::lit(".a"), ok_file.clone()]), 0);
                    assert_eq!(exec_vec(&vec![Str::lit("--bogus")]), 2);
                    assert_eq!(
                        exec_vec(&vec![Str::lit("."), rt::text(&[&dir, &"/missing.json"])]),
                        2
                    );
                    assert_eq!(exec_vec(&vec![Str::lit("."), sub_dir.clone()]), 2);
                    assert_eq!(
                        exec_vec(&vec![Str::lit("-f"), rt::text(&[&dir, &"/missing.jq"])]),
                        2
                    );
                    assert_eq!(exec_vec(&vec![Str::lit("-n"), Str::lit("[")]), 3);
                    assert_eq!(
                        exec_vec(&vec![Str::lit("-n"), Str::lit("-f"), nul_filter.clone()]),
                        3
                    );
                    assert_eq!(exec_vec(&vec![Str::lit("-n"), Str::lit("1/0")]), 5);
                })
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            match end_50__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        // A reader that closes the pipe is a failed write: jq exits 2 (only help is best-effort).
        {
            let _layer_54 = rt::sys::SystemFs::provide();
            let _layer_55 = rt::sys::stdio::BrokenPipe::provide();
            let _layer_56 = TestHost::provide();

            assert_eq!(exec_vec(&vec![Str::lit("-h")]), 0);
            assert_eq!(exec_vec(&vec![Str::lit("-V")]), 2);
            assert_eq!(exec_vec(&vec![Str::lit("-n"), Str::lit("1")]), 2);
        }
        // A full disk fails every write; only help ignores it (jq prints help best-effort).
        {
            let _layer_57 = rt::sys::SystemFs::provide();
            let _layer_58 = rt::sys::stdio::Full::provide();

            assert_eq!(exec_vec(&vec![Str::lit("-h")]), 0);
            assert_eq!(exec_vec(&vec![Str::lit("-V")]), 2);
            assert_eq!(exec_vec(&vec![Str::lit("-n"), Str::lit("1")]), 2);
            Ok(())
        }
    });
}

#[test]
fn multi_file_missing_input_continues_and_exits_2() {
    rt::testing::check(|| {
        {
            let _layer_62 = rt::sys::SystemEnv::provide();
            let _layer_63 = rt::sys::SystemFs::provide();
            let _layer_64 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("multi_io")?;
            let end_59__ = 'defer_59: {
                let ok_file: Str = rt::text(&[&dir, &"/ok.json"]);
                let str_file: Str = rt::text(&[&dir, &"/str.json"]);
                let missing: Str = rt::text(&[&dir, &"/missing.json"]);
                let deep_file: Str = rt::text(&[&dir, &"/deep.json"]);
                match rt::sys::fs::write(&ok_file, &"{\"a\":1}\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_59 Err(e.into()),
                };
                match rt::sys::fs::write(&str_file, &"\"hi\"\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_59 Err(e.into()),
                };
                let mut deep: Bytes = Bytes::new();
                for _i in 0..200u64 {
                    rt::push_byte(&mut deep, 91);
                }
                for _i in 0..200u64 {
                    rt::push_byte(&mut deep, 93);
                }
                match rt::sys::fs::write(&deep_file, &deep) {
                    Ok(v) => v,
                    Err(e) => break 'defer_59 Err(e.into()),
                };
                // Missing file + valid file: reports error, continues processing valid file, exits 2.
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-c"),
                        Str::lit(".a"),
                        missing.clone(),
                        ok_file.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-e"),
                        Str::lit(".a"),
                        missing.clone(),
                        ok_file.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-s"),
                        Str::lit("."),
                        missing.clone(),
                        ok_file.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-s"),
                        Str::lit("map(.a)"),
                        missing.clone(),
                        str_file.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-s"),
                        Str::lit("map(.a)"),
                        str_file.clone(),
                        missing.clone()
                    ]),
                    2
                );
                // jq reports the parse failure but a previous input open failure determines status.
                let bad_file: Str = rt::text(&[&dir, &"/bad.json"]);
                match rt::sys::fs::write(&bad_file, &"[1,]\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_59 Err(e.into()),
                };
                assert_eq!(
                    exec_vec(&vec![
                        Str::lit("-c"),
                        Str::lit("."),
                        missing.clone(),
                        bad_file.clone()
                    ]),
                    2
                );
                // A 200-level document is inside the reader's depth limit, so every mode reads it.
                assert_eq!(
                    exec_vec(&vec![Str::lit("-c"), Str::lit("."), deep_file.clone()]),
                    0
                );
                assert_eq!(exec_vec(&vec![Str::lit("."), deep_file.clone()]), 0);
                assert_eq!(
                    exec_vec(&vec![Str::lit("-s"), Str::lit("length"), deep_file.clone()]),
                    0
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_59__
        }
    });
}

#[test]
fn streaming_ndjson_flushes_valid_output_before_a_parse_or_runtime_error() {
    rt::testing::check(|| {
        {
            let _layer_66 = rt::sim::SimDisk::provide();
            let _layer_67 = rt::sys::stdio::Capture::provide();
            let _layer_68 = TestHost::provide();

            {
                let _layer_65 = rt::sys::SimFs::provide();

                // Fast-path `.a` over stdin flushes `1\n` before reporting `NOTJSON` and exiting 5.
                rt::sys::stdio::Capture::feed_text("{\"a\":1}\nNOTJSON\n{\"a\":4}\n");
                let a1: Vec<Str> = vec![Str::lit("-c"), Str::lit(".a")];
                assert_eq!(exec_words(&a1, DEFAULT_STACK_BYTES), 5);
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\n");
                assert!(
                    rt::sys::stdio::Capture::stderr_text()?
                        .contains("Invalid numeric literal at line 3, column 0")
                );
                // General AST evaluator `.a + 10` over stdin flushes `11\n` before parse error exit 5.
                rt::sys::stdio::Capture::clear_stdout();
                rt::sys::stdio::Capture::clear_stderr();
                rt::sys::stdio::Capture::feed_text("{\"a\":1}\nNOTJSON\n{\"a\":4}\n");
                let a2: Vec<Str> = vec![Str::lit("-c"), Str::lit(".a + 10")];
                assert_eq!(exec_words(&a2, DEFAULT_STACK_BYTES), 5);
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "11\n");
                // Identity `.` fast path over a file operand also flushes `{"a":1}\n` before parse error exit 5.
                rt::sys::stdio::Capture::clear_stdout();
                rt::sys::stdio::Capture::clear_stderr();
                rt::sys::write_text("bad.ndjson", "{\"a\":1}\nNOTJSON\n{\"a\":4}\n")?;
                let a3: Vec<Str> = vec![Str::lit("-c"), Str::lit("."), Str::lit("bad.ndjson")];
                assert_eq!(exec_words(&a3, DEFAULT_STACK_BYTES), 5);
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "{\"a\":1}\n");
                // Slurp `-s` still withholds output when a later document fails RFC 8259 validation.
                rt::sys::stdio::Capture::clear_stdout();
                rt::sys::stdio::Capture::clear_stderr();
                rt::sys::stdio::Capture::feed_text("{\"a\":1}\nNOTJSON\n");
                let a4: Vec<Str> = vec![Str::lit("-s"), Str::lit("-c"), Str::lit("map(.a)")];
                assert_eq!(exec_words(&a4, DEFAULT_STACK_BYTES), 5);
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
                Ok(())
            }
        }
    });
}

// --- Broken pipe and full disk ---
#[test]
fn a_streamed_epipe_exits_2_the_status_jq_answers_for_a_refused_write() {
    rt::testing::check(|| {
        {
            let _layer_69 = rt::sys::MemFs::provide();
            let _layer_70 = rt::sys::stdio::BrokenPipe::provide();
            let _layer_71 = TestHost::provide();

            assert_eq!(
                exec_words(&[Str::lit("-n"), Str::lit("1")], DEFAULT_STACK_BYTES),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("range(1000000)")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("repeat(1)")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("limit(3; repeat(1))")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            // Version output is data; help is best-effort and keeps jq's 0.
            assert_eq!(exec_words(&[Str::lit("-V")], DEFAULT_STACK_BYTES), 2);
            assert_eq!(exec_words(&[Str::lit("-h")], DEFAULT_STACK_BYTES), 0);
            Ok(())
        }
    });
}

#[test]
fn unbounded_generators_stop_immediately_on_epipe_and_exit_2() {
    rt::testing::check(|| {
        // Stopping promptly is half the contract; the other half is jq's status, 2, not a silent 0.
        {
            let _layer_72 = rt::sys::MemFs::provide();
            let _layer_73 = rt::sys::stdio::BrokenPipe::provide();
            let _layer_74 = TestHost::provide();

            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("range(100000000)")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("range(0; 100000000; 2)")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("range(100000000) | . + 1")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[Str::lit("-n"), Str::lit("repeat(1)")],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            assert_eq!(
                exec_words(
                    &[
                        Str::lit("-n"),
                        Str::lit("limit(100000000; range(100000000))")
                    ],
                    DEFAULT_STACK_BYTES
                ),
                2
            );
            Ok(())
        }
    });
}

#[test]
fn b_and_binary_are_accepted_as_no_ops_matching_default_raw_output() {
    rt::testing::check(|| {
        let _layer_75 = rt::sys::MemFs::provide();

        let (base_c, base_o) = cli_bytes(b"{\"a\":1}\n", &[Str::lit("-c"), Str::lit(".")]);
        let (short_c, short_o) = cli_bytes(
            b"{\"a\":1}\n",
            &[Str::lit("-b"), Str::lit("-c"), Str::lit(".")],
        );
        let (long_c, long_o) = cli_bytes(
            b"{\"a\":1}\n",
            &[Str::lit("--binary"), Str::lit("-c"), Str::lit(".")],
        );
        let (bundle_c, bundle_o) = cli_bytes(b"{\"a\":1}\n", &[Str::lit("-bc"), Str::lit(".")]);
        assert!(base_c == 0 && short_c == 0 && long_c == 0 && bundle_c == 0);
        assert!(&short_o == &base_o);
        assert!(&long_o == &base_o);
        assert!(&bundle_o == &base_o);
        let (bc, bo, be) = cli_text(
            "{\"a\":1}\n",
            &[Str::lit("-b"), Str::lit("-c"), Str::lit(".")],
        )?;
        assert!(bc == 0 && bo == "{\"a\":1}\n" && be == "");
        let (hc, ho, he) = cli_text("", &[Str::lit("--help")])?;
        assert!(hc == 0 && he == "" && ho.contains("-b, --binary") && ho.contains("no-op"));
        Ok(())
    });
}

#[test]
fn help_documents_every_implemented_flag_without_stale_color_or_indent_claims() {
    rt::testing::check(|| {
        let _layer_77 = rt::sys::MemFs::provide();

        let (hc, ho, he) = cli_text("", &[Str::lit("--help")])?;
        assert!(hc == 0 && he == "");
        assert!(!ho.contains("hjq never does"));
        assert!(ho.contains("(use -- - for a literal -)"));
        assert!(ho.contains("-1 for tabs"));
        for &flag in [
            "-a, --ascii-output",
            "-C, --color-output",
            "-M, --monochrome-output",
            "--seq",
            "--stream",
            "--stream-errors",
            "-L, --library-path DIR",
            "--build-configuration",
        ]
        .iter()
        {
            assert!(ho.contains(flag));
        }
        let parsed: Cli = parse_vec(&vec![
            Str::lit("--ascii-output"),
            Str::lit("--color-output"),
            Str::lit("--monochrome-output"),
            Str::lit("--seq"),
            Str::lit("--stream-errors"),
            Str::lit("--library-path"),
            Str::lit("mods"),
            Str::lit("."),
        ])?;
        assert!(parsed.ascii && parsed.color && parsed.monochrome && parsed.seq);
        assert!(matches!(parsed.input_mode, JsonMode::Errors));
        assert_eq!(parsed.libraries.len() as u64, 1);
        Ok(())
    });
}

/// Runs one command line over raw `stdin` bytes, answering its exit code and raw stdout.
pub(crate) fn cli_bytes(stdin: &[u8], words: &[Str]) -> (u8, Vec<u8>) {
    {
        let _layer_78 = rt::sys::stdio::Capture::provide();
        let _layer_79 = TestHost::provide();

        rt::sys::stdio::Capture::feed(stdin);
        let code: u8 = exec_words(words, DEFAULT_STACK_BYTES);
        (code, rt::sys::stdio::Capture::stdout_bytes())
    }
}

/// Parses a word vector into a `Cli`.
pub(crate) fn parse_vec(words: &Vec<Str>) -> Result<Cli, Fault> {
    parse_args_from(words)
}

/// Runs a word vector over the default stack and answers its exit code.
pub(crate) fn exec_vec(words: &Vec<Str>) -> u8 {
    {
        let _layer_80 = TestHost::provide();

        exec_words(words, DEFAULT_STACK_BYTES)
    }
}

pub(crate) fn parse_layout(words: &Vec<Str>) -> Result<Layout, Fault> {
    {
        let _layer_81 = rt::sys::MemFs::provide();

        Ok(parse_args_from(words)?.layout)
    }
}

#[test]
fn w33zone_host_zone_name_follows_symlinked_tzif_zoneinfo_files() {
    rt::testing::check(|| {
        {
            let _layer_83 = rt::sys::SystemFs::provide();
            let _layer_84 = rt::sys::SystemEnv::provide();
            let _layer_85 = rt::sys::SystemProcess::provide();

            let tmp = rt::TempDir::with_prefix("bjq-tz")?;
            let mut tmp_scope = Scoped::new(tmp, rt::TempDir::close_quiet);
            let tmp = &mut *tmp_scope;
            let dir = rt::TempDir::path(tmp);
            let target = rt::text(&[&dir, &"/est.tzif"]);
            let link = rt::text(&[&dir, &"/localtime"]);
            let dangling = rt::text(&[&dir, &"/dangling"]);
            // Minimal TZif v1: 0 transition times, 1 type (utoff = -18000 = 0xffffb9b0, isdst = 0), "EST\0".
            let tzif: Vec<u8> = vec![
                0x54, 0x5a, 0x69, 0x66, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 4, 0xff, 0xff, 0xb9, 0xb0,
                0, 0, 0x45, 0x53, 0x54, 0,
            ];
            rt::sys::fs::write(&target, &tzif)?;
            let mut mk = rt::sys::command("ln");
            rt::sys::arg(&mut mk, "-s");
            rt::sys::arg(&mut mk, &target);
            rt::sys::arg(&mut mk, &link);
            let _ = rt::sys::process::run_status(&mk)?;
            let mut mk2 = rt::sys::command("ln");
            rt::sys::arg(&mut mk2, "-s");
            rt::sys::arg(&mut mk2, &rt::text(&[&dir, &"/missing"]));
            rt::sys::arg(&mut mk2, &dangling);
            let _ = rt::sys::process::run_status(&mk2)?;
            {
                let _layer_82 = rt::sys::env::Test::provide();

                rt::sys::env::Test::set("TZ", &rt::text(&[&":", &link]));
                assert_eq!(&*host_zone_name(-18000), "EST");
                rt::sys::env::Test::set("TZ", &rt::text(&[&":", &dangling]));
                assert_eq!(&*host_zone_name(-18000), "UTC");
                rt::sys::env::Test::set("TZ", &rt::text(&[&":", &dir]));
                assert_eq!(&*host_zone_name(-18000), "UTC");
                Ok(())
            }
        }
    });
}
