//! `apps/bgrep/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

#[test]
fn bgrep_raw_argv_preserves_non_utf_8_f_ignore_file_refuses_0xff_and_help_0xff_with_utf8error_and_keeps_subdirectory_g_glob() {
rt::testing::check(|| {
let f_attached: Bytes = heme_cli::raw_arg("-fpat-", &[0xff]);
let ig_eq: Bytes = heme_cli::raw_arg("--ignore-file=ig-", &[0xfe]);
check_argv_utf8_cli(&[rt::clone_vec(&f_attached), rt::clone_vec(&ig_eq)], 0)?;
let parsed_opts: Options = parse_argv_bytes(&[f_attached, ig_eq])?;
assert!(parsed_opts.raw_pattern_files.len() == 1 && parsed_opts.raw_pattern_files[0].view_of() == b"pat-\xff");
assert!(parsed_opts.raw_ignore_files.len() == 1 && parsed_opts.raw_ignore_files[0].view_of() == b"ig-\xfe");
// Standalone `-$'\xff'` and `-e alpha -'\xff'` fail with `Utf8Error` (`byte 1: 0xff`), while `-- -'\xff'` is a pattern error.
let hyphen_raw: Bytes = heme_cli::raw_arg("-", &[0xff]);
let bare_hyphen_err: Str = match 'try_1: {
match check_argv_utf8_cli(&[rt::clone_vec(&hyphen_raw)], 0) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
assert_eq!(&*bare_hyphen_err, &*heme_cli::bad_utf8_prefixed("hgrep", 1, 1, 0xff));
let dd_hyphen_err: Str = match 'try_2: {
match check_argv_utf8_cli(&[heme_cli::raw_arg("--", &[]), rt::clone_vec(&hyphen_raw)], 0) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
assert_eq!(&*dd_hyphen_err, "hgrep: pattern given is not valid UTF-8");
let hyphen_err: Str = match 'try_3: {
match check_argv_utf8_cli(&[heme_cli::raw_arg("-e", &[]), heme_cli::raw_arg("alpha", &[]), rt::clone_vec(&hyphen_raw), heme_cli::raw_arg(".", &[])], 0) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
assert_eq!(&*hyphen_err, &*heme_cli::bad_utf8_prefixed("hgrep", 3, 1, 0xff));
// `--help -$'\xff'` also fails closed with `Utf8Error` instead of exiting 0.
let help_hyphen_err: Str = match 'try_4: {
match check_argv_utf8_cli(&[heme_cli::raw_arg("--help", &[]), hyphen_raw], 0) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
assert_eq!(&*help_hyphen_err, &*heme_cli::bad_utf8_prefixed("hgrep", 2, 1, 0xff));
// Non-UTF-8 `-m` and `-g` values fail closed with 1-based Utf8Error.
let bad_m: Bytes = heme_cli::raw_arg("-m", &[0xff]);
let bad_err: Str = match 'try_5: {
match check_argv_utf8_cli(&[bad_m], 0) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
heme_cli::assert_bad_utf8_named(&bad_err, 1);
let bad_g_err: Str = match 'try_6: {
match check_argv_utf8_cli(&[heme_cli::raw_arg("-g", &[]), heme_cli::raw_arg("sub-", &[0xff]), heme_cli::raw_arg("alpha", &[])], 0) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
assert_eq!(&*bad_g_err, &*heme_cli::bad_utf8_prefixed("hgrep", 2, 4, 0xff));
// Windows target (`2u8`) refuses non-UTF-8 `-f` / path operands at entry.
let win_f_err: Str = match 'try_7: {
match check_argv_utf8_cli(&[heme_cli::raw_arg("-f", &[]), heme_cli::raw_arg("pat-", &[0xff])], 2) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(Fault::Usage(msg)) => msg, Err(e) => return Err(e.into()), };
assert_eq!(&*win_f_err, &*heme_cli::bad_utf8_prefixed("hgrep", 2, 4, 0xff));
// Byte-level glob_prefix_bytes_* and make_glob_parent_bytes never alias `sub-\xff` to `sub-\u{FFFD}`.
let gp_raw: Bytes = make_glob_parent_bytes(b"", b"sub-\xff");
let gp_fffd: Bytes = make_glob_parent_bytes(b"", &"sub-\u{FFFD}".as_bytes().to_vec());
let pos_glob: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("**/sub-\u{FFFD}/**")];
let neg_glob: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("!**/sub-\u{FFFD}/**")];
let mut gs: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
assert!(heme_walk::allowed_entry(&pos_glob, &gp_fffd, b"a.txt", heme_walk::EntryKind::File, &mut gs));
gs.reset();
assert!(!heme_walk::allowed_entry(&pos_glob, &gp_raw, b"a.txt", heme_walk::EntryKind::File, &mut gs));
gs.reset();
assert!(matches!(heme_walk::exclude_verdict_entry(&pos_glob, &gp_fffd, b"a.txt", heme_walk::EntryKind::File, &mut gs), Some(true)));
gs.reset();
assert!(matches!(heme_walk::exclude_verdict_entry(&pos_glob, &gp_raw, b"a.txt", heme_walk::EntryKind::File, &mut gs), None));
gs.reset();
assert!(matches!(heme_walk::exclude_verdict_entry(&neg_glob, &gp_fffd, b"a.txt", heme_walk::EntryKind::File, &mut gs), Some(false)));
gs.reset();
assert!(matches!(heme_walk::exclude_verdict_entry(&neg_glob, &gp_raw, b"a.txt", heme_walk::EntryKind::File, &mut gs), None));
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_8 = rt::tasks::deterministic();
let _layer_9 = rt::sys::SystemProcess::provide();
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = rt::sys::SystemEnv::provide();
let _layer_12 = rt::sys::stdio::Capture::provide();
let _layer_13 = rt::sys::clock::Live::provide();

let td = rt::TempDir::with_prefix("bgrep-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let raw_pf: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/pat-"]), &[0xff]);
let fffd_pf: Str = rt::text(&[&dir, &"/pat-\u{FFFD}"]);
let target_raw: Str = rt::text(&[&dir, &"/only_raw.txt"]);
let target_fffd: Str = rt::text(&[&dir, &"/only_fffd.txt"]);
rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_pf), b"NEEDLE_RAW\n")?;
rt::sys::write_text(&fffd_pf, "WRONG_FFFD\n")?;
rt::sys::write_text(&target_raw, "NEEDLE_RAW\n")?;
rt::sys::write_text(&target_fffd, "WRONG_FFFD\n")?;
let no_cfg: Bytes = heme_cli::raw_arg("--no-config", &[]);
let q_flag: Bytes = heme_cli::raw_arg("-q", &[]);
let f_flag: Bytes = heme_cli::raw_arg("-f", &[]);
let t1_raw: Bytes = heme_cli::raw_arg(&target_raw, &[]);
let res1: RunResult = run_with_raw_args(&vec![rt::clone_vec(&no_cfg), rt::clone_vec(&q_flag), rt::clone_vec(&f_flag), rt::clone_vec(&raw_pf), t1_raw])?;
assert!(res1.matched && !res1.had_error);
let t2_raw: Bytes = heme_cli::raw_arg(&target_fffd, &[]);
let res2: RunResult = run_with_raw_args(&vec![rt::clone_vec(&no_cfg), q_flag, f_flag, raw_pf, t2_raw])?;
assert!(!res2.matched && !res2.had_error);
// Subdirectory `-g` glob isolation on ext4: `walk/sub-\xff/a.txt` vs `walk/sub-\u{FFFD}/a.txt`.
let walk_dir: Str = rt::text(&[&dir, &"/walk"]);
let sub_raw: Bytes = heme_cli::raw_arg(&rt::text(&[&walk_dir, &"/sub-"]), &[0xff]);
let sub_fffd: Str = rt::text(&[&walk_dir, &"/sub-\u{FFFD}"]);
rt::sys::fs::make_dir_all(&walk_dir)?;
rt::sys::fs::create_dir_mode_os(&rt::OsPath::from_bytes(&sub_raw), 493)?;
rt::sys::fs::make_dir_all(&sub_fffd)?;
let file_raw: Bytes = heme_cli::raw_arg(&rt::text(&[&walk_dir, &"/sub-"]), &[0xff, 47, 97, 46, 116, 120, 116]);
rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&file_raw), b"ONLY_IN_RAW_SUB\n")?;
rt::sys::write_text(&rt::text(&[&sub_fffd, &"/a.txt"]), "ONLY_IN_FFFD_SUB\n")?;
let pos_g: RunResult = run_with_raw_args(&vec![rt::clone_vec(&no_cfg), heme_cli::raw_arg("-q", &[]), heme_cli::raw_arg("-g", &[]), heme_cli::raw_arg("**/sub-\u{FFFD}/**", &[]), heme_cli::raw_arg("ONLY_IN_RAW_SUB", &[]), heme_cli::raw_arg(&walk_dir, &[])])?;
assert!(!pos_g.matched && !pos_g.had_error);
let neg_g: RunResult = run_with_raw_args(&vec![no_cfg, heme_cli::raw_arg("-q", &[]), heme_cli::raw_arg("-g", &[]), heme_cli::raw_arg("!**/sub-\u{FFFD}/**", &[]), heme_cli::raw_arg("ONLY_IN_RAW_SUB", &[]), heme_cli::raw_arg(&walk_dir, &[])])?;
assert!(neg_g.matched && !neg_g.had_error);
Ok(())
}
});
}

pub(crate) fn raw_word_from_slice(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s);
b
}

pub(crate) fn has_no_config_after(first: &[u8]) -> bool {
argv_has_no_config_bytes(&[raw_word_from_slice(first), raw_word_from_slice(b"--no-config"), raw_word_from_slice(b"pat")])
}

#[test]
fn derived_cli_value_flag_arity_matches_bgrepcli_across_every_long_and_short_flag() {
rt::testing::check(|| {
let spec: heme_cli::Spec = cli_spec();
let mut long_vals: u64 = 0;
let mut long_flags: u64 = 0;
for i in 0..spec.args.len() as u64 {
let f = &spec.args[i as usize].field;
if f == "positionals" {
continue;
}
let tok: Str = cli_long_flag(f);
let takes: bool = heme_cli::next_value_words_bytes(&spec, tok.as_bytes()) > 0;
assert!(long_flag_takes_value(&spec, tok.as_bytes()) == takes);
if takes {
long_vals += 1;
let consumed: Vec<Bytes> = roots_from_text(&[tok.clone(), Str::lit("--no-config"), Str::lit("pat")]);
assert!(!argv_has_no_config_bytes(&consumed));
let inline_val: Vec<Bytes> = roots_from_text(&[rt::text(&[&tok, &"=x"]), Str::lit("--no-config"), Str::lit("pat")]);
assert!(argv_has_no_config_bytes(&inline_val));
} else {
long_flags += 1;
if tok != "--no-config" {
let kept: Vec<Bytes> = roots_from_text(&[tok.clone(), Str::lit("--no-config"), Str::lit("pat")]);
assert!(argv_has_no_config_bytes(&kept));
}
}
}
assert!(long_vals == 31 && long_flags == 84);
// Every option row emitted by BgrepCli's derived help matches long_flag_takes_value.
let rendered: Str = heme_cli::help(&spec, heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
let rows: Vec<HelpRow> = declared_rows(&rendered)?;
let mut help_longs: u64 = 0;
for row in rows.iter() {
assert!(long_flag_takes_value(&spec, row.long.as_bytes()) == row.takes_value);
help_longs += 1;
}
assert_eq!(help_longs, long_vals + long_flags + 2);
// Every printable ASCII short option's arity matches BgrepCli in bare, bundled, and `-X=val` forms.
let mut short_vals: u64 = 0;
for code in 33u64..127 {
let ch: u8 = code as u8;
let bare: [u8; 2] = [b'-', ch];
let takes: bool = heme_cli::next_value_words_bytes(&spec, &bare) > 0;
assert!(short_flag_takes_value(&spec, ch) == takes);
let eq_tok: [u8; 6] = [b'-', ch, b'=', b'v', b'a', b'l'];
let norm: Vec<Bytes> = normalize_short_eq_bytes(&[raw_word_from_slice(&eq_tok)]);
if takes {
short_vals += 1;
assert!(!has_no_config_after(&bare));
let bundled: [u8; 3] = [b'-', b'i', ch];
assert!(!has_no_config_after(&bundled));
let attached: [u8; 3] = [b'-', ch, b'v'];
assert!(has_no_config_after(&attached));
assert!(norm.len() == 2 && &norm[0] == &bare && &norm[1] == b"val");
} else {
if ch != b'-' {
assert!(has_no_config_after(&bare));
}
assert!(norm.len() == 1 && &norm[0] == &eq_tok);
}
}
assert_eq!(short_vals, 15);
assert!(!long_flag_takes_value(&spec, b"--no-such-flag"));
assert!(!short_flag_takes_value(&spec, b'-'));
assert!(long_flag_takes_value(&spec, b"--completions"));
assert!(!has_no_config_after(b"--completions"));
Ok(())
});
}

pub(crate) fn cli_long_flag(field: &str) -> Str {
let name: Str = if field == "null_sep" {
Str::lit("null")
} else if field == "want_type" {
Str::lit("type")
} else {
heme_cli::kebab_name(field)
};
rt::text(&[&"--", &name])
}

pub(crate) fn cli_flag_value(field: &str) -> Str {
if field == "threads" || field == "after_context" || field == "before_context" || field == "context" || field == "max_count" || field == "max_depth" || field == "maxdepth" || field == "max_columns" {
Str::lit("1")
} else if field == "sort" || field == "sortr" {
Str::lit("path")
} else if field == "max_filesize" {
Str::lit("1K")
} else if field == "replace" {
Str::lit("x")
} else if field == "color" {
Str::lit("never")
} else if field == "colors" {
Str::lit("match:fg:red")
} else if field == "field_match_separator" || field == "field_context_separator" {
Str::lit(":")
} else if field == "context_separator" {
Str::lit("::")
} else if field == "path_separator" {
Str::lit("/")
} else if field == "hyperlink_format" {
Str::lit("none")
} else if field == "glob" || field == "iglob" {
Str::lit("*.rs")
} else if field == "glob_not" {
Str::lit("*.tmp")
} else if field == "ignore_file" {
Str::lit(".gitignore")
} else if field == "type_add" {
Str::lit("custom:*.custom")
} else if field == "type_clear" || field == "want_type" || field == "type_not" {
Str::lit("rust")
} else if field == "encoding" {
Str::lit("utf-8")
} else if field == "engine" {
Str::lit("default")
} else if field == "regexp" {
Str::lit("needle")
} else if field == "file" {
Str::lit("patterns.txt")
} else {
Str::new()
}
}

#[derive(Debug)]
pub(crate) struct HelpRow {
pub(crate) short: Option<Str>,
pub(crate) long: Str,
pub(crate) takes_value: bool,
}

pub(crate) fn invalid_help_row(line: &str) -> Fault {
Fault::Usage(rt::text(&[&"invalid help option row: ", &line]))
}

pub(crate) fn is_option_section(line: &str) -> bool {
line == "Options:" || line == "Global Options:" || line == "SEARCH OPTIONS:" || line == "FILTER OPTIONS:" || line == "OUTPUT OPTIONS:"
}

pub(crate) fn is_non_option_section(line: &str) -> bool {
line == "USAGE:" || line == "Usage:" || line == "ARGS:" || line == "Arguments:"
}

pub(crate) fn is_metavar_char(b: u8) -> bool {
(b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'_' || b == b'-'
}

pub(crate) fn is_forbidden_description_start(b: u8) -> bool {
b == b'-' || b == b'/' || b == b',' || b == b'='
}

pub(crate) fn option_value_end(raw: &[u8], start: u64) -> Option<u64> {
if start >= raw.len() as u64 {
return None;
}
if raw[start as usize] == b'<' {
let mut pos: u64 = start + 1;
let mut upper: u64 = 0;
while pos < raw.len() as u64 && raw[pos as usize] != b'>' {
let b: u8 = raw[pos as usize];
if !is_metavar_char(b) {
return None;
}
if b >= b'A' && b <= b'Z' {
upper += 1;
}
pos += 1;
}
if pos < raw.len() as u64 && upper >= 2 {
return Some(pos + 1);
}
return None;
}
let mut pos: u64 = start;
let mut upper: u64 = 0;
while pos < raw.len() as u64 {
let b: u8 = raw[pos as usize];
if !is_metavar_char(b) {
break;
}
if b >= b'A' && b <= b'Z' {
upper += 1;
}
pos += 1;
}
if upper >= 2 {
Some(pos)
} else {
None
}
}

/// Consumes ` VALUE` or ` <VALUE>`, leaving description indentation untouched.
pub(crate) fn parse_option_value(line: &str, pos: &mut u64) -> Result<bool, Fault> {
let raw = line.as_bytes();
if *pos >= raw.len() as u64 {
return Ok(false);
}
if raw[*pos as usize] == b'=' {
return Err(invalid_help_row(line));
}
if raw[*pos as usize] != b' ' || *pos + 1 >= raw.len() as u64 || raw[(*pos + 1) as usize] == b' ' {
return Ok(false);
}
let Some(end) = option_value_end(raw, *pos + 1) else {
if raw[(*pos + 1) as usize] == b'<' {
return Err(invalid_help_row(line));
}
return Ok(false);
};
*pos = end;
Ok(true)
}

pub(crate) fn validate_option_description(line: &str, pos: u64) -> Result<(), Fault> {
let raw = line.as_bytes();
if pos >= raw.len() as u64 {
return Ok(());
}
if raw[pos as usize] != b' ' {
return Err(invalid_help_row(line));
}
let mut next: u64 = pos;
while next < raw.len() as u64 && raw[next as usize] == b' ' {
next += 1;
}
if next < raw.len() as u64 && is_forbidden_description_start(raw[next as usize]) {
return Err(invalid_help_row(line));
};
Ok(())
}

pub(crate) fn parse_long_flag(line: &str, pos: &mut u64) -> Result<Str, Fault> {
let raw = line.as_bytes();
let start: u64 = *pos;
if *pos + 3 > raw.len() as u64 || raw[*pos as usize] != b'-' || raw[(*pos + 1) as usize] != b'-' {
return Err(invalid_help_row(line));
}
*pos += 2;
if !((raw[*pos as usize] >= b'a' && raw[*pos as usize] <= b'z') || (raw[*pos as usize] >= b'0' && raw[*pos as usize] <= b'9')) {
return Err(invalid_help_row(line));
}
*pos += 1;
while *pos < raw.len() as u64 {
let b: u8 = raw[*pos as usize];
if !((b >= b'a' && b <= b'z') || (b >= b'0' && b <= b'9') || b == b'-') {
break;
}
*pos += 1;
}
Ok(Str::from(&line[start as usize..*pos as usize]))
}

pub(crate) fn push_help_row(rows: &mut Vec<HelpRow>, row: HelpRow) -> Result<(), Fault> {
for existing in rows.iter() {
if (row.short.is_some() && existing.short == row.short) || existing.long == row.long {
return Err(Fault::Usage(rt::text(&[&"duplicate help option row: ", &row.long])));
}
}
rows.push(row);
Ok(())
}

/// Parses one declaration without splitting on description whitespace. A spaced slash joins two
/// independent long options; a comma joins a short option to the same argument's long option.
pub(crate) fn parse_help_row(line: &str, indent: u64) -> Result<Vec<HelpRow>, Fault> {
let raw = line.as_bytes();
let mut pos: u64 = indent;
let mut short: Option<Str> = None;
if pos + 2 <= raw.len() as u64 && raw[pos as usize] == b'-' && raw[(pos + 1) as usize] != b'-' {
let b: u8 = raw[(pos + 1) as usize];
if !((b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'.') {
return Err(invalid_help_row(line));
}
short = Some(Str::from(&line[pos as usize..(pos + 2) as usize]));
pos += 2;
if pos + 2 > raw.len() as u64 || raw[pos as usize] != b',' || raw[(pos + 1) as usize] != b' ' {
return Err(invalid_help_row(line));
}
pos += 2;
}
let long: Str = parse_long_flag(line, &mut pos)?;
let takes_value: bool = parse_option_value(line, &mut pos)?;
let mut rows: Vec<HelpRow> = Vec::new();
push_help_row(&mut rows, HelpRow { short, long, takes_value })?;
while pos + 3 <= raw.len() as u64 && raw[pos as usize] == b' ' && raw[(pos + 1) as usize] == b'/' && raw[(pos + 2) as usize] == b' ' {
if rows[0].short.is_some() {
return Err(invalid_help_row(line));
}
pos += 3;
let other_long: Str = parse_long_flag(line, &mut pos)?;
let other_takes_value: bool = parse_option_value(line, &mut pos)?;
push_help_row(&mut rows, HelpRow { short: None, long: other_long, takes_value: other_takes_value })?;
}
validate_option_description(line, pos)?;
Ok(rows)
}

/// Extracts only option sections. Deep indentation is wrapped description prose; every other
/// non-empty line in an option section must be a complete, unique declaration row.
pub(crate) fn declared_rows(text: &str) -> Result<Vec<HelpRow>, Fault> {
let mut rows: Vec<HelpRow> = Vec::new();
let mut in_options: bool = false;
for line in rt::text::lines(text).iter() {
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
if !in_options || line.trim_ascii().is_empty() {
continue;
}
let mut indent: u64 = 0;
while indent < raw.len() as u64 && raw[indent as usize] == b' ' {
indent += 1;
}
if indent >= 16 {
continue;
}
if indent < 2 || indent > 8 {
return Err(invalid_help_row(line));
}
for row in parse_help_row(line, indent)? {
push_help_row(&mut rows, row)?;
}
}
Ok(rows)
}

pub(crate) fn find_help_row(rows: &[HelpRow], long: &str) -> Option<u64> {
for i in 0..rows.len() as u64 {
if rows[i as usize].long == *long {
return Some(i);
}
}
None
}

pub(crate) fn validate_help_rows(spec: &heme_cli::Spec, rows: &[HelpRow]) -> Result<(), Fault> {
for row in rows.iter() {
if row.long == "--help" || row.long == "--version" {
let expected: Str = if row.long == "--help" {
Str::lit("-h")
} else {
Str::lit("-V")
};
if row.short != Some(expected) || row.takes_value {
return Err(Fault::Usage(rt::text(&[&"invalid built-in help row: ", &row.long])));
}
continue;
}
let Some(long_id) = spec.find_option(heme_cli::ROOT_CMD, &row.long) else {
return Err(Fault::Usage(rt::text(&[&"help option missing from schema: ", &row.long])));
};
if row.takes_value != (heme_cli::next_value_words_bytes(spec, row.long.as_bytes()) > 0) {
return Err(Fault::Usage(rt::text(&[&"help option arity differs from schema: ", &row.long])));
}
if let Some(short) = &row.short {
if spec.find_option(heme_cli::ROOT_CMD, short) != Some(long_id) {
return Err(Fault::Usage(rt::text(&[&"help option alias differs from schema: ", &row.long])));
}
} else {
for code in 33u64..127 {
let short: Str = rt::text::from_utf8_lossy(&[b'-', code as u8]);
if spec.find_option(heme_cli::ROOT_CMD, &short) == Some(long_id) {
return Err(Fault::Usage(rt::text(&[&"help option omits its short alias: ", &row.long])));
}
}
}
}
Ok(())
}

pub(crate) fn assert_same_help_rows(actual: &[HelpRow], expected: &[HelpRow]) {
assert_eq!(actual.len() as u64, expected.len() as u64);
for row in actual.iter() {
let Some(i) = find_help_row(expected, &row.long) else {
panic!("a row that is not there");
};
assert!(row.short == expected[i as usize].short);
assert!(row.takes_value == expected[i as usize].takes_value);
}
}

pub(crate) fn declared_rows_rejected(text: &str) -> Result<bool, Fault> {
Ok(match 'try_30: {
let _ = match declared_rows(text) { Ok(v) => v, Err(e) => break 'try_30 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(e) => return Err(e), })
}

pub(crate) fn help_text_rejected(spec: &heme_cli::Spec, text: &str) -> Result<bool, Fault> {
Ok(match 'try_31: {
let rows: Vec<HelpRow> = match declared_rows(text) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
match validate_help_rows(spec, &rows) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(e) => return Err(e), })
}

pub(crate) fn cli_parse_flag(spec: &heme_cli::Spec, flag: &str) -> Result<(), Fault> {
let Some(arg) = spec.find_option(heme_cli::ROOT_CMD, flag) else {
return Err(Fault::Usage(rt::text(&[&"derived option missing from schema: ", &flag])));
};
let field = spec.field(arg);
let mut words: Vec<Str> = vec![Str::lit("--no-config"), rt::owned(&flag)];
if heme_cli::next_value_words_bytes(spec, flag.as_bytes()) > 0 {
let value: Str = cli_flag_value(field);
assert!(!value.is_empty());
words.push(value);
}
words.push(Str::lit("needle"));
if field == "type_list" {
let accepted: bool = match 'try_32: {
let _ = match parse_argv(&words) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::TypeList) => true, Err(e) => return Err(e), };
assert!(accepted);
Ok(())
} else {
let _ = parse_argv(&words)?;
Ok(())
}
}

#[test]
fn bgrep_walkers_and_explicit_file_errors_escape_non_utf_8_paths_without_u_fffd() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_36 = rt::sys::SystemProcess::provide();
let _layer_37 = rt::sys::SystemFs::provide();
let _layer_38 = rt::sys::SystemEnv::provide();
let _layer_39 = rt::sys::stdio::Capture::provide();
let _layer_40 = rt::sys::clock::Live::provide();

let td = rt::TempDir::with_prefix("bgrep-raw-diag")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let walk_dir: Str = rt::text(&[&dir, &"/walk"]);
rt::sys::fs::make_dir_all(&walk_dir)?;
let sub_leaf: &[u8] = b"sub-\xff";
let wfd: DirFd = rt::DirFd::open_dir(&walk_dir)?;
let end_33__ = 'defer_33: {
match wfd.mkdir_at_bytes(sub_leaf, 0) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let file_leaf: &[u8] = b"file-\xff";
let file_raw: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/file-"]), &[0xff]);
let dfd: DirFd = match rt::DirFd::open_dir(&dir) { Ok(v) => v, Err(e) => break 'defer_33 Err(e.into()) };
let end_34__ = 'defer_34: {
let ffd: Fd = match dfd.open_at_bytes(file_leaf, rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC, 0) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
rt::os::close_quiet(ffd);
let can_bypass: bool = match wfd.open_at_bytes(sub_leaf, rt::os::O_RDONLY, 0) {
Ok(fd) => {
rt::os::close_quiet(fd);
true
},
Err(_) => false,
};
if can_bypass {
break 'defer_34 Ok(());
}
// Sequential (-j 1), sorted-parallel (--sort path), lean (-j 2 --no-ignore),
// and unsorted (-j 2 --no-ignore --max-depth 2) walkers.
let cases: Vec<Vec<Str>> = vec![vec![Str::lit("--no-config"), Str::lit("-j"), Str::lit("1"), Str::lit("NEEDLE"), walk_dir.clone()], vec![Str::lit("--no-config"), Str::lit("-j"), Str::lit("2"), Str::lit("--sort"), Str::lit("path"), Str::lit("NEEDLE"), walk_dir.clone()], vec![Str::lit("--no-config"), Str::lit("-j"), Str::lit("2"), Str::lit("--no-ignore"), Str::lit("NEEDLE"), walk_dir.clone()], vec![Str::lit("--no-config"), Str::lit("-j"), Str::lit("2"), Str::lit("--no-ignore"), Str::lit("--max-depth"), Str::lit("2"), Str::lit("NEEDLE"), walk_dir.clone()]];
for argv in cases.iter() {
rt::sys::stdio::Capture::clear_stderr();
let res: RunResult = match run_with_args(argv, &Vec::new()) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(res.had_error);
let err: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(err.contains("sub-\\xff:"));
assert!(!err.contains("sub-\u{fffd}"));
}
// Explicit unreadable file path via search_one_seq -> note_unit_errno.
rt::sys::stdio::Capture::clear_stderr();
let fres: RunResult = match run_with_raw_args(&vec![heme_cli::raw_arg("--no-config", &[]), heme_cli::raw_arg("-j", &[]), heme_cli::raw_arg("1", &[]), heme_cli::raw_arg("NEEDLE", &[]), file_raw]) { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(fres.had_error);
let ferr: Str = match rt::sys::stdio::Capture::stderr_text() { Ok(v) => v, Err(e) => break 'defer_34 Err(e.into()) };
assert!(ferr.contains("file-\\xff:"));
assert!(!ferr.contains("file-\u{fffd}"));
Ok(())
};
{
let _ = dfd.unlink_at_bytes(file_leaf, 0);
rt::DirFd::close_quiet(dfd);
}
end_34__
};
{
let _ = wfd.unlink_at_bytes(sub_leaf, rt::os::AT_REMOVEDIR);
rt::DirFd::close_quiet(wfd);
}
end_33__
}
});
}

#[test]
fn option_row_extraction_is_section_aware_preserves_aliases_and_fails_closed() {
rt::testing::check(|| {
let spec: heme_cli::Spec = cli_spec();
let rows: Vec<HelpRow> = declared_rows("Options:\n  -f, --file FILE  Mentions (--heading) and (-P)\n  -c, --count\n  --path-separator SEP\n  --cache / --no-cache  Toggle the cache\nUSAGE:\n  hgrep [OPTIONS] -e PATTERN ... [PATH ...]\n")?;
validate_help_rows(&spec, &rows)?;
assert_eq!(rows.len() as u64, 5);
assert!(matches!(find_help_row(&rows, "--file"), Some(0)));
assert!(rows[0].short == Some(Str::lit("-f")) && rows[0].takes_value);
assert!(rows[1].short == Some(Str::lit("-c")) && !rows[1].takes_value);
assert!(matches!(rows[2].short, None) && rows[2].takes_value);
assert!(rows[3].long == "--cache" && rows[4].long == "--no-cache");
let wrapped: Vec<HelpRow> = declared_rows("Options:\n  -a, --text\n                              -x is description prose, not another option\n")?;
validate_help_rows(&spec, &wrapped)?;
assert!(wrapped.len() == 1 && wrapped[0].long == "--text");
assert!(help_text_rejected(&spec, "Options:\n  -a, --count\n  -c, --text\n")?);
assert!(declared_rows_rejected("Options:\n  -a, --text\n  -a, --text\n")?);
assert!(declared_rows_rejected("Options:\n  -a, --binary\n  -a, --text\n")?);
assert!(declared_rows_rejected("Options:\n  -a, --text\n  -c, --text\n")?);
assert!(declared_rows_rejected("Options:\n      --crlf\n      --crlf\n")?);
for &text in ["Options:\n    -a --text  Desc\n", "Options:\n    --[no-]crlf  Desc\n", "Options:\n    --cache/--no-cache  Desc\n", "Options:\n    --path-separator=sep  Desc\n", "Options:\n    -,  Desc\n", "Options:\n    --file=BAR  Desc\n", "Options:\n    --path-separator=SEP  Desc\n", "Options:\n    -f,--file FILE  Desc\n", "Options:\n    -c,--count  Desc\n", "Options:\n    -f <BAR>, --file <BAR>  Desc\n", "Options:\n    --binary --bogus\n", "Options:\n    --cache --no-cache\n", "Options:\n    --binary -x\n", "Options:\n    --binary /--bogus\n", "Options:\n    --binary , --bogus\n", "Options:\n    --binary =FOO\n", "Options:\n    --binary  --bogus\n", "Options:\n    -a, --text\nUNKNOWN:\n"].iter() {
assert!(help_text_rejected(&spec, text)?);
}
Ok(())
});
}

#[test]
fn help_text_documents_and_parses_every_declared_long_and_short_flag() {
rt::testing::check(|| {
let spec: heme_cli::Spec = cli_spec();
let rendered: Str = heme_cli::help(&spec, heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
let derived: Vec<HelpRow> = declared_rows(&rendered)?;
let manual: Vec<HelpRow> = declared_rows(HELP_TEXT)?;
validate_help_rows(&spec, &derived)?;
validate_help_rows(&spec, &manual)?;
assert_same_help_rows(&manual, &derived);
for arg in spec.args.iter() {
let field = &arg.field;
if field == "positionals" {
continue;
}
let long: Str = cli_long_flag(field);
assert!(find_help_row(&derived, &long).is_some());
assert!(find_help_row(&manual, &long).is_some());
}
for row in (&derived).iter() {
if row.long != "--help" && row.long != "--version" {
cli_parse_flag(&spec, &row.long)?;
}
if let Some(short) = &row.short && short != "-h" && short != "-V" {
cli_parse_flag(&spec, short)?;
}
}
for &flag in ["--help", "--version", "-h", "-V"].iter() {
let accepted: bool = match 'try_45: {
let _ = match parse_argv(&[rt::owned(&flag)]) { Ok(v) => v, Err(e) => break 'try_45 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Help) => flag == "--help" || flag == "-h", Err(Fault::Version) => flag == "--version" || flag == "-V", Err(Fault::Usage(..) | Fault::TypeList) => false, };
assert!(accepted);
}
Ok(())
});
}

#[test]
fn previously_omitted_help_flags_toggle_their_cli_options() {
rt::testing::check(|| {
let opts: Options = parse_argv(&[Str::lit("--include-zero"), Str::lit("--no-include-zero"), Str::lit("--multiline"), Str::lit("--no-multiline"), Str::lit("--multiline-dotall"), Str::lit("--no-multiline-dotall"), Str::lit("--pcre2"), Str::lit("--no-pcre2"), Str::lit("--search-zip"), Str::lit("--no-search-zip"), Str::lit("--max-columns-preview"), Str::lit("--no-max-columns-preview"), Str::lit("--follow"), Str::lit("--no-follow"), Str::lit("--column"), Str::lit("--no-column"), Str::lit("--byte-offset"), Str::lit("--no-byte-offset"), Str::lit("--colors"), Str::lit("match:fg:red"), Str::lit("needle")])?;
assert!(!opts.include_zero);
assert!(!opts.multiline);
assert!(!opts.multiline_dotall);
assert!(matches!(opts.engine, RegexEngine::Default));
assert!(!opts.search_zip);
assert!(!opts.max_columns_preview);
assert!(!opts.follow);
assert!(!opts.column && opts.explicit_column);
assert!(!opts.byte_offset);
assert!(matches!(opts.colors.matched.fg, TermColor::Ansi(1)));
let crlf: Options = parse_argv(&[Str::lit("--crlf"), Str::lit("--no-crlf"), Str::lit("needle")])?;
assert!(!crlf.crlf && !crlf.null_data);
let null_data: Options = parse_argv(&[Str::lit("--null-data"), Str::lit("--no-crlf"), Str::lit("needle")])?;
assert!(null_data.null_data && !null_data.crlf);
let unicode: Options = parse_argv(&[Str::lit("--no-unicode"), Str::lit("--unicode"), Str::lit("needle")])?;
assert!(!unicode.no_unicode);
let pcre2_unicode: Options = parse_argv(&[Str::lit("--no-pcre2-unicode"), Str::lit("--pcre2-unicode"), Str::lit("needle")])?;
assert!(!pcre2_unicode.no_unicode);
let ascii: Options = parse_argv(&[Str::lit("--unicode"), Str::lit("--no-unicode"), Str::lit("needle")])?;
assert!(ascii.no_unicode);
let pcre2_ascii: Options = parse_argv(&[Str::lit("--pcre2-unicode"), Str::lit("--no-pcre2-unicode"), Str::lit("needle")])?;
assert!(pcre2_ascii.no_unicode);
Ok(())
});
}
