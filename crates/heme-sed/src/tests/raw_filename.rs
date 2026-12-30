//! `apps/bsed/raw_filename_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bracket_class::*;
#[allow(unused_imports)]
use crate::tests_bsed::*;
#[allow(unused_imports)]
use crate::tests_gnu_compat::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_posix::*;

pub(crate) fn read_os_text(raw: &[u8]) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text_os(&rt::OsPath::from_bytes(raw))
}

pub(crate) fn write_os_bytes(raw: &[u8], data: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_os(&rt::OsPath::from_bytes(raw), &data.to_vec())
}

#[test]
fn r_r_w_w_and_s_w_preserve_raw_non_utf_8_filenames_without_u_fffd_collision() {
rt::testing::check(|| {
{
let _layer_1 = rt::sys::MemFs::provide();
let _layer_2 = rt::sys::env::Test::provide();

let fffd_read = "/caf\u{fffd}.txt";
let fffd_out = "/out\u{fffd}";
rt::sys::fs::write(fffd_read, &b"wrong\n".to_vec())?;
rt::sys::fs::write("/nul", &b"secret\n".to_vec())?;
// Embedded NUL fails closed on w and never reads the truncated prefix on r.
let (cnw, _, enw) = exec_raw_in_fs(&vec![str_bytes("-e"), raw_arg_tail("w /nul", b"\x00tail")], "x\n")?;
assert_eq!(cnw, 4);
assert!(enw.contains("couldn't open file"));
let (cnr, onr, _) = exec_raw_in_fs(&vec![str_bytes("-e"), raw_arg_tail("r /nul", b"\x00tail")], "x\n")?;
assert_eq!(cnr, 0);
assert_eq!(&*onr, "x\n");
// Unopenable non-UTF-8 w target reports escaped bytes rather than U+FFFD.
let (cmiss, _, emiss) = exec_raw_in_fs(&vec![str_bytes("-e"), raw_arg_tail("w /no_such_dir/out", b"\xe9")], "x\n")?;
assert_eq!(cmiss, 4);
assert!(emiss.contains("\\xe9"));
assert!(!emiss.contains("\u{fffd}"));
write_os_bytes(b"/caf\xe9.txt", b"hi\nthere\n")?;
// r via -f script reads the exact byte-named file, not caf\u{fffd}.txt.
let r_script = raw_arg_tail("r /caf", b"\xe9.txt\n");
rt::sys::fs::write("/r.sed", &(&r_script).to_vec())?;
let (cr, or_txt, _) = exec_in_fs(&[Str::lit("-f"), Str::lit("/r.sed")], "x\n")?;
assert_eq!(cr, 0);
assert_eq!(&*or_txt, "x\nhi\nthere\n");
// Missing non-UTF-8 file caf\xe8.txt stays silent and does not read caf\u{fffd}.txt.
let (crm, orm, _) = exec_raw_in_fs(&vec![str_bytes("-e"), raw_arg_tail("r /caf", b"\xe8.txt")], "x\n")?;
assert_eq!(crm, 0);
assert_eq!(&*orm, "x\n");
// R reads one line per cycle from caf\xe9.txt and ignores caf\u{fffd}.txt.
let (c_rl, o_rl, _) = exec_raw_in_fs(&vec![str_bytes("-e"), raw_arg_tail("R /caf", b"\xe9.txt")], "a\nb\n")?;
assert_eq!(c_rl, 0);
assert_eq!(&*o_rl, "a\nhi\nb\nthere\n");
// Distinct non-UTF-8 w targets stay separate; duplicate target is interned; no U+FFFD file.
let mut w_script = Bytes::new();
rt::push_bytes(&mut w_script, b"w /out\xe9\nw /out\xe8\n");
rt::sys::fs::write("/w.sed", &(&w_script).to_vec())?;
let (cw, ow, _) = exec_in_fs(&[Str::lit("-n"), Str::lit("-f"), Str::lit("/w.sed")], "x\n")?;
assert_eq!(cw, 0);
assert_eq!(&*ow, "");
assert_eq!(&*read_os_text(b"/out\xe9")?, "x\n");
assert_eq!(&*read_os_text(b"/out\xe8")?, "x\n");
assert!(!rt::sys::fs::exists(fffd_out)?);
let mut dup_script = Bytes::new();
rt::push_bytes(&mut dup_script, b"w /dup\xe9\nw /dup\xe9\n");
let (cd, _, _) = exec_raw_in_fs(&vec![str_bytes("-n"), str_bytes("-e"), dup_script], "k\n")?;
assert_eq!(cd, 0);
assert_eq!(&*read_os_text(b"/dup\xe9")?, "k\nk\n");
// W writes first line only, and s///w writes the substituted line to the exact raw path.
let (c_wf, _, _) = exec_raw_in_fs(&vec![str_bytes("-n"), str_bytes("-e"), raw_arg_tail("N;W /first", b"\xe9")], "one\ntwo\n")?;
assert_eq!(c_wf, 0);
assert_eq!(&*read_os_text(b"/first\xe9")?, "one\n");
assert!(!rt::sys::fs::exists("/first\u{fffd}")?);
let (cs, _, _) = exec_raw_in_fs(&vec![str_bytes("-n"), str_bytes("-e"), raw_arg_tail("s/x/y/w /sub", b"\xe9")], "x\n")?;
assert_eq!(cs, 0);
assert_eq!(&*read_os_text(b"/sub\xe9")?, "y\n");
assert!(!rt::sys::fs::exists("/sub\u{fffd}")?);
Ok(())
}
});
}

pub(crate) fn assert_f_ok(label: &str, args: &[Str], stdin_text: &str, want: &str) -> Result<(), Malformed> {
let (code, out_text, err_text) = exec_in_fs(args, stdin_text)?;
assert!(code == 0 && err_text == "", "{}", rt::text(&[&label, &": code=", &code, &" err=", &err_text]));
assert!(out_text == *want, "{}", rt::text(&[&label, &": got=", &out_text, &" want=", &want]));
Ok(())
}

#[test]
fn f_reports_the_file_opened_when_probes_past_a_file_boundary() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::MemFs::provide();
let _layer_4 = rt::sys::env::Test::provide();

rt::sys::write_text("/a", "a\n")?;
rt::sys::write_text("/b", "b\n")?;
rt::sys::write_text("/c", "c\n")?;
rt::sys::write_text("/ab", "a\nb\n")?;
rt::sys::write_text("/e1", "")?;
rt::sys::write_text("/e2", "")?;
assert_f_ok("two files", &[Str::lit("$!F"), Str::lit("/a"), Str::lit("/b")], "", "/b\na\nb\n")?;
assert_f_ok("empty middle", &[Str::lit("$!F"), Str::lit("/a"), Str::lit("/e1"), Str::lit("/b")], "", "/b\na\nb\n")?;
assert_f_ok("trailing empty", &[Str::lit("$F"), Str::lit("/a"), Str::lit("/e1")], "", "/e1\na\n")?;
assert_f_ok("two trailing empty", &[Str::lit("$F"), Str::lit("/a"), Str::lit("/e1"), Str::lit("/e2")], "", "/e2\na\n")?;
assert_f_ok("before and after", &[Str::lit("F; $!F"), Str::lit("/a"), Str::lit("/b")], "", "/a\n/b\na\n/b\nb\n")?;
assert_f_ok("multi-line first", &[Str::lit("$!F"), Str::lit("/ab"), Str::lit("/c")], "", "/ab\na\n/c\nb\nc\n")?;
assert_f_ok("separate !F", &[Str::lit("-s"), Str::lit("$!F"), Str::lit("/a"), Str::lit("/b")], "", "a\nb\n")?;
assert_f_ok("separate F", &[Str::lit("-s"), Str::lit("$F"), Str::lit("/a"), Str::lit("/e1")], "", "/a\na\n")?;
assert_f_ok("stdin next", &[Str::lit("$!F"), Str::lit("/a"), Str::lit("-")], "b\n", "-\na\nb\n")?;
assert_f_ok("empty stdin", &[Str::lit("$F"), Str::lit("/a"), Str::lit("-")], "", "-\na\n")?;
assert_f_ok("with line num", &[Str::lit("$!{F}; ="), Str::lit("/a"), Str::lit("/b")], "", "/b\n1\na\n2\nb\n")?;
assert_exec_in_fs_err(&[Str::lit("$F"), Str::lit("/a"), Str::lit("/missing")], "", 2, "/missing\na\n", "can't read")?;
assert_exec_in_fs_err(&[Str::lit("$F"), Str::lit("/a"), Str::lit("/e1"), Str::lit("/missing")], "", 2, "/missing\na\n", "can't read")?;
Ok(())
}
});
}
