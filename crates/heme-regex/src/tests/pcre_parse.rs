//! `pkg/regex/pcre_parse_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_bitstate::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pcre_prefilter::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_re2_vectors::*;
#[allow(unused_imports)]
use crate::tests_regex_literal::*;
#[allow(unused_imports)]
use crate::tests_regex_offset_sink::*;
#[allow(unused_imports)]
use crate::tests_regex_pcre::*;
#[allow(unused_imports)]
use crate::tests_regex_pike::*;
#[allow(unused_imports)]
use crate::tests_regex_prefilter::*;
#[allow(unused_imports)]
use crate::tests_regex_run::*;
#[allow(unused_imports)]
use crate::tests_regex_teddy::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_ucd_scripts::*;
#[allow(unused_imports)]
use crate::tests_unicode16_props::*;
#[allow(unused_imports)]
use crate::tests_v014_parity::*;
#[allow(unused_imports)]
use crate::tests_v015_regex_parity::*;
#[allow(unused_imports)]
use crate::tests_v016_bytes::*;
#[allow(unused_imports)]
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

#[test]
fn pcre_n_matches_any_non_newline_across_dotall_crlf_unicode_and_byte_modes() {
rt::testing::check(|| {
assert!(needs_pcre(r"\N"));
assert!(pcre_only_semantics(r"\N"));
assert!(!needs_pcre(r"\\N"));
assert!(!needs_pcre(r"[\N]"));
assert!(!needs_pcre(r"(?#\N)a"));
assert!(!needs_pcre("(?x)a # \\N\nb"));
assert!(matches!(pcre_literal_nl_at(r"\N"), None));
assert!(matches!(pcre_literal_cr_at(r"\N"), None));
let basic = compile_pcre(r"\N")?;
assert!(!basic.is_match(b""));
assert!(!basic.is_match(b"\n"));
assert!(pcre_span_eq(basic.find(b"\na\r\nb"), 1, 2));
assert!(pcre_span_eq(basic.find_at(b"\na\r\nb", 2), 2, 3));
assert!(pcre_span_eq(basic.find_at(b"\na\r\nb", 3), 4, 5));
// `(?s)` and `dot_all` never make `\N` match a newline.
let inline_s = compile_pcre(r"(?s)\N+")?;
assert!(!inline_s.is_match(b"\n\n"));
assert!(pcre_span_eq(inline_s.find(b"\nab\r\ncd"), 1, 4));
assert!(inline_s.allows_line_mode(false));
let opt_s = compile_pcre_with(r"\N", PcreOptions { dot_all: true, case_insensitive: false, multi_line: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(!opt_s.is_match(b"\n"));
assert!(pcre_span_eq(opt_s.find(b"\n\r"), 1, 2));
// CRLF mode excludes both CR and LF even when `dot_all` is set.
let crlf = compile_pcre_with(r"\N+", PcreOptions { dot_all: true, crlf: true, case_insensitive: false, multi_line: false, need_captures: true, script_extensions: true })?;
assert!(!crlf.is_match(b"\r\n\r\n"));
assert!(pcre_span_eq(crlf.find(b"\r\na\rb\nc"), 2, 3));
assert!(pcre_span_eq(crlf.find_at(b"\r\na\rb\nc", 3), 4, 5));
assert!(pcre_span_eq(crlf.find_at(b"\r\na\rb\nc", 5), 6, 7));
assert!(crlf.allows_line_mode(true));
// Unicode mode matches one full UTF-8 scalar and skips ill-formed bytes.
let utf8 = "\u{00E9}\u{4E2D}\u{1F600}";
assert!(pcre_span_eq(basic.find_at(utf8.as_bytes(), 0), 0, 2));
assert!(pcre_span_eq(basic.find_at(utf8.as_bytes(), 2), 2, 5));
assert!(pcre_span_eq(basic.find_at(utf8.as_bytes(), 5), 5, 9));
assert!(pcre_span_eq(basic.find(b"\xff\na"), 2, 3));
assert!(!basic.is_match(b"\xff"));
// Byte mode `(?-u)` matches any single non-newline byte, including invalid UTF-8.
let raw = compile_pcre(r"(?s-u)\N")?;
assert!(!raw.is_match(b"\n"));
assert!(pcre_span_eq(raw.find(b"\n\xffa"), 1, 2));
assert!(pcre_span_eq(raw.find("\u{00E9}".as_bytes()), 0, 1));
let raw_crlf = compile_pcre_with(r"(?-u)\N", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(raw_crlf.find(b"\r\n\xff"), 2, 3));
let scoped = compile_pcre(r"(?-u:\N)\N")?;
assert!(pcre_span_eq(scoped.find(b"\xff\xc3\xa9"), 0, 3));
assert!(!scoped.is_match(b"\xff\xff"));
Ok(())
});
}

#[test]
fn pcre_n_handles_quantifiers_extended_mode_lookbehind_prefilter_and_rejections() {
rt::testing::check(|| {
assert!(pcre_span_eq(compile_pcre(r"\N*")?.find(b"\nab"), 0, 0));
assert!(pcre_span_eq(compile_pcre(r"\N{2}")?.find(b"a\nbc\n"), 2, 4));
assert!(pcre_span_eq(compile_pcre(r"\N{2,3}")?.find(b"abcd"), 0, 3));
assert!(pcre_span_eq(compile_pcre(r"\N{,2}")?.find(b"abc"), 0, 2));
assert!(pcre_span_eq(compile_pcre(r"\N{2,}")?.find(b"a\nbcd\ne"), 2, 5));
assert!(pcre_span_eq(compile_pcre(r"\N{0}")?.find(b"\n"), 0, 0));
assert!(pcre_span_eq(compile_pcre(r"(?x)\N {2}")?.find(b"a\nbc"), 2, 4));
assert!(pcre_span_eq(compile_pcre(r"(?x)\N {foo}")?.find(b"x{foo}"), 0, 6));
assert!(pcre_span_eq(compile_pcre(r"\N\Q\E{foo}")?.find(b"x{foo}"), 0, 6));
let lb = compile_pcre(r"(?s)(?<=\N)b")?;
assert!(pcre_span_eq(lb.find(b"ab"), 1, 2));
assert!(pcre_span_eq(lb.find("\u{00E9}b".as_bytes()), 2, 3));
assert!(!lb.is_match(b"\nb"));
assert!(!lb.is_match(b"b"));
let nlb = compile_pcre(r"(?<!\N)b")?;
assert!(pcre_span_eq(nlb.find(b"\nb"), 1, 2));
assert!(pcre_span_eq(nlb.find(b"b"), 0, 1));
assert!(!nlb.is_match(b"ab"));
assert!(pcre_span_eq(compile_pcre(r"(?-u)(?<=\N)b")?.find(b"\xffb"), 1, 2));
let framed = compile_pcre(r"(?s)foo\N+bar")?;
assert!(pcre_span_eq(framed.find(b"xx foo12bar yy"), 3, 11));
assert!(!framed.is_match(b"foo1\n2bar"));
let refused: [Str; 12] = [Str::from(r"[\N]"), Str::from(r"[\N{U+0041}]"), Str::from(r"\N{U+0041}"), Str::from(r"\N{U+}"), Str::from(r"\N{foo}"), Str::from(r"\N{}"), Str::from(r"\N{"), Str::from(r"\N{,}"), Str::from(r"\N{1a}"), Str::from(r"\N{3,2}"), Str::from(r"\N{99999}"), Str::from(r"(?x)\N{foo}")];
for pat in refused.iter() {
assert!(matches!(compile_pcre(pat), Err(_)));
}
assert!(v016p_pcre_err(r"\N{U+0041}").contains(r"\N{...}"));
assert!(!v016p_pcre_err(r"\N{3,2}").contains(r"\N{...}"));
assert!(matches!(parse_runtime(r"\N"), Err(_)));
Ok(())
});
}

#[test]
fn pcre_script_extensions_toggles_bare_script_properties_without_widening_age() {
rt::testing::check(|| {
let sc_only = PcreOptions { script_extensions: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true };
let def_greek = compile_pcre_with(r"^\p{Greek}$", PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(def_greek.is_match("α".as_bytes()));
assert!(def_greek.is_match("\u{0301}".as_bytes()));
let bare_greek = compile_pcre_with(r"^\p{Greek}$", sc_only)?;
assert!(bare_greek.is_match("α".as_bytes()));
assert!(!bare_greek.is_match("\u{0301}".as_bytes()));
assert!(compile_pcre_with(r"^\P{Greek}$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(!compile_pcre_with(r"^[\p{Greek}]$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(compile_pcre_with(r"^\p{scx=Greek}$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(compile_pcre_with(r"^\p{Script_Extensions=Greek}$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(!compile_pcre_with(r"^\p{sc=Greek}$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(!compile_pcre_with(r"^\p{Script=Greek}$", sc_only)?.is_match("\u{0301}".as_bytes()));
assert!(compile_pcre_with(r"^\p{sc=Greek}$", sc_only)?.is_match("α".as_bytes()));
assert!(matches!(compile_pcre_with(r"\p{Age=3.0}", PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true }), Err(_)));
assert!(matches!(compile_pcre_with(r"\p{Age=3.0}", sc_only), Err(_)));
Ok(())
});
}
