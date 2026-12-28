//! `apps/blood-sd/sd_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

pub(crate) fn rejects_template(find: &str, repl: &str) -> bool {
match 'try_1: {
let _ = match compile_engine(find, repl, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SdError::BadTemplate(..)) => true, Err(SdError::Help) => false, Err(SdError::Version) => false, Err(SdError::Usage(..)) => false, Err(SdError::BadFlag(..)) => false, Err(SdError::BadRegex { .. }) => false, Err(SdError::Completion(_)) => false, }
}

pub(crate) fn bytes_str(b: &Bytes) -> Str {
bytes_to_str(b).unwrap_or_else(|_| Str::lit("<invalid-utf8>"))
}

pub(crate) fn raw_words(words: &[Str]) -> Vec<Bytes> {
let mut out = Vec::with_capacity(words.len());
for word in words.iter() {
out.push(make_bytes(word));
}
out
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Options, SdError> {
let encoded = raw_words(words);
parse_raw(&encoded)
}

pub(crate) fn run_words(words: &Vec<Str>) -> u8 {
let encoded = raw_words(words);
run_raw(&encoded)
}

pub(crate) fn run_str(find: &str, repl: &str, input: &str, fixed: bool, flags: Flags, max_repl: u64) -> Result<(Str, u64), SdError> {
let eng: Engine = compile_engine(find, repl, fixed, flags)?;
let ReplaceOut { bytes, count, .. } = replace_bytes(&eng, input.as_bytes(), max_repl, WorkMode::Apply);
if count == 0 {
Ok((rt::owned(&input), 0))
} else {
Ok((bytes_str(&bytes), count))
}
}

pub(crate) fn write_raw(path: &str, data: &[u8]) -> Result<(), IoError> {
let mut b: Bytes = Bytes::with_capacity(data.len());
rt::push_bytes(&mut b, data);
rt::sys::fs::write(path, &b)
}

pub(crate) fn read_raw(path: &str) -> Result<Bytes, IoError> {
let mut b: Bytes = Bytes::new();
rt::sys::fs::read_into(path, &mut b)?;
Ok(b)
}

pub(crate) fn cleanup(path: &str) {
let _ = match 'try_3: {
match rt::sys::fs::remove(path) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}

pub(crate) fn make_scratch(tag: &str) -> Result<Str, IoError> {
let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"sd_", &tag]))?;
Ok(rt::TempDir::keep(d))
}

pub(crate) fn run_cap(words: &Vec<Str>, stdin_data: &[u8]) -> (u8, Str, Str) {
{
let _layer_4 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed(stdin_data);
let code = run_words(words);
let stdout = rt::sys::stdio::Capture::stdout_text().unwrap_or_else(|_| Str::lit("<invalid-utf8>"));
let stderr = rt::sys::stdio::Capture::stderr_text().unwrap_or_else(|_| Str::lit("<invalid-utf8>"));
(code, stdout, stderr)
}
}

pub struct EpipeStdio;
impl EpipeStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for EpipeStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
if !into.is_empty() {
Ok(0)
} else {
rt::push_bytes(into, "aaa\n".as_bytes());
Ok(4)
}
}
fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::BrokenPipe, ""))
}
fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
}

pub(crate) fn make_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn fill_bytes(n: u64, ch: u8) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(n as usize);
for _i in 0u64..n {
rt::push_byte(&mut b, ch);
}
b
}

pub(crate) fn copy_bytes(src: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut b, src);
b
}

pub(crate) fn put_bytes_at(dst: &mut Bytes, at: u64, src: &[u8]) {
let n: u64 = dst.len() as u64;
let sl = &mut dst[..n as usize];
for i in 0u64..src.len() as u64 {
if at + i < n {
sl[(at + i) as usize] = src[i as usize];
}
}
}

#[test]
fn flags_f_i_c_w_combine_accurately_for_both_regex_and_fixed_strings() {
rt::testing::check(|| {
let fi = parse_flags(&vec![Str::lit("i")])?;
let (s1, c1) = run_str("foo", "X", "foo FOO FoO bar", false, fi, 0)?;
assert!(c1 == 3 && s1 == "X X X bar");
let fic = parse_flags(&vec![Str::lit("i"), Str::lit("c")])?;
let (s2, c2) = run_str("foo", "X", "foo FOO", false, fic, 0)?;
assert!(c2 == 1 && s2 == "X FOO");
let fw = parse_flags(&vec![Str::lit("w")])?;
let (s3, c3) = run_str("foo", "X", "foo foobar _foo foo.", false, fw, 0)?;
assert!(c3 == 2 && s3 == "X foobar _foo X.");
let fiw = parse_flags(&vec![Str::lit("iw")])?;
let (s4, c4) = run_str("a.b", "$$", "A.B a.b xa.b aXb", true, fiw, 0)?;
assert!(c4 == 2 && s4 == "$$ $$ xa.b aXb");
let (s5, c5) = run_str("^hello", "HI", "HELLO world", false, fi, 0)?;
assert!(c5 == 1 && s5 == "HI world");
let (s6, c6) = run_str("café", "tea", "CAFÉ café", true, fi, 0)?;
assert!(c6 == 2 && s6 == "tea tea");
let bad_flag: bool = match 'try_7: {
let _ = match parse_flags(&vec![Str::lit("z")]) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SdError::BadFlag(..)) => true, Err(SdError::Help) => false, Err(SdError::Version) => false, Err(SdError::Usage(..)) => false, Err(SdError::BadRegex { .. }) => false, Err(SdError::BadTemplate(..)) => false, Err(SdError::Completion(_)) => false, };
assert!(bad_flag);
Ok(())
});
}

#[test]
fn max_replacements_n_caps_literal_and_regex_replacements_per_file() {
rt::testing::check(|| {
let (s1, c1) = run_str("x", "Y", "x-x-x-x", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c1 == 2 && s1 == "Y-Y-x-x");
let (s2, c2) = run_str("[0-9]+", "N", "1 22 333 4444", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 1)?;
assert!(c2 == 1 && s2 == "N 22 333 4444");
let (s3, c3) = run_str("[0-9]+", "N", "1 22 333 4444", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c3 == 2 && s3 == "N N 333 4444");
let (s4, c4) = run_str("[0-9]+", "N", "1 22 333", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 3 && s4 == "N N N");
Ok(())
});
}

#[test]
fn invalid_utf_8_bytes_are_preserved_verbatim_in_both_fixed_and_regex_modes() {
rt::testing::check(|| {
let raw: Bytes = vec![255, 102, 111, 111, 254, 32, 49, 50, 128, 102, 111, 111];
let ef: Engine = compile_engine("foo", "Z", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let rf: ReplaceOut = replace_bytes(&ef, &raw, 0, WorkMode::Apply);
let want_f: Bytes = vec![255, 90, 254, 32, 49, 50, 128, 90];
assert!(rf.count == 2 && &rf.bytes == &want_f);
let er: Engine = compile_engine("foo|[0-9]+", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let rr: ReplaceOut = replace_bytes(&er, &raw, 0, WorkMode::Apply);
let want_r: Bytes = vec![255, 88, 254, 32, 88, 128, 88];
assert!(rr.count == 3 && &rr.bytes == &want_r);
let bad_byte: Bytes = vec![255];
let pj: Bytes = format_json(1, 1, 1, true, &bad_byte);
assert_eq!(&*bytes_str(&pj), "{\"files_scanned\":1,\"files_changed\":1,\"replacements\":1,\"preview\":\"\\ufffd\"}\n");
Ok(())
});
}

#[test]
fn stdin_mode_stdin_explicit_h_v_dash_args_quiet_epipe_exit_0() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::SystemFs::provide();

let (c1, o1, e1) = run_cap(&vec![Str::lit("-F"), Str::lit("old"), Str::lit("new")], b"old one old\n");
assert!(c1 == 0 && o1 == "new one new\n" && e1 == "");
let (c2, o2, _) = run_cap(&vec![Str::lit("--stdin"), Str::lit("cat"), Str::lit("dog")], b"cat!\n");
assert!(c2 == 0 && o2 == "dog!\n");
let (c3, o3, _) = run_cap(&vec![Str::lit("cat"), Str::lit("dog"), Str::lit("-")], b"cat!\n");
assert!(c3 == 0 && o3 == "dog!\n");
let (c4, o4, _) = run_cap(&vec![Str::lit("-h")], b"");
assert!(c4 == 0 && o4.contains("usage: hsd"));
let (c5, o5, _) = run_cap(&vec![Str::lit("-V")], b"");
assert!(c5 == 0 && o5 == concat!("hsd ", env!("CARGO_PKG_VERSION"), "\n"));
let (c5b, o5b, _) = run_cap(&vec![Str::lit("only-find"), Str::lit("--version")], b"");
assert!(c5b == 0 && o5b == concat!("hsd ", env!("CARGO_PKG_VERSION"), "\n"));
let (c6, o6, e6) = run_cap(&vec![Str::lit("-F"), Str::lit("--"), Str::lit("-old"), Str::lit("-new")], b"-old -old\n");
assert!(c6 == 0 && e6 == "" && o6 == "-new -new\n");
let (c7, o7, e7) = run_cap(&vec![Str::lit("-F"), Str::lit("-n"), Str::lit("1"), Str::lit("--max-replacements=2"), Str::lit("x"), Str::lit("Y")], b"x-x-x\n");
assert!(c7 == 0 && e7 == "" && o7 == "Y-Y-x\n");
let (c8, o8, _) = run_cap(&vec![Str::lit("-F"), Str::lit("-n"), Str::lit("1"), Str::lit("-n"), Str::lit("0"), Str::lit("x"), Str::lit("Y")], b"x-x-x\n");
assert!(c8 == 0 && o8 == "Y-Y-Y\n");
}
{
let _layer_9 = rt::sys::SystemFs::provide();
let _layer_10 = EpipeStdio::provide();

assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("a"), Str::lit("b")]), 0);
Ok(())
}
});
}

#[test]
fn completions_prints_shell_scripts_rejects_unknown_shells_and_handles_broken_pipe() {
rt::testing::check(|| {
{
let _layer_12 = rt::sys::SystemFs::provide();

let (help_code, help_out, help_err) = run_cap(&vec![Str::lit("--help")], b"");
assert!(help_code == 0 && help_err == "" && help_out.contains("--completions SHELL"));
assert!(help_out.contains("bash, zsh, or fish"));
for &shell in ["bash", "zsh", "fish"].iter() {
let (code, stdout, stderr) = run_cap(&vec![Str::lit("--completions"), rt::owned(&shell)], b"");
assert!(code == 0 && stderr == "" && !stdout.is_empty());
assert!(stdout.contains("hsd") && stdout.contains(shell));
assert!(stdout != HELP && !stdout.starts_with("usage:"));
}
let (bad_code, bad_out, bad_err) = run_cap(&vec![Str::lit("--completions"), Str::lit("bogus")], b"");
assert!(bad_code == 2 && bad_out == "" && !bad_err.is_empty());
}
{
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = EpipeStdio::provide();

assert_eq!(run_words(&vec![Str::lit("--completions"), Str::lit("bash")]), 0);
Ok(())
}
});
}

#[test]
fn broken_pipe_after_an_i_o_error_still_exits_2_in_preview_and_json_modes() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::SystemEnv::provide();
let _layer_18 = rt::sys::SystemFs::provide();

let td: TempDir = rt::TempDir::with_prefix("sd-epipe-err")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let ok: Str = td.join("ok.txt")?;
let missing: Str = td.join("missing.txt")?;
write_raw(&ok, b"aaa\n")?;
{
let _layer_15 = rt::sys::SystemFs::provide();
let _layer_16 = EpipeStdio::provide();

assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("-p"), Str::lit("a"), Str::lit("b"), ok.clone()]), 0);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("-p"), Str::lit("a"), Str::lit("b"), missing.clone(), ok.clone()]), 2);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("--json"), Str::lit("-p"), Str::lit("a"), Str::lit("b"), ok]), 0);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("--json"), Str::lit("a"), Str::lit("b"), missing]), 2);
Ok(())
}
}
});
}

#[test]
fn preview_p_leaves_file_untouched_untouched_file_skips_rewrite_inode_mtime_atomic_replace_works() {
rt::testing::check(|| {
{
let _layer_19 = rt::sys::SystemEnv::provide();
let _layer_20 = rt::sys::SystemFs::provide();

let dir: Str = make_scratch("fs")?;
let f_mod: Str = rt::text(&[&dir, &"/mod.txt"]);
let f_same: Str = rt::text(&[&dir, &"/same.txt"]);
write_raw(&f_mod, b"line1\nhello world\nline3\n")?;
write_raw(&f_same, b"nothing here\n")?;
let st_before: Stat = rt::sys::fs::stat(&f_same)?;
let st_mod_before: Stat = rt::sys::fs::stat(&f_mod)?;
let (cp, op, ep) = run_cap(&vec![Str::lit("-p"), Str::lit("hello"), Str::lit("goodbye"), f_mod.clone(), f_same.clone()], b"");
assert!(cp == 0 && ep == "");
assert!(op.contains(&*rt::text(&[&"--- ", &f_mod, &"\n+++ ", &f_mod, &"\n"])));
assert!(op.contains("-hello world\n+goodbye world\n"));
assert!(!op.contains(&*f_same));
assert_eq!(&*bytes_str(&read_raw(&f_mod)?), "line1\nhello world\nline3\n");
assert_eq!(rt::sys::fs::stat(&f_mod)?.inode, st_mod_before.inode);
let (cr, or_, er) = run_cap(&vec![Str::lit("--json"), Str::lit("hello"), Str::lit("goodbye"), f_mod.clone(), f_same.clone()], b"");
assert!(cr == 0 && er == "");
assert_eq!(&*or_, "{\"files_scanned\":2,\"files_changed\":1,\"replacements\":1}\n");
assert_eq!(&*bytes_str(&read_raw(&f_mod)?), "line1\ngoodbye world\nline3\n");
let st_after: Stat = rt::sys::fs::stat(&f_same)?;
assert!(st_after.inode == st_before.inode && st_after.modified == st_before.modified);
let (cj, oj, _) = run_cap(&vec![Str::lit("-p"), Str::lit("--json"), Str::lit("goodbye"), Str::lit("hi\nthere"), f_mod.clone()], b"");
assert_eq!(cj, 0);
assert!(oj.contains("\"files_scanned\":1,\"files_changed\":1,\"replacements\":1,\"preview\":\""));
assert!(oj.contains("-goodbye world\\n+hi\\n+there world\\n"));
assert_eq!(&*bytes_str(&read_raw(&f_mod)?), "line1\ngoodbye world\nline3\n");
cleanup(&f_mod);
cleanup(&f_same);
cleanup(&dir);
Ok(())
}
});
}

#[test]
fn exit_2_on_missing_file_invalid_regex_missing_capture_bad_flag_missing_args() {
rt::testing::check(|| {
{
let _layer_22 = rt::sys::SystemEnv::provide();
let _layer_23 = rt::sys::SystemFs::provide();

let miss_dir: Str = make_scratch("missing")?;
let end_21__ = {
let miss_path: Str = rt::path::join(&miss_dir, "definitely-missing-999999.txt");
let (c1, _, e1) = run_cap(&vec![Str::lit("foo"), Str::lit("bar"), miss_path], b"");
assert!(c1 == 2 && e1.contains("No such file or directory"));
let (c2, _, e2) = run_cap(&vec![Str::lit("[unclosed"), Str::lit("bar")], b"abc");
assert!(c2 == 2 && e2.contains("invalid regex"));
let (c3, _, e3) = run_cap(&vec![Str::lit("(foo)"), Str::lit("$2")], b"foo");
assert!(c3 == 2 && e3.contains("invalid replacement"));
let (c4, _, e4) = run_cap(&vec![Str::lit("-f"), Str::lit("q"), Str::lit("foo"), Str::lit("bar")], b"foo");
assert!(c4 == 2 && e4.contains("unknown flag"));
let (c5, _, _) = run_cap(&vec![Str::lit("only-one")], b"");
assert_eq!(c5, 2);
let (c6, _, e6) = run_cap(&vec![Str::lit("--stdin"), Str::lit("a"), Str::lit("b"), Str::lit("file.txt")], b"");
assert!(c6 == 2 && e6.contains("--stdin"));
let (c7, o7, e7) = run_cap(&vec![Str::lit("-s"), Str::lit("a.b"), Str::lit("x")], b"aXb\n");
assert!(c7 == 2 && o7 == "" && e7.contains("unexpected argument '-s'"));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&miss_dir);
end_21__
}
});
}

#[test]
fn preview_handles_multiple_far_apart_hunks_with_line_count_delta_and_missing_trailing_newline() {
rt::testing::check(|| {
let input: Str = Str::lit("1\n2\n3\naaa\n5\n6\n7\n8\n9\n10\nbbb");
let eng: Engine = compile_engine("aaa|bbb", "x\ny", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, input.as_bytes(), 0, WorkMode::Preview);
assert_eq!(count, 2);
let mut out: Bytes = Bytes::new();
append_preview(&mut out, "f.txt", input.as_bytes(), &spans, &caps, &eng);
let diff: Str = bytes_str(&out);
assert!(diff.contains("@@ -2,5 +2,6 @@\n"));
assert!(diff.contains("@@ -9,3 +10,4 @@\n"));
assert!(diff.contains("\\ No newline at end of file\n"));
Ok(())
});
}

#[test]
fn directory_path_returns_exit_2_and_multi_file_run_still_updates_valid_files_cleanly() {
rt::testing::check(|| {
{
let _layer_24 = rt::sys::SystemEnv::provide();
let _layer_25 = rt::sys::SystemFs::provide();

let dir: Str = make_scratch("mix")?;
let good: Str = rt::text(&[&dir, &"/good.txt"]);
write_raw(&good, b"old value\n")?;
let (code, out, err) = run_cap(&vec![Str::lit("--json"), Str::lit("old"), Str::lit("new"), dir.clone(), good.clone()], b"");
assert!(code == 2 && err.contains("is_dir"));
assert_eq!(&*out, "{\"files_scanned\":1,\"files_changed\":1,\"replacements\":1}\n");
assert_eq!(&*bytes_str(&read_raw(&good)?), "new value\n");
cleanup(&good);
cleanup(&dir);
Ok(())
}
});
}

#[test]
fn preview_on_empty_file_empty_pattern_insertion_emits_0_0_1_1() {
rt::testing::check(|| {
let eng: Engine = compile_engine("", "hi", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, b"", 0, WorkMode::Preview);
assert_eq!(count, 1);
let mut out: Bytes = Bytes::new();
append_preview(&mut out, "empty.txt", b"", &spans, &caps, &eng);
let diff: Str = bytes_str(&out);
assert!(diff.contains("@@ -0,0 +1,1 @@\n+hi\n"));
Ok(())
});
}

#[test]
fn parse_words_distinguishes_stdin_from_literal_file_and_rejects_stdin_with() {
rt::testing::check(|| {
let o_stdin: Options = parse_words(&vec![Str::lit("foo"), Str::lit("bar"), Str::lit("-")])?;
assert!(o_stdin.files.len() == 1 && matches!(o_stdin.files[0], Target::Stdin));
let o_lit: Options = parse_words(&vec![Str::lit("foo"), Str::lit("bar"), Str::lit("--"), Str::lit("-")])?;
assert!(o_lit.files.len() == 1 && matches!(o_lit.files[0], Target::File(ref text_26) if text_26 == "-"));
let o_both: Options = parse_words(&vec![Str::lit("-f"), Str::lit("i"), Str::lit("-Fn1"), Str::lit("foo"), Str::lit("bar"), Str::lit("-"), Str::lit("--"), Str::lit("-")])?;
assert_eq!(o_both.files.len() as u64, 2);
assert!(matches!(o_both.files[0], Target::Stdin));
assert!(matches!(o_both.files[1], Target::File(ref text_27) if text_27 == "-"));
let o_dd_all: Options = parse_words(&vec![Str::lit("--"), Str::lit("-find"), Str::lit("-repl"), Str::lit("-")])?;
assert!(o_dd_all.find == "-find" && o_dd_all.repl == "-repl");
assert!(o_dd_all.files.len() == 1 && matches!(o_dd_all.files[0], Target::File(ref text_28) if text_28 == "-"));
let o_s_ok: Options = parse_words(&vec![Str::lit("--stdin"), Str::lit("foo"), Str::lit("bar"), Str::lit("-")])?;
assert!(o_s_ok.files.len() == 1 && matches!(o_s_ok.files[0], Target::Stdin));
let bad_s: bool = match 'try_29: {
let _ = match parse_words(&vec![Str::lit("--stdin"), Str::lit("foo"), Str::lit("bar"), Str::lit("--"), Str::lit("-")]) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SdError::Usage(..)) => true, Err(e) => return Err(e.into()), };
assert!(bad_s);
Ok(())
});
}

#[test]
fn unsafe_file_reason_blocks_symlinks_and_special_files_on_in_place_write_allows_them_in_p_preview_blocks_dirs_always() {
rt::testing::check(|| {
assert!(matches!(unsafe_file_reason(FileKind::File, false), None));
assert!(matches!(unsafe_file_reason(FileKind::File, true), None));
assert!(matches!(unsafe_file_reason(FileKind::Dir, false), Some(_)));
assert!(matches!(unsafe_file_reason(FileKind::Dir, true), Some(_)));
assert!(matches!(unsafe_file_reason(FileKind::Other, false), Some(_)));
assert!(matches!(unsafe_file_reason(FileKind::Other, true), None));
assert!(matches!(unsafe_file_reason(FileKind::Symlink, false), Some(_)));
assert!(matches!(unsafe_file_reason(FileKind::Symlink, true), None));
Ok(())
});
}

pub struct SpecialDeviceFs;
impl SpecialDeviceFs {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for SpecialDeviceFs {
fn read(&self, _path: &str) -> Result<Vec<u8>, IoError> {
Ok(Vec::new())
}
fn read_into(&self, _path: &str, _into: &mut Bytes) -> Result<(), IoError> {
Ok(())
}
fn read_text(&self, _path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
Ok(Str::new())
}
fn write(&self, path: &str, _bytes: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
Err(rt::sys::io(IoKind::NotDir, dir))
}
fn stat(&self, _path: &str) -> Result<Stat, IoError> {
Ok(Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode: 0, inode_hi: 0, mode: 0, dev: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
Ok(Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode: 0, inode_hi: 0, mode: 0, dev: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
fn remove(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn rename(&self, from: &str, _to: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, from))
}
fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
Err(rt::sys::io(IoKind::Invalid, path))
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
Ok(rt::owned(&path))
}
fn exists(&self, _path: &str) -> Result<bool, IoError> {
Ok(true)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn open(&self, path: &str, _how: OpenHow) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
Ok(0)
}
fn write_all(&self, _fd: Fd, _bytes: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, ""))
}
fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
Ok(())
}
fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
Ok(())
}
fn size(&self, _fd: Fd) -> Result<u64, IoError> {
Ok(0)
}
fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
Ok(0)
}
fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Denied, ""))
}
fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
Ok(())
}
fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
(0, 0)
}
fn copy_file_with(&self, _from: &str, to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
Err(rt::sys::io(IoKind::Denied, to))
}
fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
None
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
let _ = rt::os::into_raw(fd);
Ok(())
}
fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn read_into_os(&self, _path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
Ok(())
}
fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn stat_os(&self, _path: &OsPath) -> Result<Stat, IoError> {
Ok(Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode: 0, inode_hi: 0, mode: 0, dev: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
fn stat_follow_os(&self, _path: &OsPath) -> Result<Stat, IoError> {
Ok(Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode: 0, inode_hi: 0, mode: 0, dev: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
fn exists_os(&self, _path: &OsPath) -> Result<bool, IoError> {
Ok(true)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
}
fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
}
fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
}
fn sync_dir_os(&self, _dir: &OsPath) -> Result<(), IoError> {
Ok(())
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, &path.display_safe()))
}
fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
Err(rt::sys::io(IoKind::Invalid, ""))
}
}

pub(crate) fn check_posix_dev_null() -> bool {
let (preview_code, preview_out, preview_err) = run_cap(&vec![Str::lit("-p"), Str::lit("foo"), Str::lit("bar"), Str::lit("/dev/null")], b"");
let (write_code, write_out, _) = run_cap(&vec![Str::lit("foo"), Str::lit("bar"), Str::lit("/dev/null")], b"");
preview_code == 0 && preview_out == "" && preview_err == "" && write_code == 2 && write_out == ""
}

#[test]
fn preview_p_allows_special_device_files_and_posix_dev_null_while_in_place_write_refuses_them() {
rt::testing::check(|| {
{
let _layer_30 = SpecialDeviceFs::provide();

let (preview_code, preview_out, preview_err) = run_cap(&vec![Str::lit("-p"), Str::lit("foo"), Str::lit("bar"), Str::lit("special-null-dev")], b"");
assert!(preview_code == 0 && preview_out == "" && preview_err == "");
let (write_code, write_out, _) = run_cap(&vec![Str::lit("foo"), Str::lit("bar"), Str::lit("special-null-dev")], b"");
assert!(write_code == 2 && write_out == "");
}
{
let _layer_31 = rt::sys::SystemFs::provide();

assert!(check_posix_dev_null());
Ok(())
}
});
}

#[test]
fn append_preview_handles_many_matches_on_a_single_long_line_accurately_in_linear_time() {
rt::testing::check(|| {
let mut line: Bytes = Bytes::with_capacity(24000);
for _i in 0u64..2000 {
rt::push_bytes(&mut line, "foo bar baz ".as_bytes());
}
rt::push_byte(&mut line, 10);
let eng: Engine = compile_engine("foo", "qux", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, &line, 0, WorkMode::Preview);
assert_eq!(count, 2000);
let mut diff: Bytes = Bytes::new();
append_preview(&mut diff, "min.js", &line, &spans, &caps, &eng);
let txt: Str = bytes_str(&diff);
assert!(txt.contains("@@ -1,1 +1,1 @@\n-foo bar baz "));
assert!(txt.contains("\n+qux bar baz "));
Ok(())
});
}
