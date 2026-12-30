//! `apps/bsed/parser_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bracket_class::*;
#[allow(unused_imports)]
use crate::tests_bsed::*;
#[allow(unused_imports)]
use crate::tests_gnu_compat::*;
#[allow(unused_imports)]
use crate::tests_posix::*;
#[allow(unused_imports)]
use crate::tests_raw_filename::*;

#[test]
fn s_command_accepts_crlf_after_flags_and_rejects_stray_cr() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::MemFs::provide();
let _layer_4 = rt::sys::env::Test::provide();

let ok_cases: &[(Str, Str, Str)] = &[(Str::lit("g flag"), Str::lit("s/a/x/g\r\n"), Str::lit("xbx\n")), (Str::lit("no flags"), Str::lit("s/a/x/\r\n"), Str::lit("xba\n")), (Str::lit("two CRLF lines"), Str::lit("s/a/x/g\r\ns/b/y/g\r\n"), Str::lit("xyx\n")), (Str::lit("space before CRLF"), Str::lit("s/a/x/g \r\n"), Str::lit("xbx\n")), (Str::lit("tab before CRLF"), Str::lit("s/a/x/g\t\r\n"), Str::lit("xbx\n")), (Str::lit("inside block"), Str::lit("{\ns/a/x/g\r\n}\n"), Str::lit("xbx\n")), (Str::lit("numeric flag"), Str::lit("s/a/x/2\r\n"), Str::lit("abx\n")), (Str::lit("comment before CRLF"), Str::lit("s/a/x/g #c\r\n"), Str::lit("xbx\n"))];
for (label, script, want) in ok_cases.iter() {
rt::sys::write_text("/s.sed", script)?;
let (code, out, err) = exec_in_fs(&[Str::lit("-f"), Str::lit("/s.sed")], "aba\n")?;
assert!(code == 0 && out == *want && err == "", "{}", rt::text(&[&label, &": code=", &code, &" out=", &out, &" err=", &err]));
}
rt::sys::write_text("/s.sed", "s/a/x/g\r\n")?;
assert_exec_in_fs_ok(&[Str::lit("--posix"), Str::lit("-f"), Str::lit("/s.sed")], "aba\n", "xbx\n")?;
assert_exec_in_fs_ok(&[Str::lit("-f"), Str::lit("/s.sed"), Str::lit("-e"), Str::lit("s/b/y/")], "aba\n", "xyx\n")?;
assert_exec_in_fs_ok(&[Str::lit("-e"), Str::lit("s/a/x/g\r\n")], "aba\n", "xbx\n")?;
rt::sys::write_text("/s.sed", "s/a/x/gp\r\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("-f"), Str::lit("/s.sed")], "aba\n", "xbx\n")?;
let bad_cases: &[(Str, Str, Str)] = &[(Str::lit("bare CR at EOF"), Str::lit("s/a/x/g\r"), Str::lit("unknown option to `s'")), (Str::lit("double CR"), Str::lit("s/a/x/g\r\r\n"), Str::lit("unknown option to `s'")), (Str::lit("CR before semicolon"), Str::lit("s/a/x/g\r;p\n"), Str::lit("unknown option to `s'")), (Str::lit("CR before brace"), Str::lit("{\ns/a/x/g\r}\n"), Str::lit("unknown option to `s'")), (Str::lit("p with CRLF"), Str::lit("p\r\n"), Str::lit("extra characters after command"))];
for (label, script, needle) in bad_cases.iter() {
rt::sys::write_text("/s.sed", script)?;
let (code, out, err) = exec_in_fs(&[Str::lit("-f"), Str::lit("/s.sed")], "aba\n")?;
assert!(code == 2 && out == "" && err.contains(&**needle), "{}", rt::text(&[&label, &": code=", &code, &" out=", &out, &" err=", &err]));
}
// A synthetic newline between sources must not pair with a trailing bare CR.
rt::sys::write_text("/s.sed", "s/a/x/g\r")?;
assert_exec_in_fs_err(&[Str::lit("-f"), Str::lit("/s.sed"), Str::lit("-e"), Str::lit("p")], "aba\n", 2, "", "unknown option")?;
assert_exec_in_fs_err(&[Str::lit("-e"), Str::lit("s/a/x/g\r"), Str::lit("-e"), Str::lit("p")], "aba\n", 2, "", "unknown option")?;
Ok(())
}
});
}
