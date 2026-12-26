use crate::support::*;
use heme_jq::cli::{Cli, Show};
use heme_jq::input::Source;
use heme_jq::stream::Cursor;
use heme_jq::time::named_zone;
use std::path::Path;

fn cli_bytes(stdin: impl AsRef<[u8]>, words: impl AsRef<[&'static str]>) -> (i32, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, _) = cli_bytes_in(dir.path(), &[stdin.as_ref()], words.as_ref());
    (code, out)
}

fn is_file(s: &Source, name: &str) -> bool {
    matches!(s, Source::File(p) if p == Path::new(name))
}

/// Spaces per level, and whether a tab replaces them.
type Layout = (usize, bool);
const TABS: Layout = (0, true);

fn spaces(width: usize) -> Layout {
    (width, false)
}

fn layout(c: &Cli) -> Layout {
    if c.fmt.tab {
        TABS
    } else {
        spaces(c.fmt.indent)
    }
}

fn indent(word: &str) -> Result<Layout, Fault> {
    Ok(layout(&parse_args_from(["--indent", word, "."])?))
}

// bjq's command-line contract: how arguments decode, which bytes each output mode writes, and
// what exit status a stream of documents produces. jq 1.7/1.8's own answers are the oracle.

// --- Argument parsing ---

#[test]
fn the_argument_parser_wires_every_flag_and_rejects_unknown_options() {
    big(|| {
        {
            let a = [
                "--compact-output",
                "--raw-output",
                "--sort-keys",
                "--slurp",
                "--null-input",
                "--exit-status",
                "--arg",
                "who",
                "ada",
                "--argjson",
                "n",
                "42",
                ".a",
                "in.json",
            ];
            let cli = parse_args_from(a)?;
            assert!(
                cli.fmt.compact
                    && cli.fmt.style == Style::Raw
                    && cli.fmt.sorted
                    && cli.slurp
                    && cli.null_input
                    && cli.exit_status
            );
            assert!(cli.filter.as_deref() == Some(".a"));
            assert!(cli.vars.iter().filter(|v| v.0 != "ARGS").count() == 2);
            assert!(cli.files.len() == 1 && is_file(&cli.files[0], "in.json"));

            let j = ["--join-output", "--from-file", "q.jq"];
            let clij = parse_args_from(j)?;
            assert!(
                clij.fmt.style == Style::Join
                    && clij.filter_file.as_deref() == Some(Path::new("q.jq"))
            );

            let v = ["-V"];
            assert!(parse_args_from(v)?.show == Show::Version);

            // Empty -f argument still marks have_filter_file so it fails Io instead of silently running `.`
            let ef = ["-f", ""];
            assert!(parse_args_from(ef)?.filter_file.is_some());

            // Unknown --options fail usage (exit 2), while -- lets literal filters pass through
            let bad = ["--bogus"];
            let bad_rc = parse_args_from(bad).err().unwrap().code();
            assert!(bad_rc == 2);

            let bad_c = ["--compact"];
            let bad_c_rc = parse_args_from(bad_c).err().unwrap().code();
            assert!(bad_c_rc == 2);

            let lit = ["--", "--1"];
            let clil = parse_args_from(lit)?;
            assert!(clil.filter.as_deref() == Some("--1"));

            let neg = ["-.a"];
            assert!(parse_args_from(neg)?.filter.as_deref() == Some("-.a"));

            // Bundled short flags, help/version, inline/repeated -f, -f before flag-like name,
            // negative filter before flags, flag-like --arg values, and dangling -f.
            let help_a = ["-h"];
            let help_b = ["-ch"];
            assert!(parse_args_from(help_a)?.show == Show::Help);
            assert!(parse_args_from(help_b)?.show == Show::Help);
            let neg_c = ["-.a", "-c", "in.json"];
            let cn = parse_args_from(neg_c)?;
            assert!(
                cn.fmt.compact
                    && cn.filter.as_deref() == Some("-.a")
                    && cn.files.len() == 1
                    && is_file(&cn.files[0], "in.json")
            );
            let f_lit = ["-cf", "--arg", "in.json"];
            let cfl = parse_args_from(f_lit)?;
            assert!(
                cfl.fmt.compact
                    && cfl.filter_file.as_deref() == Some(Path::new("--arg"))
                    && cfl.files.len() == 1
            );
            let f_rep = ["-fa.jq", "--from-file=b.jq"];
            assert!(parse_args_from(f_rep)?.filter_file.as_deref() == Some(Path::new("b.jq")));
            let arg_h = ["--arg", "x", "-h", "--argjson", "n", "-42", "."];
            let cah = parse_args_from(arg_h)?;
            assert!(
                cah.show == Show::Run
                    && cah.vars.iter().filter(|v| v.0 != "ARGS").count() == 2
                    && cah.filter.as_deref() == Some(".")
            );
            let dangle = [".", "-f"];
            let d_rc = parse_args_from(dangle).err().unwrap().code();
            assert!(d_rc == 2);
            let bad_eq = ["--compact-output=true"];
            let eq_rc = parse_args_from(bad_eq).err().unwrap().code();
            assert!(eq_rc == 2);
        }
        Ok(())
    })
}

#[test]
fn a_repeated_arg_keeps_the_first_value_in_args_named_and_the_variable() {
    big(|| {
        {
            let (code, out, _) = cli_text(
                "",
                [
                    "-n",
                    "-c",
                    "[$x, $ARGS.named]",
                    "--arg",
                    "x",
                    "1",
                    "--arg",
                    "x",
                    "2",
                ],
            )?;
            assert!(code == 0 && out == "[\"1\",{\"x\":\"1\"}]\n");
        }
        Ok(())
    })
}

// --- Layout flags ---

#[test]
fn layout_flags_and_argument_parsing_errors_match_jq() {
    big(|| {
        // --indent reads like jq's: `-1` is a tab, `0` and `-0` are zero spaces, `+2` and `07` are
        // widths, and anything else -- a bare sign, a word, a width past 7, or a digit run long
        // enough to overflow -- is the same refusal (exit 2), never a tab and never a trap.
        assert!(indent("4")? == spaces(4));
        assert!(indent("+2")? == spaces(2));
        assert!(indent("07")? == spaces(7));
        assert!(indent("-1")? == TABS);
        assert!(indent("0")? == spaces(0));
        assert!(indent("-0")? == spaces(0));
        for bad in ["", "abc", "-", "+", "8", "-2", "999999999999999999999999"] {
            let f = indent(bad).err().unwrap();
            assert!(f.kind == Kind::Usage);
            assert!(f.msg == "--indent takes a number between -1 and 7");
        }

        // The flags reach the run's layout, in argv order: the last one given wins.
        {
            let cli4 = parse_args_from(["--indent", "4", "."])?;
            assert!(layout(&cli4) == spaces(4));
            let clit = parse_args_from(["--tab", "."])?;
            assert!(layout(&clit) == TABS);
            let cliff = parse_args_from(["--indent", "-1", "."])?;
            assert!(layout(&cliff) == TABS);
            let cli0 = parse_args_from(["--indent", "0", "."])?;
            assert!(layout(&cli0) == spaces(0));
            let cli_ti = parse_args_from(["--tab", "--indent", "4", "."])?;
            assert!(layout(&cli_ti) == spaces(4));
            let cli_it = parse_args_from(["--indent", "4", "--tab", "."])?;
            assert!(layout(&cli_it) == TABS);

            // Four spaces and a tab per level, matching jq 1.7.
            let v = decode_strict_str(r#"{"a":[1,2]}"#)?;
            let wide = Format {
                indent: 4,
                ..Format::default()
            };
            assert!(text_of(&v, &wide) == "{\n    \"a\": [\n        1,\n        2\n    ]\n}");
            let tabs = Format {
                tab: true,
                ..Format::default()
            };
            assert!(text_of(&v, &tabs) == "{\n\t\"a\": [\n\t\t1,\n\t\t2\n\t]\n}");

            // A refused flag names itself, and so does a flag left without its value.
            let f = parse_args_from(["--foo", "."]).err().unwrap();
            assert!(f.msg == "unknown flag '--foo'" && f.kind == Kind::Usage);
            assert!(
                parse_args_from(["--indent"]).err().unwrap().msg == "flag '--indent' needs a value"
            );
            assert!(
                parse_args_from(["--indent=", "."]).err().unwrap().msg
                    == "--indent takes a number between -1 and 7"
            );
        }

        // A missing function is named the way jq names it, at the arity the source spells.
        let f = parse_query("nosuch_builtin(.)").err().unwrap();
        assert!(f.kind == Kind::Compile && f.msg == "nosuch_builtin/1 is not defined");
        assert!(parse_query("nosuch").err().unwrap().msg == "nosuch/0 is not defined");

        // A parse error points at its line and column, counted from the start of the input.
        let mut ctx = make_test_ctx(".")?;
        let f = feed(&mut ctx, &mut Cursor::new(), b"{\"a\":1}\n[1,]", true)
            .err()
            .unwrap();
        assert!(f.kind == Kind::Parse);
        assert!(f.msg == "Expected another array element at line 2, column 4");
        Ok(())
    })
}

#[test]
fn a_value_option_s_next_word_is_never_a_layout_flag() {
    big(|| {
        // `-f --tab` reads a filter whose file is named `--tab`; the layout keeps jq's two spaces.
        let short = ["-f", "--tab", "."];
        assert!(layout(&parse_args_from(short)?) == spaces(2));
        let long = ["--from-file", "--tab", "."];
        assert!(layout(&parse_args_from(long)?) == spaces(2));
        let bundle = ["-nf", "--tab", "."];
        assert!(layout(&parse_args_from(bundle)?) == spaces(2));
        // A value option after a real layout flag does not erase it, and vice versa.
        let after4 = ["--indent", "4", "-f", "--tab"];
        assert!(layout(&parse_args_from(after4)?) == spaces(4));
        let tab_first = ["--tab", "-f", "--indent"];
        assert!(layout(&parse_args_from(tab_first)?) == TABS);
        // `--indent` as a value is skipped whole, so the `4` that follows is not read as its width.
        let hidden = ["-f", "--indent", "4", "."];
        assert!(layout(&parse_args_from(hidden)?) == spaces(2));
        Ok(())
    })
}

#[test]
fn indent_0_writes_zero_indentation_lines_tab_indent_order_decides_and_bad_widths_exit_2() {
    big(|| {
        {
            let json = r#"{"a":[1],"b":2}"#;
            // jq's --indent 0 is a multi-line document with no indentation -- not -c's one line.
            let (c0, o0, _) = cli_text(json, ["--indent", "0", "."])?;
            assert!(c0 == 0 && o0 == "{\n\"a\": [\n1\n],\n\"b\": 2\n}\n");
            // ... and -c is still the one-line layout.
            let (cc, oc, _) = cli_text(json, ["-c", "--indent", "0", "."])?;
            assert!(cc == 0 && oc == "{\"a\":[1],\"b\":2}\n");
            let (c4, o4, _) = cli_text(json, ["--indent", "4", "."])?;
            assert!(c4 == 0 && o4 == "{\n    \"a\": [\n        1\n    ],\n    \"b\": 2\n}\n");
            // The last of --tab/--indent wins, in either order.
            let (_, ti, _) = cli_text(json, ["--tab", "--indent", "4", "."])?;
            assert!(ti == o4);
            let (_, it, _) = cli_text(json, ["--indent", "4", "--tab", "."])?;
            assert!(it == "{\n\t\"a\": [\n\t\t1\n\t],\n\t\"b\": 2\n}\n");
            let (_, zt, _) = cli_text("[1]", ["--tab", "--indent", "0", "."])?;
            assert!(zt == "[\n1\n]\n");
            let (_, tz, _) = cli_text("[1]", ["--indent", "0", "--tab", "."])?;
            assert!(tz == "[\n\t1\n]\n");
            // -0 is zero spaces (not a tab) and -1 is a tab.
            let (_, neg0, _) = cli_text("[1]", ["--indent", "-0", "."])?;
            assert!(neg0 == "[\n1\n]\n");
            let (_, neg1, _) = cli_text("[1]", ["--indent", "-1", "."])?;
            assert!(neg1 == "[\n\t1\n]\n");
            // A bare sign, a word, a width past 7 and an overflowing digit run are all exit 2 --
            // never a tab, never a trap.
            for bad in ["-", "+", "abc", "8", "-2", "", "999999999999999999999999"] {
                let (code, out, err) = cli_text("[1]", ["--indent", bad, "."])?;
                assert!(code == 2 && out == "");
                assert!(err.contains("--indent takes a number between -1 and 7"));
            }
        }
        Ok(())
    })
}

// --- Named bindings, files and BOM ---

#[test]
fn args_jsonargs_and_named_bindings_build_args_like_jq() {
    big(|| {
        {
            let (acode, aout, _) = cli_text("", ["-n", "-c", "$ARGS", "--args", "a", "b"])?;
            assert!(acode == 0 && aout == "{\"positional\":[\"a\",\"b\"],\"named\":{}}\n");
            let (jcode, jout, _) =
                cli_text("", ["-n", "-c", "$ARGS", "--jsonargs", "null", "[1]"])?;
            assert!(jcode == 0 && jout == "{\"positional\":[null,[1]],\"named\":{}}\n");
            let (ncode, nout, _) = cli_text(
                "",
                [
                    "-n",
                    "-c",
                    "$ARGS",
                    "--arg",
                    "x",
                    "hi",
                    "--argjson",
                    "n",
                    "3",
                ],
            )?;
            assert!(ncode == 0 && nout == "{\"positional\":[],\"named\":{\"x\":\"hi\",\"n\":3}}\n");
            let (mcode, mout, _) = cli_text(
                "",
                [
                    "-n",
                    "-c",
                    "$ARGS.positional, $ARGS.named",
                    "--args",
                    "--arg",
                    "v",
                    "z",
                    "p",
                    "q",
                ],
            )?;
            assert!(mcode == 0 && mout == "[\"p\",\"q\"]\n{\"v\":\"z\"}\n");
        }
        Ok(())
    })
}

#[test]
fn slurpfile_and_rawfile_bind_parsed_values_and_whole_text() {
    big(|| {
        let td = tempfile::tempdir()?;
        {
            std::fs::write(td.path().join("s.json"), "1\n{\"x\":2}\n")?;
            std::fs::write(td.path().join("t.txt"), "x\ny")?;
            let (code, out, _) = cli_text_in(
                td.path(),
                "",
                [
                    "-n",
                    "-c",
                    "[$a, $r]",
                    "--slurpfile",
                    "a",
                    "s.json",
                    "--rawfile",
                    "r",
                    "t.txt",
                ],
            )?;
            assert!(code == 0 && out == "[[1,{\"x\":2}],\"x\\ny\"]\n");
            let (acode, aout, _) = cli_text_in(
                td.path(),
                "",
                ["-n", "-c", "$ARGS", "--slurpfile", "a", "s.json"],
            )?;
            assert!(acode == 0 && aout == "{\"positional\":[],\"named\":{\"a\":[1,{\"x\":2}]}}\n");
            let (miss_code, _, miss_err) =
                cli_text_in(td.path(), "", ["-n", "--slurpfile", "a", "nope.json", "."])?;
            assert!(miss_code == 2 && miss_err != "");
            let (raw_miss, _, raw_err) =
                cli_text_in(td.path(), "", ["-n", "--rawfile", "r", "nope.txt", "."])?;
            assert!(raw_miss == 2 && raw_err != "");
        }
        Ok(())
    })
}

#[test]
fn slurpfile_and_argjson_strip_a_single_leading_bom() {
    big(|| {
        let td = tempfile::tempdir()?;
        {
            let bom_one = [239, 187, 191, 49, 10];
            std::fs::write(td.path().join("bom_one.json"), bom_one)?;
            let bom_empty = [239, 187, 191];
            std::fs::write(td.path().join("bom_empty.json"), bom_empty)?;
            let bom_two = [239, 187, 191, 49, 10, 239, 187, 191, 50, 10];
            std::fs::write(td.path().join("bom_two.json"), bom_two)?;

            let (c1, o1, e1) = cli_text_in(
                td.path(),
                "",
                ["-nc", "--slurpfile", "a", "bom_one.json", "$a"],
            )?;
            assert!(c1 == 0 && o1 == "[1]\n" && e1 == "");

            let (c2, o2, e2) = cli_text_in(
                td.path(),
                "",
                ["-nc", "--slurpfile", "a", "bom_empty.json", "$a"],
            )?;
            assert!(c2 == 0 && o2 == "[]\n" && e2 == "");

            let (c3, _, _) = cli_text_in(
                td.path(),
                "",
                ["-nc", "--slurpfile", "a", "bom_two.json", "$a"],
            )?;
            assert!(c3 == 2);

            let (c4, o4, e4) =
                cli_text_in(td.path(), "", ["-nc", "--argjson", "a", "\u{feff}1", "$a"])?;
            assert!(c4 == 0 && o4 == "1\n" && e4 == "");

            // `--rawfile` keeps the BOM bytes verbatim (matches jq).
            let (c5, o5, e5) = cli_text_in(
                td.path(),
                "",
                ["-nc", "--rawfile", "a", "bom_one.json", "$a"],
            )?;
            assert!(c5 == 0 && o5 == "\"\u{feff}1\\n\"\n" && e5 == "");
        }
        Ok(())
    })
}

#[test]
fn cli_arg_argjson_and_e_track_variables_and_exit_status() {
    big(|| {
        let args1 = [
            "-c",
            "-e",
            "--arg",
            "name",
            "kit",
            "--argjson",
            "n",
            "41",
            "{who: $name, next: ($n + 1)}",
        ];
        let cli1 = parse_args_from(args1)?;
        assert!(
            cli1.fmt.compact
                && cli1.exit_status
                && cli1.vars.iter().filter(|v| v.0 != "ARGS").count() == 2
        );
        let ast1 = parse_with(&cli1.filter.unwrap(), cli1.vars)?;
        assert!(to_json_text(&eval(ast1, Value::Null)?[0]) == r#"{"who":"kit","next":42}"#);

        // Bad --argjson fails as Usage (exit code 2); undefined var fails as Compile (exit code 3).
        let bad_aj = ["--argjson", "x", "{bad", "."];
        let aj_code = parse_args_from(bad_aj).err().unwrap().code();
        assert!(aj_code == 2);
        let undef_code = run_filter("$missing", "null", true).err().unwrap().code();
        assert!(undef_code == 3);

        // Exit-status state on Ctx matches jq -e: truthy -> 0, false/null -> 1, empty -> 4.
        {
            let mut ct = make_test_ctx(".x")?;
            let d_true = r#"{"x":1}"#;
            document(&mut ct, d_true.as_bytes())?;
            assert!(ct.out.produced && ct.out.truthy);

            let mut cf = make_test_ctx(".x")?;
            let d_false = r#"{"x":false}"#;
            document(&mut cf, d_false.as_bytes())?;
            assert!(cf.out.produced && !cf.out.truthy);

            let mut cn = make_test_ctx(".x")?;
            let d_null = r#"{"x":null}"#;
            document(&mut cn, d_null.as_bytes())?;
            assert!(cn.out.produced && !cn.out.truthy);

            let mut ce = make_test_ctx("empty")?;
            document(&mut ce, d_true.as_bytes())?;
            assert!(!ce.out.produced);
        }
        Ok(())
    })
}

#[test]
fn the_bom_gate_restarts_for_every_input_file() {
    big(|| {
        let td = tempfile::tempdir()?;
        {
            // An empty File 1 settles nothing: File 2's leading BOM is still stripped like jq.
            std::fs::write(td.path().join("empty.json"), "")?;
            std::fs::write(td.path().join("bom.json"), "\u{feff}{\"a\":1}")?;
            let (code, out, _) = cli_text_in(td.path(), "", ["-c", ".", "empty.json", "bom.json"])?;
            assert!(code == 0 && out == "{\"a\":1}\n");
        }
        Ok(())
    })
}

// --- Input modes and output flags ---

#[test]
fn v_names_bjq_0_1_2_and_e_reports_the_last_value_s_truth() {
    big(|| {
        {
            let (vcode, vout, verr) = cli_text("", ["-V"])?;
            assert!(vcode == 0 && vout == heme_jq::cli::VERSION && verr == "");
            let (shcode, shout, _) = cli_text("", ["--version"])?;
            assert!(shcode == 0 && shout == heme_jq::cli::VERSION);
            // Help, version, and build-configuration skip option payload decoding only for later arguments.
            let (va_c, va_o, va_e) = cli_text("", ["--version", "--argjson", "x", "{"])?;
            assert!(va_c == 0 && va_o == heme_jq::cli::VERSION && va_e == "");
            let (vi_c, vi_o, vi_e) = cli_text("", ["-V", "--indent", "9"])?;
            assert!(vi_c == 0 && vi_o == heme_jq::cli::VERSION && vi_e == "");
            let (vj_c, vj_o, vj_e) = cli_text("", ["--version", ".", "--jsonargs", "{"])?;
            assert!(vj_c == 0 && vj_o == heme_jq::cli::VERSION && vj_e == "");
            let (vs_c, vs_o, vs_e) = cli_text("", ["--version", "--slurpfile", "x", "/nope"])?;
            assert!(vs_c == 0 && vs_o == heme_jq::cli::VERSION && vs_e == "");
            let (ha_c, ha_o, ha_e) = cli_text("", ["--help", "--argjson", "x", "{"])?;
            assert!(ha_c == 0 && ha_o.starts_with("hjq - ") && ha_e == "");
            let (hi_c, hi_o, hi_e) = cli_text("", ["-h", "--indent", "9"])?;
            assert!(hi_c == 0 && hi_o.starts_with("hjq - ") && hi_e == "");
            let (hr_c, hr_o, hr_e) = cli_text("", ["--help", "--rawfile", "x", "/nope"])?;
            assert!(hr_c == 0 && hr_o.starts_with("hjq - ") && hr_e == "");
            let (bc_c, bc_o, bc_e) = cli_text(
                "",
                [
                    "--build-configuration",
                    "--argjson",
                    "x",
                    "{",
                    "--indent",
                    "9",
                ],
            )?;
            assert!(bc_c == 0 && bc_o == heme_jq::cli::BUILD && bc_e == "");
            let (vd_c, vd_o, vd_e) =
                cli_text("", ["--arg", "x", "1", "--argjson", "x", "{", "--version"])?;
            assert!(vd_c == 0 && vd_o == heme_jq::cli::VERSION && vd_e == "");
            // Invalid flags or missing arg files before --version/--help/--build-configuration still fail (exit 2).
            let before_bad: [&[&str]; 12] = [
                &["--indent", "9", "--version"],
                &["--indent", "9", "-V"],
                &["--indent", "9", "--help"],
                &["--indent", "9", "-h"],
                &["--indent", "9", "--build-configuration"],
                &["--argjson", "x", "{", "--version"],
                &["--argjson", "x", "{", "--help"],
                &["--argjson", "x", "{", "--build-configuration"],
                &[".", "--jsonargs", "{", "--version"],
                &[".", "--jsonargs", "{", "--help"],
                &["--slurpfile", "x", "/nope", "--version"],
                &["--rawfile", "x", "/nope", "--help"],
            ];
            for bad_args in before_bad {
                let (rc, out, _) = cli_text("", bad_args)?;
                assert!(rc == 2 && out == "");
            }
            // First of --version/--help wins in argument order, matching jq.
            let (vh_c, vh_o, _) = cli_text("", ["--version", "--help"])?;
            assert!(vh_c == 0 && vh_o == heme_jq::cli::VERSION);
            let (hv_c, hv_o, _) = cli_text("", ["--help", "--version"])?;
            assert!(hv_c == 0 && hv_o.starts_with("hjq - "));
            let (t_code, _, _) = cli_text("", ["-n", "-e", "1"])?;
            assert!(t_code == 0);
            let (z_code, _, _) = cli_text("", ["-n", "-e", "0"])?;
            assert!(z_code == 0);
            let (f_code, _, _) = cli_text("", ["-n", "-e", "false"])?;
            assert!(f_code == 1);
            let (n_code, _, _) = cli_text("", ["-n", "-e", "null"])?;
            assert!(n_code == 1);
            let (e_code, _, _) = cli_text("", ["-n", "-e", "empty"])?;
            assert!(e_code == 4);
        }
        Ok(())
    })
}

#[test]
fn r_reads_lines_keeps_cr_and_replaces_invalid_utf_8() {
    big(|| {
        {
            let (code, out, _) = cli_text("a\nb c\n\n", ["-R", "-c", "."])?;
            assert!(code == 0 && out == "\"a\"\n\"b c\"\n\"\"\n");
            let (scode, sout, _) = cli_text("a\nb c\n\n", ["-R", "-s", "-c", "."])?;
            assert!(scode == 0 && sout == "\"a\\nb c\\n\\n\"\n");
            let (_, cr_out, _) = cli_text("a\r\nb\r\n", ["-R", "-c", "."])?;
            assert!(cr_out == "\"a\\r\"\n\"b\\r\"\n");
            let (empty_code, empty_out, _) = cli_text("", ["-R", "-c", "."])?;
            assert!(empty_code == 0 && empty_out == "");
            let (bad_code, bad_out) = cli_bytes([255, 10], ["-R", "-c", "."]);
            assert!(bad_code == 0 && bad_out == [34, 239, 191, 189, 34, 10]);
        }
        Ok(())
    })
}

#[test]
fn raw_output0_nul_terminates_values_and_refuses_a_nul_inside_one() {
    big(|| {
        {
            let (code, out) = cli_bytes(r#""a""#, ["--raw-output0", "."]);
            assert!(code == 0 && out == [97, 0]);
            let (two_code, two_out) = cli_bytes(r#"["a","b"]"#, ["--raw-output0", ".[]"]);
            assert!(two_code == 0 && two_out == [97, 0, 98, 0]);
            let (bad_code, bad_out) = cli_bytes(r#""a\u0000b""#, ["--raw-output0", "."]);
            assert!(bad_code == 5 && bad_out.is_empty());
        }
        Ok(())
    })
}

#[test]
fn r_streams_across_files_s_map_keeps_its_fast_plan_and_args_is_protected() {
    big(|| {
        let td = tempfile::tempdir()?;
        {
            std::fs::write(td.path().join("f1.txt"), "a\nb")?;
            std::fs::write(td.path().join("f2.txt"), "c\nd\n")?;
            // One stream across both files: the unterminated "b" joins the next file's "c".
            let (code, out, _) = cli_text_in(td.path(), "", ["-R", "-c", ".", "f1.txt", "f2.txt"])?;
            assert!(code == 0 && out == "\"a\"\n\"bc\"\n\"d\"\n");
            // -R -s concatenates every file into one string.
            let (scode, sout, _) =
                cli_text_in(td.path(), "", ["-R", "-s", "-c", ".", "f1.txt", "f2.txt"])?;
            assert!(scode == 0 && sout == "\"a\\nbc\\nd\\n\"\n");
            let (lcode, lout, _) = cli_text_in(
                td.path(),
                "",
                ["-R", "-s", "-c", "length", "f1.txt", "f2.txt"],
            )?;
            assert!(lcode == 0 && lout == "7\n");
            // `--arg ARGS` adds to ARGS.named but never replaces the built-in object.
            let (acode, aout, _) =
                cli_text_in(td.path(), "", ["-n", "-c", "$ARGS", "--arg", "ARGS", "foo"])?;
            assert!(acode == 0 && aout == "{\"positional\":[],\"named\":{\"ARGS\":\"foo\"}}\n");
            let (ncode, nout, _) = cli_text_in(
                td.path(),
                "",
                ["-n", "-c", "$ARGS.named.ARGS", "--arg", "ARGS", "foo"],
            )?;
            assert!(ncode == 0 && nout == "\"foo\"\n");
            // Slurped folds keep answering through the streaming plan.
            let (mcode, mout, _) = cli_text_in(
                td.path(),
                r#"{"a":1}{"a":2}"#,
                ["-s", "-c", "map(.a) | length"],
            )?;
            assert!(mcode == 0 && mout == "2\n");
            let (fcode, fout, _) =
                cli_text_in(td.path(), r#"{"a":1}{"a":2}"#, ["-s", "-c", "[.[] | .a]"])?;
            assert!(fcode == 0 && fout == "[1,2]\n");
        }
        Ok(())
    })
}

#[test]
fn raw_output0_keeps_its_nul_terminator_with_j_and_r() {
    big(|| {
        {
            let text = r#""a" "b""#;
            let (jcode, jout) = cli_bytes(text, ["--raw-output0", "-j", "."]);
            assert!(jcode == 0 && String::from_utf8_lossy(&jout) == "a\u{0}b\u{0}");
            let (rcode, rout) = cli_bytes(text, ["--raw-output0", "-r", "."]);
            assert!(rcode == 0 && String::from_utf8_lossy(&rout) == "a\u{0}b\u{0}");
            let (ccode, cout) = cli_bytes(text, ["--raw-output0", "."]);
            assert!(ccode == 0 && String::from_utf8_lossy(&cout) == "a\u{0}b\u{0}");
        }
        Ok(())
    })
}

#[test]
fn a_leading_utf_8_bom_is_stripped_once() {
    big(|| {
        {
            let (code, out, _) = cli_text("\u{feff}{\"a\":1}", ["-c", "."])?;
            assert!(code == 0 && out == "{\"a\":1}\n");

            // Only the very start of the input: a BOM between documents is a parse error.
            let (mcode, mout, _) = cli_text("{\"a\":1} \u{feff}{\"b\":2}", ["-c", "."])?;
            assert!(mcode == 5 && mout == "{\"a\":1}\n");

            // A lone EF prefix that ends the input is just an empty document.
            let (ecode, eout, _) = cli_text("\u{feff}", ["-c", "."])?;
            assert!(ecode == 0 && eout == "");

            // -R is raw bytes: the BOM stays inside the line.
            let (rcode, rout, _) = cli_text("\u{feff}a", ["-R", "-c", "."])?;
            assert!(rcode == 0 && rout == "\"\u{feff}a\"\n");
        }
        Ok(())
    })
}

// --- Document streams and exit status ---

#[test]
fn one_failing_document_does_not_abort_the_stream_and_the_last_document_decides() {
    big(|| {
        {
            // jq reports each failing document on stderr and still evaluates the next one.
            let (code, out, err) = cli_text("1 2 {\"a\":3}\n", ["-c", ".[]"])?;
            assert!(code == 0);
            assert!(out == "3\n");
            assert!(
                err == "jq: error (at <stdin>:1): Cannot iterate over number (1)\njq: error (at <stdin>:1): Cannot iterate over number (2)\n"
            );

            // With -e the status is the same: the last document succeeded and made a value.
            let (ecode, eout, _) = cli_text("1 2 {\"a\":3}\n", ["-c", "-e", ".[]"])?;
            assert!(ecode == 0 && eout == "3\n");

            // A last document that fails keeps jq's 5, with or without -e.
            let (lcode, lout, _) = cli_text("{\"a\":3} 1\n", ["-c", ".[]"])?;
            assert!(lcode == 5 && lout == "3\n");
            let (lecode, _, _) = cli_text("{\"a\":3} 1\n", ["-c", "-e", ".[]"])?;
            assert!(lecode == 5);

            // A last document that succeeds with no output clears the earlier error: 0 without -e,
            // 4 with it (jq's "no output at all").
            let (ncode, nout, _) = cli_text("1 []\n", ["-c", ".[]"])?;
            assert!(ncode == 0 && nout == "");
            let (necode, _, _) = cli_text("1 []\n", ["-c", "-e", ".[]"])?;
            assert!(necode == 4);

            // Every document failing still ends at 5.
            let (acode, _, _) = cli_text("1 2 3\n", ["-c", ".[]"])?;
            assert!(acode == 5);
        }
        Ok(())
    })
}

#[test]
fn a_fast_path_hit_clears_an_earlier_document_s_failure() {
    big(|| {
        {
            // doc 1 fails, doc 2 takes the fast path: the last document decides, so the exit is 0.
            let (acode, aout, aerr) = cli_text("1\n{\"a\":3}\n", ["-c", ".a"])?;
            assert!(acode == 0 && aout == "3\n");
            assert!(aerr == "jq: error (at <stdin>:1): Cannot index number with string (\"a\")\n");

            let (icode, iout, ierr) = cli_text("1 [3]\n", ["-c", ".[]"])?;
            assert!(icode == 0 && iout == "3\n");
            assert!(ierr == "jq: error (at <stdin>:1): Cannot iterate over number (1)\n");
        }
        Ok(())
    })
}

#[test]
fn an_uncaught_error_payload_never_leaks_into_the_next_document() {
    big(|| {
        {
            // doc 1's error({\"a\":1}) is reported and dropped; doc 2's internal 1/0 fault must
            // still hand `catch` its message string, not doc 1's object.
            let (code, out, err) = cli_text(
                "1\nnull\n",
                [
                    "-c",
                    r#"if . == 1 then error({"a":1}) else try (1/0) catch type end"#,
                ],
            )?;
            assert!(code == 0 && out == "\"string\"\n");
            assert!(err != "");
        }
        Ok(())
    })
}

#[test]
fn a_fault_after_some_values_keeps_them_on_stdout() {
    big(|| {
        {
            let (ncode, nout, nerr) = cli_text("", ["-n", "1, (1/0)"])?;
            assert!(ncode == 5 && nout == "1\n" && nerr != "");
            let (ucode, uout, _) = cli_text("", ["-n", "--unbuffered", "1, (1/0)"])?;
            assert!(ucode == 5 && uout == "1\n");
            // A pipe's left side finishes first, then the error lands after its values.
            let (pcode, pout, _) = cli_text("7", ["-c", "., 2, (1/0)"])?;
            assert!(pcode == 5 && pout == "7\n2\n");
            // -s streams its one array's values too.
            let (scode, sout, _) = cli_text("1 2", ["-s", "-c", ".[], (1/0)"])?;
            assert!(scode == 5 && sout == "1\n2\n");
        }
        Ok(())
    })
}

#[test]
fn a_generator_fault_keeps_the_values_it_already_made() {
    big(|| {
        {
            // jq writes each top-level generator's values as it makes them, so the values before a
            // fault stay on stdout and the error still exits 5.
            let (ccode, cout, cerr) = cli_text("", ["-n", "-c", "(1,(1/0)) | ."])?;
            assert!(ccode == 5 && cout == "1\n" && cerr != "");
            let (rcode, rout, _) = cli_text(
                "",
                ["-n", "-c", "range(3) | if .==2 then 1/0 else . end | .+10"],
            )?;
            assert!(rcode == 5 && rout == "10\n11\n");
            let (bcode, bout, _) = cli_text("", ["-n", "-c", "1 as $x | $x,(1/0)"])?;
            assert!(bcode == 5 && bout == "1\n");
            let (dcode, dout, _) = cli_text("", ["-n", "-c", "def f: 1,(1/0); f"])?;
            assert!(dcode == 5 && dout == "1\n");
            let (icode, iout, _) = cli_text("", ["-n", "-c", "if true then 1,(1/0) else 2 end"])?;
            assert!(icode == 5 && iout == "1\n");
            // The same query over an input document, and one replay through the slurp array.
            let (pcode, pout, _) = cli_text("7", ["-c", "., 2, (1/0)"])?;
            assert!(pcode == 5 && pout == "7\n2\n");
            let (scode, sout, _) = cli_text("1 2", ["-s", "-c", ".[], (1/0)"])?;
            assert!(scode == 5 && sout == "1\n2\n");
        }
        Ok(())
    })
}

#[test]
fn a_faulting_document_forgets_e_s_witness() {
    big(|| {
        {
            // Doc 1 writes 1 and then faults; jq drops that witness, so doc 2 making nothing exits 4.
            let (ncode, nout, nerr) = cli_text(
                "1\n2\n",
                ["-c", "-e", "if .==1 then 1, (1/0) else empty end"],
            )?;
            assert!(ncode == 4 && nout == "1\n" && nerr != "");
            // A later value restores the witness: 2 is truthy (0), false is 1.
            let (lcode, lout, _) =
                cli_text("1\n2\n", ["-c", "-e", "if .==1 then 1, (1/0) else 2 end"])?;
            assert!(lcode == 0 && lout == "1\n2\n");
            let (fcode, fout, _) = cli_text(
                "1\n2\n",
                ["-c", "-e", "if .==1 then 1, (1/0) else false end"],
            )?;
            assert!(fcode == 1 && fout == "1\nfalse\n");
            // Without -e the last document still succeeds, so a runtime error is not the status.
            let (pcode, pout, _) =
                cli_text("1\n2\n", ["-c", "if .==1 then 1, (1/0) else empty end"])?;
            assert!(pcode == 0 && pout == "1\n");
            // -R lines follow the same rule.
            let (rcode, rout, _) = cli_text(
                "1\n2\n",
                ["-R", "-e", r#"if .=="1" then "x", (1/0) else empty end"#],
            )?;
            assert!(rcode == 4 && rout == "\"x\"\n");
        }
        Ok(())
    })
}

#[test]
fn stdin_dash_literal_help_version_and_exit_codes_match_jq() {
    big(|| {
        {
            let stdin_cli = parse_args_from([".", "-"])?;
            assert!(stdin_cli.files.len() == 1 && matches!(stdin_cli.files[0], Source::Stdin));

            let lit_cli = parse_args_from([".", "--", "-"])?;
            assert!(lit_cli.files.len() == 1 && is_file(&lit_cli.files[0], "-"));

            let both_cli = parse_args_from([".", "-", "--", "-"])?;
            assert!(both_cli.files.len() == 2);
            assert!(matches!(both_cli.files[0], Source::Stdin));
            assert!(is_file(&both_cli.files[1], "-"));

            let ff_cli = parse_args_from(["-f", "q.jq", "-", "--", "-"])?;
            assert!(ff_cli.filter_file.is_some() && ff_cli.files.len() == 2);
            assert!(matches!(ff_cli.files[0], Source::Stdin));
            assert!(is_file(&ff_cli.files[1], "-"));

            let all_lit = parse_args_from(["--", ".", "-"])?;
            assert!(all_lit.filter.as_deref() == Some(".") && all_lit.files.len() == 1);
            assert!(is_file(&all_lit.files[0], "-"));

            assert!(parse_args_from(["-h"])?.show == Show::Help);
            assert!(parse_args_from(["--help"])?.show == Show::Help);
            assert!(parse_args_from(["-V"])?.show == Show::Version);
            assert!(parse_args_from(["--version"])?.show == Show::Version);
            let dash_h = parse_args_from(["--", "-h"])?;
            assert!((dash_h.show == Show::Run) && dash_h.filter.as_deref() == Some("-h"));
            let dash_v = parse_args_from(["--", "--version"])?;
            assert!((dash_v.show == Show::Run) && dash_v.filter.as_deref() == Some("--version"));
            let (dv_c, dv_o, _) = cli_text("", ["--", "--version"])?;
            assert!(dv_c == 3 && dv_o == "");
        }

        {
            let td = tempfile::Builder::new().prefix("bjq_cli").tempdir()?;
            let dir = td.path().display();
            let (ok_file, sub_dir) = (&*format!("{dir}/ok.json"), &*format!("{dir}/sub"));
            let nul_filter = &*format!("{dir}/nul.jq");
            std::fs::write(ok_file, "{\"a\":1}\n")?;
            std::fs::create_dir_all(sub_dir)?;
            std::fs::write(nul_filter, [46, 0, 120])?;
            let exec = |words: &[&str]| exec_words(words, Sink::Null);

            assert!(exec(&["-h"]) == 0);
            assert!(exec(&["-V"]) == 0);
            assert!(exec(&[".", "-"]) == 0);
            assert!(exec(&["-e", ".", "-"]) == 4);
            assert!(exec(&[".a", ok_file]) == 0);
            assert!(exec(&["--bogus"]) == 2);
            assert!(exec(&[".", &*format!("{dir}/missing.json")]) == 2);
            assert!(exec(&[".", sub_dir]) == 2);
            assert!(exec(&["-f", &*format!("{dir}/missing.jq")]) == 2);
            assert!(exec(&["-n", "["]) == 3);
            assert!(exec(&["-n", "-f", nul_filter]) == 3);
            assert!(exec(&["-n", "1/0"]) == 5);
        }

        // A reader that closes the pipe is a failed write: jq exits 2 (only help is best-effort).
        // A full disk fails every write; only help ignores it (jq prints help best-effort).
        for sink in [Sink::BrokenPipe, Sink::Full] {
            assert!(exec_words(&["-h"], sink) == 0);
            assert!(exec_words(&["-V"], sink) == 2);
            assert!(exec_words(&["-n", "1"], sink) == 2);
        }
        Ok(())
    })
}

#[test]
fn multi_file_missing_input_continues_and_exits_2() {
    big(|| {
        let td = tempfile::Builder::new().prefix("bjq_multi_io").tempdir()?;
        let dir = td.path().display();
        let (ok_file, str_file) = (&*format!("{dir}/ok.json"), &*format!("{dir}/str.json"));
        let (missing, deep_file) = (
            &*format!("{dir}/missing.json"),
            &*format!("{dir}/deep.json"),
        );
        std::fs::write(ok_file, "{\"a\":1}\n")?;
        std::fs::write(str_file, "\"hi\"\n")?;
        std::fs::write(deep_file, "[".repeat(200) + &"]".repeat(200))?;
        let exec = |words: &[&str]| exec_words(words, Sink::Null);

        // Missing file + valid file: reports error, continues processing valid file, exits 2.
        assert!(exec(&["-c", ".a", missing, ok_file]) == 2);
        assert!(exec(&["-e", ".a", missing, ok_file]) == 2);
        assert!(exec(&["-s", ".", missing, ok_file]) == 2);
        assert!(exec(&["-s", "map(.a)", missing, str_file]) == 2);
        assert!(exec(&["-s", "map(.a)", str_file, missing]) == 2);
        // jq reports the parse failure but a previous input open failure determines status.
        let bad_file = &*format!("{dir}/bad.json");
        std::fs::write(bad_file, "[1,]\n")?;
        assert!(exec(&["-c", ".", missing, bad_file]) == 2);
        // A 200-level document is inside the reader's depth limit, so every mode reads it.
        assert!(exec(&["-c", ".", deep_file]) == 0);
        assert!(exec(&[".", deep_file]) == 0);
        assert!(exec(&["-s", "length", deep_file]) == 0);
        Ok(())
    })
}

#[test]
fn streaming_ndjson_flushes_valid_output_before_a_parse_or_runtime_error() {
    big(|| {
        // Fast-path `.a` over stdin flushes `1\n` before reporting `NOTJSON` and exiting 5.
        let (rc, out, err) = cli_text("{\"a\":1}\nNOTJSON\n{\"a\":4}\n", ["-c", ".a"])?;
        assert!(
            rc == 5 && out == "1\n" && err.contains("Invalid numeric literal at line 3, column 0")
        );

        // General AST evaluator `.a + 10` over stdin flushes `11\n` before parse error exit 5.
        let (rc, out, _) = cli_text("{\"a\":1}\nNOTJSON\n{\"a\":4}\n", ["-c", ".a + 10"])?;
        assert!(rc == 5 && out == "11\n");

        // Identity `.` fast path over a file operand also flushes `{"a":1}\n` before parse error exit 5.
        let td = tempfile::tempdir()?;
        std::fs::write(
            td.path().join("bad.ndjson"),
            "{\"a\":1}\nNOTJSON\n{\"a\":4}\n",
        )?;
        let (rc, out, _) = cli_text_in(td.path(), "", ["-c", ".", "bad.ndjson"])?;
        assert!(rc == 5 && out == "{\"a\":1}\n");

        // Slurp `-s` still withholds output when a later document fails RFC 8259 validation.
        let (rc, out, _) = cli_text("{\"a\":1}\nNOTJSON\n", ["-s", "-c", "map(.a)"])?;
        assert!(rc == 5 && out == "");
        Ok(())
    })
}

// --- Broken pipe and full disk ---

#[test]
fn a_streamed_epipe_exits_2_the_status_jq_answers_for_a_refused_write() {
    big(|| {
        {
            assert!(exec_words(&["-n", "1"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "range(1000000)"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "repeat(1)"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "limit(3; repeat(1))"], Sink::BrokenPipe) == 2);
            // Version output is data; help is best-effort and keeps jq's 0.
            assert!(exec_words(&["-V"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-h"], Sink::BrokenPipe) == 0);
        }
        Ok(())
    })
}

#[test]
fn unbounded_generators_stop_immediately_on_epipe_and_exit_2() {
    big(|| {
        // Stopping promptly is half the contract; the other half is jq's status, 2, not a silent 0.
        {
            assert!(exec_words(&["-n", "range(100000000)"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "range(0; 100000000; 2)"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "range(100000000) | . + 1"], Sink::BrokenPipe) == 2);
            assert!(exec_words(&["-n", "repeat(1)"], Sink::BrokenPipe) == 2);
            assert!(
                exec_words(
                    &["-n", "limit(100000000; range(100000000))"],
                    Sink::BrokenPipe
                ) == 2
            );
        }
        Ok(())
    })
}

#[test]
fn b_and_binary_are_accepted_as_no_ops_matching_default_raw_output() {
    big(|| {
        {
            let (base_c, base_o) = cli_bytes(b"{\"a\":1}\n", ["-c", "."]);
            let (short_c, short_o) = cli_bytes(b"{\"a\":1}\n", ["-b", "-c", "."]);
            let (long_c, long_o) = cli_bytes(b"{\"a\":1}\n", ["--binary", "-c", "."]);
            let (bundle_c, bundle_o) = cli_bytes(b"{\"a\":1}\n", ["-bc", "."]);
            assert!(base_c == 0 && short_c == 0 && long_c == 0 && bundle_c == 0);
            assert!(short_o == base_o);
            assert!(long_o == base_o);
            assert!(bundle_o == base_o);
            let (bc, bo, be) = cli_text("{\"a\":1}\n", ["-b", "-c", "."])?;
            assert!(bc == 0 && bo == "{\"a\":1}\n" && be == "");
            let (hc, ho, he) = cli_text("", ["--help"])?;
            assert!(hc == 0 && he == "" && ho.contains("-b, --binary") && ho.contains("no-op"));
        }
        Ok(())
    })
}

#[test]
fn help_documents_every_implemented_flag_without_stale_color_or_indent_claims() {
    big(|| {
        {
            let (hc, ho, he) = cli_text("", ["--help"])?;
            assert!(hc == 0 && he == "");
            assert!(!ho.contains("bjq never does"));
            assert!(ho.contains("(use -- - for a literal -)"));
            assert!(ho.contains("-1 for tabs"));
            for flag in [
                "-a, --ascii-output",
                "-C, --color-output",
                "-M, --monochrome-output",
                "--seq",
                "--stream",
                "--stream-errors",
                "-L, --library-path DIR",
                "--build-configuration",
            ] {
                assert!(ho.contains(flag));
            }
            let parsed = parse_args_from([
                "--ascii-output",
                "--color-output",
                "--monochrome-output",
                "--seq",
                "--stream-errors",
                "--library-path",
                "mods",
                ".",
            ])?;
            assert!(parsed.fmt.ascii && parsed.color && parsed.mono && parsed.fmt.seq);
            assert!(parsed.mode == Mode::Errors);
            assert!(parsed.libraries.len() == 1);
        }
        Ok(())
    })
}

#[test]
fn w33zone_host_zone_name_follows_symlinked_tzif_zoneinfo_files() {
    big(|| {
        {
            let tmp = tempfile::Builder::new().prefix("bjq-tz").tempdir()?;
            let dir = tmp.path().display();
            let target = &*format!("{dir}/est.tzif");
            let link = &*format!("{dir}/localtime");
            let dangling = &*format!("{dir}/dangling");
            // Minimal TZif v1: 0 transition times, 1 type (utoff = -18000 = 0xffffb9b0, isdst = 0), "EST\0".
            let tzif = [
                0x54, 0x5au8, 0x69, 0x66, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 4, 0xffu8, 0xffu8,
                0xb9, 0xb0, 0, 0, 0x45, 0x53, 0x54, 0,
            ];
            std::fs::write(target, tzif)?;
            std::os::unix::fs::symlink(target, link)?;
            std::os::unix::fs::symlink(format!("{dir}/missing"), dangling)?;
            assert!(named_zone(&format!(":{link}"), -18000) == "EST");
            assert!(named_zone(&format!(":{dangling}"), -18000) == "UTC");
            assert!(named_zone(&format!(":{dir}"), -18000) == "UTC");
        }
        Ok(())
    })
}
