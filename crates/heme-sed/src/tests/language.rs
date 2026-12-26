//! Scripts: syntax, regexes, escapes, addresses and commands.
use super::tables::*;
use super::*;
use crate::regex::Regex;
use crate::translate::Flags;

const RECURSIVE_CTRL_ESCAPE: &str = "recursive escaping after \\c not allowed";

fn compile(raw: &[u8], dialect: Dialect, flags: Flags) -> Regex {
    Regex::new(raw, dialect, flags).unwrap_or_else(|e| panic!("{}", e.msg))
}

fn vm_error(script: &str, input: &str) -> String {
    let r = try_vm(parse_prog(script, cfg()), input.as_bytes(), cfg());
    r.expect_err("the script fails").msg
}

#[test]
fn script_syntax_address_substitution_and_missing_label_errors_report_expected_exit_codes() {
    let bre = cfg();
    for &bad in BRE_PARSE_FAILS {
        assert_parse_err(bad, bre)
    }
    assert_parse_ok("1{p};2{p}", bre);
    assert_parse_err("s/a/b/gg", bre);
    assert_parse_err("s/a/b/g2g", bre);
    assert_parse_err("s/a/b/ggp", bre);
    assert_parse_ok("s/a/b/gp", bre);
    assert_parse_err(
        "s/a{2,1}/X/",
        Cfg {
            dialect: Dialect::Ere,
            ..cfg()
        },
    );
    assert_parse_err(
        "s/*a/X/g",
        Cfg {
            dialect: Dialect::Ere,
            ..cfg()
        },
    );
    assert_parse_err(
        "s/+a/X/g",
        Cfg {
            dialect: Dialect::Ere,
            ..cfg()
        },
    );
    assert_parse_err(
        "s/?a/X/g",
        Cfg {
            dialect: Dialect::Ere,
            ..cfg()
        },
    );
    assert_parse_err("s/a/X/0", bre);

    {
        let _world = world::enter();
        assert_sed(
            "1{p};2{p}",
            "a\nb\n",
            "a\nb\n",
            Cfg {
                quiet: true,
                ..cfg()
            },
        );
    }
    for &(script, needle) in SCRIPT_SYNTAX_ERRS {
        assert_exit2(&[script], "a\n", needle);
    }
    assert_exec_ok(&["//d"], "", "");
    let (code, out_text, err_text) = exec_hermetic(&["b missing"], "a\n");
    assert_eq!(code, 4);
    assert_eq!(out_text, "");
    assert!(err_text.contains("can't find label for jump to `missing'"));
}

#[test]
fn bre_and_ere_compilation_handles_groups_anchors_intervals_and_leading_brackets() {
    let anchored = compile(b"^a", Dialect::Bre, Flags::default());
    assert_eq!(anchored.anchors(), [true, false]);
    assert_eq!(anchored.groups, 0);

    let grouped = compile(b"\\(a\\)\\(b\\)$", Dialect::Bre, Flags::default());
    assert_eq!(grouped.groups, 2);
    assert_eq!(grouped.anchors(), [false, true]);

    let folded = compile(
        b"abc",
        Dialect::Ere,
        Flags {
            icase: true,
            ..Flags::default()
        },
    );
    assert!(folded.shape.icase);
    assert!(!folded.multiline);
    assert_eq!(folded.groups, 0);

    {
        let _world = world::enter();
        assert_sed_mode_cases(BRE_COMPILE_CASES);
    }
}

#[test]
fn regex_compilation_handles_escaped_asterisks_stacked_quantifiers_brackets_and_posix_plus() {
    let bre = cfg();
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };
    for bad in ["s/[^]/X/", "s/[\\c]/X/", "s/[\\"] {
        assert_parse_err(bad, bre)
    }
    for script in [r"s/a**/X/", r"s/\(a\)\{1,2\}*/X/", r"s/a*\{2\}/X/"] {
        assert_parse_err_exact(script, bre, "Invalid preceding regular expression");
        assert_parse_err_exact(script, bre_posix, "Invalid preceding regular expression");
    }
    assert_parse_err(r"s/a\?*/X/", bre);
    assert_parse_err(r"s/a\+\{2\}/X/", bre);
    assert_parse_err(r"s/a\|**/X/", bre_posix);

    {
        let _world = world::enter();
        assert_sed_cases(BRE_STAR_AND_BRACKET_CASES, bre);
        assert_sed_mode_cases(STACKED_QUANT_CASES);
        assert_sed("s/a**/X/", "aab\n", "Xb\n", ere);
        assert_sed(r"s/a*\+/X/", "aab\n", "Xb\n", bre);
        assert_sed(r"s/a*\+/X/", "aab\naa+b\n", "aab\nXb\n", bre_posix);
        assert_sed(r"s/a\?*/X/", "aa\n", "Xa\n", bre_posix);
        assert_sed(r"s/a\|\{2\}/X/", "a||\n", "X\n", bre_posix);
    }
    assert_exec_ok(&["-E", "--posix", "s/a**/X/;s/[b]+/Y/g"], "aabb\n", "XY\n");
    let posix_plus = [
        (r"s/[a]\+/X/g", "aa+\n", "aX\n"),
        (r"s/^[a]\+//", "aa+\n", "aa+\n"),
        (r"s/[a]\+$//", "aa+\n", "a\n"),
        (r"s/[a]\+:[b]\+/X/g", "a:b a+:b+\n", "a:b X\n"),
    ];
    for (script, input, want) in posix_plus {
        assert_exec_ok(&["--posix", script], input, want);
    }
}

#[test]
fn backreferences_end_after_one_digit_and_reject_step_budget_exhaustion() {
    let bre = cfg();
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    let input = "aa1\na\t\n";
    let pat = "s/\\(a\\|a\\)*\\(b\\|b\\)*\\(c\\)\\3/<<MATCH>>/";
    let ok_in = "aaaaaaaabbbbbbbbxcc\n";
    let bomb_in = "aaaaaaaaaaaabbbbbbbbbbbbxcc\n";

    {
        let _world = world::enter();
        assert_sed("s/[[:digit:]]\\+/N/", "abc123\n", "abcN\n", bre);
        assert_sed("s/\\(a\\)\\(b\\)\\(c\\)/\\3\\2\\1/", "abc\n", "cba\n", bre);
        assert_sed(
            "s/\\(a\\)\\(b\\)\\(c\\)\\(d\\)\\(e\\)\\(f\\)\\(g\\)\\(h\\)\\(i\\)/\\9\\8\\7\\6\\5\\4\\3\\2\\1/",
            "abcdefghi\n",
            "ihgfedcba\n",
            bre,
        );
        assert_sed(r"s/\(a\)\11/X/", input, "X\na\t\n", bre);
        assert_sed(r"/\(a\)\11/d", input, "a\t\n", bre);
        assert_sed(r"s/(a)\10/X/", "aa0\n", "X\n", ere);
        assert_sed(
            r"s/(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\10/X/",
            "abcdefghija0\nabcdefghijj\n",
            "X\nabcdefghijj\n",
            ere,
        );
        assert_sed(r"s/(a)\1\o061/X/", input, "X\na\t\n", ere);
        assert_sed(r"s/\(a\)\11/\11:\01/", input, "a1:aa11\na\t\n", bre_posix);
        assert_sed(r"s/[\11]/X/g", "1\\\t\n", "XX\t\n", bre);
        assert_sed(r"s/\011/X/;s/\o011/Y/", "011\t\n", "XY\n", bre);

        assert_sed(pat, ok_in, "aaaaaaaabbbbbbbbx<<MATCH>>\n", bre);
        let sub_err = vm_error(pat, bomb_in);
        assert!(sub_err.contains("step limit"));
        let addr_err = vm_error("/\\(a\\|a\\)*\\(b\\|b\\)*\\(c\\)\\3/d", bomb_in);
        assert!(addr_err.contains("step limit"));
    }

    {
        let _world = world::enter();
        write_text("/budget_in.txt", bomb_in);
        let (code, _, _) = exec_in_fs(&["-i", pat, "/budget_in.txt"], "");
        assert!(code != 0);
        assert_eq!(read_text("/budget_in.txt"), bomb_in);
    }
}

#[test]
fn substitution_handles_flags_captures_case_escapes_zero_length_matches_and_word_boundaries() {
    {
        let _world = world::enter();
        assert_sed_mode_cases(SUBST_CASES);
    }
    for &(script, input, want) in WORD_BOUNDARY_CASES {
        assert_exec_ok(&[script], input, want);
    }
    assert_exec_ok(&["-E", "s/^foo|bar/X/g"], "foobar foo bar\n", "XX foo X\n");

    {
        let _world = world::enter();
        for (script, want) in [
            ("s/\\bfoo/bar/g", &b"\xffbar xfoo bar\n"[..]),
            ("s/\\bfoo/bar/2", b"\xfffoo xfoo bar\n"),
        ] {
            let input = b"\xfffoo xfoo foo\n";
            let (code, out, err) = exec_bytes(&[script.as_bytes()], input, &[]);
            assert_eq!((code, &out[..], &err[..]), (0, want, &b""[..]));
        }
    }
}

#[test]
fn alternation_captures_and_non_dfa_backends_pick_posix_leftmost_longest_matches() {
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };
    let ere_nul = Cfg {
        dialect: Dialect::Ere,
        sep: 0,
        ..cfg()
    };
    let dot_prog = parse_prog("s/.|.../X/", ere);
    assert!(dot_prog.regexes[0].uses_pike());

    let wide_arms: Vec<String> = (0..70).map(|i| format!("k{}{}", i / 10, i % 10)).collect();
    let wide_arms = wide_arms.join("|");

    {
        let _world = world::enter();
        assert_sed_mode_cases(ALT_AND_LEFTMOST_CASES);
        assert_sed(
            &format!("s/{wide_arms}|a|ab/[&]/g"),
            "ab a k00\n",
            "[ab] [a] [k00]\n",
            ere,
        );
        assert_sed(
            &format!("s/({wide_arms})|(a)|(ab)/[&][\\2][\\3]/g"),
            "ab a\n",
            "[ab][][ab] [a][a][]\n",
            ere,
        );

        assert_fast_eq(
            "s/\\xff|\\xff\\xff\\xff/X/g",
            b"\xff\xff\xff\xff\n",
            b"XX\n",
            ere,
        );
        let raw_in = b"\x80\x81\x82\xff\n";
        assert_fast_eq("s/.|.../X/g", raw_in, b"XX\n", ere);
        assert_fast_eq(
            "s/(.)|(...)/[\\2:\\1]/g",
            raw_in,
            b"[\x80\x81\x82:][:\xff]\n",
            ere,
        );
        assert_fast_eq(
            "s/(.)|(...)/[\\1:\\2]/g",
            "abcdefg\nab\nc\n",
            "[:abc][:def][g:]\n[a:][b:]\n[c:]\n",
            ere,
        );
        assert_fast_eq("/a/s/.|.../X/", "abc\nxyz\n", "X\nxyz\n", ere);
        assert_fast_eq("s/.|.../X/g;s/X/Y/g", "abcdefg\n", "YYY\n", ere);
        assert_fast_eq(
            "s/.|.../X/g",
            b"abcdefg\x00a\nb\x00",
            b"XXX\x00X\x00",
            ere_nul,
        );
    }

    {
        let _world = world::enter();
        write_text("/alt_cap.txt", "ab\n");
        assert_exec_in_fs_ok(&["-E", "-i", "s/(a|ab)/\\1/", "/alt_cap.txt"], "", "");
        assert_eq!(read_text("/alt_cap.txt"), "ab\n");
    }
}

#[test]
fn empty_regex_substitution_matches_gnu_and_posix_backreference_rules() {
    assert_exit2(&["s//\\1/"], "foo\n", "no previous regular expression");
    assert_exit2(
        &["--posix", "s//\\1/"],
        "foo\n",
        "no previous regular expression",
    );
    assert_exit2(&["y/a/a/;s//\\1/"], "a\n", "no previous regular expression");
    assert_exit2(&["/foo/s//\\1/"], "foo\n", "invalid reference");
    assert_exit2(&["/\\(foo\\)/s//\\2/"], "foo\n", "invalid reference");
    assert_exit2(&["-E", "/(foo)/s//\\2/"], "foo\n", "invalid reference");
    assert_exit2(&["/foo/p;s//\\1/"], "foo\n", "invalid reference");
    assert_exit2(&["/foo/p;s//\\1/"], "bar\n", "invalid reference");
    assert_exit2(&["/foo/p;//p;s//\\1/"], "foo\n", "invalid reference");
    assert_exit2(&["s/foo/foo/;/bar/s//\\1/"], "bar\n", "invalid reference");
    assert_exit2(
        &["1{/foo/s//foo/;};2{/foo/s//\\1/;}"],
        "foo\nfoo\n",
        "invalid reference",
    );
    assert_exec_ok(&["-E", "--posix", "/(foo)/s//\\2/"], "foo\n", "\n");

    {
        let _world = world::enter();
        assert_sed_mode_cases(EMPTY_RE_CASES);
    }
}

#[test]
fn gnu_control_escapes_decode_in_patterns_replacements_transliteration_and_command_text() {
    let bre = cfg();
    let nul_bre = Cfg { sep: 0, ..cfg() };
    for bad in [
        "y/a\\",
        "y/a/b\\",
        "y/a/b/\\",
        "y1a1\\x411",
        "y/a/\\c//",
        "y/a/\n/",
        "y/a/\\c\n/",
    ] {
        assert_parse_err(bad, bre);
    }

    {
        let _world = world::enter();
        assert_sed_mode_cases(GNU_ESC_CASES);
        for &(script, want) in DELIM_ESC_SUB_CASES {
            assert_sed(script, "z\n", want, bre)
        }
        for &(script, input) in DELIM_ESC_Y_CASES {
            assert_sed(script, input, "Z\n", bre)
        }
        assert_sed("s/a/\\c\\\\f/", "a\n", "\x1cf\n", bre);
        assert_sed("s/\\c\\\\/X/", "\x1c\n", "X\n", bre);
        assert_sed("s/[\\c\\\\f]/X/g", "\x1cf\\\n", "XX\\\n", bre);
        assert_sed("1a\\\\c\\\\f", "row\n", "row\n\x1cf\n", bre);
        assert_sed("y/a/\\c\\//", "a\n", "o\n", bre);
        assert_sed("s/a/\\c\\//", "a\n", "o\n", bre);
        assert_sed("y/a/\\\n/", "a\n", "\n\n", bre);

        assert_fast_eq("s/\\f//g", b"coffee\x0cflag\n", b"coffeeflag\n", bre);
        assert_fast_eq("y/\\a\\f\\v/AFV/", b"\x07\x0c\x0b\n", b"AFV\n", bre);
        assert_fast_eq("y/\\x0a/Z/", b"a\nb\n", b"a\nb\n", bre);
        let nul_ab = nul_records(&["a", "b"]);
        assert_fast_eq("y/\\x00/Z/", &nul_ab, &nul_ab, nul_bre);
        assert_sed("y/\\x00/Z/", "a\x00b\n", "aZb\n", bre);
        assert_fast_eq("y/\\x00/Z/", b"a\x00b\n", b"aZb\n", bre);
    }
}

#[test]
fn control_escapes_decode_backslash_c_backslash_lf_reject_recursive_escapes_and_stop_at_a_i_c_newlines()
 {
    let bre = cfg();
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    let ere = Cfg {
        dialect: Dialect::Ere,
        ..cfg()
    };
    let nul_bre = Cfg { sep: 0, ..cfg() };

    for cfg in [
        cfg(),
        Cfg {
            posix: true,
            ..cfg()
        },
    ] {
        let Err(e) = try_prog("1a\\\nfoo\\c\nbar\n", cfg) else {
            panic!("a label is missing");
        };
        assert!(e.code == 4 && e.msg.contains("can't find label"));
        assert_parse_err("1a\\\nfoo\\c\n{\n", cfg);
    }
    assert_parse_err("s/[\\c\n]/X/", bre);

    {
        let _world = world::enter();
        assert_sed_both_modes(TRAILING_C_CASES);
        assert_sed_both_modes(CTRL_ESC_OK_CASES);
        assert_sed("s/\\c\\\n/X/", "J\n", "X\n", ere);
        assert_sed_bytes("s/a\\\nb/X/", b"a\nb\x00", b"X\x00", nul_bre);
        assert_sed_bytes("s/a\\\nb/X/", b"ab\x00", b"ab\x00", nul_bre);
        assert_sed("s/[\\c\\\\]/X/", "\x1c\n", "X\n", bre);
        assert_sed("s/[\\c\\a]/X/", "a\n", "X\n", bre_posix);
        assert_sed("s&a&\\\\\\&&", "a\n", "\\&\n", bre);
    }

    for &script in CTRL_ESC_REC_ALL {
        assert_parse_err_exact(script, bre, RECURSIVE_CTRL_ESCAPE);
        assert_parse_err_exact(script, bre_posix, RECURSIVE_CTRL_ESCAPE);
    }
    assert_parse_err_exact("s/\\c\\n/X/", ere, RECURSIVE_CTRL_ESCAPE);
    for &script in CTRL_ESC_REC_BR {
        assert_parse_err_exact(script, bre, RECURSIVE_CTRL_ESCAPE)
    }
    for &script in CTRL_ESC_UNTERM {
        let err = parse_err_msg(script, bre);
        assert!(err.contains("unterminated"));
        assert!(!err.contains("recursive"));
        let err_p = parse_err_msg(script, bre_posix);
        assert!(err_p.contains("unterminated"));
        assert!(!err_p.contains("recursive"));
    }
}

#[test]
fn unpaired_trailing_backslashes_and_escaped_source_boundary_newlines_follow_gnu_and_posix_rules() {
    let bre = cfg();
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };

    {
        let _world = world::enter();
        for &(script, want) in UNPAIRED_BS_CASES {
            assert_sed(script, "x\n", want, bre);
            assert_parse_err_exact(script, bre_posix, "incomplete command");
        }
        for &(script, want) in PAIRED_BS_CASES {
            assert_sed(script, "x\n", want, bre);
            assert_sed(script, "x\n", want, bre_posix);
        }

        let expr2 = [
            ("1afoo\\", "bar\\", "x\nfoo\nbar\n"),
            ("1a\\\\\\", "bar\\", "x\n\\\nbar\n"),
            ("1a\\\\\\\\\\", "bar\\", "x\n\\\\\\\nbar\n"),
            ("1a\\\\\\", "\\", "x\n\\\n\n"),
            ("1a\\\\", "p", "x\nx\n\n"),
            ("1a\\\\\\", "bar", "x\n\nbar\n"),
            ("1a\\\\\\\\\\", "bar", "x\n\\\nbar\n"),
            ("1afoo\\c\\", "bar", "x\nfooJbar\n"),
        ];
        for (a, b, want) in expr2 {
            assert_eq!(run_sources_str(vec![expr(a), expr(b)]), want);
        }
        let expr3 = [
            ("1a\\", "foo\\", "bar\\", "x\nfoo\nbar\n"),
            (
                "1a\\",
                "foo\\n\\",
                "baz\\n\\\nqux\\",
                "x\nfoo\\n\nbaz\\n\\\nqux\n",
            ),
            ("1a\\", "foo\\\\\\", "bar\\", "x\nfoo\\\\\nbar\n"),
            ("1a\\", "\\", "bar\\", "x\n\nbar\n"),
            ("1a\\", "foo\\", "\\", "x\nfoo\n\n"),
            ("1a\\", "foo\\c\\", "bar\\", "x\nfoo\\c\nbar\n"),
            ("1a\\", "foo\\a\\", "", "x\nfoo\x07\n\n"),
            ("1a\\", "foo\\c\\", "p", "x\nfooJp\n"),
            ("1a\\", "foo\\c\\", "", "x\nfooJ\n"),
            ("1a\\", "foo\\c\\\\\\", "bar", "x\nfoo\x1c\nbar\n"),
        ];
        for (a, b, c, want) in expr3 {
            assert_eq!(run_sources_str(vec![expr(a), expr(b), expr(c)]), want);
        }

        write_text("/s1.sed", "1a\\\nfoo\\n\\");
        write_text("/s2.sed", "bar\\");
        let fsrcs = || vec![file("/s1.sed"), file("/s2.sed")];
        assert_eq!(run_sources_str(fsrcs()), "x\nfoo\\n\nbar\n");
        write_text("/sp1.sed", "1a\\\nfoo\\\n");
        write_text("/spc.sed", "1a\\\nfoo\\c\\\n");
        let psrcs = || vec![file("/sp1.sed"), expr("p")];
        assert_eq!(run_sources_str(psrcs()), "x\nx\nfoo\n\n");
        assert_eq!(sources_err_msg(psrcs(), bre_posix), "");
        write_text("/sp2.sed", "bar\\\n");
        let msrcs = || vec![file("/s1.sed"), file("/sp2.sed"), expr("p")];
        assert_eq!(run_sources_str(msrcs()), "x\nx\nfoo\n\nbar\n\n");
        let pcsrcs = || vec![file("/spc.sed"), expr("p")];
        assert_eq!(sources_err_msg(pcsrcs(), bre), RECURSIVE_CTRL_ESCAPE);

        for pair in [["1a\\\\\\", "foo"], ["1a\\", "foo"], ["1a\\", "foo\\"]] {
            let srcs = || vec![expr(pair[0]), expr(pair[1])];
            assert_eq!(sources_err_msg(srcs(), bre_posix), "incomplete command");
        }
        assert_eq!(sources_err_msg(fsrcs(), bre_posix), "incomplete command");

        for &pair in EXPR_BOUNDARY_PAIRS {
            let srcs = || vec![expr(pair[0]), expr(pair[1])];
            assert!(sources_err_msg(srcs(), bre).contains("unterminated"));
            assert!(sources_err_msg(srcs(), bre_posix).contains("unterminated"));
        }
        for &pair in FILE_BOUNDARY_PAIRS {
            write_text("/r1.sed", pair[0]);
            write_text("/r2.sed", pair[1]);
            let rsrcs = || vec![file("/r1.sed"), file("/r2.sed")];
            assert!(sources_err_msg(rsrcs(), bre).contains("unterminated"));
            assert!(sources_err_msg(rsrcs(), bre_posix).contains("unterminated"));
        }
    }
}

#[test]
fn posix_mode_filters_gnu_extensions_while_preserving_non_bracket_escapes() {
    let bre = cfg();
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    for bad in [
        "Q",
        "s/a/b/I",
        "s/a/b/i",
        "1,+2p",
        "/abc/Ip",
        "/abc/Mp",
        "\\#abc#Ip",
        "\\#abc#Mp",
        "a hello",
        "i hello",
        "c hello",
    ] {
        assert_parse_err(bad, bre_posix);
    }
    for good in ["s/a/b/g", "a\\\nhello", "a\\hello", "\\#abc#p", "/abc/p"] {
        assert_parse_ok(good, bre_posix);
    }

    {
        let _world = world::enter();
        assert_sed_cases(POSIX_ESC_CASES, bre_posix);
        assert_sed("N;s/[\\n]/Z/g", "a\nn\n", "aZn\n", bre);
    }
    assert_exec_ok(&["--posix", "-E", "s/\\f//g"], "f\x0c\n", "f\n");

    {
        let _world = world::enter();
        make_dir_all("/gnu-escapes");
        write_text("/gnu-escapes/input_gnu.txt", "coffee\x0cflag\n");
        assert_exec_in_fs_ok(&["-i", "s/\\f//g", "/gnu-escapes/input_gnu.txt"], "", "");
        assert_eq!(read_text("/gnu-escapes/input_gnu.txt"), "coffeeflag\n");
        assert!(!has_temp_files("/gnu-escapes"));

        world::with(|w| w.posix = true);
        write_text("/gnu-escapes/input_posix.txt", "coffee\x0cflag\n");
        assert_exec_in_fs_ok(&["-i", "s/\\f//g", "/gnu-escapes/input_posix.txt"], "", "");
        assert_eq!(read_text("/gnu-escapes/input_posix.txt"), "coffeeflag\n");
        assert!(!has_temp_files("/gnu-escapes"));
    }
}

#[test]
fn transliteration_addresses_steps_ranges_and_numeric_saturation_match_expected_behavior() {
    let bre = cfg();
    let quiet = Cfg {
        quiet: true,
        ..cfg()
    };
    let bre_posix = Cfg {
        posix: true,
        ..cfg()
    };
    assert_parse_err("5,3~0d", bre_posix);
    assert_parse_err("0~0,/2/p", bre_posix);

    {
        let _world = world::enter();
        assert_sed_mode_cases(TRANSLIT_AND_ADDR_CASES);

        let seven = "1\n2\n3\n4\n5\n6\n7\n";
        assert_sed("5,3~0d", seven, "1\n2\n3\n4\n6\n7\n", bre);
        assert_fast_matches_vm("5,3~0d", seven, bre);
        assert_sed("3,3~0p", seven, "3\n", quiet);
        assert_sed("3,5~0p", seven, "3\n4\n5\n", quiet);
        assert_sed("5d;3,5~0p", seven, "3\n4\n", quiet);
        assert_sed("/[35]/,1~0p", seven, "3\n5\n", quiet);
        assert_sed("3,0~0p", seven, "3\n", quiet);
        assert_fast_matches_vm("3,0~0p", seven, quiet);

        let four = "1\n2\n3\n4\n";
        assert_sed("2d;2~0,$p", four, "3\n4\n", quiet);
        assert_sed("2d;2~0,1~0p", four, "", quiet);
        assert_sed("0~0,/2/p", four, "1\n2\n", quiet);

        let five = "1\n2\n3\n4\n5\n";
        assert_sed("3,2~1p", five, "3\n", quiet);
        assert_sed("3,2~2p", five, "3\n4\n", quiet);

        assert_sed_code("q 99999999999999999999", "a\n", "a\n", 255, bre);
        assert_sed_code("Q 99999999999999999999", "a\n", "", 255, bre);
        assert_sed_code("q 256", "a\n", "a\n", 0, bre);
        assert_sed_code("q 257", "a\n", "a\n", 1, bre);

        assert_fast_eq("1,99999999999999999999d", "a\nb\n", "", bre);
        assert_fast_eq("1,+99999999999999999999p", "a\nb\n", "a\nb\n", quiet);
        assert_fast_eq("99999999999999999999q", "a\nb\n", "a\nb\n", bre);
    }
}

#[test]
fn pattern_space_commands_quit_codes_n_and_chomped_final_lines_behave_as_specified() {
    let bre = cfg();
    let quiet = Cfg {
        quiet: true,
        ..cfg()
    };
    let line80 = keep("a".repeat(80) + "\n");

    {
        let _world = world::enter();
        assert_sed_mode_cases(CMD_AND_CHOMP_CASES);
        let wrapped = run_vm_str("l", line80, quiet);
        assert_eq!(wrapped.len(), 84);
        assert!(wrapped.contains("\\\n"));
        assert!(wrapped.ends_with("$\n"));

        assert_sed_code("2q", "1\n2\n3\n", "1\n2\n", 0, bre);
        assert_sed_code("2q5", "1\n2\n3\n", "1\n2\n", 5, bre);
        assert_sed_code("2Q7", "1\n2\n3\n", "1\n", 7, bre);
        assert_sed_code("q", "a", "a\n", 0, bre);
        assert_sed_code("Q", "a", "", 0, bre);
    }

    {
        let _world = world::enter();
        for &(script, input, want) in RANGE_CHANGE_CASES {
            assert_exec_in_fs_ok(&[script], input, want);
        }
        write_text("/ca.txt", "a\nb\n");
        write_text("/cb.txt", "c\nd\n");
        assert_exec_in_fs_ok(&["-s", "2,5c\\X", "/ca.txt", "/cb.txt"], "", "a\nc\n");
        assert_exec_in_fs_ok(&["2,5c\\X", "/ca.txt", "/cb.txt"], "", "a\n");
    }
}

#[test]
fn hold_space_folding_and_pattern_space_cursor_sliding_stay_exact_across_compaction() {
    let bre = cfg();
    let quiet = Cfg {
        quiet: true,
        ..cfg()
    };
    let pad = keep("x".repeat(64));
    let n5_rev = make_numbered(5, true);
    let n20 = make_numbered(20, false);
    let n20_rev = make_numbered(20, true);
    let n100 = make_numbered(100, false);
    let n100_rev = make_numbered(100, true);
    let n200 = make_numbered(200, false);
    let n200_rev = make_numbered(200, true);
    let n200_end = &format!("{n200}END\n");
    let n200_chomp = &format!("{n200}tail");
    let tail100: String = (100..200).map(|i| format!("{pad}-{i}\n")).collect();
    let tail100 = keep(tail100);

    {
        let _world = world::enter();
        assert_sed("1h;2G", "1\n2\n3\n", "1\n2\n1\n3\n", bre);
        assert_sed("1h;2g", "1\n2\n", "1\n1\n", bre);
        assert_sed("1h;2x", "1\n2\n", "1\n1\n", bre);
        assert_sed("1!G;h;$!d", "a\nb\nc\n", "c\nb\na\n", bre);
        assert_sed("1!G;h;$!d", "1\n2\n3\n4\n", "4\n3\n2\n1\n", bre);

        let rev = "1!G;h;$!d";
        assert_sed(rev, "a\n", "a\n", bre);
        assert_sed(rev, "a\nb\n", "b\na\n", bre);
        assert_sed(rev, n20, n20_rev, bre);
        assert_sed(rev, "a\nb", "b\na\n", bre);
        assert_sed(rev, n200, n200_rev, bre);

        let revx = "1!G;h;$!d;x";
        assert_sed(revx, n20, n20_rev, bre);
        assert_sed(revx, make_numbered(5, false), n5_rev, bre);
        assert_sed(revx, "a\n", "a\n", bre);
        assert_sed(revx, "a\nb", "b\na\n", bre);
        assert_sed("1!G;h;$!d;x;g", make_numbered(5, false), n5_rev, bre);
        assert_sed("2,$x;1!G;h;$!d", "a\nb\nc\nd\n", "a\nb\nc\nd\n", bre);
        assert_sed("2,$x;1!G;h;$!d", n20, n20, bre);

        assert_sed(":a;N;$!ba;:b;P;D", "a\nb\nc\n", "a\nb\nc\n", bre);
        assert_sed(":a;N;$!ba;:b;P;D", "a\nb\nc", "a\nb\nc", bre);
        assert_sed(":a;N;$!ba;:b;P;D", n200, n200, bre);
        assert_sed("$!{:a;N;$!ba};P;D", n200, n200, quiet);
        assert_sed("$!{:a;N;$!ba};P;D", n200_chomp, n200_chomp, quiet);
        assert_sed("$!{:a;N;$!ba};P;D", "solo", "solo", quiet);

        assert_sed("1{h;d};2,200{H;d};/^END$/x;P;D", n200_end, n200, quiet);
        assert_sed("$!{1!G;h;d};/^END$/x;P;D", n200_end, n200_rev, quiet);
        assert_sed(
            "1,2{1!G;h;d};3,3{H;d};x",
            "a\nb\nc\nEND\n",
            "b\na\nc\n",
            bre,
        );
        assert_sed(
            "1,100{1!G;h;d};101,200{H;d};x",
            n200_end,
            &format!("{n100_rev}{tail100}"),
            bre,
        );
        assert_sed(
            "1{x;s/^/init/;x};/^FLUSH$/{x;H;x;p;q};N;D",
            &format!("{n100}FLUSH\n"),
            "FLUSH\ninit\n",
            quiet,
        );
        assert_sed(
            "1h;/^END$/{G;p;q};N;D",
            &format!("{n100}END\n"),
            &format!("END\n{pad}-0\n"),
            quiet,
        );

        assert_sed("N;D", n200, &format!("{pad}-199\n"), bre);
        assert_sed("N;D", n200_chomp, "tail", bre);
        assert_sed("N;P;D", n200, n200, bre);
        assert_sed("N;P;D", n200_chomp, n200_chomp, bre);
        assert_sed(
            ":a;$q;N;4,$D;ba",
            n200,
            &format!("{pad}-197\n{pad}-198\n{pad}-199\n"),
            bre,
        );
        assert_sed(":a;$q;N;101,$D;ba", n200, tail100, bre);

        assert_sed_mode_cases(PS_START_CASES);
    }

    {
        let _world = world::enter();
        assert_exec_in_fs_ok(
            &["-n", "1{N;D};2{N;W /first.txt\nw /all.txt\n}"],
            "skip\nL1\nL2\n",
            "",
        );
        assert_eq!(read_text("/first.txt"), "L1\n");
        assert_eq!(read_text("/all.txt"), "L1\nL2\n");
        assert_exec_in_fs_ok(&["-n", "1{N;D};W /chomp.txt"], "skip\nlast", "");
        assert_eq!(read_text("/chomp.txt"), "last");
        assert_exec_in_fs_ok(&["-n", "1,80{N;D};81W /big.txt"], n100, "");
        assert_eq!(read_text("/big.txt"), *&format!("{pad}-80\n"));
    }
}

#[test]
fn labels_branching_and_duplicate_label_resolution_follow_gnu_and_posix_rules() {
    let bre = cfg();
    for ok_script in [
        ":a;p;ba",
        "{:a;p;ba}",
        ":a # comment\np",
        ":foo;q;b foo ; p",
        "{b foo};:foo",
    ] {
        assert_parse_ok(ok_script, bre);
    }
    assert_parse_ok(
        ":lbl p",
        Cfg {
            posix: true,
            ..cfg()
        },
    );

    {
        let _world = world::enter();
        assert_sed(":a;s/aa/a/;ta", "aaaa\n", "a\n", bre);
        assert_sed("b end;s/a/b/;:end", "a\n", "a\n", bre);
        assert_sed("t end;s/a/b/;:end", "a\n", "b\n", bre);
        assert_sed("s/a/A/;T end;s/$/!/;:end", "a\n", "A!\n", bre);
        assert_sed("s/x/y/;T end;s/$/!/;:end", "a\n", "a\n", bre);
        assert_sed("t check;N;s/a/A/;D;:check;s/$/!/", "a\nb\n", "b!\n", bre);
        assert_sed("s/x/y/;t end;s/$/!/;:end", "a\n", "a!\n", bre);
        assert_sed(
            "s/a/A/;T skip;t yes;s/$/!/;:yes;s/$/?/;:skip",
            "a\n",
            "A!?\n",
            bre,
        );

        assert_sed_both_modes(LABEL_SAME_CASES);
        assert_sed("{:a }", "hi\n", "hi\n", bre);
        assert_sed("{b a };:a", "hi\n", "hi\n", bre);
        assert_sed("b\tfoo\tp;:foo", "hi\n", "hi\n", bre);
        assert_sed("T foo p;:foo;q", "hi\n", "hi\n", bre);
        assert_sed("s/h/H/;T foo p;:foo;q", "hi\n", "Hi\nHi\n", bre);

        assert_sed_both_modes(DUP_LABEL_CASES);
        assert_sed("s/x/x/;t a;b;:a s/x/1/;:a s/x/2/", "x\n", "2\n", bre);
        assert_sed("T a;b;:a s/x/1/;:a s/x/2/", "x\n", "2\n", bre);
    }

    assert_exit2(&["--posix", "T foo p;:foo;q"], "hi\n", "unknown command");
    let missing_jumps = [
        (":foo;q;b foo bar", "can't find label for jump to `ar'"),
        ("b foo p", "can't find label for jump to `foo'"),
        ("t foo p", "can't find label for jump to `foo'"),
        ("T foo p", "can't find label for jump to `foo'"),
        ("b p", "can't find label for jump to `p'"),
        ("b foo bar", "can't find label for jump to `ar'"),
        ("b foo bar;:ar s/h/H/", "can't find label for jump to `foo'"),
    ];
    {
        let _world = world::enter();
        for (script, needle) in missing_jumps {
            let (code, _, err_text) = exec_in_fs(&[script], "hi\n");
            assert_eq!(code, 4);
            assert!(err_text.contains(needle));
        }
        let (cp1, _, ep1) = exec_in_fs(&["--posix", ":foo;q;b foo bar"], "hi\n");
        assert_eq!(cp1, 4);
        assert!(ep1.contains("can't find label for jump to `ar'"));
        let (cp2, _, ep2) = exec_in_fs(&["--posix", "b foo bar"], "hi\n");
        assert_eq!(cp2, 4);
        assert!(ep2.contains("can't find label for jump to `ar'"));

        assert_exec_in_fs_ok(
            &[
                "-e", "b a", "-e", ":a", "-e", "d", "-e", ":a", "-e", "s/x/2/",
            ],
            "x\n",
            "2\n",
        );
        assert_exec_in_fs_ok(
            &[
                "--posix", "-e", "b a", "-e", ":a", "-e", "d", "-e", ":a", "-e", "s/x/2/",
            ],
            "x\n",
            "2\n",
        );

        make_dir_all("/dup");
        write_text("/dup/a.txt", "hello\n");
        assert_exec_in_fs_ok(&["-i.bak", "b a;:a d;:a", "/dup/a.txt"], "", "");
        assert_eq!(read_text("/dup/a.txt"), "hello\n");
        assert_eq!(read_text("/dup/a.txt.bak"), "hello\n");

        write_text("/dup/b.txt", "hello\n");
        assert_exec_in_fs_ok(&["--posix", "-i", "b a;:a d;:a", "/dup/b.txt"], "", "");
        assert_eq!(read_text("/dup/b.txt"), "hello\n");
    }

    assert_exit2(&[":foo;q;b foo 1"], "hi\n", "missing command");
    assert_exit2(&[": ;p"], "hi\n", "lacks a label");
    assert_exit2(&["{:lbl}p"], "hi\n", "extra characters after command");
    assert_exit2(
        &["--posix", "{:lbl}p"],
        "hi\n",
        "extra characters after command",
    );
}

#[test]
fn nul_delimited_mode_preserves_records_multiline_boundaries_and_a_i_c_terminators() {
    let nul_bre = Cfg { sep: 0, ..cfg() };
    let nul_ere = Cfg {
        sep: 0,
        dialect: Dialect::Ere,
        ..cfg()
    };
    let inp = b"a\nb\0c\nd\0";

    {
        let _world = world::enter();
        let nul_aa = nul_records(&["a", "a"]);
        let nul_bb = nul_records(&["b", "b"]);
        assert_sed_bytes("s/a/b/g", nul_aa, nul_bb, nul_bre);
        let nul_a = nul_records(&["a"]);
        assert_sed_bytes("q", b"a\0b", &nul_a, nul_bre);

        let ml_cases: [(&str, &[u8], &[u8]); 33] = [
            ("N;s/^/Q/gm", inp, b"Qa\nb\0Qc\nd\0"),
            ("N;s/$/Q/gm", inp, b"a\nbQ\0c\ndQ\0"),
            ("N;s/^c/Q/m", inp, b"a\nb\0Q\nd\0"),
            ("N;s/^b/Q/m", inp, inp),
            ("N;s/b$/Q/m", inp, b"a\nQ\0c\nd\0"),
            ("N;s/a$/Q/m", inp, inp),
            ("N;s/^c\\nd$/Q/m", inp, b"a\nb\0Q\0"),
            ("N;s/./X/gm", inp, b"X\nX\0X\nX\0"),
            ("N;s/[^x]/X/gm", inp, b"X\nX\0X\nX\0"),
            ("N;s/\\n/L/gm", b"a\nb\0c\0", b"aLb\0c\0"),
            ("N;s/b\\x00c/X/gm", b"a\nb\0c\0", b"a\nb\0c\0"),
            ("N;s/\\x00/Z/gm", b"a\nb\0c\0", b"a\nb\0c\0"),
            ("N;s/^/Q/2m", b"a\0b\0", b"a\0Qb\0"),
            ("N;s/a/X/3m", b"a a\0a\0", b"a a\0X\0"),
            ("N;N;s/^$/Q/gm", b"a\0\0b\0", b"a\0Q\0b\0"),
            ("N;s/\\(a\\)\\n\\1/X/gm", b"a\na\0b\0", b"X\0b\0"),
            ("N;s/\\(c\\)\\\\n\\(d\\)$/\\2\\1/m", inp, inp),
            ("N;s/\\(c\\)\\n\\(d\\)$/\\2\\1/m", inp, b"a\nb\0dc\0"),
            ("N;/^c/Mp", b"a\nb\0c\0", b"a\nb\0c\0a\nb\0c\0"),
            ("N;/^b/Mp", b"a\nb\0c\0", b"a\nb\0c\0"),
            ("N;s/a*/X/gm", b"\0\0", b"X\0X\0"),
            ("N;s/a*/X/gm", b"b\0c\0", b"XbX\0XcX\0"),
            ("N;s/a*/X/gm", b"a\0b\0", b"X\0XbX\0"),
            ("N;s/a*/X/2m", b"a\0b\0", b"a\0Xb\0"),
            ("N;s/a/X/2gm", b"a a\0a a\0", b"a X\0X X\0"),
            ("N;s/a/X/5m;t hit;s/$/!/;:hit", b"a\0a\0", b"a\0a!\0"),
            ("N;s/b$/Q/m", b"a\nb\n\0c\0", b"a\nb\n\0c\0"),
            ("N;s/\\(a\\)\\1$/Q/m", b"aa\n\0aa\0", b"aa\n\0Q\0"),
            ("N;s/^a/X/igm", b"A\0a\0", b"X\0X\0"),
            ("N;s/\\(a\\|ab\\)/[\\1]/gm", b"ab\0ab\0", b"[ab]\0[ab]\0"),
            ("N;s/\\(^a\\|^ab\\)/[\\1]/gm", b"x\0ab\0", b"x\0[ab]\0"),
            ("N;s/[^x]\\+/X/gm", b"ab\ncd\0ef\n\0", b"X\nX\0X\n\0"),
            ("N;/^c/Ms//Q/g", b"a\nb\0c\0", b"a\nb\0Q\0"),
        ];
        for (script, src, want) in ml_cases {
            assert_sed_bytes(script, src, want, nul_bre);
        }
        assert_sed_bytes("N;s/(^| )c/Q/gm", b"a c\0c d\0", b"aQ\0Q d\0", nul_ere);

        assert_fast_eq("s/[^x]\\+/X/gm", inp, b"X\nX\0X\nX\0", nul_bre);
        assert_fast_eq("s/^/Q/gm", inp, b"Qa\nb\0Qc\nd\0", nul_bre);
        let pipe_in = b"a:b\nc\0";
        assert_fast_eq("s/:/\\x00/g;s/^/Q/gm", pipe_in, b"Qa\0Qb\nc\0", nul_bre);
        let nul_ab = nul_records(&["a", "b"]);
        let (_, v4, h4) = run_fast_pair("N;s/\0/Z/m", &nul_ab, nul_bre);
        assert!(!h4);
        assert_eq!(v4, b"a\0b\0");
        assert_fast_eq("s/:/\\x00/g;s/a\0b/Z/gm", pipe_in, b"a\0b\nc\0", nul_bre);
        assert_fast_eq("s/:/\\x00/g;/a\0b/Md", pipe_in, b"a\0b\nc\0", nul_bre);

        let big_in = [&[b'a'; 8192][..], b"\0\na\0"].concat();
        let big_exp = [&[b'X'; 8192][..], b"\0\nX\0"].concat();
        assert_sed_bytes("N;s/./X/gm", big_in, big_exp, nul_bre);

        let zw_cases: [(&str, &[u8], &[u8]); 8] = [
            ("N;s/$/Q/M", b"a\0b\0", b"aQ\0b\0"),
            ("N;s/$/Q/m", b"a\0b\0", b"aQ\0b\0"),
            ("N;s/$/Q/M", b"a\0b", b"aQ\0b"),
            ("N;s/^/Q/M", b"\0b\0", b"Q\0b\0"),
            ("N;N;s/$/Q/2M", b"a\0b\0c\0", b"a\0bQ\0c\0"),
            ("N;s/a*/X/2M", b"b\0c\0", b"bX\0c\0"),
            ("N;s/a*/X/M", b"\0b\0", b"X\0b\0"),
            ("N;N;s/$/Q/2gM", b"a\0b\0c\0", b"a\0bQ\0cQ\0"),
        ];
        for (script, src, want) in zw_cases {
            assert_sed_bytes(script, src, want, nul_bre);
        }

        assert_sed_bytes("1a\\X", &nul_ab, b"a\0X\nb\0", nul_bre);
        let exp_i = nul_records(&["X", "a", "b"]);
        let exp_c = nul_records(&["X", "b"]);
        assert_sed_bytes("1i\\X", &nul_ab, exp_i, nul_bre);
        assert_sed_bytes("1c\\X", &nul_ab, exp_c, nul_bre);
        assert_sed_bytes("1a\\X", b"a", b"a\0X\n", nul_bre);
        assert_sed_bytes("1a\\X", nul_a, b"a\0X\n", nul_bre);
    }
}
