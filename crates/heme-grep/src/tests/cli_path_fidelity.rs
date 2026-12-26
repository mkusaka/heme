//! `apps/bgrep/cli_path_fidelity_tests.blood`.
use super::*;

#[test]
fn bgrep_raw_argv_preserves_non_utf_8_f_ignore_file_refuses_0xff_and_help_0xff_with_utf8error_and_keeps_subdirectory_g_globs_byte_exact()
 {
    let f_attached = args::testing::raw_arg("-fpat-", &[0xff]);
    let ig_eq = args::testing::raw_arg("--ignore-file=ig-", &[0xfe]);
    check_argv_utf8_cli(&[f_attached.clone(), ig_eq.clone()], 0).unwrap();
    let parsed_opts = parse_argv_bytes(&[f_attached, ig_eq]).unwrap();
    assert!(
        parsed_opts.raw_pattern_files.len() == 1
            && parsed_opts.raw_pattern_files[0].view_of() == b"pat-\xff"
    );
    assert!(
        parsed_opts.raw_ignore_files.len() == 1
            && parsed_opts.raw_ignore_files[0].view_of() == b"ig-\xfe"
    );
    // Standalone `-$'\xff'` and `-e alpha -'\xff'` fail with `Utf8Error` (`byte 1: 0xff`), while `-- -'\xff'` is a pattern error.
    let hyphen_raw = args::testing::raw_arg("-", &[0xff]);
    let bare_hyphen_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(std::slice::from_ref(&hyphen_raw), 0)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        bare_hyphen_err,
        args::testing::bad_utf8_prefixed("hgrep", 1, 1, 0xff)
    );
    let dd_hyphen_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(&[args::testing::raw_arg("--", &[]), hyphen_raw.clone()], 0)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(dd_hyphen_err, "hgrep: pattern given is not valid UTF-8");
    let hyphen_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(
            &[
                args::testing::raw_arg("-e", &[]),
                args::testing::raw_arg("alpha", &[]),
                hyphen_raw.clone(),
                args::testing::raw_arg(".", &[]),
            ],
            0,
        )?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        hyphen_err,
        args::testing::bad_utf8_prefixed("hgrep", 3, 1, 0xff)
    );
    // `--help -$'\xff'` also fails closed with `Utf8Error` instead of exiting 0.
    let help_hyphen_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(&[args::testing::raw_arg("--help", &[]), hyphen_raw], 0)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        help_hyphen_err,
        args::testing::bad_utf8_prefixed("hgrep", 2, 1, 0xff)
    );
    // Non-UTF-8 `-m` and `-g` values fail closed with 1-based Utf8Error.
    let bad_m = args::testing::raw_arg("-m", &[0xff]);
    let bad_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(&[bad_m], 0)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    args::testing::assert_bad_utf8_named(&bad_err, 1);
    let bad_g_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(
            &[
                args::testing::raw_arg("-g", &[]),
                args::testing::raw_arg("sub-", &[0xff]),
                args::testing::raw_arg("alpha", &[]),
            ],
            0,
        )?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        bad_g_err,
        args::testing::bad_utf8_prefixed("hgrep", 2, 4, 0xff)
    );
    // Windows target (`2u8`) refuses non-UTF-8 `-f` / path operands at entry.
    let win_f_err = match (|| -> Result<String, Fault> {
        check_argv_utf8_cli(
            &[
                args::testing::raw_arg("-f", &[]),
                args::testing::raw_arg("pat-", &[0xff]),
            ],
            2,
        )?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(e) => panic!("{e:?}"),
    };
    assert_eq!(
        win_f_err,
        args::testing::bad_utf8_prefixed("hgrep", 2, 4, 0xff)
    );
    // Byte-level glob_prefix_bytes_* and make_glob_parent_bytes never alias `sub-\xff` to `sub-\u{FFFD}`.
    let gp_raw = make_glob_parent_bytes(b"", b"sub-\xff");
    let gp_fffd = make_glob_parent_bytes(b"", "sub-�".as_bytes());
    let pos_glob: Vec<walker::Glob> = vec![walker::Glob::parse("**/sub-�/**")];
    let neg_glob: Vec<walker::Glob> = vec![walker::Glob::parse("!**/sub-�/**")];
    let mut gs = walker::EntryScratch::new();
    assert!(walker::allowed_entry(
        &pos_glob[..],
        &gp_fffd[..],
        b"a.txt",
        walker::EntryKind::File,
        &mut gs
    ));
    gs.reset();
    assert!(!walker::allowed_entry(
        &pos_glob[..],
        &gp_raw[..],
        b"a.txt",
        walker::EntryKind::File,
        &mut gs
    ));
    gs.reset();
    assert!(matches!(
        walker::exclude_verdict_entry(
            &pos_glob[..],
            &gp_fffd[..],
            b"a.txt",
            walker::EntryKind::File,
            &mut gs
        ),
        Some(true)
    ));
    gs.reset();
    assert!(
        walker::exclude_verdict_entry(
            &pos_glob[..],
            &gp_raw[..],
            b"a.txt",
            walker::EntryKind::File,
            &mut gs
        )
        .is_none()
    );
    gs.reset();
    assert!(matches!(
        walker::exclude_verdict_entry(
            &neg_glob[..],
            &gp_fffd[..],
            b"a.txt",
            walker::EntryKind::File,
            &mut gs
        ),
        Some(false)
    ));
    gs.reset();
    assert!(
        walker::exclude_verdict_entry(
            &neg_glob[..],
            &gp_raw[..],
            b"a.txt",
            walker::EntryKind::File,
            &mut gs
        )
        .is_none()
    );
    if !os::linux() {
        return;
    }
    {
        let _layers = layers(&["Tasks.Deterministic", "Stdio.Capture"]);
        let td = test::TempDir::with_prefix("hgrep-raw-pf").unwrap();

        let dir = td.path();
        let raw_pf = args::testing::raw_arg(&format!("{dir}/pat-"), &[0xff]);
        let fffd_pf = format!("{dir}/pat-�");
        let target_raw = format!("{dir}/only_raw.txt");
        let target_fffd = format!("{dir}/only_fffd.txt");
        sys::Fs::write_atomic_os(&path::OsPath::from_bytes(&raw_pf[..]), b"NEEDLE_RAW\n").unwrap();
        sys::write_text(&fffd_pf, "WRONG_FFFD\n").unwrap();
        sys::write_text(&target_raw, "NEEDLE_RAW\n").unwrap();
        sys::write_text(&target_fffd, "WRONG_FFFD\n").unwrap();
        let no_cfg = args::testing::raw_arg("--no-config", &[]);
        let q_flag = args::testing::raw_arg("-q", &[]);
        let f_flag = args::testing::raw_arg("-f", &[]);
        let t1_raw = args::testing::raw_arg(&target_raw, &[]);
        let res1 = run_with_raw_args(&[
            no_cfg.clone(),
            q_flag.clone(),
            f_flag.clone(),
            raw_pf.clone(),
            t1_raw,
        ])
        .unwrap();
        assert!(res1.matched && !res1.had_error);
        let t2_raw = args::testing::raw_arg(&target_fffd, &[]);
        let res2 = run_with_raw_args(&[no_cfg.clone(), q_flag, f_flag, raw_pf, t2_raw]).unwrap();
        assert!(!res2.matched && !res2.had_error);
        // Subdirectory `-g` glob isolation on ext4: `walk/sub-\xff/a.txt` vs `walk/sub-\u{FFFD}/a.txt`.
        let walk_dir = format!("{dir}/walk");
        let sub_raw = args::testing::raw_arg(&format!("{walk_dir}/sub-"), &[0xff]);
        let sub_fffd = format!("{walk_dir}/sub-�");
        sys::Fs::make_dir_all(&walk_dir).unwrap();
        sys::Fs::create_dir_mode_os(&path::OsPath::from_bytes(&sub_raw[..]), 493).unwrap();
        sys::Fs::make_dir_all(&sub_fffd).unwrap();
        let file_raw = args::testing::raw_arg(
            &format!("{walk_dir}/sub-"),
            &[0xff, 47, 97, 46, 116, 120, 116],
        );
        sys::Fs::write_atomic_os(
            &path::OsPath::from_bytes(&file_raw[..]),
            b"ONLY_IN_RAW_SUB\n",
        )
        .unwrap();
        sys::write_text(&format!("{sub_fffd}/a.txt"), "ONLY_IN_FFFD_SUB\n").unwrap();
        let pos_g = run_with_raw_args(&[
            no_cfg.clone(),
            args::testing::raw_arg("-q", &[]),
            args::testing::raw_arg("-g", &[]),
            args::testing::raw_arg("**/sub-�/**", &[]),
            args::testing::raw_arg("ONLY_IN_RAW_SUB", &[]),
            args::testing::raw_arg(&walk_dir, &[]),
        ])
        .unwrap();
        assert!(!pos_g.matched && !pos_g.had_error);
        let neg_g = run_with_raw_args(&[
            no_cfg,
            args::testing::raw_arg("-q", &[]),
            args::testing::raw_arg("-g", &[]),
            args::testing::raw_arg("!**/sub-�/**", &[]),
            args::testing::raw_arg("ONLY_IN_RAW_SUB", &[]),
            args::testing::raw_arg(&walk_dir, &[]),
        ])
        .unwrap();
        assert!(neg_g.matched && !neg_g.had_error);
    };
}

pub fn raw_word_from_slice(s: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len());
    b.extend_from_slice(s);
    b
}

pub fn has_no_config_after(first: &[u8]) -> bool {
    argv_has_no_config_bytes(&[
        raw_word_from_slice(first),
        raw_word_from_slice(b"--no-config"),
        raw_word_from_slice(b"pat"),
    ])
}

#[test]
fn derived_cli_value_flag_arity_matches_bgrepcli_across_every_long_and_short_flag() {
    let spec = cli_spec();
    let mut long_vals: usize = 0;
    let mut long_flags: usize = 0;
    for i in 0..spec.args.len() {
        let f = spec.args[i].field;
        if f == "positionals" {
            continue;
        }
        let tok = cli_long_flag(f);
        let takes = args::next_value_words_bytes(&spec, tok.as_bytes()) > 0;
        assert_eq!(long_flag_takes_value(&spec, tok.as_bytes()), takes);
        if takes {
            long_vals += 1;
            let consumed =
                roots_from_text(&[tok.clone(), "--no-config".to_string(), "pat".to_string()]);
            assert!(!argv_has_no_config_bytes(&consumed[..]));
            let inline_val = roots_from_text(&[
                format!("{tok}=x"),
                "--no-config".to_string(),
                "pat".to_string(),
            ]);
            assert!(argv_has_no_config_bytes(&inline_val[..]));
        } else {
            long_flags += 1;
            if tok != "--no-config" {
                let kept =
                    roots_from_text(&[tok.clone(), "--no-config".to_string(), "pat".to_string()]);
                assert!(argv_has_no_config_bytes(&kept[..]));
            }
        }
    }
    assert!(long_vals == 31 && long_flags == 84);
    // Every option row emitted by BgrepCli's derived help matches long_flag_takes_value.
    let rendered = args::help(&spec);
    let rows = declared_rows(&rendered).unwrap();
    let mut help_longs: usize = 0;
    for row in &rows {
        assert_eq!(
            long_flag_takes_value(&spec, row.long.as_bytes()),
            row.takes_value
        );
        help_longs += 1;
    }
    assert_eq!(help_longs, long_vals + long_flags + 2);
    // Every printable ASCII short option's arity matches BgrepCli in bare, bundled, and `-X=val` forms.
    let mut short_vals: usize = 0;
    for code in 33..127 {
        let ch = code as u8;
        let bare: [u8; 2] = [b'-', ch];
        let takes = args::next_value_words_bytes(&spec, &bare) > 0;
        assert_eq!(short_flag_takes_value(&spec, ch), takes);
        let eq_tok: [u8; 6] = [b'-', ch, b'=', b'v', b'a', b'l'];
        let norm = normalize_short_eq_bytes(&[raw_word_from_slice(&eq_tok)]);
        if takes {
            short_vals += 1;
            assert!(!has_no_config_after(&bare));
            let bundled: [u8; 3] = [b'-', b'i', ch];
            assert!(!has_no_config_after(&bundled));
            let attached: [u8; 3] = [b'-', ch, b'v'];
            assert!(has_no_config_after(&attached));
            assert!(norm.len() == 2 && norm[0][..] == bare && &norm[1][..] == b"val");
        } else {
            if ch != b'-' {
                assert!(has_no_config_after(&bare));
            }
            assert!(norm.len() == 1 && norm[0][..] == eq_tok);
        }
    }
    assert_eq!(short_vals, 15);
    assert!(!long_flag_takes_value(&spec, b"--no-such-flag"));
    assert!(!short_flag_takes_value(&spec, b'-'));
    assert!(long_flag_takes_value(&spec, b"--completions"));
    assert!(!has_no_config_after(b"--completions"));
}

pub fn cli_long_flag(field: &str) -> String {
    let name = if field == "null_sep" {
        "null".to_string()
    } else if field == "want_type" {
        "type".to_string()
    } else {
        args::testing::kebab_name(field)
    };
    format!("--{name}")
}

pub fn cli_flag_value(field: &str) -> String {
    if field == "threads"
        || field == "after_context"
        || field == "before_context"
        || field == "context"
        || field == "max_count"
        || field == "max_depth"
        || field == "maxdepth"
        || field == "max_columns"
    {
        "1".to_string()
    } else if field == "sort" || field == "sortr" {
        "path".to_string()
    } else if field == "max_filesize" {
        "1K".to_string()
    } else if field == "replace" {
        "x".to_string()
    } else if field == "color" {
        "never".to_string()
    } else if field == "colors" {
        "match:fg:red".to_string()
    } else if field == "field_match_separator" || field == "field_context_separator" {
        ":".to_string()
    } else if field == "context_separator" {
        "::".to_string()
    } else if field == "path_separator" {
        "/".to_string()
    } else if field == "hyperlink_format" {
        "none".to_string()
    } else if field == "glob" || field == "iglob" {
        "*.rs".to_string()
    } else if field == "glob_not" {
        "*.tmp".to_string()
    } else if field == "ignore_file" {
        ".gitignore".to_string()
    } else if field == "type_add" {
        "custom:*.custom".to_string()
    } else if field == "type_clear" || field == "want_type" || field == "type_not" {
        "rust".to_string()
    } else if field == "encoding" {
        "utf-8".to_string()
    } else if field == "engine" {
        "default".to_string()
    } else if field == "regexp" {
        "needle".to_string()
    } else if field == "file" {
        "patterns.txt".to_string()
    } else {
        String::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    pub short: Option<String>,
    pub long: String,
    pub takes_value: bool,
}

pub fn invalid_help_row(line: &str) -> Fault {
    Fault::Usage {
        msg: format!("invalid help option row: {line}"),
    }
}

pub fn is_option_section(line: &str) -> bool {
    line == "Options:"
        || line == "Global Options:"
        || line == "SEARCH OPTIONS:"
        || line == "FILTER OPTIONS:"
        || line == "OUTPUT OPTIONS:"
}

pub fn is_non_option_section(line: &str) -> bool {
    line == "USAGE:" || line == "Usage:" || line == "ARGS:" || line == "Arguments:"
}

pub fn is_metavar_char(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-'
}

pub fn is_forbidden_description_start(b: u8) -> bool {
    b == b'-' || b == b'/' || b == b',' || b == b'='
}

pub fn option_value_end(raw: &[u8], start: usize) -> Option<usize> {
    if start >= raw.len() {
        return None;
    }
    if raw[start] == b'<' {
        let mut pos = start + 1;
        let mut upper: usize = 0;
        while pos < raw.len() && raw[pos] != b'>' {
            let b = raw[pos];
            if !is_metavar_char(b) {
                return None;
            }
            if b.is_ascii_uppercase() {
                upper += 1;
            }
            pos += 1;
        }
        if pos < raw.len() && upper >= 2 {
            return Some(pos + 1);
        }
        return None;
    }
    let mut pos = start;
    let mut upper: usize = 0;
    while pos < raw.len() {
        let b = raw[pos];
        if !is_metavar_char(b) {
            break;
        }
        if b.is_ascii_uppercase() {
            upper += 1;
        }
        pos += 1;
    }
    if upper >= 2 { Some(pos) } else { None }
}

/// Consumes ` VALUE` or ` <VALUE>`, leaving description indentation untouched.
pub fn parse_option_value(line: &str, pos: &mut usize) -> Result<bool, Fault> {
    let raw = line.as_bytes();
    if *pos >= raw.len() {
        return Ok(false);
    }
    if raw[*pos] == b'=' {
        return Err(invalid_help_row(line));
    }
    if raw[*pos] != b' ' || *pos + 1 >= raw.len() || raw[*pos + 1] == b' ' {
        return Ok(false);
    }
    let Some(end) = option_value_end(raw, *pos + 1) else {
        if raw[*pos + 1] == b'<' {
            return Err(invalid_help_row(line));
        }
        return Ok(false);
    };
    *pos = end;
    Ok(true)
}

pub fn validate_option_description(line: &str, pos: usize) -> Result<(), Fault> {
    let raw = line.as_bytes();
    if pos >= raw.len() {
        return Ok(());
    }
    if raw[pos] != b' ' {
        return Err(invalid_help_row(line));
    }
    let mut next = pos;
    while next < raw.len() && raw[next] == b' ' {
        next += 1;
    }
    if next < raw.len() && is_forbidden_description_start(raw[next]) {
        return Err(invalid_help_row(line));
    }
    Ok(())
}

pub fn parse_long_flag(line: &str, pos: &mut usize) -> Result<String, Fault> {
    let raw = line.as_bytes();
    let start = *pos;
    if *pos + 3 > raw.len() || raw[*pos] != b'-' || raw[*pos + 1] != b'-' {
        return Err(invalid_help_row(line));
    }
    *pos += 2;
    if !((raw[*pos] >= b'a' && raw[*pos] <= b'z') || (raw[*pos] >= b'0' && raw[*pos] <= b'9')) {
        return Err(invalid_help_row(line));
    }
    *pos += 1;
    while *pos < raw.len() {
        let b = raw[*pos];
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            break;
        }
        *pos += 1;
    }
    Ok(line[start..*pos].to_string())
}

pub fn push_help_row(rows: &mut Vec<HelpRow>, row: HelpRow) -> Result<(), Fault> {
    for existing in rows.iter() {
        if (row.short.is_some() && existing.short == row.short) || existing.long == row.long {
            return Err(Fault::Usage {
                msg: format!("duplicate help option row: {}", row.long),
            });
        }
    }
    rows.push(row);
    Ok(())
}

/// Parses one declaration without splitting on description whitespace. A spaced slash joins two
/// independent long options; a comma joins a short option to the same argument's long option.
pub fn parse_help_row(line: &str, indent: usize) -> Result<Vec<HelpRow>, Fault> {
    let raw = line.as_bytes();
    let mut pos = indent;
    let mut short: Option<String> = None;
    if pos + 2 <= raw.len() && raw[pos] == b'-' && raw[pos + 1] != b'-' {
        let b = raw[pos + 1];
        if !(b.is_ascii_lowercase() || b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.') {
            return Err(invalid_help_row(line));
        }
        short = Some(line[pos..pos + 2].to_string());
        pos += 2;
        if pos + 2 > raw.len() || raw[pos] != b',' || raw[pos + 1] != b' ' {
            return Err(invalid_help_row(line));
        }
        pos += 2;
    }
    let long = parse_long_flag(line, &mut pos)?;
    let takes_value = parse_option_value(line, &mut pos)?;
    let mut rows: Vec<HelpRow> = Vec::new();
    push_help_row(
        &mut rows,
        HelpRow {
            short,
            long,
            takes_value,
        },
    )?;
    while pos + 3 <= raw.len() && raw[pos] == b' ' && raw[pos + 1] == b'/' && raw[pos + 2] == b' ' {
        if rows[0].short.is_some() {
            return Err(invalid_help_row(line));
        }
        pos += 3;
        let other_long = parse_long_flag(line, &mut pos)?;
        let other_takes_value = parse_option_value(line, &mut pos)?;
        push_help_row(
            &mut rows,
            HelpRow {
                short: None,
                long: other_long,
                takes_value: other_takes_value,
            },
        )?;
    }
    validate_option_description(line, pos)?;
    Ok(rows)
}

/// Extracts only option sections. Deep indentation is wrapped description prose; every other
/// non-empty line in an option section must be a complete, unique declaration row.
pub fn declared_rows(text: &str) -> Result<Vec<HelpRow>, Fault> {
    let mut rows: Vec<HelpRow> = Vec::new();
    let mut in_options = false;
    for line in &text::lines(text) {
        let raw = line.as_bytes();
        if !raw.is_empty() && raw[0] != b' ' && raw[raw.len() - 1] == b':' {
            if is_option_section(line) {
                in_options = true;
            } else if is_non_option_section(line) {
                in_options = false;
            } else {
                return Err(invalid_help_row(line));
            }
            continue;
        }
        if !in_options || line.trim().is_empty() {
            continue;
        }
        let mut indent: usize = 0;
        while indent < raw.len() && raw[indent] == b' ' {
            indent += 1;
        }
        if indent >= 16 {
            continue;
        }
        if !(2..=8).contains(&indent) {
            return Err(invalid_help_row(line));
        }
        for row in parse_help_row(line, indent)? {
            push_help_row(&mut rows, row)?;
        }
    }
    Ok(rows)
}

pub fn find_help_row(rows: &[HelpRow], long: &str) -> Option<usize> {
    for i in 0..rows.len() {
        if rows[i].long == *long {
            return Some(i);
        }
    }
    None
}

pub fn validate_help_rows(spec: &args::Spec, rows: &[HelpRow]) -> Result<(), Fault> {
    for row in rows {
        if row.long == "--help" || row.long == "--version" {
            let expected = if row.long == "--help" {
                "-h".to_string()
            } else {
                "-V".to_string()
            };
            if row.short != Some(expected) || row.takes_value {
                return Err(Fault::Usage {
                    msg: format!("invalid built-in help row: {}", row.long),
                });
            }
            continue;
        }
        let Some(long_id) = spec.find_option(&row.long) else {
            return Err(Fault::Usage {
                msg: format!("help option missing from schema: {}", row.long),
            });
        };
        if row.takes_value != (args::next_value_words_bytes(spec, row.long.as_bytes()) > 0) {
            return Err(Fault::Usage {
                msg: format!("help option arity differs from schema: {}", row.long),
            });
        }
        if let Some(short) = &row.short {
            if spec.find_option(short) != Some(long_id) {
                return Err(Fault::Usage {
                    msg: format!("help option alias differs from schema: {}", row.long),
                });
            }
        } else {
            for code in 33..127 {
                let short = from_utf8_lossy(&[b'-', code as u8]);
                if spec.find_option(&short) == Some(long_id) {
                    return Err(Fault::Usage {
                        msg: format!("help option omits its short alias: {}", row.long),
                    });
                }
            }
        }
    }
    Ok(())
}

pub fn assert_same_help_rows(actual: &[HelpRow], expected: &[HelpRow]) {
    assert_eq!(actual.len(), expected.len());
    for row in actual {
        let Some(i) = find_help_row(expected, &row.long) else {
            unreachable!();
        };
        assert_eq!(row.short, expected[i].short);
        assert_eq!(row.takes_value, expected[i].takes_value);
    }
}

pub fn declared_rows_rejected(text: &str) -> Result<bool, Fault> {
    Ok(
        match (|| -> Result<bool, Fault> {
            let _ = declared_rows(text)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::Usage { .. }) => true,
            Err(e) => return Err(e),
        },
    )
}

pub fn help_text_rejected(spec: &args::Spec, text: &str) -> Result<bool, Fault> {
    Ok(
        match (|| -> Result<bool, Fault> {
            let rows = declared_rows(text)?;
            validate_help_rows(spec, &rows[..])?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::Usage { .. }) => true,
            Err(e) => return Err(e),
        },
    )
}

pub fn cli_parse_flag(spec: &args::Spec, flag: &str) -> Result<(), Fault> {
    let Some(arg) = spec.find_option(flag) else {
        return Err(Fault::Usage {
            msg: format!("derived option missing from schema: {flag}"),
        });
    };
    let field = spec.field(arg);
    let mut words: Vec<String> = vec!["--no-config".to_string(), flag.to_string()];
    if args::next_value_words_bytes(spec, flag.as_bytes()) > 0 {
        let value = cli_flag_value(field);
        assert!(!value.is_empty());
        words.push(value);
    }
    words.push("needle".to_string());
    if field == "type_list" {
        let accepted = match (|| -> Result<bool, Fault> {
            let _ = parse_argv(&words[..])?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::TypeList) => true,
            Err(e) => return Err(e),
        };
        assert!(accepted);
        Ok(())
    } else {
        let _ = parse_argv(&words[..])?;
        Ok(())
    }
}

#[test]
fn option_row_extraction_is_section_aware_preserves_aliases_and_fails_closed() {
    let spec = cli_spec();
    let rows = declared_rows("Options:\n  -f, --file FILE  Mentions (--heading) and (-P)\n  -c, --count\n  --path-separator SEP\n  --cache / --no-cache  Toggle the cache\nUSAGE:\n  hgrep [OPTIONS] -e PATTERN ... [PATH ...]\n").unwrap();
    validate_help_rows(&spec, &rows[..]).unwrap();
    assert_eq!(rows.len(), 5);
    assert!(matches!(find_help_row(&rows[..], "--file"), Some(0)));
    assert!(rows[0].short == Some("-f".to_string()) && rows[0].takes_value);
    assert!(rows[1].short == Some("-c".to_string()) && !rows[1].takes_value);
    assert!(rows[2].short.is_none() && rows[2].takes_value);
    assert!(rows[3].long == "--cache" && rows[4].long == "--no-cache");
    let wrapped = declared_rows("Options:\n  -a, --text\n                              -x is description prose, not another option\n").unwrap();
    validate_help_rows(&spec, &wrapped[..]).unwrap();
    assert!(wrapped.len() == 1 && wrapped[0].long == "--text");
    assert!(help_text_rejected(&spec, "Options:\n  -a, --count\n  -c, --text\n").unwrap());
    assert!(declared_rows_rejected("Options:\n  -a, --text\n  -a, --text\n").unwrap());
    assert!(declared_rows_rejected("Options:\n  -a, --binary\n  -a, --text\n").unwrap());
    assert!(declared_rows_rejected("Options:\n  -a, --text\n  -c, --text\n").unwrap());
    assert!(declared_rows_rejected("Options:\n      --crlf\n      --crlf\n").unwrap());
    for text in &[
        "Options:\n    -a --text  Desc\n".to_string(),
        "Options:\n    --[no-]crlf  Desc\n".to_string(),
        "Options:\n    --cache/--no-cache  Desc\n".to_string(),
        "Options:\n    --path-separator=sep  Desc\n".to_string(),
        "Options:\n    -,  Desc\n".to_string(),
        "Options:\n    --file=BAR  Desc\n".to_string(),
        "Options:\n    --path-separator=SEP  Desc\n".to_string(),
        "Options:\n    -f,--file FILE  Desc\n".to_string(),
        "Options:\n    -c,--count  Desc\n".to_string(),
        "Options:\n    -f <BAR>, --file <BAR>  Desc\n".to_string(),
        "Options:\n    --binary --bogus\n".to_string(),
        "Options:\n    --cache --no-cache\n".to_string(),
        "Options:\n    --binary -x\n".to_string(),
        "Options:\n    --binary /--bogus\n".to_string(),
        "Options:\n    --binary , --bogus\n".to_string(),
        "Options:\n    --binary =FOO\n".to_string(),
        "Options:\n    --binary  --bogus\n".to_string(),
        "Options:\n    -a, --text\nUNKNOWN:\n".to_string(),
    ] {
        assert!(help_text_rejected(&spec, text).unwrap());
    }
}

#[test]
fn help_text_documents_and_parses_every_declared_long_and_short_flag() {
    let spec = cli_spec();
    let rendered = args::help(&spec);
    let derived = declared_rows(&rendered).unwrap();
    let manual = declared_rows(HELP_TEXT).unwrap();
    validate_help_rows(&spec, &derived[..]).unwrap();
    validate_help_rows(&spec, &manual[..]).unwrap();
    assert_same_help_rows(&manual[..], &derived[..]);
    for arg in spec.args {
        let field = arg.field;
        if field == "positionals" {
            continue;
        }
        let long = cli_long_flag(field);
        assert!(find_help_row(&derived[..], &long).is_some());
        assert!(find_help_row(&manual[..], &long).is_some());
    }
    for row in &derived[..] {
        if row.long != "--help" && row.long != "--version" {
            cli_parse_flag(&spec, &row.long).unwrap();
        }
        if let Some(short) = &row.short
            && short != "-h"
            && short != "-V"
        {
            cli_parse_flag(&spec, short).unwrap();
        }
    }
    for flag in &[
        "--help".to_string(),
        "--version".to_string(),
        "-h".to_string(),
        "-V".to_string(),
    ] {
        let accepted = match (|| -> Result<bool, Fault> {
            let _ = parse_argv(std::slice::from_ref(flag))?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::Help) => flag == "--help" || flag == "-h",
            Err(Fault::Version) => flag == "--version" || flag == "-V",
            Err(Fault::Usage { .. } | Fault::TypeList) => false,
        };
        assert!(accepted);
    }
}

#[test]
fn previously_omitted_help_flags_toggle_their_cli_options() {
    let opts = parse_argv(&[
        "--include-zero".to_string(),
        "--no-include-zero".to_string(),
        "--multiline".to_string(),
        "--no-multiline".to_string(),
        "--multiline-dotall".to_string(),
        "--no-multiline-dotall".to_string(),
        "--pcre2".to_string(),
        "--no-pcre2".to_string(),
        "--search-zip".to_string(),
        "--no-search-zip".to_string(),
        "--max-columns-preview".to_string(),
        "--no-max-columns-preview".to_string(),
        "--follow".to_string(),
        "--no-follow".to_string(),
        "--column".to_string(),
        "--no-column".to_string(),
        "--byte-offset".to_string(),
        "--no-byte-offset".to_string(),
        "--colors".to_string(),
        "match:fg:red".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(!opts.include_zero);
    assert!(!opts.multiline);
    assert!(!opts.multiline_dotall);
    assert!(matches!(opts.engine, RegexEngine::Default));
    assert!(!opts.search_zip);
    assert!(!opts.max_columns_preview);
    assert!(!opts.follow);
    assert!(!opts.column && opts.explicit_column);
    assert!(!opts.byte_offset);
    assert!(matches!(
        opts.colors.matched.fg,
        TermColor::Ansi { code: 1 }
    ));
    let crlf = parse_argv(&[
        "--crlf".to_string(),
        "--no-crlf".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(!crlf.crlf && !crlf.null_data);
    let null_data = parse_argv(&[
        "--null-data".to_string(),
        "--no-crlf".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(null_data.null_data && !null_data.crlf);
    let unicode = parse_argv(&[
        "--no-unicode".to_string(),
        "--unicode".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(!unicode.no_unicode);
    let pcre2_unicode = parse_argv(&[
        "--no-pcre2-unicode".to_string(),
        "--pcre2-unicode".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(!pcre2_unicode.no_unicode);
    let ascii = parse_argv(&[
        "--unicode".to_string(),
        "--no-unicode".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(ascii.no_unicode);
    let pcre2_ascii = parse_argv(&[
        "--pcre2-unicode".to_string(),
        "--no-pcre2-unicode".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    assert!(pcre2_ascii.no_unicode);
}
