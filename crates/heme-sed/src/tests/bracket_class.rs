//! `apps/bsed/bracket_class_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bsed::*;
#[allow(unused_imports)]
use crate::tests_gnu_compat::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_posix::*;
#[allow(unused_imports)]
use crate::tests_raw_filename::*;

pub(crate) const COLON_CLASS_MESSAGE: &str = "character class syntax is [[:space:]], not [:space:]";

#[test]
fn un_doubled_class_brackets_fail_before_editing_in_place() {
rt::testing::check(|| {
{
let _layer_2 = rt::sys::MemFs::provide();
let _layer_3 = rt::sys::env::Test::provide();

let sample = "apple pie: 3 cups\n";
for &script in ["s/[:space:]//g", "s/[:digit:]//g", "s/[:foo:]//g", "s/[:a:]//g", "s/[^:space:]//g", "s/[::a:]//g", "s/[:a::]//g", "s/[:a:b:]//g", "s/[:\\x3aa:]//g", "s/[:a\\x3a]//g", "/[:space:]/d", "s/[:space:]\\+//g", "s/^[:space:]*//"].iter() {
pt_assert_rejected(&[rt::owned(&script)], sample, COLON_CLASS_MESSAGE)?;
}
pt_assert_rejected(&[Str::lit("-E"), Str::lit("s/[:space:]//g")], sample, COLON_CLASS_MESSAGE)?;
pt_assert_rejected(&[Str::lit("-E"), Str::lit("s/[:space:]+//g")], sample, COLON_CLASS_MESSAGE)?;
rt::sys::write_text("/in.txt", sample)?;
pt_assert_rejected(&[Str::lit("-i"), Str::lit("s/[:space:]//g"), Str::lit("/in.txt")], "", COLON_CLASS_MESSAGE)?;
assert_eq!(&*rt::sys::fs::read_text("/in.txt")?, AsRef::<str>::as_ref(&sample));
Ok(())
}
});
}

#[test]
fn valid_colon_brackets_stay_accepted_and_posix_mode_permits_space() {
rt::testing::check(|| {
{
let _layer_5 = rt::sys::MemFs::provide();
let _layer_6 = rt::sys::env::Test::provide();

for &script in ["s/[:]//g", "s/[::]//g", "s/[:::]//g", "s/[:a]//g", "s/[a:]//g", "s/[:a-]//g", "s/[:a-z:]//g", "s/[:-:]//g", "s/[:-a:]//g", "s/[:a-a:]//g", "s/[:[:alpha:]:]//g", "s/[[:space:]]//g", "s/[:[=a=]:]//g", "s/[:[.a.]:]//g", "s/[[=:=]a:]//g", "s/[:a[=:=]]//g", "s/[]a:]//g", "s/[:a:b]//g", "s/[\\:a:]//g"].iter() {
let (code, _, err) = pt_exec(&[rt::owned(&script)], "abc:123 \n")?;
assert_eq!(code, 0);
assert_eq!(&*err, "");
}
let (p_code, p_out, p_err) = pt_exec(&[Str::lit("--posix"), Str::lit("s/[:space:]//g")], "apple pie: 3\n")?;
assert_eq!(p_code, 0);
assert_eq!(&*p_out, "l i 3\n");
assert_eq!(&*p_err, "");
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
let (e_code, e_out, e_err) = pt_exec(&[Str::lit("s/[:space:]//g")], "apple pie: 3\n")?;
assert_eq!(e_code, 0);
assert_eq!(&*e_out, "l i 3\n");
assert_eq!(&*e_err, "");
Ok(())
}
});
}

#[test]
fn case_insensitive_bracket_ranges_fold_ascii_endpoints_to_uppercase() {
rt::testing::check(|| {
{
let _layer_10 = rt::sys::MemFs::provide();
let _layer_11 = rt::sys::env::Test::provide();

let sample = "0@aAbBcCdDyYzZ_[`~\n";
// Raw-inverted pairs ([a-C], [a-A], [z-Z], [a-_], [y-[]) follow LC_ALL=C.UTF-8 GNU sed 4.9.
let cases: &[(Str, Str)] = &[(Str::lit("s/[A-c]/X/gi"), Str::lit("0@XXXXXXdDyYzZ_[`~\n")), (Str::lit("s/[a-C]/X/gi"), Str::lit("0@XXXXXXdDyYzZ_[`~\n")), (Str::lit("s/[a-c]/X/gi"), Str::lit("0@XXXXXXdDyYzZ_[`~\n")), (Str::lit("s/[A-C]/X/gi"), Str::lit("0@XXXXXXdDyYzZ_[`~\n")), (Str::lit("s/[A-a]/X/gi"), Str::lit("0@XXbBcCdDyYzZ_[`~\n")), (Str::lit("s/[a-A]/X/gi"), Str::lit("0@XXbBcCdDyYzZ_[`~\n")), (Str::lit("s/[Z-z]/X/gi"), Str::lit("0@aAbBcCdDyYXX_[`~\n")), (Str::lit("s/[z-Z]/X/gi"), Str::lit("0@aAbBcCdDyYXX_[`~\n")), (Str::lit("s/[A-_]/X/gi"), Str::lit("0@XXXXXXXXXXXXXX`~\n")), (Str::lit("s/[a-_]/X/gi"), Str::lit("0@XXXXXXXXXXXXXX`~\n")), (Str::lit("s/[0-a]/X/gi"), Str::lit("XXXXbBcCdDyYzZ_[`~\n")), (Str::lit("s/[@-b]/X/gi"), Str::lit("0XXXXXcCdDyYzZ_[`~\n")), (Str::lit("s/[Y-[]/X/gi"), Str::lit("0@aAbBcCdDXXXX_X`~\n")), (Str::lit("s/[y-[]/X/gi"), Str::lit("0@aAbBcCdDXXXX_X`~\n")), (Str::lit("s/[a-~]/X/gi"), Str::lit("0@XXXXXXXXXXXXXXXX\n")), (Str::lit("s/[^A-c]/X/gi"), Str::lit("XXaAbBcCXXXXXXXXXX\n")), (Str::lit("s/[^a-C]/X/gi"), Str::lit("XXaAbBcCXXXXXXXXXX\n")), (Str::lit("s/[A-c]/X/g"), Str::lit("0@XXXXXXdXyXzXXXX~\n"))];
for (script, want) in cases.iter() {
let (code, out, err) = pt_exec(&[rt::owned(&script)], sample)?;
assert!(code == 0 && err == "", "{}", rt::text(&[&script, &": code=", &code, &" err=", &err]));
assert!(out == *want, "{}", rt::text(&[&script, &": got=", &out, &" want=", &want]));
}
let (ec, eo, ee) = pt_exec(&[Str::lit("-E"), Str::lit("s/[A-c]/X/gi")], sample)?;
assert!(ec == 0 && ee == "", "{}", rt::text(&[&"ere: code=", &ec, &" err=", &ee]));
assert!(eo == "0@XXXXXXdDyYzZ_[`~\n", "{}", rt::text(&[&"ere: got=", &eo]));
let (ac, ao, ae) = pt_exec(&[Str::lit("-n"), Str::lit("/[A-c]/Ip")], "a\nC\nd\nZ\n_\n")?;
assert!(ac == 0 && ae == "", "{}", rt::text(&[&"addr: code=", &ac, &" err=", &ae]));
assert!(ao == "a\nC\n", "{}", rt::text(&[&"addr: got=", &ao]));
let cross = "aAbByYzZ_[`{~\n";
for (script, want) in [(Str::lit("s/[b-~]/X/gi"), Str::lit("aAXXXXXXXXXXX\n")), (Str::lit("s/[z-{]/X/gi"), Str::lit("aAbByYXXXXXX~\n")), (Str::lit("s/[`-{]/X/gi"), Str::lit("aAbByYzZ_[XX~\n")), (Str::lit("s/[^z-~]/X/gi"), Str::lit("XXXXXXzZ_[`{~\n"))].iter() {
let (code, out, err) = pt_exec(&[rt::owned(&script)], cross)?;
assert!(code == 0 && err == "", "{}", rt::text(&[&script, &": code=", &code, &" err=", &err]));
assert!(out == *want, "{}", rt::text(&[&script, &": got=", &out, &" want=", &want]));
}
let no_chunks: [u64; 0] = [];
let hb = exec_bytes_full(&pt_raw_args(&[Str::lit("s/[z-\\x80]/X/gi")]), b"aAzZ_`{\x80\x81\n", &no_chunks);
let hb_code = hb.code;
assert!(hb_code == 0 && hb.err_buf.is_empty(), "{}", rt::text(&[&"high-byte: code=", &hb_code]));
assert!(&hb.out_buf == b"aAXXXXXX\x81\n", "{}", "high-byte: out");
let (bc, bo, be) = pt_exec(&[Str::lit("s/\\([A-c]\\)\\1/X/gi")], "aAdDZz__cC\n")?;
assert!(bc == 0 && be == "", "{}", rt::text(&[&"backref: code=", &bc, &" err=", &be]));
assert!(bo == "XdDZz__X\n", "{}", rt::text(&[&"backref: got=", &bo]));
let (zc, zo, ze) = pt_exec(&[Str::lit("s/\\([z-{]\\)\\1/X/gi")], "aA zZ __ {{\n")?;
assert!(zc == 0 && ze == "", "{}", rt::text(&[&"backref-cross: code=", &zc, &" err=", &ze]));
assert!(zo == "aA X X X\n", "{}", rt::text(&[&"backref-cross: got=", &zo]));
for &bad in ["s/[C-a]/X/gi", "s/[c-A]/X/gi", "s/[_-c]/X/gi", "s/[_-C]/X/gi", "s/[_-z]/X/gi", "s/[Z-a]/X/gi", "s/[z-A]/X/gi", "s/[[-b]/X/gi", "s/[`-b]/X/gi", "s/[a-C]/X/g"].iter() {
pt_assert_rejected(&[rt::owned(&bad)], sample, "Invalid range end")?;
}
Ok(())
}
});
}
