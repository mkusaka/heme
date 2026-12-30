//! `apps/bsed/posix_tests.blood`.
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
use crate::tests_raw_filename::*;

pub(crate) fn pt_raw_args(words: &[Str]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut b: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut b, w.as_bytes());
out.push(b);
}
out
}

pub(crate) fn pt_exec(words: &[Str], stdin_text: &str) -> Result<(u8, Str, Str), Malformed> {
{
let _layer_2 = rt::sys::stdio::Capture::provide();
let _layer_3 = NullSedHost::provide();

if !stdin_text.is_empty() {
rt::sys::stdio::Capture::feed_text(stdin_text);
}
let code: u8 = exec_raw_words_hosted(&pt_raw_args(words));
let out: Str = rt::sys::stdio::Capture::stdout_text()?;
let err: Str = rt::sys::stdio::Capture::stderr_text()?;
Ok((code, out, err))
}
}

pub(crate) fn pt_assert_rejected(words: &[Str], stdin_text: &str, needle: &str) -> Result<(), Malformed> {
let (code, out, err) = pt_exec(words, stdin_text)?;
assert_eq!(code, 2);
assert_eq!(&*out, "");
assert!(err.starts_with("hsed: ") && err.contains(needle));
Ok(())
}

#[test]
fn posix_and_posixly_correct_reject_q_t_r_w_f_and_z_with_exit_2() {
rt::testing::check(|| {
{
let _layer_6 = rt::sys::MemFs::provide();
let _layer_7 = rt::sys::env::Test::provide();

let cases: &[(Str, Str)] = &[(Str::lit("Q"), Str::lit("unknown command: `Q'")), (Str::lit("Q 5"), Str::lit("unknown command: `Q'")), (Str::lit("1,2Q"), Str::lit("unknown command: `Q'")), (Str::lit("T"), Str::lit("unknown command: `T'")), (Str::lit("T done\n:done"), Str::lit("unknown command: `T'")), (Str::lit("R /in.txt"), Str::lit("unknown command: `R'")), (Str::lit("R"), Str::lit("unknown command: `R'")), (Str::lit("W /out.txt"), Str::lit("unknown command: `W'")), (Str::lit("W"), Str::lit("unknown command: `W'")), (Str::lit("2W /out.txt"), Str::lit("unknown command: `W'")), (Str::lit("1!W /out.txt"), Str::lit("unknown command: `W'")), (Str::lit("{W /out.txt\n}"), Str::lit("unknown command: `W'")), (Str::lit("F"), Str::lit("unknown command: `F'")), (Str::lit("z"), Str::lit("unknown command: `z'"))];
for row in cases.iter() {
let (script, needle) = row;
pt_assert_rejected(&[Str::lit("--posix"), rt::owned(&script)], "", needle)?;
}
// Script loaded via `-f` goes through the same parser guard.
rt::sys::write_text("/script.sed", "2W /out.txt\n")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-f"), Str::lit("/script.sed")], "", "unknown command: `W'")?;
assert!(!rt::sys::fs::exists("/out.txt")?);
// `POSIXLY_CORRECT` enables the same `--posix` command check.
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
let env_cases: &[(Str, Str)] = &[(Str::lit("Q"), Str::lit("unknown command: `Q'")), (Str::lit("T"), Str::lit("unknown command: `T'")), (Str::lit("R /in.txt"), Str::lit("unknown command: `R'")), (Str::lit("W /out.txt"), Str::lit("unknown command: `W'")), (Str::lit("F"), Str::lit("unknown command: `F'")), (Str::lit("z"), Str::lit("unknown command: `z'"))];
for row in env_cases.iter() {
let (script, needle) = row;
pt_assert_rejected(&[rt::owned(&script)], "", needle)?;
}
Ok(())
}
});
}

#[test]
fn posix_rejects_w_before_opening_creating_or_truncating_output_files() {
rt::testing::check(|| {
{
let _layer_10 = rt::sys::MemFs::provide();
let _layer_11 = rt::sys::env::Test::provide();

let orig: Str = Str::lit("keep-exact\nbytes");
rt::sys::write_text("/out.txt", &orig)?;
rt::sys::write_text("/ok.txt", "ok-before\n")?;
rt::sys::write_text("/in.txt", "one\ntwo\n")?;
// Raw non-UTF-8 bytes are also preserved untouched.
let raw_orig: [u8; 5] = [0xde, 0xad, 0x00, 0xbe, 0xef];
{
let fd: Fd = rt::sys::fs::open("/bin.out", OpenHow::Truncate)?;
let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
rt::sys::fs::write_all(fd, &raw_orig)?;
}
// `2W` on empty and non-empty stdin neither truncates existing files nor creates new ones.
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("2W /out.txt")], "", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("2W /out.txt")], "a\nb\n", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("2W /bin.out")], "", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("2W /new.txt")], "", "unknown command: `W'")?;
// Verify with `Stdio.Null` as well.
{
let _layer_8 = rt::sys::stdio::Null::provide();
let _layer_9 = NullSedHost::provide();

assert_eq!(exec_raw_words_hosted(&pt_raw_args(&[Str::lit("--posix"), Str::lit("2W /out.txt")])), 2);
}
// Earlier valid `w` / `s///w` followed by `2W` (separated by newline or `-e`, since POSIX
// `sed` treats `;` as part of `w`'s filename) must fail before opening any output target.
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("w /out.txt\n2W /out.txt")], "a\nb\n", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-e"), Str::lit("w /out.txt"), Str::lit("-e"), Str::lit("2W /out.txt")], "a\nb\n", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-e"), Str::lit("w /ok.txt"), Str::lit("-e"), Str::lit("2W /bad.txt")], "a\nb\n", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-e"), Str::lit("w /ok_new.txt"), Str::lit("-e"), Str::lit("2W /bad.txt")], "a\nb\n", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("s/a/b/w /out.txt\n2W /out.txt")], "a\nb\n", "unknown command: `W'")?;
// In-place mode also rejects `W` during parsing before opening `/out.txt` or editing `/in.txt`.
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-i"), Str::lit("2W /out.txt"), Str::lit("/in.txt")], "", "unknown command: `W'")?;
// `POSIXLY_CORRECT` without `--posix` preserves existing files and skips creating new ones.
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
pt_assert_rejected(&[Str::lit("2W /out.txt")], "", "unknown command: `W'")?;
pt_assert_rejected(&[Str::lit("2W /env_new.txt")], "", "unknown command: `W'")?;
assert_eq!(&*rt::sys::fs::read_text("/out.txt")?, &*orig);
assert_eq!(&*rt::sys::fs::read_text("/ok.txt")?, "ok-before\n");
assert_eq!(&*rt::sys::fs::read_text("/in.txt")?, "one\ntwo\n");
let mut raw_after: Bytes = Bytes::new();
rt::sys::fs::read_into("/bin.out", &mut raw_after)?;
assert!(&raw_after == &raw_orig);
assert!(!rt::sys::fs::exists("/new.txt")?);
assert!(!rt::sys::fs::exists("/bad.txt")?);
assert!(!rt::sys::fs::exists("/ok_new.txt")?);
assert!(!rt::sys::fs::exists("/env_new.txt")?);
Ok(())
}
});
}

#[test]
fn gnu_commands_still_work_without_posix_and_posix_lowercase_commands_stay_accepted() {
rt::testing::check(|| {
{
let _layer_12 = rt::sys::MemFs::provide();
let _layer_13 = rt::sys::env::Test::provide();

rt::sys::write_text("/r.txt", "r1\nr2\n")?;
rt::sys::write_text("/f.txt", "hi\n")?;
// Default (GNU) mode keeps Q, T, R, W, F, and z working.
let (cw, ow, ew) = pt_exec(&[Str::lit("-n"), Str::lit("N;W /first.txt")], "L1\nL2\n")?;
assert!(cw == 0 && ow == "" && ew == "" && rt::sys::fs::read_text("/first.txt")? == "L1\n");
let (cq, oq, eq) = pt_exec(&[Str::lit("Q 3")], "hi\n")?;
assert!(cq == 3 && oq == "" && eq == "");
let (ct, ot, et) = pt_exec(&[Str::lit("s/x/y/;T end;s/a/A/;:end")], "a\n")?;
assert!(ct == 0 && ot == "a\n" && et == "");
let (cr, or_, er) = pt_exec(&[Str::lit("R /r.txt")], "a\nb\n")?;
assert!(cr == 0 && or_ == "a\nr1\nb\nr2\n" && er == "");
let (cf, of, ef) = pt_exec(&[Str::lit("F"), Str::lit("/f.txt")], "")?;
assert!(cf == 0 && of == "/f.txt\nhi\n" && ef == "");
let (cz, oz, ez) = pt_exec(&[Str::lit("z")], "hi\n")?;
assert!(cz == 0 && oz == "\n" && ez == "");
// `--posix` keeps standard lowercase q, t, r, w, and s working.
let (pq, poq, peq) = pt_exec(&[Str::lit("--posix"), Str::lit("1q")], "a\nb\n")?;
assert!(pq == 0 && poq == "a\n" && peq == "");
let (pt_, pot, pet) = pt_exec(&[Str::lit("--posix"), Str::lit("s/a/b/;t done;s/b/c/;:done")], "a\n")?;
assert!(pt_ == 0 && pot == "b\n" && pet == "");
let (pr, por, per) = pt_exec(&[Str::lit("--posix"), Str::lit("r /r.txt")], "a\n")?;
assert!(pr == 0 && por == "a\nr1\nr2\n" && per == "");
let (pw, pow, pew) = pt_exec(&[Str::lit("--posix"), Str::lit("-n"), Str::lit("w /pw.txt")], "a\nb\n")?;
assert!(pw == 0 && pow == "" && pew == "" && rt::sys::fs::read_text("/pw.txt")? == "a\nb\n");
let (ps, pos, pes) = pt_exec(&[Str::lit("--posix"), Str::lit("s/a/b/")], "a\n")?;
assert!(ps == 0 && pos == "b\n" && pes == "");
Ok(())
}
});
}

#[test]
fn w22bsed_posix_rejects_0_re_and_l_width_and_posixly_correct_stops_option_scan() {
rt::testing::check(|| {
{
let _layer_14 = rt::sys::MemFs::provide();
let _layer_15 = rt::sys::env::Test::provide();

let (c0, _, e0) = pt_exec(&[Str::lit("--posix"), Str::lit("0,/a/d")], "a\n")?;
assert!(c0 == 2 && e0.contains("0"));
let (cl, _, _) = pt_exec(&[Str::lit("--posix"), Str::lit("l 40")], "a\n")?;
assert_eq!(cl, 2);
let (cok, _, _) = pt_exec(&[Str::lit("--posix"), Str::lit("l")], "a\n")?;
assert_eq!(cok, 0);
let (cg, og, _) = pt_exec(&[Str::lit("0,/a/d")], "a\nb\n")?;
assert!(cg == 0 && og == "b\n");
rt::sys::fs::write("-n", &b"hi\n".to_vec())?;
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
let (cp, op, _) = pt_exec(&[Str::lit("p"), Str::lit("-n")], "")?;
assert!(cp == 0 && op == "hi\nhi\n");
let (ch, oh, _) = pt_exec(&[Str::lit("p"), Str::lit("--help")], "")?;
assert!(ch != 0 && !oh.contains("Usage"));
let (ce, oe, _) = pt_exec(&[Str::lit("-e"), Str::lit("p"), Str::lit("-n"), Str::lit("--"), Str::lit("-n")], "")?;
assert!(ce == 0 && oe == "hi\n");
Ok(())
}
});
}

#[test]
fn w27bsed_escaped_delimiter_beats_escape_sequences_in_y_and_s_replacement() {
rt::testing::check(|| {
{
let _layer_16 = rt::sys::MemFs::provide();
let _layer_17 = rt::sys::env::Test::provide();

let (cy, oy, _) = pt_exec(&[Str::lit("yn\\nnxn")], "n\n")?;
assert!(cy == 0 && oy == "x\n");
let (c1, o1, _) = pt_exec(&[Str::lit("s1a1\\11")], "a\n")?;
assert!(c1 == 0 && o1 == "1\n");
let (cn, on, _) = pt_exec(&[Str::lit("snanb\\ncn")], "a\n")?;
assert!(cn == 0 && on == "bnc\n");
let (cx, ox, _) = pt_exec(&[Str::lit("sxax\\x41x")], "a\n")?;
assert!(cx == 0 && ox == "x41\n");
let (cu, ou, _) = pt_exec(&[Str::lit("sUaU\\UbU")], "a\n")?;
assert!(cu == 0 && ou == "Ub\n");
Ok(())
}
});
}

#[test]
fn posix_rejects_ranges_on_a_i_r_and_s_rejects_duplicate_p() {
rt::testing::check(|| {
{
let _layer_22 = rt::sys::MemFs::provide();
let _layer_23 = rt::sys::env::Test::provide();

for &s in ["1,2a\\\nx", "1,2i\\\nx", "1,2r /r.txt", "1,2=", "1,2!="].iter() {
pt_assert_rejected(&[Str::lit("--posix"), rt::owned(&s)], "a\nb\n", "command only uses one address")?;
}
let ok: &[(Str, Str)] = &[(Str::lit("1,2c\\\nx"), Str::lit("x\n")), (Str::lit("1,2l"), Str::lit("a$\nb$\n")), (Str::lit("1="), Str::lit("1\n")), (Str::lit("="), Str::lit("1\n2\n"))];
for (s, want) in ok.iter() {
let (c, o, e) = pt_exec(&[Str::lit("--posix"), Str::lit("-n"), rt::owned(&s)], "a\nb\n")?;
assert!(c == 0 && o == *want && e == "");
}
for &s in ["s/a/b/pp", "s/a/b/pgp"].iter() {
let msg = "multiple `p' options to `s' command";
pt_assert_rejected(&[Str::lit("-n"), rt::owned(&s)], "aa\n", msg)?;
pt_assert_rejected(&[Str::lit("--posix"), Str::lit("-n"), rt::owned(&s)], "aa\n", msg)?;
}
let def: &[(Str, Str, Str)] = &[(Str::lit("1,2="), Str::lit("a\nb\n"), Str::lit("1\na\n2\nb\n")), (Str::lit("s/a/b/p"), Str::lit("aa\n"), Str::lit("ba\nba\n")), (Str::lit("s/a/b/gp"), Str::lit("aa\n"), Str::lit("bb\nbb\n")), (Str::lit("s/a/b/ii"), Str::lit("A\n"), Str::lit("b\n")), (Str::lit("s/a/b/mm"), Str::lit("a\n"), Str::lit("b\n"))];
for (s, inp, want) in def.iter() {
let (c, o, e) = pt_exec(&[rt::owned(&s)], inp)?;
assert!(c == 0 && o == *want && e == "");
}
Ok(())
}
});
}
