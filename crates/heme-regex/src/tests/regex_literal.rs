//! `pkg/regex/regex_literal_tests.blood`.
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
use crate::tests_pcre_parse::*;
#[allow(unused_imports)]
use crate::tests_pcre_prefilter::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_re2_vectors::*;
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
fn exact_regex_literals_preserve_scalar_boundaries_and_byte_widths() {
rt::testing::check(|| {
let mut bytes: Vec<u8> = Vec::new();
let mut mask: u64 = 0;
let scalars: [u64; 9] = [0x7F, 0x80, 0x7FF, 0x800, 0xD7FF, 0xE000, 0xFFFF, 0x10000, 0x10FFFF];
for &c in scalars.iter() {
let fs = fixed_scalar(&pat_one(c));
let before = bytes.len() as u64;
literal_push(&mut bytes, &mut mask, fs);
assert_eq!(bytes.len() as u64, before + fs.width);
}
assert_eq!(mask, 0);
assert!(&bytes == b"\x7F\xC2\x80\xDF\xBF\xE0\xA0\x80\xED\x9F\xBF\xEE\x80\x80\xEF\xBF\xBF\xF0\x90\x80\x80\xF4\x8F\xBF\xBF");
Ok(())
});
}

#[test]
fn surrogates_and_virtual_or_oversized_code_points_never_supply_regex_literal_bytes() {
rt::testing::check(|| {
let mut bytes: Vec<u8> = vec![65];
let invalid: [u64; 5] = [0xD800, 0xDFFF, 0x110000, 0xFFFF_FFFF, 0x1_0000_0041];
for &c in invalid.iter() {
assert_eq!(fixed_scalar(&pat_one(c)).width, 0);
literal_push_scalar(c, &mut bytes);
assert!(&bytes == b"A");
}
Ok(())
});
}
