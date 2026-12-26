use super::tables::*;
use super::*;
use crate::cli::{HELP, KEY_MODS, Key, Opt, TABLE, long_option, max_batch, parse_key};
use crate::external::merge_files;
use crate::io::{Sink, Temps};
use crate::key::{extract, sep_field};

const NONE: Flags = Flags {
    mode: Mode::Byte,
    reverse: false,
    fold: false,
    blanks_start: false,
    blanks_end: false,
    dictionary: false,
    printable: false,
    local: false,
};
const LOCAL: Flags = Flags {
    local: true,
    ..NONE
};

#[test]
fn default_options_and_short_or_long_flags_set_global_ordering_modes_and_blanks() {
    let o = options(&[]);
    assert_eq!(o.global, NONE);
    assert!(o.keys.is_empty() && o.files.is_empty() && o.temp_dirs.is_empty());
    assert_eq!((o.buffer, o.parallel, o.batch), (0, 0, 16));
    assert_eq!((o.check, &o.output), (Check::No, &None));
    assert!(!o.merge && !o.unique && !o.stable && !o.zero);
    let global = |args: &[&str]| options(args).global;
    assert_eq!(
        global(&["-nr"]),
        Flags {
            mode: Mode::Numeric,
            reverse: true,
            ..NONE
        }
    );
    for (flag, mode) in SHORT_MODE_CASES.iter().chain(&SORT_WORD_CASES) {
        assert_eq!(global(&[flag]).mode, *mode);
    }
    for (flag, mode) in CHECK_MODE_CASES {
        assert_eq!(options(&[flag]).check, mode);
    }
    assert_eq!(
        global(&["-b"]),
        Flags {
            blanks_start: true,
            blanks_end: true,
            ..NONE
        }
    );
    let key = |arg: &str| options(&[arg]).keys[0].flags;
    assert_eq!(
        key("-k1,2b"),
        Flags {
            blanks_end: true,
            ..LOCAL
        }
    );
    assert_eq!(
        key("-k2b,3"),
        Flags {
            blanks_start: true,
            ..LOCAL
        }
    );
}

#[test]
fn key_specifications_parse_bounds_offsets_modifiers_inheritance_and_leading_plus() {
    let first = |args: &[&str]| options(args).keys[0];
    assert_eq!(
        first(&["-n", "-k2r"]).flags,
        Flags {
            reverse: true,
            ..LOCAL
        }
    );
    assert_eq!(
        first(&["-f", "-k1,2b"]).flags,
        Flags {
            blanks_end: true,
            ..LOCAL
        }
    );
    assert_eq!(
        first(&["-n", "-k2"]).flags,
        Flags {
            mode: Mode::Numeric,
            ..NONE
        }
    );
    let mixed = options(&["-f", "-k1", "-k2n", "-k3,4d"]).keys;
    assert_eq!(mixed[0].flags, Flags { fold: true, ..NONE });
    assert_eq!(
        mixed[1].flags,
        Flags {
            mode: Mode::Numeric,
            ..LOCAL
        }
    );
    assert_eq!(
        mixed[2].flags,
        Flags {
            dictionary: true,
            ..LOCAL
        }
    );
    let bounds = |k: Key| (k.start_field, k.start_char, k.end_field, k.end_char);
    let k = first(&["-k2.3,4.5n"]);
    assert_eq!(bounds(k), (2, 3, 4, 5));
    assert_eq!(
        k.flags,
        Flags {
            mode: Mode::Numeric,
            ..LOCAL
        }
    );
    for (spec, mode) in [
        ("-k1,2M", Mode::Month),
        ("-k3V", Mode::Version),
        ("-k1g", Mode::General),
        ("-k1h", Mode::Human),
    ] {
        assert_eq!(first(&[spec]).flags.mode, mode);
    }
    let want = Flags {
        dictionary: true,
        fold: true,
        printable: true,
        ..LOCAL
    };
    assert_eq!(first(&["-k1dfi"]).flags, want);
    let plus = options(&["-k", " +2.+1b, +3.0", "--parallel=+2", "-S", "M"]);
    assert_eq!(bounds(plus.keys[0]), (2, 1, 3, 0));
    assert_eq!(
        plus.keys[0].flags,
        Flags {
            blanks_start: true,
            ..LOCAL
        }
    );
    assert_eq!((plus.parallel, plus.buffer), (2, 1_048_576));
    assert!(parse_message(&["-k1.+0"]).starts_with("character offset is zero"));
    assert!(parse_message(&["-k1 ,1"]).starts_with("stray character"));
    assert_eq!(parse_message(&["-k999999999999999999999999"]), "<ok>");
}

#[test]
fn field_separator_output_path_double_dash_and_lone_dash_preserve_operand_semantics() {
    let sep = |args: &[&str]| options(args).sep;
    assert_eq!(sep(&["-t,"]), Some(b','));
    assert_eq!(sep(&["-t", "\\0"]), Some(0));
    assert_eq!(sep(&["--field-separator=:"]), Some(b':'));
    assert_eq!(sep(&[]), None);
    assert_eq!(sep(&["-t,", "-t,"]), Some(b','));
    let files = |args: &[&str]| options(args).files;
    let dash = crate::io::is_stdin;
    let dd = options(&["--", "-n", "--help", "-", "-file"]);
    assert_eq!(dd.files, ["-n", "--help", "-", "-file"].map(PathBuf::from));
    assert!(dash(&dd.files[2]) && !dash(&dd.files[3]));
    assert_eq!(dd.global.mode, Mode::Byte);
    let lone = files(&["-"]);
    assert!(lone.len() == 1 && dash(&lone[0]));
    let literal = files(&["./-", "--", "./-"]);
    assert_eq!(literal.len(), 2);
    assert!(literal.iter().all(|f| f.as_os_str() == "./-" && !dash(f)));
    let output = |args: &[&str]| options(args).output.unwrap();
    assert_eq!(output(&["-o", "out.txt"]), Path::new("out.txt"));
    assert_eq!(output(&["--output=long.txt"]), Path::new("long.txt"));
    assert_eq!(parse_message(&["-o", "a", "-o", "a"]), "<ok>");
    assert_eq!(
        parse_message(&["-o", "a", "-o", "b"]),
        "multiple output files specified"
    );
}

#[test]
fn buffer_size_suffixes_percent_denominator_parallel_and_batch_size_validate_bounds() {
    let size = |args: &[&str]| options(args).buffer;
    for (arg, want) in BUF_SIZE_CASES {
        assert_eq!(size(&["-S", arg]), want);
    }
    assert_eq!(size(&["-S", "1K", "-S", "2K"]), 2048);
    assert_eq!(size(&["-S", "1%"]), PHYSICAL / 100);
    assert_eq!(size(&["-S", "25%"]), PHYSICAL / 4);
    for (arg, want) in BUF_SIZE_ERRS {
        assert_eq!(parse_message(&["-S", arg]), want);
    }
    assert_eq!(size(&["-S18446744073709551615b"]), u64::MAX);
    assert!(parse_message(&["-S18446744073709551616b"]).starts_with("invalid suffix"));
    assert_eq!(options(&["--parallel=4"]).parallel, 4);
    assert_eq!(options(&["--parallel", "3"]).parallel, 3);
    assert_eq!(options(&["--batch-size=8"]).batch, 8);
}

#[test]
fn default_merge_batch_size_caps_at_descriptor_limit_and_fails_below_two() {
    for (nofile, want) in MAX_BATCH_CASES {
        assert_eq!(max_batch(nofile), want);
    }
    let batch = |args: &[&str], cap: u64| match parse_with(args, cap + 6) {
        Ok(Action::Run(o)) => o.batch,
        _ => panic!("{args:?} with {cap}"),
    };
    assert_eq!(batch(&[], 1018), 16);
    for (cap, want) in [(16, 16), (10, 10), (2, 2)] {
        assert_eq!(batch(&[], cap), want);
    }
    for (flag, cap, want) in [
        ("--batch-size=4", 10, 4),
        ("--batch-size=10", 10, 10),
        ("--batch-size=32", 1018, 32),
    ] {
        assert_eq!(batch(&[flag], cap), want);
    }
    let too_large = |n: u64, cap: u64| {
        format!(
            "--batch-size argument '{n}' too large\nhsort: maximum --batch-size argument with current rlimit is {cap}"
        )
    };
    let too_small =
        "invalid --batch-size argument '1'\nhsort: minimum --batch-size argument is '2'";
    for (args, cap, want) in [
        (&["--batch-size=11"][..], 10, too_large(11, 10)),
        (&[], 1, too_large(2, 1)),
        (&[], 0, too_large(2, 0)),
        (&["--batch-size=2"], 1, too_large(2, 1)),
        (&["--batch-size=1"], 1, too_small.into()),
    ] {
        assert_eq!(message(parse_with(args, cap + 6)), want);
    }
    assert!(matches!(parse_with(&["--help"], 6), Ok(Action::Help)));
    assert!(matches!(parse_with(&["--version"], 6), Ok(Action::Version)));

    let dir = tempfile::tempdir().unwrap();
    let tmp = dir.path().join("tmp");
    std::fs::create_dir(&tmp).unwrap();
    let mut args = vec![
        "-m".into(),
        "-n".into(),
        "-T".into(),
        tmp.display().to_string(),
    ];
    let mut want = String::new();
    for i in 1..11 {
        let path = dir.path().join(format!("f{i}"));
        std::fs::write(&path, format!("{i}\n")).unwrap();
        args.push(path.display().to_string());
        want += &format!("{i}\n");
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Ok(Action::Run(low)) = parse_with(&args, 8) else {
        panic!("a fan-in of two is allowed");
    };
    assert_eq!(low.batch, 2);
    let mut temps = Temps::new(&low);
    let mut sink = Sink::stdout();
    merge_files(&low, &mut temps, &mut sink).unwrap();
    sink.finish().unwrap();
    assert!(temps.serial > 0);
    drop(temps);
    assert_eq!(stdio::replace(Capture::default()).out, want.as_bytes());
    assert_eq!(entries(&tmp), 0);
}

fn help_has_token(token: &str) -> bool {
    let mut words = HELP.split([' ', '\n', ',', '=']);
    words.any(|w| w == token)
}

#[test]
fn option_tables_flag_parity_prefix_resolution_and_invalid_flags_match_gnu_diagnostics() {
    assert_eq!(options(&["--num"]).global.mode, Mode::Numeric);
    assert!(options(&["--ignore-l"]).global.blanks_start);
    assert!(options(&["--uniq"]).unique);
    for (a, want) in PARSE_ERRS_1 {
        assert_eq!(parse_message(&[a]), want);
    }
    for (a, b, want) in PARSE_ERRS_2 {
        assert_eq!(parse_message(&[a, b]), want);
    }
    for (a, b, c, want) in PARSE_ERRS_3 {
        assert_eq!(parse_message(&[a, b, c]), want);
    }
    assert!(!help_has_token("--ver") && !help_has_token("--sort-"));
    for (name, opt, short) in TABLE {
        let word = format!("--{name}");
        if opt == Opt::Reserved {
            assert!(matches!(long_option(name), Err(Fault::Option(_))));
            assert!(!HELP.contains(&word));
            continue;
        }
        assert_eq!(long_option(name).unwrap(), (name, opt));
        let missing = parse_message(&[&word]).ends_with("requires an argument");
        assert_eq!(missing, opt.takes_value(), "{word}");
        assert!(help_has_token(&word), "{word}");
        if short != 0 {
            assert_eq!(Opt::of_short(short), Some(opt));
            assert!(help_has_token(&format!("-{}", char::from(short))));
        }
        if let Opt::Mode(mode) = opt {
            assert_eq!(options(&[&word]).global.mode, mode);
        }
    }
    for c in KEY_MODS {
        let c = char::from(*c);
        let global = options(&[&format!("-{c}")]).global;
        let b = c == 'b';
        assert_eq!(
            (global.local, global.blanks_start, global.blanks_end),
            (false, b, b)
        );
        let key = |arg: String| options(&[&arg]).keys[0].flags;
        let want = |start, end| Flags {
            blanks_start: start,
            blanks_end: end,
            local: true,
            ..global
        };
        assert_eq!(key(format!("-k1{c}")), want(b, false));
        assert_eq!(key(format!("-k1,1{c}")), want(false, b));
        if b {
            assert_eq!(key("-k1b,1b".into()), want(true, true));
        }
    }
    for args in [
        &["-RV"][..],
        &["-VR"],
        &["--sort=version", "-R"],
        &["-V", "--sort=random"],
    ] {
        assert_eq!(options(args).global.mode, Mode::Random);
    }
    for arg in ["-k1RV", "-k1VR", "-k1V,1R"] {
        assert_eq!(options(&[arg]).keys[0].flags.mode, Mode::Random);
    }
    assert_eq!(
        options(&["--sort=numeric"]).global.mode,
        options(&["-k1n"]).keys[0].flags.mode
    );
}

#[test]
fn key_extraction_spans_blank_and_separator_fields_offsets_stops_and_out_of_range_bounds() {
    let key = |def: &str| parse_key(def).unwrap();
    let two = b"alpha\nbeta\n";
    assert_eq!(extract(two, 0, 5, &key("1"), None), (0, 5));
    assert_eq!(extract(two, 6, 10, &key("1"), None), (6, 10));
    #[track_caller]
    fn check(
        data: &[u8],
        len: usize,
        def: &str,
        sep: Option<u8>,
        lo: usize,
        hi: usize,
        want: &str,
    ) {
        let span = extract(data, 0, len, &parse_key(def).unwrap(), sep);
        assert_eq!(span, (lo, hi), "{def}");
        assert_eq!(&data[lo..hi], want.as_bytes());
    }
    let b = b"aa bb cc\n";
    for (def, lo, hi, want) in [
        ("2", 2, 8, " bb cc"),
        ("1,1", 0, 2, "aa"),
        ("2,2", 2, 5, " bb"),
        ("2,1", 2, 2, ""),
    ] {
        check(b, 8, def, None, lo, hi, want);
    }
    check(b"aa   bb cc\n", 10, "2b", None, 5, 10, "bb cc");
    check(b"alpha beta\n", 10, "2.2,2.3", None, 6, 8, "be");
    check(b"aa\n", 2, "9", None, 2, 2, "");
    let s = b"aa:bb:cc\n";
    check(s, 8, "2", Some(b':'), 3, 8, "bb:cc");
    check(s, 8, "2,2", Some(b':'), 3, 5, "bb");
    for (n, lo, hi) in [(2, 3, 5), (1, 0, 2), (9, 8, 8)] {
        assert_eq!(sep_field(s, 0, 8, n, b':'), (lo, hi));
    }
    check(b"aa bb cc dd", 11, "2,4", None, 2, 11, " bb cc dd");
    check(b"aa bb cc dd", 11, "2.2,1", None, 3, 3, "");
    let f = b"aa:bb:cc:dd";
    for (def, lo, hi, want) in [
        ("2,4", 3, 11, "bb:cc:dd"),
        ("2.2,2", 4, 5, "b"),
        ("4,2", 9, 9, ""),
    ] {
        check(f, 11, def, Some(b':'), lo, hi, want);
    }
    assert_eq!(
        extract(f, 0, 11, &key("2,2"), Some(b':')),
        sep_field(f, 0, 11, 2, b':')
    );
    let is_sep_field = |spec: &str| {
        let o = options(&["-t:", spec]);
        o.keys[0].is_sep_field(o.sep)
    };
    assert!(is_sep_field("-k2,2n"));
    for spec in ["-k2.2,2n", "-k2,3n", "-k2b,2n"] {
        assert!(!is_sep_field(spec), "{spec}");
    }
}
