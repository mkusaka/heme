//! `apps/btoml/btoml_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
use crate::*;

pub(crate) fn parse_fault(words: &Vec<Str>) -> Option<Fault> {
    match 'try_1: {
        let _ = match parse_words(words) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(f) => Some(f),
    }
}

pub(crate) fn parse_fails(words: &Vec<Str>) -> bool {
    matches!(parse_fault(words), Some(Fault::Usage(..)))
}

pub(crate) fn fresh_dir(tag: &str) -> Result<Str, IoError> {
    let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"btoml_", &tag]))?;
    Ok(rt::TempDir::keep(d))
}

#[test]
fn parse_words_handles_flags_get_forms_help_version_stdin_dash_and() {
    rt::testing::check(|| {
        let oc: Options = parse_words(&vec![Str::lit("--check"), Str::lit("cfg.toml")])?;
        assert!(matches!(oc.action, Action::Check(..)) && oc.file == Some(Str::lit("cfg.toml")));
        let o: Options = parse_words(&vec![
            Str::lit("--tagged"),
            Str::lit("--get"),
            Str::lit("a.b.0"),
            Str::lit("cfg.toml"),
        ])?;
        assert!(
            matches!(&o.action, Action::Get { path, .. } if path == "a.b.0" && o.tagged && o.file == Some(Str::lit("cfg.toml")))
        );
        let eq: Options = parse_words(&vec![Str::lit("--get=pkg.name"), Str::lit("-")])?;
        assert!(
            matches!(&eq.action, Action::Get { path, .. } if path == "pkg.name" && matches!(eq.file, None))
        );
        let get_dash_stdin: Options =
            parse_words(&vec![Str::lit("--get"), Str::lit("-"), Str::lit("-")])?;
        assert!(
            matches!(&get_dash_stdin.action, Action::Get { path, .. } if path == "-" && matches!(get_dash_stdin.file, None))
        );
        let get_dash_lit: Options = parse_words(&vec![
            Str::lit("--get"),
            Str::lit("-"),
            Str::lit("--"),
            Str::lit("-"),
        ])?;
        assert!(
            matches!(&get_dash_lit.action, Action::Get { path, .. } if path == "-" && get_dash_lit.file == Some(Str::lit("-")))
        );
        let lit: Options = parse_words(&vec![Str::lit("--"), Str::lit("-weird.toml")])?;
        assert!(lit.file == Some(Str::lit("-weird.toml")));
        let lit_dash: Options = parse_words(&vec![Str::lit("--"), Str::lit("-")])?;
        assert!(lit_dash.file == Some(Str::lit("-")));
        let dash_h: Options = parse_words(&vec![Str::lit("--"), Str::lit("-h")])?;
        assert!(matches!(dash_h.action, Action::Print) && dash_h.file == Some(Str::lit("-h")));
        let dash_v: Options = parse_words(&vec![Str::lit("--"), Str::lit("-V")])?;
        assert!(matches!(dash_v.action, Action::Print) && dash_v.file == Some(Str::lit("-V")));
        assert!(matches!(
            parse_words(&vec![Str::lit("-h")])?.action,
            Action::Show(..)
        ));
        assert!(matches!(
            parse_words(&vec![Str::lit("--help")])?.action,
            Action::Show(..)
        ));
        assert!(
            matches!(&parse_words(&vec![Str::lit("-V")])?.action, Action::Show(text) if text == concat!("htoml ", env!("CARGO_PKG_VERSION"), "\n"))
        );
        assert!(
            matches!(&parse_words(&vec![Str::lit("--version")])?.action, Action::Show(text) if text == concat!("htoml ", env!("CARGO_PKG_VERSION"), "\n"))
        );
        Ok(())
    });
}

#[test]
fn btoml_distinguishes_subcommands_from_literal_filenames_after() {
    rt::testing::check(|| {
        assert!(matches!(
            parse_words(&vec![
                Str::lit("fmt"),
                Str::lit("--check"),
                Str::lit("cfg.toml")
            ])?
            .action,
            Action::Fmt { check: true, .. }
        ));
        let file = parse_words(&vec![Str::lit("--"), Str::lit("fmt")])?;
        assert!(matches!(file.action, Action::Print) && file.file == Some(Str::lit("fmt")));
        let get = parse_words(&vec![
            Str::lit("--get"),
            Str::lit("a.b"),
            Str::lit("--"),
            Str::lit("set"),
        ])?;
        assert!(
            matches!(&get.action, Action::Get { path, .. } if path == "a.b" && get.file == Some(Str::lit("set")))
        );
        Ok(())
    });
}

#[test]
fn parse_words_rejects_empty_get_missing_arg_unknown_flag_and_extra_files() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![Str::lit("--get=")]));
        assert!(parse_fails(&vec![Str::lit("--get")]));
        assert!(parse_fails(&vec![
            Str::lit("--check"),
            Str::lit("--get"),
            Str::lit("missing")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--get"),
            Str::lit("a"),
            Str::lit("--check")
        ]));
        assert!(parse_fails(&vec![Str::lit("--unknown")]));
        assert!(parse_fails(&vec![Str::lit("-z")]));
        assert!(parse_fails(&vec![Str::lit("a.toml"), Str::lit("b.toml")]));
        assert!(parse_fails(&vec![Str::lit("-"), Str::lit("b.toml")]));
        Ok(())
    });
}

pub(crate) fn query_json_out(
    doc: &heme_toml_lib::Value,
    path: &str,
    tagged: bool,
) -> Result<Option<Str>, rt::OneOf3<heme_toml_lib::Error, Fault, Malformed>> {
    let Some(v) = heme_toml_lib::Value::query(doc.clone(), path).map_err(rt::OneOf3::A)? else {
        return Ok(None);
    };
    {
        let _layer_2 = rt::sys::stdio::Capture::provide();

        print_json(&v, tagged).map_err(rt::OneOf3::B)?;
        Ok(Some(
            rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf3::C)?,
        ))
    }
}

#[test]
fn query_walks_nested_tables_and_array_indices_and_returns_none_on_misses() {
    rt::testing::check(|| {
        let doc: heme_toml_lib::Value =
            heme_toml_lib::parse("[pkg]\nname = \"blood\"\nnums = [10, 20, 30]\n")?;
        assert!(query_json_out(&doc, "pkg.name", false)? == Some(Str::lit("\"blood\"\n")));
        assert!(query_json_out(&doc, "pkg.nums.1", false)? == Some(Str::lit("20\n")));
        assert!(matches!(query_json_out(&doc, "pkg.nums.9", false)?, None));
        assert!(matches!(
            query_json_out(&doc, "pkg.nums.nope", false)?,
            None
        ));
        assert!(matches!(query_json_out(&doc, "pkg.missing", false)?, None));
        assert!(matches!(
            query_json_out(&doc, "pkg.name.deeper", false)?,
            None
        ));
        Ok(())
    });
}

#[test]
fn input_bytes_reach_the_parser_intact_and_invalid_utf_8_reports_coordinates() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("key = \"hi\"");
            assert_eq!(
                &*bytes_to_str(&read_input(&Options {
                    file: None,
                    raw_file: None,
                    action: Action::Print,
                    tagged: false,
                    spec: heme_toml_lib::Spec::V1_1
                })?)?,
                "key = \"hi\""
            );
        }
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed(&[0xff, 0xfe]);
            assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
            assert!(
                rt::sys::stdio::Capture::stderr_text()?
                    .contains("<stdin>:1:1: input is not valid UTF-8 (byte 0)")
            );
            Ok(())
        }
    });
}

#[test]
fn tagged_encoding_through_btoml_produces_valid_toml_test_json() {
    rt::testing::check(|| {
        let root: heme_toml_lib::Value = heme_toml_lib::parse("n = 7\nflag = false\np = +inf\n")?;
        assert_eq!(
            &*heme_toml_lib::encode_json(&root.clone(), true),
            "{\"n\":{\"type\":\"integer\",\"value\":\"7\"},\"flag\":{\"type\":\"bool\",\"value\":\"false\"},\"p\":{\"type\":\"float\",\"value\":\"inf\"}}"
        );
        assert!(
            query_json_out(&root, "n", true)?
                == Some(Str::lit("{\"type\":\"integer\",\"value\":\"7\"}\n"))
        );
        Ok(())
    });
}

#[test]
fn read_input_reads_a_toml_file_and_reports_fault_io_when_missing() {
    rt::testing::check(|| {
        let _layer_9 = rt::sys::SystemEnv::provide();
        let _layer_10 = rt::sys::SystemFs::provide();
        let _layer_11 = rt::sys::stdio::Null::provide();

        let root: Str = fresh_dir("read")?;
        let end_7__ = 'defer_7: {
            let path: Str = rt::text(&[&root, &"/sample.toml"]);
            match rt::sys::write_text(&path, "title = \"ok\"\n") {
                Ok(v) => v,
                Err(e) => break 'defer_7 Err(e.into()),
            };
            let o: Options = match parse_words(&vec![path.clone()]) {
                Ok(v) => v,
                Err(e) => break 'defer_7 Err(e.into()),
            };
            assert_eq!(
                &*(match bytes_to_str(&match read_input(&o) {
                    Ok(v) => v,
                    Err(e) => break 'defer_7 Err(e.into()),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'defer_7 Err(e.into()),
                }),
                "title = \"ok\"\n"
            );
            let miss: Options = match parse_words(&vec![rt::text(&[&root, &"/missing.toml"])]) {
                Ok(v) => v,
                Err(e) => break 'defer_7 Err(e.into()),
            };
            let got_io: Option<Fault> = match 'try_8: {
                let _ = match read_input(&miss) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(f) => Some(f),
            };
            match got_io {
                Some(Fault::Io { path, .. }) => {
                    {
                        assert_eq!(&*path, &*rt::text(&[&root, &"/missing.toml"]));
                    };
                    Ok(())
                }
                Some(_) | None => {
                    {
                        assert!(false);
                    };
                    Ok(())
                }
            }
        };
        let _ = rt::sys::fs::remove_tree(&root.clone());
        end_7__
    });
}

#[test]
fn exec_words_exits_0_on_valid_help_version_epipe_1_on_missing_key_2_on_invalid_toml_missing_file_utf_8()
 {
    rt::testing::check(|| {
        {
            let _layer_13 = rt::sys::SystemEnv::provide();
            let _layer_14 = rt::sys::SystemFs::provide();
            let _layer_15 = rt::sys::stdio::Null::provide();

            let root: Str = fresh_dir("exec")?;
            let end_12__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_12: {
                rt::Flow::Value({
                    let good: Str = rt::text(&[&root, &"/good.toml"]);
                    let bad: Str = rt::text(&[&root, &"/bad.toml"]);
                    let raw_bad: Str = rt::text(&[&root, &"/bad_utf8.toml"]);
                    match rt::sys::write_text(&good, "a = 1\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_12 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&bad, "a = [1, 2\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_12 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&raw_bad, &vec![0xff, 0xfe]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_12 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
                    assert_eq!(exec_words(&vec![good.clone()]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("--check"), good.clone()]), 0);
                    assert_eq!(
                        exec_words(&vec![Str::lit("--get"), Str::lit("a"), good.clone()]),
                        0
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("--get"), Str::lit("missing"), good.clone()]),
                        1
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--check"),
                            Str::lit("--get"),
                            Str::lit("missing"),
                            good.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--check"),
                            Str::lit("--get"),
                            Str::lit("a"),
                            good.clone()
                        ]),
                        2
                    );
                    assert_eq!(exec_words(&vec![bad.clone()]), 2);
                    assert_eq!(exec_words(&vec![Str::lit("--check"), bad.clone()]), 2);
                    assert_eq!(exec_words(&vec![raw_bad.clone()]), 2);
                    assert_eq!(exec_words(&vec![rt::text(&[&root, &"/missing.toml"])]), 2);
                    assert_eq!(exec_words(&vec![Str::lit("--unknown")]), 2);
                })
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            match end_12__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_16 = rt::sys::SystemFs::provide();
            let _layer_17 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("name = \"blood\"\n");
            assert_eq!(exec_words(&vec![Str::lit("-")]), 0);
            rt::sys::stdio::Capture::feed_text("name = \"blood\"\n");
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("name"), Str::lit("-")]),
                0
            );
            rt::sys::stdio::Capture::feed_text("name = \"blood\"\n");
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("nope"), Str::lit("-")]),
                1
            );
            rt::sys::stdio::Capture::feed_text("= broken\n");
            assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
            rt::sys::stdio::Capture::feed_text("= broken\n");
            assert_eq!(exec_words(&vec![Str::lit("--check"), Str::lit("-")]), 2);
        }
        {
            let _layer_18 = rt::sys::SystemFs::provide();
            let _layer_19 = rt::sys::stdio::BrokenPipe::provide();

            assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
            assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
            assert_eq!(exec_words(&vec![Str::lit("-")]), 0);
        }
        {
            let _layer_20 = rt::sys::SystemFs::provide();
            let _layer_21 = rt::sys::stdio::Full::provide();

            assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
            Ok(())
        }
    });
}

pub(crate) fn encode_stream(
    root: &heme_toml_lib::Value,
    tagged: bool,
) -> Result<Str, rt::OneOf2<Fault, Malformed>> {
    {
        let _layer_22 = rt::sys::stdio::Capture::provide();

        print_json(root, tagged).map_err(rt::OneOf2::A)?;
        let text = rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?;
        Ok(Str::from(&text[..text.len() - 1]))
    }
}

#[test]
fn streaming_cli_matches_toml_encode_json_on_all_scalar_kinds_escapes_datetimes_and_long_strings() {
    rt::testing::check(|| {
        let mut big: Str = Str::new();
        for _ in 0u64..2000 {
            big.push_str("abcdef\\\"\\n");
        }
        let src: Str = rt::text(&[
            &"s = \"hi\\n\\t\\\"x\\u0001\"\nn = -42\nf = 3.125\ninf = +inf\nninf = -inf\nnan = nan\nb1 = true\nb2 = false\nodt = 2026-12-08T01:02:03Z\nldt = 2026-12-08T01:02:03\nld = 2026-12-08\nlt = 01:02:03\narr = [1, \"two\", { k = false }]\n[sub]\nlong = \"",
            &big,
            &"\"\n",
        ]);
        let root: heme_toml_lib::Value = heme_toml_lib::parse(&src)?;
        assert_eq!(
            &*encode_stream(&root, false)?,
            &*heme_toml_lib::encode_json(&root, false)
        );
        assert_eq!(
            &*encode_stream(&root, true)?,
            &*heme_toml_lib::encode_json(&root, true)
        );
        let want_long: Str = heme_toml_lib::encode_json(
            &root.get_table("sub").unwrap_or_else(|| root.clone()),
            false,
        );
        let got_long: Str = query_json_out(&root, "sub", false)?.unwrap_or_default();
        assert_eq!(&*got_long, &*rt::text(&[&want_long, &"\n"]));
        Ok(())
    });
}

#[test]
fn query_supports_toml_quoted_dotted_keys_and_rejects_non_canonical_array_indices() {
    rt::testing::check(|| {
        let doc: heme_toml_lib::Value = heme_toml_lib::parse(
            "\"\" = \"root\"\n\"127.0.0.1\" = \"loop\"\n[pkg]\n\"foo.bar\" = [10, 20, 30]\n\"a\\nb\" = \"nl\"\n'lit\\k' = 7\n\"\" = \"sub\"\n",
        )?;
        assert!(query_json_out(&doc, "\"\"", false)? == Some(Str::lit("\"root\"\n")));
        assert!(query_json_out(&doc, "\"127.0.0.1\"", false)? == Some(Str::lit("\"loop\"\n")));
        assert!(query_json_out(&doc, "pkg.\"foo.bar\".0", false)? == Some(Str::lit("10\n")));
        assert!(query_json_out(&doc, "pkg.\"foo.bar\".2", false)? == Some(Str::lit("30\n")));
        assert!(query_json_out(&doc, "pkg.\"a\\nb\"", false)? == Some(Str::lit("\"nl\"\n")));
        assert!(query_json_out(&doc, "pkg.'lit\\k'", false)? == Some(Str::lit("7\n")));
        assert!(query_json_out(&doc, "pkg.\"\"", false)? == Some(Str::lit("\"sub\"\n")));
        // Signed and leading-zero array indices must not resolve elements.
        assert!(matches!(
            query_json_out(&doc, "pkg.\"foo.bar\".+0", false)?,
            None
        ));
        assert!(matches!(
            query_json_out(&doc, "pkg.\"foo.bar\".+1", false)?,
            None
        ));
        assert!(matches!(
            query_json_out(&doc, "pkg.\"foo.bar\".00", false)?,
            None
        ));
        assert!(matches!(
            query_json_out(&doc, "pkg.\"foo.bar\".01", false)?,
            None
        ));
        // Malformed quoted --get paths fail as usage errors (exit 2).
        assert!(parse_fails(&vec![
            Str::lit("--get"),
            Str::lit("\"unclosed")
        ]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("'unclosed")]));
        assert!(parse_fails(&vec![
            Str::lit("--get"),
            Str::lit("\"a\"trail")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--toml"),
            Str::lit("1.0"),
            Str::lit("--get"),
            Str::lit("\"\\x41\"")
        ]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("\"\\x4\"")]));
        assert!(parse_fails(&vec![
            Str::lit("--get"),
            Str::lit("\"\\uD800\"")
        ]));
        Ok(())
    });
}

#[test]
fn streaming_json_ending_exactly_at_stdout_buffer_bytes_keeps_its_trailing_newline() {
    rt::testing::check(|| {
        let mut payload: Str = Str::new();
        while (payload.len() as u64) < rt::io::STDOUT_BUFFER_BYTES - 8 {
            payload.push_str("a");
        }
        let root: heme_toml_lib::Value =
            heme_toml_lib::parse(&rt::text(&[&"k = \"", &payload, &"\"\n"]))?;
        let got: Str = encode_stream(&root, false)?;
        assert_eq!(got.len() as u64, rt::io::STDOUT_BUFFER_BYTES);
        assert_eq!(&*got, &*rt::text(&[&"{\"k\":\"", &payload, &"\"}"]));
        Ok(())
    });
}

#[test]
fn streaming_cli_flushes_mid_table_and_mid_array_past_stdout_buffer_bytes_and_stops_on_epipe() {
    rt::testing::check(|| {
        let mut flat: Bytes = Bytes::with_capacity(140_000);
        for i in 0..3000u64 {
            rt::push_bytes(&mut flat, "key_".as_bytes());
            rt::bytes::bytes_::push_u64(&mut flat, i);
            rt::push_bytes(
                &mut flat,
                " = \"0123456789abcdef0123456789abcdef\"\n".as_bytes(),
            );
        }
        let root: heme_toml_lib::Value = heme_toml_lib::parse(&bytes_to_str(&flat)?)?;
        assert_eq!(
            &*encode_stream(&root, false)?,
            &*heme_toml_lib::encode_json(&root, false)
        );
        let saw_epipe: bool = {
            let _layer_27 = rt::sys::stdio::BrokenPipe::provide();

            match 'try_26: {
                match print_json(&root, false) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(f) => matches!(f, Fault::BrokenPipe),
            }
        };
        assert!(saw_epipe);
        Ok(())
    });
}

#[test]
fn escaped_keys_select_the_same_json_through_dotted_and_bracket_paths_across_flushes() {
    rt::testing::check(|| {
        let _layer_29 = rt::sys::SystemFs::provide();
        let _layer_30 = rt::sys::stdio::Capture::provide();

        let mut payload: Str = Str::new();
        while (payload.len() as u64) < rt::io::STDOUT_BUFFER_BYTES {
            payload.push_str("0123456789abcdef");
        }
        let input = rt::text(&[
            &"'a.b' = [{ x = [\"",
            &payload,
            &"\", \"\\n\\\"\", 3], tail = true }]\n",
        ]);
        let expected = rt::text(&[
            &"{\"x\":[\"",
            &payload,
            &"\",\"\\n\\\"\",3],\"tail\":true}\n",
        ]);
        rt::sys::stdio::Capture::feed_text(&input);
        assert_eq!(
            exec_words(&vec![Str::lit("--get"), Str::lit("\"a\\x2Eb\".0")]),
            0
        );
        assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*expected);
        rt::sys::stdio::Capture::clear_stdout();
        rt::sys::stdio::Capture::feed_text(&input);
        assert_eq!(
            exec_words(&vec![
                Str::lit("--toml"),
                Str::lit("1.0"),
                Str::lit("--get"),
                Str::lit("\"a\\u002Eb\"[-1]")
            ]),
            0
        );
        assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*expected);
        assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
        Ok(())
    });
}

#[test]
fn bare_empty_get_segments_are_usage_errors_while_quoted_empty_keys_still_work() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![Str::lit("--get"), Str::new()]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("a.")]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit(".a")]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("a..b")]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("\"a\".")]));
        assert!(parse_fails(&vec![Str::lit("--get"), Str::lit("'a'.")]));
        let doc: heme_toml_lib::Value = heme_toml_lib::parse("\"\" = 1\n[a]\n\"\" = 2\n")?;
        assert!(query_json_out(&doc, "\"\"", false)? == Some(Str::lit("1\n")));
        assert!(query_json_out(&doc, "a.\"\"", false)? == Some(Str::lit("2\n")));
        Ok(())
    });
}

#[test]
fn version_is_one_fact_and_version_prints_it() {
    rt::testing::check(|| {
        assert_eq!(VERSION, concat!("htoml ", env!("CARGO_PKG_VERSION")));
        let Action::Show(help) = &parse_words(&vec![Str::lit("--help")])?.action else {
            assert!(false);
            return Ok(());
        };
        assert!(help.contains("TOML 1.1") && help.contains("--toml"));
        assert!(help.contains("--get"));
        Ok(())
    });
}

#[test]
fn help_usage_puts_file_and_a_subcommand_on_separate_lines_as_the_parser_reads_them() {
    rt::testing::check(|| {
        let Action::Show(help) = &parse_words(&vec![Str::lit("--help")])?.action else {
            assert!(false);
            return Ok(());
        };
        assert!(
            help.contains("Usage: htoml [OPTIONS] [FILE]...\n       htoml [OPTIONS] <COMMAND>\n")
        );
        assert!(!help.contains("[FILE]... [COMMAND]"));
        assert!(help.contains("multiple require --check"));
        // The FILE operand commits the line to the default action, so a command after it is refused.
        assert!(parse_fails(&vec![Str::lit("Cargo.toml"), Str::lit("fmt")]));
        assert!(matches!(
            parse_words(&vec![
                Str::lit("--toml"),
                Str::lit("1.0"),
                Str::lit("fmt"),
                Str::lit("Cargo.toml")
            ])?
            .action,
            Action::Fmt { .. }
        ));
        Ok(())
    });
}

#[test]
fn subcommand_help_lists_only_accepted_global_options_never_default_action_flags() {
    rt::testing::check(|| {
        let Action::Show(fmt_help) =
            &parse_words(&vec![Str::lit("fmt"), Str::lit("--help")])?.action
        else {
            assert!(false);
            return Ok(());
        };
        assert!(fmt_help.contains("Global Options:\n"));
        assert!(fmt_help.contains("--toml <VER>"));
        assert!(!fmt_help.contains("--tagged"));
        assert!(!fmt_help.contains("--get"));
        assert!(!fmt_help.contains("--set "));
        assert!(!fmt_help.contains("--set-str"));
        assert!(!fmt_help.contains("--del"));
        assert!(!fmt_help.contains("--string") && !fmt_help.contains("--raw"));
        assert!(!fmt_help.contains("--if-exists"));
        assert!(matches!(
            parse_words(&vec![
                Str::lit("fmt"),
                Str::lit("--toml"),
                Str::lit("1.0"),
                Str::lit("Cargo.toml")
            ])?
            .action,
            Action::Fmt { .. }
        ));
        assert!(parse_fails(&vec![Str::lit("fmt"), Str::lit("--tagged")]));
        assert!(parse_fails(&vec![Str::lit("--tagged"), Str::lit("fmt")]));
        let Action::Show(set_help) =
            &parse_words(&vec![Str::lit("set"), Str::lit("--help")])?.action
        else {
            assert!(false);
            return Ok(());
        };
        assert!(
            set_help.contains("--string, --raw")
                && set_help.contains("-i, --in-place")
                && set_help.contains("-o, --output")
        );
        assert!(set_help.contains("Global Options:\n") && set_help.contains("--toml <VER>"));
        assert!(
            !set_help.contains("--tagged")
                && !set_help.contains("--check")
                && !set_help.contains("--get")
        );
        assert!(!set_help.contains("--del") && !set_help.contains("--if-exists"));
        let Action::Show(del_help) =
            &parse_words(&vec![Str::lit("del"), Str::lit("--help")])?.action
        else {
            assert!(false);
            return Ok(());
        };
        assert!(
            del_help.contains("--if-exists")
                && del_help.contains("-i, --in-place")
                && del_help.contains("-o, --output")
        );
        assert!(del_help.contains("Global Options:\n") && del_help.contains("--toml <VER>"));
        assert!(
            !del_help.contains("--tagged")
                && !del_help.contains("--check")
                && !del_help.contains("--get")
        );
        assert!(
            !del_help.contains("--set ")
                && !del_help.contains("--string")
                && !del_help.contains("--raw")
        );
        Ok(())
    });
}

#[test]
fn bad_queries_stop_before_stdin_and_invalid_documents_never_leak_json_to_stdout() {
    rt::testing::check(|| {
        let _layer_31 = rt::sys::SystemFs::provide();
        let _layer_32 = rt::sys::stdio::Capture::provide();

        rt::sys::stdio::Capture::feed_text("\"é\" = ?");
        assert_eq!(
            exec_words(&vec![Str::lit("--get"), Str::lit("a.'b\nc'")]),
            2
        );
        assert_eq!(rt::sys::stdio::Capture::stdin_left(), 8);
        assert!(rt::sys::stdio::Capture::stderr_text()?.contains("--get: column 5"));
        rt::sys::stdio::Capture::clear_stderr();
        assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
        assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
        assert!(
            rt::sys::stdio::Capture::stderr_text()?
                .contains("<stdin>:1:7: expected a value (byte 7)")
        );
        Ok(())
    });
}

#[test]
fn generated_completions_quoted_query_output_and_full_stdout_errors_use_real_cli_paths() {
    rt::testing::check(|| {
        {
            let _layer_33 = rt::sys::SystemFs::provide();
            let _layer_34 = rt::sys::stdio::Capture::provide();

            assert_eq!(
                exec_words(&vec![Str::lit("--completions"), Str::lit("bash")]),
                0
            );
            assert!(rt::sys::stdio::Capture::stdout_text()?.contains("complete"));
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("[[app]]\n'a.b'=[42]");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--get"),
                    Str::lit("app . 0 . 'a.b' . 0"),
                    Str::lit("--tagged")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "{\"type\":\"integer\",\"value\":\"42\"}\n"
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
        }
        {
            let _layer_35 = rt::sys::SystemFs::provide();
            let _layer_36 = rt::sys::stdio::Full::provide();

            assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
            assert_eq!(exec_words(&vec![Str::lit("--check"), Str::lit("-")]), 0);
            Ok(())
        }
    });
}

#[test]
fn toml_1_0_and_toml_1_1_default_gate_toml_1_1_constructs_across_print_check_tagged_and_get() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![Str::lit("--toml"), Str::lit("0.5")]));
        assert!(parse_fails(&vec![Str::lit("--toml=2.0")]));
        {
            let _layer_37 = rt::sys::SystemFs::provide();
            let _layer_38 = rt::sys::stdio::Capture::provide();

            let v11_doc: Str = Str::lit("t = {\n  x = \"\\e\\x41\",\n  at = 07:32,\n}\n");
            // Default (1.1) and explicit --toml 1.1 / --toml=1.1 accept TOML 1.1.
            rt::sys::stdio::Capture::feed_text(&v11_doc);
            assert_eq!(exec_words(&vec![Str::lit("--tagged")]), 0);
            let tagged_out: Str = rt::sys::stdio::Capture::stdout_text()?;
            assert!(tagged_out.contains("\"\\u001bA\"") && tagged_out.contains("\"07:32:00\""));
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text(&v11_doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--toml=1.1"), Str::lit("--check")]),
                0
            );
            rt::sys::stdio::Capture::feed_text(&v11_doc);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--toml"),
                    Str::lit("1.1"),
                    Str::lit("--get"),
                    Str::lit("t.at")
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"07:32:00\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            // --toml 1.0 / --toml=1.0 rejects TOML 1.1 constructs across print, --check, and --get.
            rt::sys::stdio::Capture::feed_text(&v11_doc);
            assert_eq!(exec_words(&vec![Str::lit("--toml"), Str::lit("1.0")]), 2);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text(&v11_doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--toml=1.0"), Str::lit("--check")]),
                2
            );
            rt::sys::stdio::Capture::clear_stderr();
            // Late-error rejection under --get: valid key followed by TOML 1.1 construct fails under --toml 1.0.
            let late_doc: Str = Str::lit("ok = 1\nlater = 07:32\n");
            rt::sys::stdio::Capture::feed_text(&late_doc);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--toml"),
                    Str::lit("1.0"),
                    Str::lit("--get"),
                    Str::lit("ok")
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text(&late_doc);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--toml"),
                    Str::lit("1.1"),
                    Str::lit("--get"),
                    Str::lit("ok")
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1\n");
            Ok(())
        }
    });
}

#[test]
fn set_set_str_del_string_if_exists_and_set_del_subcommands_preserve_comments_and_execute_in_argv_order()
 {
    rt::testing::check(|| {
        {
            let _layer_39 = rt::sys::SystemFs::provide();
            let _layer_40 = rt::sys::stdio::Capture::provide();

            let doc: Str = Str::lit(
                "# Header\nname = \"old\" # keep\ncount = 1 # count\n[server]\nhost = \"127.0.0.1\" # bind\n",
            );
            // Interleaved --set, --del, --set in exact CLI order!
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--set"),
                    Str::lit("name=\"mid\""),
                    Str::lit("--del"),
                    Str::lit("count"),
                    Str::lit("--set-str"),
                    Str::lit("name=final"),
                    Str::lit("--set"),
                    Str::lit("server.port=8080")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "# Header\nname = \"final\" # keep\n[server]\nhost = \"127.0.0.1\" # bind\nport = 8080\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // --string / --raw alias with --set
            rt::sys::stdio::Capture::feed_text("v = \"0.1.0\" # ver\n");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--raw"),
                    Str::lit("--set"),
                    Str::lit("v=1.2.3")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "v = \"1.2.3\" # ver\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // Subcommand `btoml set` both PATH=VALUE and PATH VALUE forms
            rt::sys::stdio::Capture::feed_text("a = 1 # c\n");
            assert_eq!(exec_words(&vec![Str::lit("set"), Str::lit("a=2")]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "a = 2 # c\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a = \"x\" # c\n");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("set"),
                    Str::lit("--string"),
                    Str::lit("a"),
                    Str::lit("hello world")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "a = \"hello world\" # c\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // Subcommand `btoml del` existing, missing (exit 1), and --if-exists (exit 0)
            rt::sys::stdio::Capture::feed_text("a = 1\nb = 2 # keep\n");
            assert_eq!(exec_words(&vec![Str::lit("del"), Str::lit("a")]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "b = 2 # keep\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a = 1\n");
            assert_eq!(exec_words(&vec![Str::lit("del"), Str::lit("missing")]), 1);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text("a = 1\n");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("del"),
                    Str::lit("--if-exists"),
                    Str::lit("missing")
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "a = 1\n");
            rt::sys::stdio::Capture::clear_stdout();
            // --get supports bracket indices and negative indices consistently with --set/--del
            rt::sys::stdio::Capture::feed_text(
                "items = [{ name = \"first\" }, { name = \"last\" }]\n",
            );
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("items[-1].name")]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"last\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text(
                "items = [{ name = \"first\" }, { name = \"last\" }]\n",
            );
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("items[0].name")]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"first\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            Ok(())
        }
    });
}

#[test]
fn btoml_fmt_handles_stdin_check_exit_0_1_2_indent_sort_keys_o_and_toml_1_0() {
    rt::testing::check(|| {
        {
            let _layer_41 = rt::sys::SystemFs::provide();
            let _layer_42 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("b=2 # b\na=1 # a\n");
            assert_eq!(exec_words(&vec![Str::lit("fmt")]), 0);
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "b = 2 # b\na = 1 # a\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("b=2 # b\na=1 # a\n");
            assert_eq!(
                exec_words(&vec![Str::lit("fmt"), Str::lit("--sort-keys")]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "a = 1 # a\nb = 2 # b\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a = [\n1,\n]\n");
            assert_eq!(
                exec_words(&vec![Str::lit("fmt"), Str::lit("--indent"), Str::lit("4")]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "a = [\n    1,\n]\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // --check exits 0 when formatted, 1 when changes needed, 2 on invalid TOML
            rt::sys::stdio::Capture::feed_text("a = 1\n");
            assert_eq!(exec_words(&vec![Str::lit("fmt"), Str::lit("--check")]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::feed_text("a=1\n");
            assert_eq!(exec_words(&vec![Str::lit("fmt"), Str::lit("--check")]), 1);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text("a = [1, 2\n");
            assert_eq!(exec_words(&vec![Str::lit("fmt"), Str::lit("--check")]), 2);
            rt::sys::stdio::Capture::clear_stderr();
            // --toml 1.0 rejects TOML 1.1 constructs in fmt
            rt::sys::stdio::Capture::feed_text("t = {\n  x = 1,\n}\n");
            assert_eq!(
                exec_words(&vec![Str::lit("fmt"), Str::lit("--toml"), Str::lit("1.0")]),
                2
            );
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text("t = {\n  x = 1,\n}\n");
            assert_eq!(
                exec_words(&vec![Str::lit("fmt"), Str::lit("--toml"), Str::lit("1.1")]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "t = {\n  x = 1,\n}\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            Ok(())
        }
    });
}

#[test]
fn in_place_i_preserves_permissions_handles_multiple_files_leaves_file_untouched_on_errors_and_fails_cleanly_on_dev_full()
 {
    rt::testing::check(|| {
        {
            let _layer_45 = rt::sys::SystemEnv::provide();
            let _layer_46 = rt::sys::SystemFs::provide();
            let _layer_47 = rt::sys::stdio::Null::provide();

            let root: Str = fresh_dir("inplace")?;
            let end_43__ = 'defer_43: {
                // Create file with restrictive 0600 permissions (384u32) on POSIX
                let f1: Str = rt::text(&[&root, &"/secret.toml"]);
                let fd: Fd = match rt::sys::fs::open_mode_os(
                    &rt::OsPath::from_str(&f1.clone()),
                    OpenHow::CreateNew,
                    384,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_43 Err(e.into()),
                };
                {
                    let end_44__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_44: {
                        rt::Flow::Value({
                            match rt::sys::fs::write_all(fd, b"# secret\nkey=\"old\" # keep\n") {
                                Ok(v) => v,
                                Err(e) => break 'defer_44 rt::Flow::Return(Err(e.into())),
                            };
                        })
                    };

                    match end_44__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(left_44__) => {
                            if left_44__.is_err() {
                                rt::sys::close_quiet(fd);
                            }
                            break 'defer_43 left_44__;
                        }
                    }
                }
                match rt::sys::fs::close(fd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_43 Err(e.into()),
                };
                // --set -i preserves comments AND 0600 mode
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("key=\"new\""),
                        Str::lit("-i"),
                        f1.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "# secret\nkey=\"new\" # keep\n"
                );
                {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&f1.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_43 Err(e.into()),
                        })
                        .mode
                            & 511),
                        384
                    );
                }
                // Conflict error MUST NOT touch the file
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("key.nested=1"),
                        Str::lit("-i"),
                        f1.clone()
                    ]),
                    2
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "# secret\nkey=\"new\" # keep\n"
                );
                // Missing --del MUST NOT touch the file
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--del"),
                        Str::lit("nonexistent"),
                        Str::lit("-i"),
                        f1.clone()
                    ]),
                    1
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "# secret\nkey=\"new\" # keep\n"
                );
                // fmt --check exits 1 without modifying f1
                assert_eq!(
                    exec_words(&vec![Str::lit("fmt"), Str::lit("--check"), f1.clone()]),
                    1
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "# secret\nkey=\"new\" # keep\n"
                );
                // fmt -i formats multiple files atomically & preserves 0600 mode on f1
                let f2: Str = rt::text(&[&root, &"/second.toml"]);
                match rt::sys::write_text(&f2.clone(), "[a]\nx=1\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_43 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("fmt"),
                        Str::lit("-i"),
                        f1.clone(),
                        f2.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f1.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "# secret\nkey = \"new\" # keep\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f2.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "[a]\nx = 1\n"
                );
                {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&f1.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'defer_43 Err(e.into()),
                        })
                        .mode
                            & 511),
                        384
                    );
                }
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("fmt"),
                        Str::lit("--check"),
                        f1.clone(),
                        f2.clone()
                    ]),
                    0
                );
                // -o writes to destination without altering input
                let out_f: Str = rt::text(&[&root, &"/out.toml"]);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("x=99"),
                        Str::lit("-o"),
                        out_f.clone(),
                        f2.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&f2.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "[a]\nx = 1\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&out_f.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_43 Err(e.into()),
                    }),
                    "x = 99\n\n[a]\nx = 1\n"
                );
                // Ensure zero temp leftovers in directory (only secret.toml, second.toml, out.toml)
                let entries: Vec<DirEntry> = match rt::sys::fs::list(&root.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_43 Err(e.into()),
                };
                assert_eq!(entries.len() as u64, 3);
                // /dev/full write failure on Linux exits 2 cleanly
                if cfg!(target_os = "linux") {
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("fmt"),
                            Str::lit("-o"),
                            Str::lit("/dev/full"),
                            f2.clone()
                        ]),
                        2
                    );
                };
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_43__
        }
    });
}

#[test]
fn cli_usage_errors_print_one_newline_on_stderr() {
    rt::testing::check(|| {
        let _layer_48 = rt::sys::SystemFs::provide();
        let _layer_49 = rt::sys::stdio::Capture::provide();

        assert_eq!(exec_words(&vec![Str::lit("--unknown")]), 2);
        let err: Str = rt::sys::stdio::Capture::stderr_text()?;
        assert!(err.contains("--unknown"));
        assert!(err.ends_with("\n"));
        assert!(!err.ends_with("\n\n"));
        Ok(())
    });
}

#[test]
fn set_subcommand_reads_path_value_file_and_path_value_file_forms() {
    rt::testing::check(|| {
        let _layer_51 = rt::sys::SystemEnv::provide();
        let _layer_52 = rt::sys::SystemFs::provide();
        let _layer_53 = rt::sys::stdio::Capture::provide();

        let root: Str = fresh_dir("set_file")?;
        let end_50__ = 'defer_50: {
            let path: Str = rt::text(&[&root, &"/cfg.toml"]);
            match rt::sys::write_text(&path.clone(), "a = 1 # c\n") {
                Ok(v) => v,
                Err(e) => break 'defer_50 Err(e.into()),
            };
            assert_eq!(
                exec_words(&vec![Str::lit("set"), Str::lit("a=2"), path.clone()]),
                0
            );
            assert_eq!(
                &*(match rt::sys::stdio::Capture::stdout_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_50 Err(e.into()),
                }),
                "a = 2 # c\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            assert_eq!(
                exec_words(&vec![
                    Str::lit("set"),
                    Str::lit("a"),
                    Str::lit("3"),
                    path.clone()
                ]),
                0
            );
            assert_eq!(
                &*(match rt::sys::stdio::Capture::stdout_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_50 Err(e.into()),
                }),
                "a = 3 # c\n"
            );
            assert_eq!(
                &*(match rt::sys::fs::read_text(&path.clone()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_50 Err(e.into()),
                }),
                "a = 1 # c\n"
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root.clone());
        end_50__
    });
}

#[test]
fn fmt_rejects_invalid_toml_with_the_file_path_and_coordinates() {
    rt::testing::check(|| {
        let _layer_55 = rt::sys::SystemEnv::provide();
        let _layer_56 = rt::sys::SystemFs::provide();
        let _layer_57 = rt::sys::stdio::Capture::provide();

        let root: Str = fresh_dir("fmt_bad")?;
        let end_54__ = 'defer_54: {
            let path: Str = rt::text(&[&root, &"/bad.toml"]);
            match rt::sys::write_text(&path.clone(), "key = ?\n") {
                Ok(v) => v,
                Err(e) => break 'defer_54 Err(e.into()),
            };
            assert_eq!(exec_words(&vec![Str::lit("fmt"), path.clone()]), 2);
            let err: Str = match rt::sys::stdio::Capture::stderr_text() {
                Ok(v) => v,
                Err(e) => break 'defer_54 Err(e.into()),
            };
            assert!(err.contains(&*rt::text(&[&"htoml: ", &path, &":1:"])));
            assert!(err.contains("expected a value"));
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root.clone());
        end_54__
    });
}

#[test]
fn fmt_check_names_unformatted_stdin_and_files_on_stderr() {
    rt::testing::check(|| {
        let _layer_59 = rt::sys::SystemEnv::provide();
        let _layer_60 = rt::sys::SystemFs::provide();
        let _layer_61 = rt::sys::stdio::Capture::provide();

        rt::sys::stdio::Capture::feed_text("a=1\n");
        assert_eq!(exec_words(&vec![Str::lit("fmt"), Str::lit("--check")]), 1);
        assert_eq!(
            &*rt::sys::stdio::Capture::stderr_text()?,
            "htoml: <stdin>: needs formatting\n"
        );
        rt::sys::stdio::Capture::clear_stderr();
        let root: Str = fresh_dir("fmt_check")?;
        let end_58__ = 'defer_58: {
            let path: Str = rt::text(&[&root, &"/raw.toml"]);
            match rt::sys::write_text(&path.clone(), "a=1\n") {
                Ok(v) => v,
                Err(e) => break 'defer_58 Err(e.into()),
            };
            assert_eq!(
                exec_words(&vec![Str::lit("fmt"), Str::lit("--check"), path.clone()]),
                1
            );
            assert_eq!(
                &*(match rt::sys::stdio::Capture::stderr_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_58 Err(e.into()),
                }),
                &*rt::text(&[&"htoml: ", &path, &": needs formatting\n"])
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root.clone());
        end_58__
    });
}

#[test]
fn usage_validation_rejects_incompatible_edit_fmt_flag_combinations() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("--check")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("--get"),
            Str::lit("a")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("--tagged")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("-i")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("-i"),
            Str::lit("-")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("-i"),
            Str::lit("-o"),
            Str::lit("out.toml"),
            Str::lit("in.toml")
        ]));
        assert!(parse_fails(&vec![Str::lit("-i"), Str::lit("in.toml")]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("--check"),
            Str::lit("-i"),
            Str::lit("in.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("--check"),
            Str::lit("-o"),
            Str::lit("out.toml"),
            Str::lit("in.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("-i"),
            Str::lit("-o"),
            Str::lit("out.toml"),
            Str::lit("in.toml")
        ]));
        assert!(parse_fails(&vec![Str::lit("fmt"), Str::lit("-i")]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("-i"),
            Str::lit("-")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("-o"),
            Str::lit("out.toml"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("fmt"),
            Str::lit("--indent"),
            Str::lit("999")
        ]));
        assert!(parse_fails(&vec![Str::lit("set")]));
        assert!(parse_fails(&vec![Str::lit("set"), Str::lit("only_path")]));
        Ok(())
    });
}

#[test]
fn parse_raw_rejects_unused_string_and_if_exists_modifiers_with_exit_code_2() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![
            Str::lit("--string"),
            Str::lit("--del"),
            Str::lit("a")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--raw"),
            Str::lit("--del"),
            Str::lit("a")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--string"),
            Str::lit("--set-str"),
            Str::lit("a=1")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--raw"),
            Str::lit("--set-str"),
            Str::lit("a=1")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--if-exists"),
            Str::lit("--set"),
            Str::lit("a=1")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--if-exists"),
            Str::lit("--set-str"),
            Str::lit("a=1")
        ]));
        assert!(parse_fails(&vec![Str::lit("--string")]));
        assert!(parse_fails(&vec![Str::lit("--if-exists")]));
        {
            let _layer_62 = rt::sys::SystemFs::provide();
            let _layer_63 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("a = 1\n");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--string"),
                    Str::lit("--del"),
                    Str::lit("a")
                ]),
                2
            );
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 6);
            assert!(rt::sys::stdio::Capture::stderr_text()?.contains("--string requires --set"));
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--if-exists"),
                    Str::lit("--set"),
                    Str::lit("a=2")
                ]),
                2
            );
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 6);
            assert!(rt::sys::stdio::Capture::stderr_text()?.contains("--if-exists requires --del"));
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--string"),
                    Str::lit("--set"),
                    Str::lit("a=2"),
                    Str::lit("--if-exists"),
                    Str::lit("--del"),
                    Str::lit("missing")
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "a = \"2\"\n");
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            Ok(())
        }
    });
}

#[test]
fn get_streams_bracket_indices_respects_typed_table_array_lookup_clears_stale_1_matches_and_validates_after_hit()
 {
    rt::testing::check(|| {
        {
            let _layer_64 = rt::sys::SystemFs::provide();
            let _layer_65 = rt::sys::stdio::Capture::provide();

            let doc: Str = Str::lit(
                "[[package]]\nname = \"a\"\n[[package]]\nname = \"b\"\n[[package]]\nversion = \"3\"\n[tbl]\n\"0\" = \"key0\"\n\"-1\" = \"keym1\"\nnums = [1, 2, 3]\n",
            );
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("package[1].name")]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"b\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--tagged"),
                    Str::lit("--get"),
                    Str::lit("package[0].name")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "{\"type\":\"string\",\"value\":\"a\"}\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // Final [[package]] has no `name`: exit 1, not stale "b".
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("package[-1].name")]),
                1
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("package[-1]")]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "{\"version\":\"3\"}\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("package[-2].name")]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"b\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            // Bracket index never matches a numeric table key; dotted key does.
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(exec_words(&vec![Str::lit("--get"), Str::lit("tbl[0]")]), 1);
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(exec_words(&vec![Str::lit("--get"), Str::lit("tbl.0")]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "\"key0\"\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(exec_words(&vec![Str::lit("--get"), Str::lit("tbl[-1]")]), 1);
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("tbl.nums[-1]")]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "3\n");
            rt::sys::stdio::Capture::clear_stdout();
            // Whole array-of-tables direct JSON matches parse.
            rt::sys::stdio::Capture::feed_text(&doc);
            assert_eq!(exec_words(&vec![Str::lit("--get"), Str::lit("package")]), 0);
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "[{\"name\":\"a\"},{\"name\":\"b\"},{\"version\":\"3\"}]\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            // Late error after bracket hit exits 2 with empty stdout.
            rt::sys::stdio::Capture::feed_text(
                "[[package]]\nname = \"ok\"\n[[package]]\ndup = 1\ndup = 2\n",
            );
            assert_eq!(
                exec_words(&vec![Str::lit("--get"), Str::lit("package[0].name")]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            rt::sys::stdio::Capture::feed_text("[[package]]\nname = \"ok\"\nt = 07:32\n");
            assert_eq!(
                exec_words(&vec![
                    Str::lit("--toml"),
                    Str::lit("1.0"),
                    Str::lit("--get"),
                    Str::lit("package[-1].name")
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            Ok(())
        }
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum MmapMode {
    Real,
    Empty,
    Fail,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MmapProbeState {
    pub(crate) opens: u64,
    pub(crate) mmap_calls: u64,
    pub(crate) read_some_calls: u64,
    pub(crate) mode: MmapMode,
    pub(crate) fail_close: bool,
}

pub trait MmapProbe: Send + Sync {
    fn reset(&self, mode: MmapMode, fail_close: bool) {
        rt::service::undefined("MmapProbe.reset")
    }
    fn opens(&self) -> u64 {
        rt::service::undefined("MmapProbe.opens")
    }
    fn mmap_calls(&self) -> u64 {
        rt::service::undefined("MmapProbe.mmap_calls")
    }
    fn read_some_calls(&self) -> u64 {
        rt::service::undefined("MmapProbe.read_some_calls")
    }
}
pub static MMAP_PROBE: rt::service::Service<dyn MmapProbe> = rt::service::Service::new();
pub mod mmap_probe {
    use super::*;
    pub fn reset(mode: MmapMode, fail_close: bool) {
        match MMAP_PROBE.active() {
            Some(layer) => layer.reset(mode, fail_close),
            None => MMAP_PROBE.required("MmapProbe").reset(mode, fail_close),
        }
    }
    pub fn opens() -> u64 {
        match MMAP_PROBE.active() {
            Some(layer) => layer.opens(),
            None => MMAP_PROBE.required("MmapProbe").opens(),
        }
    }
    pub fn mmap_calls() -> u64 {
        match MMAP_PROBE.active() {
            Some(layer) => layer.mmap_calls(),
            None => MMAP_PROBE.required("MmapProbe").mmap_calls(),
        }
    }
    pub fn read_some_calls() -> u64 {
        match MMAP_PROBE.active() {
            Some(layer) => layer.read_some_calls(),
            None => MMAP_PROBE.required("MmapProbe").read_some_calls(),
        }
    }
}

pub struct MmapFallbackFs {
    state: std::sync::Arc<rt::sync::Mutex<MmapProbeState>>,
}
impl MmapFallbackFs {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(MmapProbeState {
            opens: 0,
            mmap_calls: 0,
            read_some_calls: 0,
            mode: MmapMode::Empty,
            fail_close: false,
        }));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = rt::sys::FS.provide(layer.clone());
        let guard_1 = MMAP_PROBE.provide(layer);
        (guard_1, guard_0)
    }
}
impl rt::sys::Fs for MmapFallbackFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::resolve(path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        (|s: &mut MmapProbeState| -> () {
            s.read_some_calls += 1;
        })(&mut *self.state.lock());
        rt::sys::fs::read_some(fd, into)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let should_fail: bool = (|s: &mut MmapProbeState| s.fail_close)(&mut *self.state.lock());
        rt::sys::fs::close(fd)?;
        if should_fail {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        };
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        (|s: &mut MmapProbeState| -> () {
            s.opens += 1;
        })(&mut *self.state.lock());
        rt::sys::fs::open_mode_os(path, how, mode)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        (|s: &mut MmapProbeState| -> () {
            s.opens += 1;
        })(&mut *self.state.lock());
        rt::sys::fs::read_into_os(path, into)
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write_os(path, bytes)
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_os(path)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_follow_os(path)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        let mode: MmapMode = (|s: &mut MmapProbeState| -> MmapMode {
            s.mmap_calls += 1;
            s.mode
        })(&mut *self.state.lock());
        match mode {
            MmapMode::Real => rt::sys::fs::mmap_ro_os(path),
            MmapMode::Empty => Ok(rt::ReadMap::empty()),
            MmapMode::Fail => Err(rt::sys::io(IoKind::Invalid, "")),
        }
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        let mode: MmapMode = (|s: &mut MmapProbeState| -> MmapMode {
            s.mmap_calls += 1;
            s.mode
        })(&mut *self.state.lock());
        match mode {
            MmapMode::Real => rt::sys::fs::mmap_ro_fd(fd),
            MmapMode::Empty => Ok(rt::ReadMap::empty()),
            MmapMode::Fail => Err(rt::sys::io(IoKind::Invalid, "")),
        }
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
}
impl MmapProbe for MmapFallbackFs {
    fn reset(&self, mode: MmapMode, fail_close: bool) {
        (|s: &mut MmapProbeState| -> () {
            s.opens = 0;
            s.mmap_calls = 0;
            s.read_some_calls = 0;
            s.mode = mode;
            s.fail_close = fail_close;
        })(&mut *self.state.lock());
    }
    fn opens(&self) -> u64 {
        (|s: &mut MmapProbeState| s.opens)(&mut *self.state.lock())
    }
    fn mmap_calls(&self) -> u64 {
        (|s: &mut MmapProbeState| s.mmap_calls)(&mut *self.state.lock())
    }
    fn read_some_calls(&self) -> u64 {
        (|s: &mut MmapProbeState| s.read_some_calls)(&mut *self.state.lock())
    }
}

#[test]
fn empty_or_failing_mmap_drains_the_single_open_fd_instead_of_truncating_to_empty() {
    rt::testing::check(|| {
        let dir: Str = {
            let _layer_66 = rt::sys::SystemEnv::provide();
            let _layer_67 = rt::sys::SystemFs::provide();

            fresh_dir("mmap_fallback")?
        };
        let end_68__ = 'defer_68: {
            let ok_path: Str = rt::text(&[&dir, &"/ok.toml"]);
            let bad_path: Str = rt::text(&[&dir, &"/bad.toml"]);
            let empty_path: Str = rt::text(&[&dir, &"/empty.toml"]);
            let mut ok_buf = Bytes::new();
            rt::push_bytes(&mut ok_buf, "a = 1\n".as_bytes());
            let mut bad_buf = Bytes::new();
            rt::push_bytes(&mut bad_buf, "not valid toml\n".as_bytes());
            {
                let _layer_69 = rt::sys::SystemFs::provide();

                match rt::sys::fs::write(&ok_path.clone(), &ok_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                };
                match rt::sys::fs::write(&bad_path.clone(), &bad_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                };
                match rt::sys::fs::write(&empty_path.clone(), &Vec::new()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                }
            }
            {
                let _layer_72 = rt::sys::SystemFs::provide();

                {
                    let _layer_70 = MmapFallbackFs::provide();
                    let _layer_71 = rt::sys::stdio::Capture::provide();

                    // Non-empty ReadMap reads directly without falling back to read_some.
                    mmap_probe::reset(MmapMode::Real, false);
                    assert_eq!(exec_words(&vec![ok_path.clone()]), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        "{\"a\":1}\n"
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert_eq!(mmap_probe::mmap_calls(), 1);
                    assert_eq!(mmap_probe::read_some_calls(), 0);
                    rt::sys::stdio::Capture::clear_stdout();
                    // Close failure on a non-empty mapped file surfaces as Fault.Io (exit 2).
                    mmap_probe::reset(MmapMode::Real, true);
                    assert_eq!(exec_words(&vec![ok_path.clone()]), 2);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        })
                        .contains("htoml:")
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert_eq!(mmap_probe::mmap_calls(), 1);
                    assert_eq!(mmap_probe::read_some_calls(), 0);
                    rt::sys::stdio::Capture::clear_stderr();
                    // Empty ReadMap (as on Linux st_size == 0 procfs/sysfs regular files).
                    mmap_probe::reset(MmapMode::Empty, false);
                    assert_eq!(exec_words(&vec![ok_path.clone()]), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        "{\"a\":1}\n"
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert_eq!(mmap_probe::mmap_calls(), 1);
                    assert!(mmap_probe::read_some_calls() >= 1);
                    rt::sys::stdio::Capture::clear_stdout();
                    mmap_probe::reset(MmapMode::Empty, false);
                    assert_eq!(exec_words(&vec![bad_path.clone()]), 2);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        })
                        .contains("expected '='")
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert!(mmap_probe::read_some_calls() >= 1);
                    rt::sys::stdio::Capture::clear_stderr();
                    mmap_probe::reset(MmapMode::Empty, false);
                    assert_eq!(exec_words(&vec![Str::lit("--check"), bad_path.clone()]), 2);
                    assert_eq!(mmap_probe::opens(), 1);
                    assert!(mmap_probe::read_some_calls() >= 1);
                    rt::sys::stdio::Capture::clear_stderr();
                    mmap_probe::reset(MmapMode::Empty, false);
                    assert_eq!(exec_words(&vec![empty_path.clone()]), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        "{}\n"
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert!(mmap_probe::read_some_calls() >= 1);
                    rt::sys::stdio::Capture::clear_stdout();
                    // Failing mmap_ro_fd (as on FIFOs/pipes/devices) also opens the path only once.
                    mmap_probe::reset(MmapMode::Fail, false);
                    assert_eq!(
                        exec_words(&vec![Str::lit("--get"), Str::lit("a"), ok_path.clone()]),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_68 Err(e.into()),
                        }),
                        "1\n"
                    );
                    assert_eq!(mmap_probe::opens(), 1);
                    assert_eq!(mmap_probe::mmap_calls(), 1);
                    assert!(mmap_probe::read_some_calls() >= 1);
                    rt::sys::stdio::Capture::clear_stdout();
                    Ok(())
                }
            }
        };
        {
            let _ = {
                let _layer_74 = rt::sys::SystemFs::provide();

                match 'try_73: {
                    match rt::sys::fs::remove_tree(&dir.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'try_73 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
        }
        end_68__
    });
}

#[test]
fn btoml_check_accepts_multiple_files_checks_every_input_and_reports_each_failure() {
    rt::testing::check(|| {
        let multi: Options = parse_words(&vec![
            Str::lit("--toml"),
            Str::lit("1.0"),
            Str::lit("--check"),
            Str::lit("a.toml"),
            Str::lit("-"),
            Str::lit("--"),
            Str::lit("-"),
        ])?;
        assert!(
            matches!(multi.spec, heme_toml_lib::Spec::V1_0)
                && multi.file == Some(Str::lit("a.toml"))
        );
        match &multi.action {
            Action::Check(files) => {
                assert_eq!(files.len() as u64, 3);
                assert!(matches!(&files[0], Some(p) if p.display_safe() == "a.toml"));
                assert!(matches!(files[1], None));
                assert!(matches!(&files[2], Some(p) if p.display_safe() == "-"));
            }
            _ => {
                assert!(false);
            }
        }
        assert!(
            matches!(&parse_words(&vec![Str::lit("--check"), Str::lit("Cargo.toml"), Str::lit("fmt")])?.action, Action::Check(files) if files.len() == 2)
        );
        // Non-check modes and conflicting combinations still reject multiple files.
        assert!(parse_fails(&vec![
            Str::lit("--get"),
            Str::lit("a"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--tagged"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set-str"),
            Str::lit("a=1"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--del"),
            Str::lit("a"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--check"),
            Str::lit("--get"),
            Str::lit("a"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--set"),
            Str::lit("a=1"),
            Str::lit("--check"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--check"),
            Str::lit("-o"),
            Str::lit("out.toml"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        assert!(parse_fails(&vec![
            Str::lit("--check"),
            Str::lit("-i"),
            Str::lit("a.toml"),
            Str::lit("b.toml")
        ]));
        {
            let _layer_76 = rt::sys::SystemEnv::provide();
            let _layer_77 = rt::sys::SystemFs::provide();
            let _layer_78 = rt::sys::stdio::Capture::provide();

            let root: Str = fresh_dir("check_multi")?;
            let end_75__ = 'defer_75: {
                let good1: Str = rt::text(&[&root, &"/good1.toml"]);
                let good2: Str = rt::text(&[&root, &"/good2.toml"]);
                let empty: Str = rt::text(&[&root, &"/empty.toml"]);
                let bad1: Str = rt::text(&[&root, &"/bad1.toml"]);
                let bad2: Str = rt::text(&[&root, &"/bad2.toml"]);
                let bad_utf8: Str = rt::text(&[&root, &"/bad_utf8.toml"]);
                let missing: Str = rt::text(&[&root, &"/missing.toml"]);
                let v10: Str = rt::text(&[&root, &"/v10.toml"]);
                let v11: Str = rt::text(&[&root, &"/v11.toml"]);
                match rt::sys::write_text(&good1.clone(), "a = 1\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&good2.clone(), "b = \"ok\"\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&empty.clone(), "") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&bad1.clone(), "a = [1, 2\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&bad2.clone(), "= broken\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::fs::write(&bad_utf8.clone(), &vec![0xff, 0xfe]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&v10.clone(), "k = \"ok\"\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                match rt::sys::write_text(&v11.clone(), "k = \"\\x41\"\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                // All valid: exit 0, nothing printed to stdout or stderr.
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--check"),
                        good1.clone(),
                        good2.clone(),
                        empty.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                // Mixed valid, invalid, missing, and invalid UTF-8: checks all and names every failure.
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--check"),
                        good1.clone(),
                        bad1.clone(),
                        missing.clone(),
                        bad_utf8.clone(),
                        bad2.clone(),
                        good2.clone()
                    ]),
                    2
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                let err: Str = match rt::sys::stdio::Capture::stderr_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                assert!(err.contains(&*rt::text(&[&"htoml: ", &bad1, &":"])));
                assert!(err.contains(&*rt::text(&[&"htoml: ", &missing, &":"])));
                assert!(err.contains(&*rt::text(&[
                    &"htoml: ",
                    &bad_utf8,
                    &":1:1: input is not valid UTF-8"
                ])));
                assert!(err.contains(&*rt::text(&[&"htoml: ", &bad2, &":"])));
                assert!(!err.contains("good1.toml") && !err.contains("good2.toml"));
                rt::sys::stdio::Capture::clear_stderr();
                // --toml 1.0 applies to every file in the batch.
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--toml"),
                        Str::lit("1.0"),
                        Str::lit("--check"),
                        v10.clone(),
                        v11.clone()
                    ]),
                    2
                );
                let err10: Str = match rt::sys::stdio::Capture::stderr_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                assert!(
                    err10.contains(&*rt::text(&[&"htoml: ", &v11, &":"]))
                        && !err10.contains("v10.toml")
                );
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--toml"),
                        Str::lit("1.1"),
                        Str::lit("--check"),
                        v10.clone(),
                        v11.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                // Mixed stdin and files.
                rt::sys::stdio::Capture::feed_text("from_stdin = true\n");
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--check"),
                        good1.clone(),
                        Str::lit("-"),
                        good2.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                assert_eq!(
                    &*(match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_75 Err(e.into()),
                    }),
                    ""
                );
                rt::sys::stdio::Capture::feed_text("bad = ?\n");
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--check"),
                        good1.clone(),
                        Str::lit("-"),
                        bad1.clone()
                    ]),
                    2
                );
                let err_in: Str = match rt::sys::stdio::Capture::stderr_text() {
                    Ok(v) => v,
                    Err(e) => break 'defer_75 Err(e.into()),
                };
                assert!(
                    err_in.contains("htoml: <stdin>:")
                        && err_in.contains(&*rt::text(&[&"htoml: ", &bad1, &":"]))
                );
                rt::sys::stdio::Capture::clear_stderr();
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_75__
        }
    });
}

pub(crate) fn is_posix() -> bool {
    true
}

pub(crate) fn write_file_with_exact_mode(
    path: &str,
    text: &[u8],
    mode: u32,
) -> Result<(), IoError> {
    let fd: Fd = rt::sys::fs::open_mode_os(&rt::OsPath::from_str(path), OpenHow::CreateNew, 384)?;
    {
        let end_79__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_79: {
            rt::Flow::Value({
                match rt::sys::fs::write_all(fd, text) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 rt::Flow::Return(Err(e)),
                };
                if is_posix() {
                    match rt::sys::set_file_mode(fd, mode) {
                        Ok(v) => v,
                        Err(e) => break 'defer_79 rt::Flow::Return(Err(e)),
                    };
                }
            })
        };

        match end_79__ {
            rt::Flow::Value(()) => {}
            rt::Flow::Return(left_79__) => {
                if left_79__.is_err() {
                    rt::sys::fs::close_quiet(fd);
                }
                return left_79__;
            }
        }
    }
    rt::sys::fs::close(fd)
}

pub(crate) fn create_fifo_for_test(path: &str) -> bool {
    let mut mk: Command = rt::sys::command("mkfifo");
    rt::sys::arg(&mut mk, path);
    match 'try_80: {
        let _out: Output = match rt::sys::process::run(&mk) {
            Ok(v) => v,
            Err(e) => break 'try_80 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(IoError { .. })) => false,
        Err(rt::OneOf2::B(Nonzero { .. })) => false,
    }
}

pub(crate) fn create_raw_symlink_for_test(target: &[u8], link: &[u8]) -> bool {
    let argv: Vec<Bytes> = vec![
        heme_cli::raw_arg("ln", &[]),
        heme_cli::raw_arg("-s", &[]),
        heme_cli::raw_arg("", target),
        heme_cli::raw_arg("", link),
    ];
    let cmd: RawCommand = rt::RawCommand::new(argv);
    match 'try_81: {
        let outs: Vec<BytesOutput> = match rt::sys::run_bytes_batch(&vec![cmd], 1) {
            Ok(v) => v,
            Err(e) => break 'try_81 Err(e),
        };
        Ok(outs.len() == 1
            && matches!(outs[0].spawn, None)
            && matches!(outs[0].status, Exit::Code(0)))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

pub(crate) fn assert_no_hidden_temps(dir: &str, expected_count: u64) -> Result<(), IoError> {
    let entries: Vec<DirEntry> = rt::sys::fs::list(dir)?;
    assert_eq!(entries.len() as u64, expected_count);
    for e in entries.iter() {
        assert!(!e.name.starts_with("."));
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(crate) enum InPlaceSpyMode {
    PassThrough,
    FakeSpecialDevice,
    FakeZeroFileId,
    FailClose,
    SwapDirectOnStatOs { path: Str, replacement: Str },
    RetargetOnResolve { link: Str, new_target: Str },
    RetargetAfterRead { link: Str, new_target: Str },
    ReplaceTargetAfterRead { target: Str, replacement: Str },
    ReplaceSymlinkWithHardlinkAfterRead { link: Str, target: Str },
    ReplaceDirectWithSymlinkAfterRead { path: Str, victim: Str },
}

#[derive(Debug)]
pub(crate) struct InPlaceSpyState {
    pub(crate) mode: InPlaceSpyMode,
    pub(crate) triggered: bool,
    pub(crate) read_eof_seen: bool,
    pub(crate) last_open_how: Option<OpenHow>,
    pub(crate) stat_fd_calls: u64,
    pub(crate) read_some_calls: u64,
    pub(crate) write_os_calls: u64,
    pub(crate) open_fd_balance: i64,
    pub(crate) reval_fd_balance: Option<i64>,
}

pub trait InPlaceSpy: Send + Sync {
    fn reset(&self, mode: &InPlaceSpyMode) {
        rt::service::undefined("InPlaceSpy.reset")
    }
    fn last_open_how(&self) -> Option<OpenHow> {
        rt::service::undefined("InPlaceSpy.last_open_how")
    }
    fn stat_fd_calls(&self) -> u64 {
        rt::service::undefined("InPlaceSpy.stat_fd_calls")
    }
    fn read_some_calls(&self) -> u64 {
        rt::service::undefined("InPlaceSpy.read_some_calls")
    }
    fn write_os_calls(&self) -> u64 {
        rt::service::undefined("InPlaceSpy.write_os_calls")
    }
    fn open_fd_balance(&self) -> i64 {
        rt::service::undefined("InPlaceSpy.open_fd_balance")
    }
    fn reval_fd_balance(&self) -> Option<i64> {
        rt::service::undefined("InPlaceSpy.reval_fd_balance")
    }
}
pub static IN_PLACE_SPY: rt::service::Service<dyn InPlaceSpy> = rt::service::Service::new();
pub mod in_place_spy {
    use super::*;
    pub fn reset(mode: &InPlaceSpyMode) {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.reset(mode),
            None => IN_PLACE_SPY.required("InPlaceSpy").reset(mode),
        }
    }
    pub fn last_open_how() -> Option<OpenHow> {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.last_open_how(),
            None => IN_PLACE_SPY.required("InPlaceSpy").last_open_how(),
        }
    }
    pub fn stat_fd_calls() -> u64 {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.stat_fd_calls(),
            None => IN_PLACE_SPY.required("InPlaceSpy").stat_fd_calls(),
        }
    }
    pub fn read_some_calls() -> u64 {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.read_some_calls(),
            None => IN_PLACE_SPY.required("InPlaceSpy").read_some_calls(),
        }
    }
    pub fn write_os_calls() -> u64 {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.write_os_calls(),
            None => IN_PLACE_SPY.required("InPlaceSpy").write_os_calls(),
        }
    }
    pub fn open_fd_balance() -> i64 {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.open_fd_balance(),
            None => IN_PLACE_SPY.required("InPlaceSpy").open_fd_balance(),
        }
    }
    pub fn reval_fd_balance() -> Option<i64> {
        match IN_PLACE_SPY.active() {
            Some(layer) => layer.reval_fd_balance(),
            None => IN_PLACE_SPY.required("InPlaceSpy").reval_fd_balance(),
        }
    }
}

pub(crate) fn swap_symlink_target(link: &str, new_target: &str) -> Result<(), IoError> {
    rt::sys::fs::remove(link)?;
    rt::sys::fs::symlink(new_target, link)
}

pub struct InPlaceSpyFs {
    state: std::sync::Arc<rt::sync::Mutex<InPlaceSpyState>>,
}
impl InPlaceSpyFs {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(InPlaceSpyState {
            mode: InPlaceSpyMode::PassThrough,
            triggered: false,
            read_eof_seen: false,
            last_open_how: None,
            stat_fd_calls: 0,
            read_some_calls: 0,
            write_os_calls: 0,
            open_fd_balance: 0,
            reval_fd_balance: None,
        }));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = rt::sys::FS.provide(layer.clone());
        let guard_1 = IN_PLACE_SPY.provide(layer);
        (guard_1, guard_0)
    }
}
impl rt::sys::Fs for InPlaceSpyFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        let mode: InPlaceSpyMode = (|s: &mut InPlaceSpyState| -> InPlaceSpyMode {
            s.stat_fd_calls += 1;
            s.mode.clone()
        })(&mut *self.state.lock());
        let st: Stat = rt::sys::fs::stat_fd(fd)?;
        match mode {
            InPlaceSpyMode::FakeSpecialDevice => Ok(Stat {
                kind: FileKind::Other,
                ..st
            }),
            InPlaceSpyMode::FakeZeroFileId => Ok(Stat {
                inode: 0,
                inode_hi: 0,
                ..st
            }),
            _ => Ok(st),
        }
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        let retarget: Option<(Str, Str)> = (|s: &mut InPlaceSpyState| -> Option<_> {
            if !s.triggered
                && let InPlaceSpyMode::RetargetOnResolve { link, new_target } = &s.mode
            {
                s.triggered = true;
                return Some((rt::owned(&link), rt::owned(&new_target)));
            }
            None
        })(&mut *self.state.lock());
        if let Some((link, new_target)) = &retarget {
            swap_symlink_target(link, new_target)?;
        }
        rt::sys::fs::resolve(path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        (|s: &mut InPlaceSpyState| -> () {
            s.read_some_calls += 1;
        })(&mut *self.state.lock());
        let n: u64 = rt::sys::fs::read_some(fd, into)?;
        if n == 0 {
            let after_eof: Option<InPlaceSpyMode> = (|s: &mut InPlaceSpyState| -> Option<_> {
                s.read_eof_seen = true;
                if !s.triggered {
                    match s.mode {
                        InPlaceSpyMode::RetargetAfterRead { .. }
                        | InPlaceSpyMode::ReplaceTargetAfterRead { .. }
                        | InPlaceSpyMode::ReplaceSymlinkWithHardlinkAfterRead { .. }
                        | InPlaceSpyMode::ReplaceDirectWithSymlinkAfterRead { .. } => {
                            s.triggered = true;
                            return Some(s.mode.clone());
                        }
                        _ => {}
                    }
                }
                None
            })(&mut *self.state.lock());
            if let Some(action) = &after_eof {
                match action {
                    InPlaceSpyMode::RetargetAfterRead { link, new_target } => {
                        swap_symlink_target(link, new_target)?
                    }
                    InPlaceSpyMode::ReplaceTargetAfterRead {
                        target,
                        replacement,
                    } => rt::sys::fs::rename(replacement, target)?,
                    InPlaceSpyMode::ReplaceSymlinkWithHardlinkAfterRead { link, target } => {
                        rt::sys::fs::remove(link)?;
                        rt::sys::fs::link_os(
                            &rt::OsPath::from_str(target),
                            &rt::OsPath::from_str(link),
                        )?;
                    }
                    InPlaceSpyMode::ReplaceDirectWithSymlinkAfterRead { path, victim } => {
                        rt::sys::fs::remove(path)?;
                        rt::sys::fs::symlink(victim, path)?;
                    }
                    _ => {}
                }
            }
        }
        Ok(n)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let should_fail: bool = (|s: &mut InPlaceSpyState| -> bool {
            s.open_fd_balance -= 1;
            matches!(s.mode, InPlaceSpyMode::FailClose)
        })(&mut *self.state.lock());
        rt::sys::fs::close(fd)?;
        if should_fail {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        };
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        let fd: Fd = rt::sys::fs::open_mode_os(path, how, mode)?;
        (|s: &mut InPlaceSpyState| -> () {
            s.last_open_how = Some(how);
            s.open_fd_balance += 1;
        })(&mut *self.state.lock());
        Ok(fd)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into_os(path, into)
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        (|s: &mut InPlaceSpyState| -> () {
            s.write_os_calls += 1;
        })(&mut *self.state.lock());
        rt::sys::fs::write_os(path, bytes)
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let swap: Option<(Str, Str)> = (|s: &mut InPlaceSpyState| -> Option<_> {
            if s.read_eof_seen && matches!(s.reval_fd_balance, None) {
                s.reval_fd_balance = Some(s.open_fd_balance);
            }
            if !s.triggered
                && let InPlaceSpyMode::SwapDirectOnStatOs {
                    path: target,
                    replacement,
                } = &s.mode
            {
                s.triggered = true;
                return Some((rt::owned(&target), rt::owned(&replacement)));
            }
            None
        })(&mut *self.state.lock());
        if let Some((target, replacement)) = &swap {
            rt::sys::fs::rename(replacement, target)?;
        }
        rt::sys::fs::stat_os(path)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_follow_os(path)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    fn symlink(&self, target: &str, link: &str) -> Result<(), IoError> {
        rt::sys::fs::symlink(target, link)
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_os(path)
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_fd(fd)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
}
impl InPlaceSpy for InPlaceSpyFs {
    fn reset(&self, mode: &InPlaceSpyMode) {
        (|s: &mut InPlaceSpyState| -> () {
            s.mode = mode.clone();
            s.triggered = false;
            s.read_eof_seen = false;
            s.last_open_how = None;
            s.stat_fd_calls = 0;
            s.read_some_calls = 0;
            s.write_os_calls = 0;
            s.open_fd_balance = 0;
            s.reval_fd_balance = None;
        })(&mut *self.state.lock());
    }
    fn last_open_how(&self) -> Option<OpenHow> {
        (|s: &mut InPlaceSpyState| s.last_open_how)(&mut *self.state.lock())
    }
    fn stat_fd_calls(&self) -> u64 {
        (|s: &mut InPlaceSpyState| s.stat_fd_calls)(&mut *self.state.lock())
    }
    fn read_some_calls(&self) -> u64 {
        (|s: &mut InPlaceSpyState| s.read_some_calls)(&mut *self.state.lock())
    }
    fn write_os_calls(&self) -> u64 {
        (|s: &mut InPlaceSpyState| s.write_os_calls)(&mut *self.state.lock())
    }
    fn open_fd_balance(&self) -> i64 {
        (|s: &mut InPlaceSpyState| s.open_fd_balance)(&mut *self.state.lock())
    }
    fn reval_fd_balance(&self) -> Option<i64> {
        (|s: &mut InPlaceSpyState| s.reval_fd_balance)(&mut *self.state.lock())
    }
}

#[test]
fn in_place_i_preserves_0777_regular_permissions_follows_symlinks_distinguishes_trailing_separators_and_rejects_fifos_and_n()
 {
    rt::testing::check(|| {
        {
            let _layer_85 = rt::sys::SystemEnv::provide();
            let _layer_86 = rt::sys::SystemFs::provide();
            let _layer_87 = rt::sys::SystemProcess::provide();
            let _layer_88 = rt::sys::stdio::Capture::provide();

            let root: Str = fresh_dir("inplace_symlinks_702")?;
            let end_83__ = 'defer_83: {
                // 1. Regular file edit/fmt/del -i works across platforms and preserves 0644 bits on POSIX.
                let reg_dir: Str = rt::text(&[&root, &"/reg"]);
                match rt::sys::fs::make_dir_all(&reg_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                let reg644: Str = rt::text(&[&reg_dir, &"/regular644.toml"]);
                match write_file_with_exact_mode(&reg644, b"# header\na=1\nb=2\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                if is_posix() {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&reg644) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                }
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=2"),
                        Str::lit("-i"),
                        reg644.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&reg644) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    }),
                    "# header\na=2\nb=2\n"
                );
                assert!(matches!(
                    (match rt::sys::fs::stat(&reg644) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .kind,
                    FileKind::File
                ));
                if is_posix() {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&reg644) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                }
                assert_eq!(
                    exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), reg644.clone()]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&reg644) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    }),
                    "# header\na = 2\nb = 2\n"
                );
                if is_posix() {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&reg644) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                }
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("del"),
                        Str::lit("b"),
                        Str::lit("-i"),
                        reg644.clone()
                    ]),
                    0
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&reg644) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    }),
                    "# header\na = 2\n"
                );
                if is_posix() {
                    assert_eq!(
                        ((match rt::sys::fs::stat(&reg644) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                }
                match assert_no_hidden_temps(&reg_dir, 1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                // 2. Portable invalid-path and error-path checks (dir, parse error, empty, NUL, trailing sep).
                let err_dir: Str = rt::text(&[&root, &"/errs"]);
                let sub_dir: Str = rt::text(&[&err_dir, &"/subdir"]);
                match rt::sys::fs::make_dir_all(&sub_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                let reg_in_err: Str = rt::text(&[&err_dir, &"/reg.toml"]);
                match write_file_with_exact_mode(&reg_in_err, b"a = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                let bad_toml: Str = rt::text(&[&err_dir, &"/bad.toml"]);
                match write_file_with_exact_mode(&bad_toml, b"a = [\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                };
                let bad_fid: Option<FileId> = (match rt::sys::fs::stat(&bad_toml) {
                    Ok(v) => v,
                    Err(e) => break 'defer_83 Err(e.into()),
                })
                .file_id();
                let missing_target: Str = rt::text(&[&err_dir, &"/does_not_exist.toml"]);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        sub_dir.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        bad_toml.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), bad_toml.clone()]),
                    2
                );
                assert!(
                    (match rt::sys::fs::stat(&bad_toml) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .file_id()
                        == bad_fid
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&bad_toml) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    }),
                    "a = [\n"
                );
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        Str::new()
                    ]),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .contains("No such file or directory")
                );
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_raw(&[
                        heme_cli::raw_arg("--set", &[]),
                        heme_cli::raw_arg("a=1", &[]),
                        heme_cli::raw_arg("-i", &[]),
                        heme_cli::raw_arg("--", &[]),
                        heme_cli::raw_arg(
                            &rt::text(&[&err_dir, &"/nul"]),
                            &[0, 46, 116, 111, 109, 108]
                        )
                    ]),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .contains("Invalid argument")
                );
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        rt::text(&[&sub_dir, &"/"])
                    ]),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .contains("Is a directory")
                );
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        rt::text(&[&reg_in_err, &"/"])
                    ]),
                    2
                );
                if is_posix() {
                    let err_reg_slash: Str = match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert!(
                        err_reg_slash.contains("Not a directory")
                            && !err_reg_slash.contains("Is a directory")
                    );
                }
                rt::sys::stdio::Capture::clear_stderr();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=1"),
                        Str::lit("-i"),
                        rt::text(&[&missing_target, &"/"])
                    ]),
                    2
                );
                assert!(
                    (match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .contains("No such file or directory")
                );
                // 3. POSIX symlink, FIFO, and mode-preservation checks (excludes Windows and Wasm).
                if is_posix() {
                    // Direct same-directory relative symlink (`link.toml -> real.toml`, issue #702).
                    let same_dir: Str = rt::text(&[&root, &"/same"]);
                    match rt::sys::fs::make_dir_all(&same_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let real_path: Str = rt::text(&[&same_dir, &"/real.toml"]);
                    let link_path: Str = rt::text(&[&same_dir, &"/link.toml"]);
                    match write_file_with_exact_mode(&real_path, b"# keep comment\na=1\n", 420) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::symlink("real.toml", &link_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=2"),
                            Str::lit("-i"),
                            link_path.clone()
                        ]),
                        0
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&link_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert_eq!(
                        &*(match rt::sys::fs::read_link(&link_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "real.toml"
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::File
                    ));
                    assert_eq!(
                        ((match rt::sys::fs::stat(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "# keep comment\na=2\n"
                    );
                    match assert_no_hidden_temps(&same_dir, 2) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let real_fid: Option<FileId> = (match rt::sys::fs::stat(&real_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .file_id();
                    assert!(matches!(real_fid, Some(_)));
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a.nested=9"),
                            Str::lit("-i"),
                            link_path.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--del"),
                            Str::lit("missing_key"),
                            Str::lit("-i"),
                            link_path.clone()
                        ]),
                        1
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&link_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(
                        (match rt::sys::fs::stat(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id()
                            == real_fid
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "# keep comment\na=2\n"
                    );
                    assert_eq!(
                        ((match rt::sys::fs::stat(&real_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        420
                    );
                    match assert_no_hidden_temps(&same_dir, 2) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    // Chained cross-directory relative symlinks with 0640 mode (416) and no-op fmt -i.
                    let dir_a: Str = rt::text(&[&root, &"/dir_a"]);
                    let dir_b: Str = rt::text(&[&root, &"/dir_b"]);
                    let dir_c: Str = rt::text(&[&root, &"/dir_c"]);
                    match rt::sys::fs::make_dir_all(&dir_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::make_dir_all(&dir_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::make_dir_all(&dir_c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let chain_target: Str = rt::text(&[&dir_c, &"/target.toml"]);
                    let chain_mid: Str = rt::text(&[&dir_b, &"/mid.toml"]);
                    let chain_entry: Str = rt::text(&[&dir_a, &"/entry.toml"]);
                    match write_file_with_exact_mode(
                        &chain_target,
                        b"[pkg]\nversion=\"0.1.0\"\n",
                        416,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::symlink("../dir_c/target.toml", &chain_mid) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::symlink("../dir_b/mid.toml", &chain_entry) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("set"),
                            Str::lit("--string"),
                            Str::lit("pkg.version"),
                            Str::lit("0.2.0"),
                            Str::lit("-i"),
                            chain_entry.clone()
                        ]),
                        0
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), chain_entry.clone()]),
                        0
                    );
                    let chain_fid_before_noop: Option<FileId> =
                        (match rt::sys::fs::stat(&chain_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id();
                    assert!(matches!(chain_fid_before_noop, Some(_)));
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), chain_entry.clone()]),
                        0
                    );
                    assert!(
                        (match rt::sys::fs::stat(&chain_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id()
                            == chain_fid_before_noop
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&chain_entry) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert_eq!(
                        &*(match rt::sys::fs::read_link(&chain_entry) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "../dir_b/mid.toml"
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&chain_mid) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert_eq!(
                        &*(match rt::sys::fs::read_link(&chain_mid) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "../dir_c/target.toml"
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&chain_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::File
                    ));
                    assert_eq!(
                        ((match rt::sys::fs::stat(&chain_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .mode
                            & 511),
                        416
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&chain_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "[pkg]\nversion = \"0.2.0\"\n"
                    );
                    match assert_no_hidden_temps(&dir_a, 1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match assert_no_hidden_temps(&dir_b, 1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match assert_no_hidden_temps(&dir_c, 1) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    // Symlink error cases and isolated writerless FIFO in err_dir.
                    let reg_link_in_err: Str = rt::text(&[&err_dir, &"/reg_link.toml"]);
                    match rt::sys::fs::symlink("reg.toml", &reg_link_in_err) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("fmt"),
                            Str::lit("-i"),
                            rt::text(&[&reg_link_in_err, &"/"])
                        ]),
                        2
                    );
                    let err_link_slash: Str = match rt::sys::stdio::Capture::stderr_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert!(
                        err_link_slash.contains("Not a directory")
                            && !err_link_slash.contains("Is a directory")
                    );
                    let dangling: Str = rt::text(&[&err_dir, &"/dangling.toml"]);
                    match rt::sys::fs::symlink("does_not_exist.toml", &dangling) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            dangling.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), dangling.clone()]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&dangling) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(
                        !(match rt::sys::fs::exists(&missing_target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                    );
                    let loop_a: Str = rt::text(&[&err_dir, &"/loop_a.toml"]);
                    let loop_b: Str = rt::text(&[&err_dir, &"/loop_b.toml"]);
                    match rt::sys::fs::symlink("loop_b.toml", &loop_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    match rt::sys::fs::symlink("loop_a.toml", &loop_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            loop_a.clone()
                        ]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&loop_a) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(matches!(
                        (match rt::sys::fs::stat(&loop_b) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    let dir_link: Str = rt::text(&[&err_dir, &"/dir_link.toml"]);
                    match rt::sys::fs::symlink("subdir", &dir_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            dir_link.clone()
                        ]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&dir_link) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    let bad_link: Str = rt::text(&[&err_dir, &"/bad_link.toml"]);
                    match rt::sys::fs::symlink("bad.toml", &bad_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            bad_link.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), bad_link.clone()]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&bad_link) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(
                        (match rt::sys::fs::stat(&bad_toml) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id()
                            == bad_fid
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&bad_toml) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "a = [\n"
                    );
                    let fifo_path: Str = rt::text(&[&err_dir, &"/pipe.fifo"]);
                    let fifo_link: Str = rt::text(&[&err_dir, &"/fifo_link.toml"]);
                    assert!(create_fifo_for_test(&fifo_path));
                    match rt::sys::fs::symlink("pipe.fifo", &fifo_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            fifo_path.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), fifo_path.clone()]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("a=1"),
                            Str::lit("-i"),
                            fifo_link.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), fifo_link.clone()]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&fifo_path) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Other
                    ));
                    assert!(matches!(
                        (match rt::sys::fs::stat(&fifo_link) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    match assert_no_hidden_temps(&err_dir, 11) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                } else {
                    match assert_no_hidden_temps(&err_dir, 3) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                }
                // 4. Non-UTF-8 symlink path and non-UTF-8 symlink target fail closed without modifying files.
                if cfg!(target_os = "linux") {
                    let raw_dir: Str = rt::text(&[&root, &"/nonutf8_links"]);
                    match rt::sys::fs::make_dir_all(&raw_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let utf8_real: Str = rt::text(&[&raw_dir, &"/real.toml"]);
                    match write_file_with_exact_mode(&utf8_real, b"a=1\n", 420) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let utf8_real_fid: Option<FileId> = (match rt::sys::fs::stat(&utf8_real) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    })
                    .file_id();
                    let tmp_link: Str = rt::text(&[&raw_dir, &"/tmp_link.toml"]);
                    match rt::sys::fs::symlink("real.toml", &tmp_link) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let raw_link_bytes: Bytes = heme_cli::raw_arg(
                        &rt::text(&[&raw_dir, &"/link-"]),
                        &[0xff, 46, 116, 111, 109, 108],
                    );
                    let raw_link_os: OsPath = rt::OsPath::from_bytes(&raw_link_bytes);
                    match rt::sys::fs::rename_os(&rt::OsPath::from_str(&tmp_link), &raw_link_os) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert_eq!(
                        exec_raw(&[
                            heme_cli::raw_arg("--set", &[]),
                            heme_cli::raw_arg("a=2", &[]),
                            heme_cli::raw_arg("-i", &[]),
                            heme_cli::raw_arg("--", &[]),
                            rt::clone_vec(&raw_link_bytes)
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_raw(&[
                            heme_cli::raw_arg("fmt", &[]),
                            heme_cli::raw_arg("-i", &[]),
                            heme_cli::raw_arg("--", &[]),
                            rt::clone_vec(&raw_link_bytes)
                        ]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat_os(&raw_link_os) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(
                        (match rt::sys::fs::stat(&utf8_real) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id()
                            == utf8_real_fid
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&utf8_real) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        }),
                        "a=1\n"
                    );
                    let raw_target_leaf: Bytes =
                        heme_cli::raw_arg("target-", &[0xff, 46, 116, 111, 109, 108]);
                    let raw_target_bytes: Bytes = heme_cli::raw_arg(
                        &rt::text(&[&raw_dir, &"/target-"]),
                        &[0xff, 46, 116, 111, 109, 108],
                    );
                    let raw_target_os: OsPath = rt::OsPath::from_bytes(&raw_target_bytes);
                    match rt::sys::fs::write_os(&raw_target_os, &"b=1\n".as_bytes().to_vec()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    let raw_target_fid: Option<FileId> =
                        (match rt::sys::fs::stat_os(&raw_target_os) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id();
                    let utf8_to_raw_link: Str = rt::text(&[&raw_dir, &"/utf8_to_raw.toml"]);
                    let raw_link_str_bytes: Bytes = heme_cli::raw_arg(&utf8_to_raw_link, &[]);
                    assert!(create_raw_symlink_for_test(
                        &raw_target_leaf,
                        &raw_link_str_bytes
                    ));
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--set"),
                            Str::lit("b=2"),
                            Str::lit("-i"),
                            utf8_to_raw_link.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("fmt"),
                            Str::lit("-i"),
                            utf8_to_raw_link.clone()
                        ]),
                        2
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat(&utf8_to_raw_link) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert!(
                        (match rt::sys::fs::stat_os(&raw_target_os) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        })
                        .file_id()
                            == raw_target_fid
                    );
                    assert!(
                        &match rt::sys::fs::read_os(&raw_target_os) {
                            Ok(v) => v,
                            Err(e) => break 'defer_83 Err(e.into()),
                        } == b"b=1\n"
                    );
                    let listing: DirListing = match rt::sys::fs::list_lossless(&raw_dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_83 Err(e.into()),
                    };
                    assert!(listing.entries.len() == 2 && listing.invalid.len() == 2);
                };
                Ok(())
            };
            let _ = match 'try_84: {
                match rt::sys::fs::remove_tree(&root) {
                    Ok(v) => v,
                    Err(e) => break 'try_84 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_83__
        }
    });
}

#[test]
fn in_place_i_validates_opened_fd_before_reading_skips_writes_on_no_op_and_fails_closed_on_symlink_retarget_or_replacement()
 {
    rt::testing::check(|| {
        let root: Str = {
            let _layer_89 = rt::sys::SystemEnv::provide();
            let _layer_90 = rt::sys::SystemFs::provide();

            fresh_dir("inplace_spy_702")?
        };
        let end_91__ = 'defer_91: {
            let file_a: Str = rt::text(&[&root, &"/a.toml"]);
            let direct_pre: Str = rt::text(&[&root, &"/direct_pre.toml"]);
            let direct_pre_repl: Str = rt::text(&[&root, &"/direct_pre_repl.toml"]);
            let direct_post: Str = rt::text(&[&root, &"/direct_post.toml"]);
            let direct_post_repl: Str = rt::text(&[&root, &"/direct_post_repl.toml"]);
            let close_fail_file: Str = rt::text(&[&root, &"/close_fail.toml"]);
            let bad_parse: Str = rt::text(&[&root, &"/bad_parse.toml"]);
            {
                let _layer_92 = rt::sys::SystemFs::provide();

                match write_file_with_exact_mode(&file_a, b"a = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&direct_pre, b"p = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&direct_pre_repl, b"p = 99\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&direct_post, b"d = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&direct_post_repl, b"d = 77\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&close_fail_file, b"k = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&bad_parse, b"broken = [\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                }
            }
            {
                let _layer_93 = rt::sys::SystemEnv::provide();
                let _layer_94 = rt::sys::SystemFs::provide();
                let _layer_95 = InPlaceSpyFs::provide();
                let _layer_96 = rt::sys::stdio::Null::provide();

                // 1. Direct no-op fmt -i: ReadNonBlock open, zero write_os calls, unchanged FileId.
                let fid_a0: Option<FileId> = (match rt::sys::fs::stat(&file_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::PassThrough);
                assert_eq!(
                    exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), file_a.clone()]),
                    0
                );
                assert!(in_place_spy::last_open_how() == Some(OpenHow::ReadNonBlock));
                assert_eq!(in_place_spy::stat_fd_calls(), 1);
                assert!(in_place_spy::read_some_calls() > 0);
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert!(
                    (match rt::sys::fs::stat(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_a0
                );
                // 2. Special file (FileKind.Other on stat_fd) fails before any read_some or write_os.
                in_place_spy::reset(&InPlaceSpyMode::FakeSpecialDevice);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=9"),
                        Str::lit("-i"),
                        file_a.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::last_open_how() == Some(OpenHow::ReadNonBlock));
                assert_eq!(in_place_spy::stat_fd_calls(), 1);
                assert_eq!(in_place_spy::read_some_calls(), 0);
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "a = 1\n"
                );
                // 3. Unavailable FileId (inode == 0, inode_hi == 0) fails closed before reading.
                in_place_spy::reset(&InPlaceSpyMode::FakeZeroFileId);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=9"),
                        Str::lit("-i"),
                        file_a.clone()
                    ]),
                    2
                );
                assert_eq!(in_place_spy::read_some_calls(), 0);
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "a = 1\n"
                );
                // 4. Direct regular file swapped between open_mode_os and lstat fails before reading.
                let repl_fid: Option<FileId> = (match rt::sys::fs::stat(&direct_pre_repl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::SwapDirectOnStatOs {
                    path: direct_pre.clone(),
                    replacement: direct_pre_repl.clone(),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("p=2"),
                        Str::lit("-i"),
                        direct_pre.clone()
                    ]),
                    2
                );
                assert_eq!(in_place_spy::read_some_calls(), 0);
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&direct_pre) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "p = 99\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&direct_pre) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == repl_fid
                );
                // 5. Direct regular file replaced after read fails revalidation with anchor open.
                let post_repl_fid: Option<FileId> = (match rt::sys::fs::stat(&direct_post_repl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::ReplaceTargetAfterRead {
                    target: direct_post.clone(),
                    replacement: direct_post_repl.clone(),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("d=2"),
                        Str::lit("-i"),
                        direct_post.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::read_some_calls() > 0);
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&direct_post) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "d = 77\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&direct_post) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == post_repl_fid
                );
                // 6. Successful-path Fs.close failures propagate on both no-op and changed runs.
                let close_fail_fid: Option<FileId> = (match rt::sys::fs::stat(&close_fail_file) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::FailClose);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("fmt"),
                        Str::lit("-i"),
                        close_fail_file.clone()
                    ]),
                    2
                );
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert!(
                    (match rt::sys::fs::stat(&close_fail_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == close_fail_fid
                );
                in_place_spy::reset(&InPlaceSpyMode::FailClose);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("k=2"),
                        Str::lit("-i"),
                        close_fail_file.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&close_fail_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "k = 1\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&close_fail_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == close_fail_fid
                );
                // 7. Parse error on -i closes anchor cleanly with zero writes.
                in_place_spy::reset(&InPlaceSpyMode::PassThrough);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("x=1"),
                        Str::lit("-i"),
                        bad_parse.clone()
                    ]),
                    2
                );
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&bad_parse) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "broken = [\n"
                );
                // 8. Successful changed write holds anchor open through revalidation and closes cleanly.
                in_place_spy::reset(&InPlaceSpyMode::PassThrough);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("k=2"),
                        Str::lit("-i"),
                        close_fail_file.clone()
                    ]),
                    0
                );
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 1);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&close_fail_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "k = 2\n"
                );
            }
            // 9. POSIX symlink & hardlink race checks (retargeting, target/symlink swaps, parent-dir swap).
            if !is_posix() {
                break 'defer_91 Ok(());
            }
            let file_b: Str = rt::text(&[&root, &"/b.toml"]);
            let file_c: Str = rt::text(&[&root, &"/c.toml"]);
            let link_ab: Str = rt::text(&[&root, &"/link.toml"]);
            let direct_path: Str = rt::text(&[&root, &"/direct.toml"]);
            let victim_path: Str = rt::text(&[&root, &"/victim.toml"]);
            let hlink_target: Str = rt::text(&[&root, &"/hlink_target.toml"]);
            let hlink_entry: Str = rt::text(&[&root, &"/hlink_entry.toml"]);
            let same_ino_a: Str = rt::text(&[&root, &"/same_ino_a.toml"]);
            let same_ino_b: Str = rt::text(&[&root, &"/same_ino_b.toml"]);
            let same_ino_link: Str = rt::text(&[&root, &"/same_ino_link.toml"]);
            let pdir_a: Str = rt::text(&[&root, &"/pdir_a"]);
            let pdir_b: Str = rt::text(&[&root, &"/pdir_b"]);
            let pdir_a_cfg: Str = rt::text(&[&pdir_a, &"/config.toml"]);
            let pdir_b_cfg: Str = rt::text(&[&pdir_b, &"/config.toml"]);
            let pdir_cur: Str = rt::text(&[&root, &"/current"]);
            {
                let _layer_97 = rt::sys::SystemFs::provide();

                match write_file_with_exact_mode(&file_b, b"b = 2\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&file_c, b"c = 3\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::symlink("a.toml", &link_ab) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&direct_path, b"x = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&victim_path, b"victim = true\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&hlink_target, b"h = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::symlink("hlink_target.toml", &hlink_entry) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&same_ino_a, b"s = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::link_os(
                    &rt::OsPath::from_str(&same_ino_a),
                    &rt::OsPath::from_str(&same_ino_b),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::symlink("same_ino_a.toml", &same_ino_link) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&pdir_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&pdir_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match write_file_with_exact_mode(&pdir_a_cfg, b"p = 1\n", 420) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::link_os(
                    &rt::OsPath::from_str(&pdir_a_cfg),
                    &rt::OsPath::from_str(&pdir_b_cfg),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::fs::symlink("pdir_a", &pdir_cur) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                }
            }
            {
                let _layer_98 = rt::sys::SystemEnv::provide();
                let _layer_99 = rt::sys::SystemFs::provide();
                let _layer_100 = InPlaceSpyFs::provide();
                let _layer_101 = rt::sys::stdio::Null::provide();

                let fid_a0: Option<FileId> = (match rt::sys::fs::stat(&file_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                let fid_b0: Option<FileId> = (match rt::sys::fs::stat(&file_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                // No-op fmt -i through symlink skips write_os.
                in_place_spy::reset(&InPlaceSpyMode::PassThrough);
                assert_eq!(
                    exec_words(&vec![Str::lit("fmt"), Str::lit("-i"), link_ab.clone()]),
                    0
                );
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert!(
                    (match rt::sys::fs::stat(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_a0
                );
                // Symlink retargeted A -> B during Fs.resolve fails before reading.
                in_place_spy::reset(&InPlaceSpyMode::RetargetOnResolve {
                    link: link_ab.clone(),
                    new_target: Str::lit("b.toml"),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=9"),
                        Str::lit("-i"),
                        link_ab.clone()
                    ]),
                    2
                );
                assert_eq!(in_place_spy::read_some_calls(), 0);
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "a = 1\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "b = 2\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_a0
                );
                assert!(
                    (match rt::sys::fs::stat(&file_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_b0
                );
                match swap_symlink_target(&link_ab, "a.toml") {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                // Symlink retargeted A -> B after read fails revalidation.
                in_place_spy::reset(&InPlaceSpyMode::RetargetAfterRead {
                    link: link_ab.clone(),
                    new_target: Str::lit("b.toml"),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=9"),
                        Str::lit("-i"),
                        link_ab.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::read_some_calls() > 0);
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "a = 1\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "b = 2\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_a0
                );
                assert!(
                    (match rt::sys::fs::stat(&file_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_b0
                );
                // Resolved target A replaced by C after read fails revalidation.
                match swap_symlink_target(&link_ab, "a.toml") {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                let fid_c0: Option<FileId> = (match rt::sys::fs::stat(&file_c) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::ReplaceTargetAfterRead {
                    target: file_a.clone(),
                    replacement: file_c.clone(),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("a=9"),
                        Str::lit("-i"),
                        link_ab.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "c = 3\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&file_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == fid_c0
                );
                // Direct regular file replaced by symlink after read fails revalidation.
                let victim_fid: Option<FileId> = (match rt::sys::fs::stat(&victim_path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::ReplaceDirectWithSymlinkAfterRead {
                    path: direct_path.clone(),
                    victim: Str::lit("victim.toml"),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("x=2"),
                        Str::lit("-i"),
                        direct_path.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert!(matches!(
                    (match rt::sys::fs::stat(&direct_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .kind,
                    FileKind::Symlink
                ));
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&victim_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "victim = true\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&victim_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == victim_fid
                );
                // Symlink replaced by hardlink to same target inode fails on InPlaceKind / path change.
                let hlink_fid: Option<FileId> = (match rt::sys::fs::stat(&hlink_target) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                in_place_spy::reset(&InPlaceSpyMode::ReplaceSymlinkWithHardlinkAfterRead {
                    link: hlink_entry.clone(),
                    target: hlink_target.clone(),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("h=2"),
                        Str::lit("-i"),
                        hlink_entry.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert!(matches!(
                    (match rt::sys::fs::stat(&hlink_entry) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .kind,
                    FileKind::File
                ));
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&hlink_target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "h = 1\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&hlink_target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == hlink_fid
                );
                // Same-inode hardlink symlink retarget fails on resolved path change.
                let same_ino_fid: Option<FileId> = (match rt::sys::fs::stat(&same_ino_a) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                assert!(
                    (match rt::sys::fs::stat(&same_ino_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == same_ino_fid
                );
                in_place_spy::reset(&InPlaceSpyMode::RetargetAfterRead {
                    link: same_ino_link.clone(),
                    new_target: Str::lit("same_ino_b.toml"),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("s=2"),
                        Str::lit("-i"),
                        same_ino_link.clone()
                    ]),
                    2
                );
                assert!(in_place_spy::read_some_calls() > 0);
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&same_ino_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "s = 1\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&same_ino_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "s = 1\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&same_ino_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == same_ino_fid
                );
                assert!(
                    (match rt::sys::fs::stat(&same_ino_b) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == same_ino_fid
                );
                // Symlinked parent dir retargeted between hardlinked leaves (`current -> pdir_a` swapped
                // to `pdir_b`, both containing hardlinked `config.toml`): leaf FileId and orig_path still
                // match, so parent_id revalidation catches the swap and refuses to overwrite pdir_b's entry.
                let pcfg_fid: Option<FileId> = (match rt::sys::fs::stat(&pdir_a_cfg) {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                })
                .file_id();
                assert!(
                    (match rt::sys::fs::stat(&pdir_b_cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == pcfg_fid
                );
                assert!(
                    (match rt::sys::fs::stat(&pdir_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        != (match rt::sys::fs::stat(&pdir_b) {
                            Ok(v) => v,
                            Err(e) => break 'defer_91 Err(e.into()),
                        })
                        .file_id()
                );
                in_place_spy::reset(&InPlaceSpyMode::RetargetAfterRead {
                    link: pdir_cur.clone(),
                    new_target: Str::lit("pdir_b"),
                });
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--set"),
                        Str::lit("p=2"),
                        Str::lit("-i"),
                        rt::text(&[&pdir_cur, &"/config.toml"])
                    ]),
                    2
                );
                assert!(in_place_spy::read_some_calls() > 0);
                assert!(in_place_spy::reval_fd_balance() == Some(1));
                assert_eq!(in_place_spy::write_os_calls(), 0);
                assert_eq!(in_place_spy::open_fd_balance(), 0);
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&pdir_a_cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "p = 1\n"
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&pdir_b_cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    }),
                    "p = 1\n"
                );
                assert!(
                    (match rt::sys::fs::stat(&pdir_a_cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == pcfg_fid
                );
                assert!(
                    (match rt::sys::fs::stat(&pdir_b_cfg) {
                        Ok(v) => v,
                        Err(e) => break 'defer_91 Err(e.into()),
                    })
                    .file_id()
                        == pcfg_fid
                );
                Ok(())
            }
        };
        {
            let _ = {
                let _layer_103 = rt::sys::SystemFs::provide();

                match 'try_102: {
                    match rt::sys::fs::remove_tree(&root) {
                        Ok(v) => v,
                        Err(e) => break 'try_102 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                }
            };
        }
        end_91__
    });
}

#[test]
fn tagged_decoder_mode_exits_1_on_invalid_toml_and_utf_8_while_keeping_exit_2_for_usage_i_o_and_get_parse_errors()
 {
    rt::testing::check(|| {
        {
            let _layer_105 = rt::sys::SystemEnv::provide();
            let _layer_106 = rt::sys::SystemFs::provide();
            let _layer_107 = rt::sys::stdio::Capture::provide();

            let root = fresh_dir("tagged_exit")?;
            let end_104__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_104: {
                rt::Flow::Value({
                    let good = rt::text(&[&root, &"/good.toml"]);
                    let bad = rt::text(&[&root, &"/bad.toml"]);
                    let raw_bad = rt::text(&[&root, &"/bad_utf8.toml"]);
                    match rt::sys::write_text(&good, "a = 1\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&bad, "a = [1,, 2]\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&raw_bad, &vec![0xff, 0xfe]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(exec_words(&vec![Str::lit("--tagged"), good.clone()]), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        "{\"a\":{\"type\":\"integer\",\"value\":\"1\"}}\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    rt::sys::stdio::Capture::clear_stdout();
                    assert_eq!(exec_words(&vec![Str::lit("--tagged"), bad.clone()]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains(&*rt::text(&[&bad, &":"]))
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(exec_words(&vec![Str::lit("--tagged"), raw_bad.clone()]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("input is not valid UTF-8")
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    rt::sys::stdio::Capture::feed_text("a = [1,, 2]\n");
                    assert_eq!(exec_words(&vec![Str::lit("--tagged")]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("<stdin>:1:8:")
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    rt::sys::stdio::Capture::feed_text("= broken\n");
                    assert_eq!(exec_words(&vec![Str::lit("--tagged"), Str::lit("-")]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("<stdin>:")
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    rt::sys::stdio::Capture::feed(&[0xff, 0xfe]);
                    assert_eq!(exec_words(&vec![Str::lit("--tagged")]), 1);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("<stdin>:1:1: input is not valid UTF-8 (byte 0)")
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    // TOML 1.1 construct rejected under `--toml 1.0 --tagged` exits 1; accepted under default 1.1.
                    let v11_doc = "at = 07:32\n";
                    rt::sys::stdio::Capture::feed_text(v11_doc);
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--toml"),
                            Str::lit("1.0"),
                            Str::lit("--tagged")
                        ]),
                        1
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("<stdin>:")
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    rt::sys::stdio::Capture::feed_text(v11_doc);
                    assert_eq!(exec_words(&vec![Str::lit("--tagged")]), 0);
                    assert!(
                        (match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        })
                        .contains("\"07:32:00\"")
                    );
                    rt::sys::stdio::Capture::clear_stdout();
                    // `--tagged --get` preserves exit 1 for missing key and exit 2 for malformed TOML.
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--tagged"),
                            Str::lit("--get"),
                            Str::lit("missing"),
                            good.clone()
                        ]),
                        1
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--tagged"),
                            Str::lit("--get"),
                            Str::lit("a"),
                            bad.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_104 rt::Flow::Return(Err(e.into())),
                        }),
                        ""
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    // Untagged mode and `--check` (with or without `--tagged`) keep exit 2 on malformed input.
                    assert_eq!(exec_words(&vec![bad.clone()]), 2);
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(exec_words(&vec![Str::lit("--check"), bad.clone()]), 2);
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--tagged"),
                            Str::lit("--check"),
                            bad.clone()
                        ]),
                        2
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![Str::lit("--tagged"), Str::lit("--unknown")]),
                        2
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--toml"),
                            Str::lit("0.5"),
                            Str::lit("--tagged")
                        ]),
                        2
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![Str::lit("--tagged"), good.clone(), bad.clone()]),
                        2
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--tagged"),
                            rt::text(&[&root, &"/missing.toml"])
                        ]),
                        2
                    );
                    rt::sys::stdio::Capture::clear_stderr();
                })
            };
            let _ = rt::sys::fs::remove_tree(&root);
            match end_104__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_108 = rt::sys::SystemFs::provide();
            let _layer_109 = rt::sys::stdio::BrokenPipe::provide();

            assert_eq!(exec_words(&vec![Str::lit("--tagged"), Str::lit("-")]), 0);
        }
        {
            let _layer_110 = rt::sys::SystemFs::provide();
            let _layer_111 = rt::sys::stdio::Full::provide();

            assert_eq!(exec_words(&vec![Str::lit("--tagged"), Str::lit("-")]), 2);
            Ok(())
        }
    });
}
