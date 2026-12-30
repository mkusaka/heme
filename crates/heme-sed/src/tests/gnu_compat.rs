//! `apps/bsed/gnu_compat_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bracket_class::*;
#[allow(unused_imports)]
use crate::tests_bsed::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_posix::*;
#[allow(unused_imports)]
use crate::tests_raw_filename::*;

#[test]
fn regex_gnu_byte_escapes_normalize_once_before_compilation() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
{
let _layer_3 = rt::sys::MemFs::provide();
let _layer_4 = rt::sys::stdio::Null::provide();

for &s in [r"/\x2E/p", r"/\d046/p", r"/\d302/p", r"/\o056/p", r"/\o56/p", r"/\o456/p"].iter() {
assert_sed(s, "a\n.\n", "a\n.\n", &quiet)?;
}
assert_sed_cases(&[(Str::from(r"/\d46x/p"), Str::lit("ax\n.x\n"), Str::lit("ax\n.x\n")), (Str::from(r"/\x2e/p"), Str::lit("a\n.\n"), Str::lit("a\n.\n")), (Str::from(r"/[\x2e]/p"), Str::lit("a\n.\nx\n"), Str::lit(".\n")), (Str::from(r"/a\x2a/p"), Str::lit("aaa\na*\n"), Str::lit("aaa\na*\n")), (Str::from(r"/a\x2b/p"), Str::lit("aa\na+\n"), Str::lit("a+\n")), (Str::from(r"/\x5ea/p"), Str::lit("a\n^a\n"), Str::lit("a\n")), (Str::from(r"/a\x24/p"), Str::lit("a\na$\n"), Str::lit("a\n")), (Str::from(r"/\x28a\x29/p"), Str::lit("a\n(a)\n"), Str::lit("(a)\n")), (Str::from(r"/\x5ba]/p"), Str::lit("[a]\na\nb\n"), Str::lit("[a]\na\n")), (Str::from(r"/[\x5d]/p"), Str::lit("]\na\n"), Str::lit("]\n")), (Str::from(r"/[a\x5d]/p"), Str::lit("a]\na\n]\n"), Str::lit("a]\n")), (Str::from(r"/[\x5d-a]/p"), Str::lit("_\nz\n"), Str::lit("_\n")), (Str::from(r"/[a\x2dc]/p"), Str::lit("b\n-\n"), Str::lit("b\n")), (Str::from(r"/[\x5ea]/p"), Str::lit("b\n^\na\n"), Str::lit("b\n^\n")), (Str::from(r"/[\x5c]/p"), Str::lit("\\\na\n"), Str::lit("\\\n")), (Str::from(r"/[\x5cn]/p"), Str::lit("\\\nn\na\n"), Str::lit("\\\nn\n")), (Str::from(r"N;/a[\x5cn]b/p"), Str::lit("a\nb\n"), Str::new()), (Str::from(r"/[\\x2e]/p"), Str::lit("\\\nx\n2\ne\n.\n"), Str::lit("\\\nx\n2\ne\n")), (Str::from(r"/[[:\x61lpha:]]/p"), Str::lit("a\n1\n"), Str::lit("a\n")), (Str::from(r"/[\x5b:alpha:]]/p"), Str::lit("a\n1\n"), Str::lit("a\n")), (Str::from(r"/\x5c./p"), Str::lit("\\a\n.\na\n"), Str::lit(".\n")), (Str::from(r"/\x5c\x2e/p"), Str::lit(".\na\n"), Str::lit(".\n")), (Str::from(r"/\x5cx2e/p"), Str::lit("x2e\n.\na\n"), Str::lit("x2e\n")), (Str::from(r"/\x5c\x782e/p"), Str::lit("x2e\n.\na\n"), Str::lit("x2e\n")), (Str::from(r"/\\x2e/p"), Str::lit("\\x2e\n\\.\n.\n"), Str::lit("\\x2e\n")), (Str::from(r"/\x5cn/p"), Str::lit("n\n"), Str::lit("n\n")), (Str::from(r"N;/a\x5cnb/p"), Str::lit("a\nb\n"), Str::new()), (Str::from(r"N;/a\x5c\nb/p"), Str::lit("a\nb\n"), Str::lit("a\nb\n")), (Str::from(r"/\x5cw/p"), Str::lit("a\n!\n"), Str::lit("a\n")), (Str::from(r"/\x5ccA/p"), Str::lit("cA\n\x01\n"), Str::lit("cA\n")), (Str::from(r"/\x5c\cA/p"), Str::lit("\x01\ncA\n"), Str::lit("\x01\n")), (Str::from(r"/\x5c(a\x5c)/p"), Str::lit("a\n(a)\n"), Str::lit("a\n(a)\n")), (Str::from(r"/\(a\)\x5c1/p"), Str::lit("aa\nab\n"), Str::lit("aa\n")), (Str::from(r"/a\x5c{2\x5c}/p"), Str::lit("aa\na\n"), Str::lit("aa\n")), (Str::from(r"/\x2f/p"), Str::lit("a/b\nab\n"), Str::lit("a/b\n")), (Str::from(r"/\x/p"), Str::lit("x\na\n"), Str::lit("x\n")), (Str::from(r"/\xz/p"), Str::lit("xz\na\n"), Str::lit("xz\n")), (Str::from(r"/a\d/p"), Str::lit("ad\na1\n"), Str::lit("ad\n")), (Str::from(r"/a\o8/p"), Str::lit("ao8\na\n"), Str::lit("ao8\n")), (Str::from(r"N;/a\x0ab/p"), Str::lit("a\nb\n"), Str::lit("a\nb\n"))], &quiet)?;
assert_sed_cases(&[(Str::from(r"/\x2e/p"), Str::lit("a\n.\n"), Str::lit("a\n.\n")), (Str::from(r"/[\x2e]/p"), Str::lit("a\n.\nx\n"), Str::lit(".\n")), (Str::from(r"/a\x2b/p"), Str::lit("aa\na+\n"), Str::lit("aa\na+\n")), (Str::from(r"/\x28a\x29/p"), Str::lit("a\n(a)\n"), Str::lit("a\n(a)\n"))], &CliConfig { quiet: true, dialect: RegexDialect::Ere, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
assert_sed_cases(&[(Str::from(r"s/\x5c\./X/"), Str::lit("\\a\n\\.\n.\na\n"), Str::lit("X\nX\n.\na\n")), (Str::from(r"s/\\\x2e/X/"), Str::lit("\\a\n\\.\n.\na\n"), Str::lit("X\nX\n.\na\n")), (Str::from(r"s/\x5c\x5c/X/"), Str::lit("a\\b\n"), Str::lit("aXb\n")), (Str::from(r"s/a\x5c\x7cb/X/"), Str::lit("a\nb\nc\n"), Str::lit("X\nX\nc\n")), (Str::from(r"s/\x5c\x28a\x5c\x29/[\1]/"), Str::lit("a\n"), Str::lit("[a]\n")), (Str::from(r"s/[[.\x5c.]]/X/"), Str::lit("\\\n"), Str::lit("X\n")), (Str::from(r"s/\x5b\x]/X/g"), Str::lit("\\x\n"), Str::lit("\\X\n")), (Str::from(r"s/\x5b\d]/X/g"), Str::lit("\\d\n"), Str::lit("\\X\n")), (Str::from(r"s/\x5b\o8]/X/g"), Str::lit("\\o8\n"), Str::lit("\\XX\n")), (Str::from(r"s/[\x]/X/g"), Str::lit("\\x\n"), Str::lit("\\X\n")), (Str::from(r"s/\x5c\x/X/g"), Str::lit("\\x\n"), Str::lit("\\X\n")), (Str::from(r"s/\x5c\z/X/g"), Str::lit("\\z\n"), Str::lit("X\n")), (Str::from(r"s/[[.\x.]]/X/"), Str::lit("x\n"), Str::lit("X\n")), (Str::from(r"s/\b\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("aX\n*a\n")), (Str::from(r"s/\>\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("aX\n*a\n")), (Str::from(r"s/\B\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("a*\nXa\n")), (Str::from(r"s/\`\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("a*\nXa\n")), (Str::from(r"s/\<\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("a*\n*a\n")), (Str::from(r"s/\'\x2a/X/"), Str::lit("a*\n*a\n"), Str::lit("a*\n*a\n")), (Str::from(r"s/\b\+/X/"), Str::lit("a+\n+a\n"), Str::lit("aX\n+a\n")), (Str::from(r"s/\b\?/X/"), Str::lit("a?\n?a\n"), Str::lit("aX\n?a\n")), (Str::from(r"s/\b\b*/X/"), Str::lit("a*\n"), Str::lit("aX\n")), (Str::from(r"s/\b^/X/"), Str::lit("a^\n^a\n"), Str::lit("aX\n^a\n")), (Str::from(r"s/a\b\x2a/X/"), Str::lit("a*\n"), Str::lit("X\n")), (Str::from(r"s/\x5b\x5d]/X/"), Str::lit("]\na\n"), Str::lit("X\na\n")), (Str::from(r"s/\x5b\x5e\x5d]/X/"), Str::lit("]\na\n"), Str::lit("]\nX\n")), (Str::from(r"sx\x2exXxg"), Str::lit("a.b\nx2e\n"), Str::lit("a.b\nX\n")), (Str::from(r"N;s/a\x2eb/X/m"), Str::lit("a\nb\n"), Str::lit("a\nb\n")), (Str::lit("N;s/a\\x5c\\\nb/X/"), Str::lit("a\nb\n"), Str::lit("X\n")), (Str::lit("N;s/a\\x5c\\\nb/X/"), Str::lit("a\\\nb\n"), Str::lit("a\\\nb\n"))], &bre)?;
assert_sed_cases(&[(Str::from(r"s/a\x7b2\x7d/X/"), Str::lit("aa\na{2}\n"), Str::lit("X\na{2}\n")), (Str::from(r"s/a\x7cb/X/"), Str::lit("a\nb\nc\n"), Str::lit("X\nX\nc\n")), (Str::from(r"s/a\x3f/X/"), Str::lit("b\nab\n"), Str::lit("Xb\nXb\n")), (Str::from(r"s/\b\x5c{/X/"), Str::lit("a{\n{a\n"), Str::lit("aX\n{a\n"))], &ere)?;
assert_sed_cases(&[(Str::from(r"s/\x2e/X/g"), Str::lit("a.b\n"), Str::lit("XXX\n")), (Str::from(r"s/[\x2e]/X/g"), Str::lit("\\x2e.a\n"), Str::lit("XXXX.a\n")), (Str::from(r"s/[a\x2dc]/X/g"), Str::lit("b-\n"), Str::lit("b-\n")), (Str::from(r"s/[[:alpha:]\x2e]/X/g"), Str::lit("a\\.\n"), Str::lit("XX.\n")), (Str::from(r"s/[a]\x2e/X/"), Str::lit("ab\na.\nb.\n"), Str::lit("X\nX\nb.\n")), (Str::from(r"s/\x5b\x61]/X/"), Str::lit("a\nb\n"), Str::lit("X\nb\n")), (Str::from(r"s/\x5c\x/X/g"), Str::lit("\\x\n"), Str::lit("\\X\n")), (Str::from(r"s/a\x5c+b/X/"), Str::lit("aab\na+b\n"), Str::lit("aab\nX\n")), (Str::from(r"s/[\x]/X/g"), Str::lit("\\x\n"), Str::lit("XX\n")), (Str::from(r"s/\x5cb\{1,2\}/X/"), Str::lit("bb\n"), Str::lit("X\n")), (Str::from(r"s/\B\<\>\`\'/X/"), Str::lit("B<>`'\n"), Str::lit("X\n"))], &posix)?;
assert_sed(r"s/\x5cb+/X/", "bb\n", "X\n", &CliConfig { posix: true, dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
assert_sed_bytes(r"s/\x2/X/", b"\x02\nx2\n", b"X\nx2\n", &bre)?;
assert_sed_bytes(r"s/\x2g/X/", b"\x02g\nx2g\n", b"X\nx2g\n", &bre)?;
assert_sed_bytes(r"s/\x00/X/", b"a\x00b\nab\n", b"aXb\nab\n", &bre)?;
for (s, inp, want) in [(Str::from(r"s/\x2e/X/g"), Str::lit("a.b\n"), Str::lit("XXX\n")), (Str::from(r"s/[\x2e]/X/g"), Str::lit("a.b\n"), Str::lit("aXb\n")), (Str::from(r"s/\x5e/X/"), Str::lit("ab\n"), Str::lit("Xab\n")), (Str::from(r"s/\x24/X/"), Str::lit("ab\n"), Str::lit("abX\n")), (Str::from(r"s/\x61/X/g"), Str::lit("aba\n"), Str::lit("XbX\n")), (Str::from(r"s/\x5e[ ]*//"), Str::lit("  hi\n"), Str::lit("hi\n")), (Str::from(r"N;s/\x0a/X/"), Str::lit("a\nb\n"), Str::lit("aXb\n"))].iter() {
assert_fast_eq(s, inp.as_bytes(), want.as_bytes(), &bre)?;
}
assert_fast_eq(r"s/[0-9]\x2b/X/g", b"a12b\n", b"aXb\n", &ere)?;
assert_fast_eq(r"s/([a-z]\x2b)\x3d([0-9]\x2b)/\2:\1/g", b"k=12\n", b"12:k\n", &ere)?;
}
for &b in [r"s/\x5c/X/", r"s/\\\x5c/X/"].iter() {
assert_parse_err_exact(b, &bre, "Trailing backslash");
}
for &bad in [r"s/[[.\\.]]/X/", r"s/[[=\\=]]/X/", r"s/[[.\z.]]/X/"].iter() {
assert_parse_err_exact(bad, &bre, "Invalid collation character");
}
assert_parse_err_exact(r"s/\x5c{/X/", &posix, "Invalid preceding regular expression");
assert_parse_err(r"s/\b\x5c{/X/", &posix);
for &bad in [r"s/\x5c{/X/", r"s/\x5c{2\x5c}/X/", r"s/^\x5c{/X/", r"s/\b\x5c{/X/", r"s/\b\{1,2\}/X/", r"s/\<\x5c{/X/", r"s/\'\x5c{/X/", r"s/\b\{3,1\}/X/", r"s/a\(\b\{3,1\}\)/X/", r"s/a\b\{1,2\}/X/", r"s/a\b\{,\}/X/", r"s/a\b\{32767\}/X/", r"s/a\b\{32768,\}/X/", r"s/\b\{32768\}/X/", r"s/\(a\)\1\b\{1,2\}/X/", r"s/a\|\b\{3,1\}/X/", r"s/^\B\{3,1\}/X/", r"s/a\b\{3,1\}/X/", r"s/a\b\x5c{/X/", r"s/a\b\{\}/X/", r"s/a\b\{a\}/X/", r"s/a\b\b\{3,1\}/X/", r"s/\(\)\b\{3,1\}/X/", r"s/\(a\)\1\b\{3,1\}/X/", r"s/a\>\x5c{/X/", r"s/a\B\{3,1\}/X/", r"s/a\b\{32768,32767\}/X/", r"s/a\b\{32768\}/X/", r"s/a\b\{1,32768\}/X/", r"s/a\b\{0,32768\}/X/", r"s/a\b\{99999999999999999999\}/X/"].iter() {
assert_parse_err_exact(bad, &bre, "Invalid preceding regular expression");
}
for &bad in [r"s/\b\x2a/X/", r"s/\B\x2a/X/", r"s/\<\x2a/X/", r"s/\>\x2a/X/", r"s/\`\x2a/X/", r"s/\'\x2a/X/", r"s/\b+/X/", r"s/\b?/X/", r"s/\b{1,2}/X/"].iter() {
assert_parse_err_exact(bad, &ere, "Invalid preceding regular expression");
}
for &bad in [r"s/\x5b/X/", r"s/\x5b\x5d/X/", r"s/a\x5c{/X/"].iter() {
assert_parse_err(bad, &bre);
}
for &bad in [r"s/[\x3aspace\x3a]/X/", r"s/\x5b:a:]/X/"].iter() {
assert_parse_err_exact(bad, &bre, COLON_CLASS_MESSAGE);
}
Ok(())
});
}

#[test]
fn single_char_case_escapes_carry_across_at_most_one_empty_reference() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
{
let _layer_11 = rt::sys::MemFs::provide();
let _layer_12 = rt::sys::stdio::Null::provide();

assert_sed_cases(&[(Str::from(r"s/\(x*\)\(.\)/\u\1\2/"), Str::lit("abc\n"), Str::lit("Abc\n")), (Str::from(r"s/\(x*\)\(.\)/\l\1\2/"), Str::lit("ABC\n"), Str::lit("aBC\n")), (Str::from(r"s/\(\)ab/\u\1ab/"), Str::lit("ab\n"), Str::lit("Ab\n")), (Str::from(r"s/\(\)\(\)ab/\u\1\2ab/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)\(\)\(\)ab/\u\1\2\3ab/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)\(\)\(a\)b/\u\1\2\3b/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)\(\)ab/\l\1\2AB/"), Str::lit("ab\n"), Str::lit("AB\n")), (Str::from(r"s/\(\)ab/\u\1\1ab/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)/\u&a/"), Str::lit("b\n"), Str::lit("Ab\n")), (Str::from(r"s/\(\)/\u&&a/"), Str::lit("b\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)/\u&\1a/"), Str::lit("b\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)/\u\0a/"), Str::lit("b\n"), Str::lit("Ab\n")), (Str::from(r"s/\(\)/\u\0\0a/"), Str::lit("b\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)a/\u\11a/"), Str::lit("a\n"), Str::lit("1a\n")), (Str::from(r"s/\(a\)\?\(b\)\?c/\u\1\2c/"), Str::lit("c\nbc\nac\n"), Str::lit("c\nBc\nAc\n")), (Str::from(r"s/\(a\)\?\(\)c/\u\1\2c/"), Str::lit("c\n"), Str::lit("c\n")), (Str::from(r"s/\(\)\(b\)\?c/\u\1\2c/"), Str::lit("c\n"), Str::lit("c\n")), (Str::from(r"s/\(\)ab/\L\u\1AB/"), Str::lit("ab\n"), Str::lit("Ab\n")), (Str::from(r"s/\(\)\(\)ab/\L\u\1\2AB/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)ab/\U\l\1ab/"), Str::lit("ab\n"), Str::lit("aB\n")), (Str::from(r"s/\(\)\(\)ab/\U\l\1\2ab/"), Str::lit("ab\n"), Str::lit("AB\n")), (Str::from(r"s/\(\)\(\)a/\u\1\u\2a/"), Str::lit("a\n"), Str::lit("A\n")), (Str::from(r"s/\(\)\(\)c/\u\u\1\2c/"), Str::lit("c\n"), Str::lit("c\n")), (Str::from(r"s/\(\)\(\)ab/\u\1\l\2AB/"), Str::lit("ab\n"), Str::lit("aB\n")), (Str::from(r"s/\(\)ab/\l\1\Uab/"), Str::lit("ab\n"), Str::lit("AB\n")), (Str::from(r"s/\(\)\(\)a/\u\1x\2a/"), Str::lit("a\n"), Str::lit("Xa\n")), (Str::from(r"s/\(\)ab/\u\1\Eab/"), Str::lit("ab\n"), Str::lit("ab\n")), (Str::from(r"s/\(\)ab/\u\1\LAB/"), Str::lit("ab\n"), Str::lit("ab\n"))], &bre)?;
assert_sed_cases(&[(Str::from(r"s/(a)|(b)|(c)/\u\1\2\3/"), Str::lit("a\nb\nc\n"), Str::lit("A\nB\nc\n")), (Str::from(r"s/()()c/\u\1\2c/"), Str::lit("c\n"), Str::lit("c\n"))], &CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
assert_sed(r"s/\(\)a/\u\1a/", "a\n", "ua\n", &CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
assert_sed_bytes(r"s/\(\)\(\)ab/\u\1\x00\2ab/", b"ab\n", b"\x00ab\n", &bre)?;
assert_fast_eq(r"s/\(\)\(\)c/\u\1\2c/g", b"cc\n", b"cc\n", &bre)?;
assert_fast_eq(r"s/\(\)c/\u\1c/g", b"cc\n", b"CC\n", &bre)?;
Ok(())
}
});
}

#[test]
fn trailing_c_in_a_regex_normalizes_to_a_lone_backslash() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::MemFs::provide();
let _layer_16 = rt::sys::stdio::Null::provide();

for cfg in [CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() }, CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() }].iter() {
for &bad in [r"s/\c/X/", r"s/a\c/X/", r"/\c/d"].iter() {
assert_parse_err_exact(bad, cfg, "Trailing backslash");
}
assert_sed(r"s/\x5c\c/X/g", "a\\b\n", "aXb\n", cfg)?;
assert_sed(r"s/\x5c\c/X/g", "\\c\nc\n", "Xc\nc\n", cfg)?;
assert_sed(r"sc\ccXc", "c\n", "X\n", cfg)?;
}
Ok(())
}
});
}
