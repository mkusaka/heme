//! `pkg/regex/ucd_scripts_tests.blood`.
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

#[derive(Clone, Debug)]
pub(crate) struct ScriptCountOracle {
pub(crate) name: &'static str,
pub(crate) ranges: u64,
pub(crate) scalars: u64,
}

pub(crate) const SCRIPT_ORACLES: [ScriptCountOracle; 237] = [ScriptCountOracle { name: "Latin", ranges: 39, scalars: 1487 }, ScriptCountOracle { name: "Greek", ranges: 36, scalars: 518 }, ScriptCountOracle { name: "Cyrillic", ranges: 10, scalars: 508 }, ScriptCountOracle { name: "Han", ranges: 22, scalars: 99030 }, ScriptCountOracle { name: "Hiragana", ranges: 6, scalars: 381 }, ScriptCountOracle { name: "Katakana", ranges: 14, scalars: 321 }, ScriptCountOracle { name: "Hangul", ranges: 14, scalars: 11739 }, ScriptCountOracle { name: "Arabic", ranges: 59, scalars: 1373 }, ScriptCountOracle { name: "Hebrew", ranges: 9, scalars: 134 }, ScriptCountOracle { name: "Devanagari", ranges: 5, scalars: 164 }, ScriptCountOracle { name: "Thai", ranges: 2, scalars: 86 }, ScriptCountOracle { name: "Armenian", ranges: 4, scalars: 96 }, ScriptCountOracle { name: "Georgian", ranges: 10, scalars: 173 }, ScriptCountOracle { name: "Bengali", ranges: 14, scalars: 96 }, ScriptCountOracle { name: "Tamil", ranges: 18, scalars: 123 }, ScriptCountOracle { name: "Common", ranges: 174, scalars: 9053 }, ScriptCountOracle { name: "Inherited", ranges: 29, scalars: 657 }, ScriptCountOracle { name: "Adlam", ranges: 3, scalars: 88 }, ScriptCountOracle { name: "Ahom", ranges: 3, scalars: 65 }, ScriptCountOracle { name: "Anatolian_Hieroglyphs", ranges: 1, scalars: 583 }, ScriptCountOracle { name: "Avestan", ranges: 2, scalars: 61 }, ScriptCountOracle { name: "Balinese", ranges: 2, scalars: 127 }, ScriptCountOracle { name: "Bamum", ranges: 2, scalars: 657 }, ScriptCountOracle { name: "Bassa_Vah", ranges: 2, scalars: 36 }, ScriptCountOracle { name: "Batak", ranges: 2, scalars: 56 }, ScriptCountOracle { name: "Bhaiksuki", ranges: 4, scalars: 97 }, ScriptCountOracle { name: "Bopomofo", ranges: 3, scalars: 77 }, ScriptCountOracle { name: "Brahmi", ranges: 3, scalars: 115 }, ScriptCountOracle { name: "Braille", ranges: 1, scalars: 256 }, ScriptCountOracle { name: "Buginese", ranges: 2, scalars: 30 }, ScriptCountOracle { name: "Buhid", ranges: 1, scalars: 20 }, ScriptCountOracle { name: "Canadian_Aboriginal", ranges: 3, scalars: 726 }, ScriptCountOracle { name: "Carian", ranges: 1, scalars: 49 }, ScriptCountOracle { name: "Caucasian_Albanian", ranges: 2, scalars: 53 }, ScriptCountOracle { name: "Chakma", ranges: 2, scalars: 71 }, ScriptCountOracle { name: "Cham", ranges: 4, scalars: 83 }, ScriptCountOracle { name: "Cherokee", ranges: 3, scalars: 172 }, ScriptCountOracle { name: "Chorasmian", ranges: 1, scalars: 28 }, ScriptCountOracle { name: "Coptic", ranges: 3, scalars: 137 }, ScriptCountOracle { name: "Cuneiform", ranges: 4, scalars: 1234 }, ScriptCountOracle { name: "Cypriot", ranges: 6, scalars: 55 }, ScriptCountOracle { name: "Cypro_Minoan", ranges: 1, scalars: 99 }, ScriptCountOracle { name: "Deseret", ranges: 1, scalars: 80 }, ScriptCountOracle { name: "Dives_Akuru", ranges: 8, scalars: 72 }, ScriptCountOracle { name: "Dogra", ranges: 1, scalars: 60 }, ScriptCountOracle { name: "Duployan", ranges: 5, scalars: 143 }, ScriptCountOracle { name: "Egyptian_Hieroglyphs", ranges: 2, scalars: 5105 }, ScriptCountOracle { name: "Elbasan", ranges: 1, scalars: 40 }, ScriptCountOracle { name: "Elymaic", ranges: 1, scalars: 23 }, ScriptCountOracle { name: "Ethiopic", ranges: 36, scalars: 523 }, ScriptCountOracle { name: "Garay", ranges: 3, scalars: 69 }, ScriptCountOracle { name: "Glagolitic", ranges: 6, scalars: 134 }, ScriptCountOracle { name: "Gothic", ranges: 1, scalars: 27 }, ScriptCountOracle { name: "Grantha", ranges: 15, scalars: 85 }, ScriptCountOracle { name: "Gujarati", ranges: 14, scalars: 91 }, ScriptCountOracle { name: "Gunjala_Gondi", ranges: 6, scalars: 63 }, ScriptCountOracle { name: "Gurmukhi", ranges: 16, scalars: 80 }, ScriptCountOracle { name: "Gurung_Khema", ranges: 1, scalars: 58 }, ScriptCountOracle { name: "Hanifi_Rohingya", ranges: 2, scalars: 50 }, ScriptCountOracle { name: "Hanunoo", ranges: 1, scalars: 21 }, ScriptCountOracle { name: "Hatran", ranges: 3, scalars: 26 }, ScriptCountOracle { name: "Imperial_Aramaic", ranges: 2, scalars: 31 }, ScriptCountOracle { name: "Inscriptional_Pahlavi", ranges: 2, scalars: 27 }, ScriptCountOracle { name: "Inscriptional_Parthian", ranges: 2, scalars: 30 }, ScriptCountOracle { name: "Javanese", ranges: 3, scalars: 90 }, ScriptCountOracle { name: "Kaithi", ranges: 2, scalars: 68 }, ScriptCountOracle { name: "Kannada", ranges: 13, scalars: 91 }, ScriptCountOracle { name: "Kawi", ranges: 3, scalars: 87 }, ScriptCountOracle { name: "Kayah_Li", ranges: 2, scalars: 47 }, ScriptCountOracle { name: "Kharoshthi", ranges: 8, scalars: 68 }, ScriptCountOracle { name: "Khitan_Small_Script", ranges: 3, scalars: 472 }, ScriptCountOracle { name: "Khmer", ranges: 4, scalars: 146 }, ScriptCountOracle { name: "Khojki", ranges: 2, scalars: 65 }, ScriptCountOracle { name: "Khudawadi", ranges: 2, scalars: 69 }, ScriptCountOracle { name: "Kirat_Rai", ranges: 1, scalars: 58 }, ScriptCountOracle { name: "Lao", ranges: 11, scalars: 83 }, ScriptCountOracle { name: "Lepcha", ranges: 3, scalars: 74 }, ScriptCountOracle { name: "Limbu", ranges: 5, scalars: 68 }, ScriptCountOracle { name: "Linear_A", ranges: 3, scalars: 341 }, ScriptCountOracle { name: "Linear_B", ranges: 7, scalars: 211 }, ScriptCountOracle { name: "Lisu", ranges: 2, scalars: 49 }, ScriptCountOracle { name: "Lycian", ranges: 1, scalars: 29 }, ScriptCountOracle { name: "Lydian", ranges: 2, scalars: 27 }, ScriptCountOracle { name: "Mahajani", ranges: 1, scalars: 39 }, ScriptCountOracle { name: "Makasar", ranges: 1, scalars: 25 }, ScriptCountOracle { name: "Malayalam", ranges: 7, scalars: 118 }, ScriptCountOracle { name: "Mandaic", ranges: 2, scalars: 29 }, ScriptCountOracle { name: "Manichaean", ranges: 2, scalars: 51 }, ScriptCountOracle { name: "Marchen", ranges: 3, scalars: 68 }, ScriptCountOracle { name: "Masaram_Gondi", ranges: 7, scalars: 75 }, ScriptCountOracle { name: "Medefaidrin", ranges: 1, scalars: 91 }, ScriptCountOracle { name: "Meetei_Mayek", ranges: 3, scalars: 79 }, ScriptCountOracle { name: "Mende_Kikakui", ranges: 2, scalars: 213 }, ScriptCountOracle { name: "Meroitic_Cursive", ranges: 3, scalars: 90 }, ScriptCountOracle { name: "Meroitic_Hieroglyphs", ranges: 1, scalars: 32 }, ScriptCountOracle { name: "Miao", ranges: 3, scalars: 149 }, ScriptCountOracle { name: "Modi", ranges: 2, scalars: 79 }, ScriptCountOracle { name: "Mongolian", ranges: 6, scalars: 168 }, ScriptCountOracle { name: "Mro", ranges: 3, scalars: 43 }, ScriptCountOracle { name: "Multani", ranges: 5, scalars: 38 }, ScriptCountOracle { name: "Myanmar", ranges: 4, scalars: 243 }, ScriptCountOracle { name: "Nabataean", ranges: 2, scalars: 40 }, ScriptCountOracle { name: "Nag_Mundari", ranges: 1, scalars: 42 }, ScriptCountOracle { name: "Nandinagari", ranges: 3, scalars: 65 }, ScriptCountOracle { name: "New_Tai_Lue", ranges: 4, scalars: 83 }, ScriptCountOracle { name: "Newa", ranges: 2, scalars: 97 }, ScriptCountOracle { name: "Nko", ranges: 2, scalars: 62 }, ScriptCountOracle { name: "Nushu", ranges: 2, scalars: 397 }, ScriptCountOracle { name: "Nyiakeng_Puachue_Hmong", ranges: 4, scalars: 71 }, ScriptCountOracle { name: "Ogham", ranges: 1, scalars: 29 }, ScriptCountOracle { name: "Ol_Chiki", ranges: 1, scalars: 48 }, ScriptCountOracle { name: "Ol_Onal", ranges: 2, scalars: 44 }, ScriptCountOracle { name: "Old_Hungarian", ranges: 3, scalars: 108 }, ScriptCountOracle { name: "Old_Italic", ranges: 2, scalars: 39 }, ScriptCountOracle { name: "Old_North_Arabian", ranges: 1, scalars: 32 }, ScriptCountOracle { name: "Old_Permic", ranges: 1, scalars: 43 }, ScriptCountOracle { name: "Old_Persian", ranges: 2, scalars: 50 }, ScriptCountOracle { name: "Old_Sogdian", ranges: 1, scalars: 40 }, ScriptCountOracle { name: "Old_South_Arabian", ranges: 1, scalars: 32 }, ScriptCountOracle { name: "Old_Turkic", ranges: 1, scalars: 73 }, ScriptCountOracle { name: "Old_Uyghur", ranges: 1, scalars: 26 }, ScriptCountOracle { name: "Oriya", ranges: 14, scalars: 91 }, ScriptCountOracle { name: "Osage", ranges: 2, scalars: 72 }, ScriptCountOracle { name: "Osmanya", ranges: 2, scalars: 40 }, ScriptCountOracle { name: "Pahawh_Hmong", ranges: 5, scalars: 127 }, ScriptCountOracle { name: "Palmyrene", ranges: 1, scalars: 32 }, ScriptCountOracle { name: "Pau_Cin_Hau", ranges: 1, scalars: 57 }, ScriptCountOracle { name: "Phags_Pa", ranges: 1, scalars: 56 }, ScriptCountOracle { name: "Phoenician", ranges: 2, scalars: 29 }, ScriptCountOracle { name: "Psalter_Pahlavi", ranges: 3, scalars: 29 }, ScriptCountOracle { name: "Rejang", ranges: 2, scalars: 37 }, ScriptCountOracle { name: "Runic", ranges: 2, scalars: 86 }, ScriptCountOracle { name: "Samaritan", ranges: 2, scalars: 61 }, ScriptCountOracle { name: "Saurashtra", ranges: 2, scalars: 82 }, ScriptCountOracle { name: "Sharada", ranges: 1, scalars: 96 }, ScriptCountOracle { name: "Shavian", ranges: 1, scalars: 48 }, ScriptCountOracle { name: "Siddham", ranges: 2, scalars: 92 }, ScriptCountOracle { name: "SignWriting", ranges: 3, scalars: 672 }, ScriptCountOracle { name: "Sinhala", ranges: 13, scalars: 111 }, ScriptCountOracle { name: "Sogdian", ranges: 1, scalars: 42 }, ScriptCountOracle { name: "Sora_Sompeng", ranges: 2, scalars: 35 }, ScriptCountOracle { name: "Soyombo", ranges: 1, scalars: 83 }, ScriptCountOracle { name: "Sundanese", ranges: 2, scalars: 72 }, ScriptCountOracle { name: "Sunuwar", ranges: 2, scalars: 44 }, ScriptCountOracle { name: "Syloti_Nagri", ranges: 1, scalars: 45 }, ScriptCountOracle { name: "Syriac", ranges: 4, scalars: 88 }, ScriptCountOracle { name: "Tagalog", ranges: 2, scalars: 23 }, ScriptCountOracle { name: "Tagbanwa", ranges: 3, scalars: 18 }, ScriptCountOracle { name: "Tai_Le", ranges: 2, scalars: 35 }, ScriptCountOracle { name: "Tai_Tham", ranges: 5, scalars: 127 }, ScriptCountOracle { name: "Tai_Viet", ranges: 2, scalars: 72 }, ScriptCountOracle { name: "Takri", ranges: 2, scalars: 68 }, ScriptCountOracle { name: "Tangsa", ranges: 2, scalars: 89 }, ScriptCountOracle { name: "Tangut", ranges: 4, scalars: 6914 }, ScriptCountOracle { name: "Telugu", ranges: 13, scalars: 100 }, ScriptCountOracle { name: "Thaana", ranges: 1, scalars: 50 }, ScriptCountOracle { name: "Tibetan", ranges: 7, scalars: 207 }, ScriptCountOracle { name: "Tifinagh", ranges: 3, scalars: 59 }, ScriptCountOracle { name: "Tirhuta", ranges: 2, scalars: 82 }, ScriptCountOracle { name: "Todhri", ranges: 1, scalars: 52 }, ScriptCountOracle { name: "Toto", ranges: 1, scalars: 31 }, ScriptCountOracle { name: "Tulu_Tigalari", ranges: 11, scalars: 80 }, ScriptCountOracle { name: "Ugaritic", ranges: 2, scalars: 31 }, ScriptCountOracle { name: "Vai", ranges: 1, scalars: 300 }, ScriptCountOracle { name: "Vithkuqi", ranges: 8, scalars: 70 }, ScriptCountOracle { name: "Wancho", ranges: 2, scalars: 59 }, ScriptCountOracle { name: "Warang_Citi", ranges: 2, scalars: 84 }, ScriptCountOracle { name: "Yezidi", ranges: 3, scalars: 47 }, ScriptCountOracle { name: "Yi", ranges: 2, scalars: 1220 }, ScriptCountOracle { name: "Zanabazar_Square", ranges: 1, scalars: 72 }, ScriptCountOracle { name: "ASCII", ranges: 1, scalars: 128 }, ScriptCountOracle { name: "ASCII_Hex_Digit", ranges: 3, scalars: 22 }, ScriptCountOracle { name: "Hex_Digit", ranges: 6, scalars: 44 }, ScriptCountOracle { name: "White_Space", ranges: 10, scalars: 25 }, ScriptCountOracle { name: "Alphabetic", ranges: 757, scalars: 142759 }, ScriptCountOracle { name: "Lowercase", ranges: 675, scalars: 2569 }, ScriptCountOracle { name: "Uppercase", ranges: 656, scalars: 1978 }, ScriptCountOracle { name: "Any", ranges: 2, scalars: 1112064 }, ScriptCountOracle { name: "Assigned", ranges: 731, scalars: 292531 }, ScriptCountOracle { name: "Emoji", ranges: 150, scalars: 1431 }, ScriptCountOracle { name: "Emoji_Presentation", ranges: 80, scalars: 1212 }, ScriptCountOracle { name: "Emoji_Modifier", ranges: 1, scalars: 5 }, ScriptCountOracle { name: "Emoji_Modifier_Base", ranges: 40, scalars: 134 }, ScriptCountOracle { name: "Emoji_Component", ranges: 10, scalars: 146 }, ScriptCountOracle { name: "Extended_Pictographic", ranges: 78, scalars: 3537 }, ScriptCountOracle { name: "Bidi_Control", ranges: 4, scalars: 12 }, ScriptCountOracle { name: "Bidi_Mirrored", ranges: 114, scalars: 554 }, ScriptCountOracle { name: "Case_Ignorable", ranges: 452, scalars: 2749 }, ScriptCountOracle { name: "Cased", ranges: 159, scalars: 4578 }, ScriptCountOracle { name: "Changes_When_Casefolded", ranges: 626, scalars: 1533 }, ScriptCountOracle { name: "Changes_When_Casemapped", ranges: 131, scalars: 2981 }, ScriptCountOracle { name: "Changes_When_Lowercased", ranges: 614, scalars: 1460 }, ScriptCountOracle { name: "Changes_When_Titlecased", ranges: 629, scalars: 1479 }, ScriptCountOracle { name: "Changes_When_Uppercased", ranges: 630, scalars: 1552 }, ScriptCountOracle { name: "Dash", ranges: 24, scalars: 31 }, ScriptCountOracle { name: "Default_Ignorable_Code_Point", ranges: 17, scalars: 4174 }, ScriptCountOracle { name: "Deprecated", ranges: 8, scalars: 15 }, ScriptCountOracle { name: "Diacritic", ranges: 214, scalars: 1178 }, ScriptCountOracle { name: "Extender", ranges: 41, scalars: 59 }, ScriptCountOracle { name: "Grapheme_Base", ranges: 894, scalars: 152730 }, ScriptCountOracle { name: "Grapheme_Extend", ranges: 375, scalars: 2193 }, ScriptCountOracle { name: "Grapheme_Link", ranges: 58, scalars: 69 }, ScriptCountOracle { name: "Hyphen", ranges: 10, scalars: 11 }, ScriptCountOracle { name: "IDS_Binary_Operator", ranges: 3, scalars: 13 }, ScriptCountOracle { name: "IDS_Trinary_Operator", ranges: 1, scalars: 2 }, ScriptCountOracle { name: "IDS_Unary_Operator", ranges: 1, scalars: 2 }, ScriptCountOracle { name: "ID_Compat_Math_Continue", ranges: 18, scalars: 43 }, ScriptCountOracle { name: "ID_Compat_Math_Start", ranges: 13, scalars: 13 }, ScriptCountOracle { name: "ID_Continue", ranges: 793, scalars: 144541 }, ScriptCountOracle { name: "ID_Start", ranges: 677, scalars: 141269 }, ScriptCountOracle { name: "Ideographic", ranges: 21, scalars: 106477 }, ScriptCountOracle { name: "Join_Control", ranges: 1, scalars: 2 }, ScriptCountOracle { name: "Logical_Order_Exception", ranges: 7, scalars: 19 }, ScriptCountOracle { name: "Math", ranges: 139, scalars: 2312 }, ScriptCountOracle { name: "Modifier_Combining_Mark", ranges: 9, scalars: 14 }, ScriptCountOracle { name: "Noncharacter_Code_Point", ranges: 18, scalars: 66 }, ScriptCountOracle { name: "Other_Alphabetic", ranges: 250, scalars: 1495 }, ScriptCountOracle { name: "Other_Default_Ignorable_Code_Point", ranges: 11, scalars: 3776 }, ScriptCountOracle { name: "Other_Grapheme_Extend", ranges: 49, scalars: 160 }, ScriptCountOracle { name: "Other_ID_Continue", ranges: 7, scalars: 16 }, ScriptCountOracle { name: "Other_ID_Start", ranges: 4, scalars: 6 }, ScriptCountOracle { name: "Other_Lowercase", ranges: 28, scalars: 311 }, ScriptCountOracle { name: "Other_Math", ranges: 134, scalars: 1362 }, ScriptCountOracle { name: "Other_Uppercase", ranges: 5, scalars: 120 }, ScriptCountOracle { name: "Pattern_Syntax", ranges: 28, scalars: 2760 }, ScriptCountOracle { name: "Pattern_White_Space", ranges: 5, scalars: 11 }, ScriptCountOracle { name: "Prepended_Concatenation_Mark", ranges: 7, scalars: 13 }, ScriptCountOracle { name: "Quotation_Mark", ranges: 13, scalars: 30 }, ScriptCountOracle { name: "Radical", ranges: 3, scalars: 329 }, ScriptCountOracle { name: "Regional_Indicator", ranges: 1, scalars: 26 }, ScriptCountOracle { name: "Sentence_Terminal", ranges: 88, scalars: 170 }, ScriptCountOracle { name: "Soft_Dotted", ranges: 34, scalars: 50 }, ScriptCountOracle { name: "Terminal_Punctuation", ranges: 116, scalars: 291 }, ScriptCountOracle { name: "Unified_Ideograph", ranges: 17, scalars: 97680 }, ScriptCountOracle { name: "Variation_Selector", ranges: 4, scalars: 260 }, ScriptCountOracle { name: "XID_Continue", ranges: 800, scalars: 144522 }, ScriptCountOracle { name: "XID_Start", ranges: 684, scalars: 141246 }];

/// Binary search membership in flat inclusive `[lo0, hi0, lo1, hi1, ...]` `buf<u32>`.
pub(crate) fn ranges_contain(rs: &Vec<u32>, c: u32) -> bool {
let n: u64 = rs.len() as u64 / 2;
let mut lo: u64 = 0;
let mut hi: u64 = n;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
let a: u32 = rs[(mid * 2) as usize];
let b: u32 = rs[(mid * 2 + 1) as usize];
if c < a {
hi = mid;
} else if c > b {
lo = mid + 1;
} else {
return true;
}
}
false
}

/// Whether sorted half-open `sub` is a subset of sorted half-open `sup`.
pub(crate) fn chars_is_subset(sub: &Vec<Chars>, sup: &Vec<Chars>) -> bool {
let mut j: u64 = 0;
for i in 0..sub.len() as u64 {
let a: Chars = sub[i as usize];
while j < sup.len() as u64 && sup[j as usize].hi <= a.lo {
j = j + 1;
}
if j >= sup.len() as u64 {
return false;
}
let b: Chars = sup[j as usize];
if a.lo < b.lo || a.hi > b.hi {
return false;
}
}
true
}

/// Whether two sorted half-open range lists share zero code points.
pub(crate) fn chars_disjoint(a: &Vec<Chars>, b: &Vec<Chars>) -> bool {
let mut i: u64 = 0;
let mut j: u64 = 0;
while i < a.len() as u64 && j < b.len() as u64 {
let x: Chars = a[i as usize];
let y: Chars = b[j as usize];
if x.hi <= y.lo {
i = i + 1;
} else if y.hi <= x.lo {
j = j + 1;
} else {
return false;
}
}
true
}

/// Compile-time BIR-VM verification of lookup, normalization, membership, and decoding.
pub(crate) fn ucd_sc_const_smoke() -> bool {
let norm_ok: bool = normalize_prop_name("ASCII_Hex-Digit ") == "asciihexdigit";
let has_ok: bool = has_script("Script=Greek") && has_script("sc=Grek") && !has_script("sc=ASCII") && !has_script("NoSuchScript");
let mem_ok: bool = in_script("Latin", 0x212A) && in_script("Greek", 0x03B1) && !in_script("Greek", 0x0041);
let len_ok: bool = match script_ranges("thai") {
Some(rs) => rs.len() == 4 && rs[0] == 0x0E01,
None => false,
};
norm_ok && has_ok && mem_ok && len_ok
}

pub(crate) static UCD_SC_CONST_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| ucd_sc_const_smoke());

#[test]
fn every_registered_ucd_16_0_0_table_is_sorted_maximally_merged_surrogate_free_and_matches_exact_counts() {
rt::testing::check(|| {
assert_eq!(SCRIPT_NAMES.len() as u64, SCRIPT_ORACLES.len() as u64);
for k in 0..SCRIPT_ORACLES.len() as u64 {
let oracle = &SCRIPT_ORACLES[k as usize];
assert_eq!(SCRIPT_NAMES[k as usize], &*oracle.name);
assert!(has_script(oracle.name));
let norm: Str = normalize_prop_name(oracle.name);
assert!(matches!(script_table(&norm), Some(..)));
let Some(rs) = script_ranges(&norm) else {
assert!(false);
return Ok(());
};
let Some(cs) = script_chars(&norm) else {
assert!(false);
return Ok(());
};
assert!(rs.len() >= 2 && (rs.len() as u64 % 2) == 0);
let pair_count: u64 = rs.len() as u64 / 2;
assert_eq!(pair_count, oracle.ranges);
assert_eq!(cs.len() as u64, pair_count);
let mut scalar_total: u64 = 0;
let mut prev_hi: u32 = 0;
for i in 0..pair_count {
let lo: u32 = rs[(i * 2) as usize];
let hi: u32 = rs[(i * 2 + 1) as usize];
assert!(lo <= hi);
assert!(hi <= 0x10FFFF);
// No UTF-16 surrogates (0xD800..=0xDFFF).
assert!((hi < 0xD800 || lo > 0xDFFF));
// Strictly sorted AND maximally merged (no touching or overlapping ranges).
if i > 0 {
assert!(prev_hi as u64 + 1 < lo as u64);
}
let ch: Chars = cs[i as usize];
assert!(ch.lo == lo as u64 && ch.hi == hi as u64 + 1);
scalar_total = scalar_total + (hi as u64 - lo as u64 + 1);
prev_hi = hi;
}
assert_eq!(scalar_total, oracle.scalars);
// Boundary checks via zero-alloc `in_script` on every range of compact tables.
if pair_count <= 200 {
for i in 0..pair_count {
let lo: u32 = rs[(i * 2) as usize];
let hi: u32 = rs[(i * 2 + 1) as usize];
assert!(in_script(oracle.name, lo));
assert!(in_script(oracle.name, hi));
if lo > 0 {
assert!(!in_script(oracle.name, lo - 1));
}
if hi < 0x10FFFF {
assert!(!in_script(oracle.name, hi + 1));
}
}
} else {
let first_lo: u32 = rs[0];
let first_hi: u32 = rs[1];
let last_lo: u32 = rs[((pair_count - 1) * 2) as usize];
let last_hi: u32 = rs[((pair_count - 1) * 2 + 1) as usize];
assert!(in_script(oracle.name, first_lo));
assert!(in_script(oracle.name, first_hi));
assert!(in_script(oracle.name, last_lo));
assert!(in_script(oracle.name, last_hi));
if last_hi < 0x10FFFF {
assert!(!in_script(oracle.name, last_hi + 1));
}
}
}
Ok(())
});
}

#[test]
fn all_17_scripts_are_pairwise_disjoint_and_surrogates_out_of_range_scalars_never_match() {
rt::testing::check(|| {
for i in 0u64..17 {
let a_name: Str = Str::from(SCRIPT_NAMES[i as usize]);
let Some(a) = lookup_script_chars(&a_name) else {
assert!(false);
return Ok(());
};
assert!(!in_script(&a_name, 0xD800));
assert!(!in_script(&a_name, 0xDFFF));
assert!(!in_script(&a_name, 0x110000));
for j in (i + 1)..17 {
let b_name: Str = Str::from(SCRIPT_NAMES[j as usize]);
let Some(b) = lookup_script_chars(&b_name) else {
assert!(false);
return Ok(());
};
assert!(chars_disjoint(&a, &b));
}
}
Ok(())
});
}

#[test]
fn scripts_and_binary_properties_spot_checks_match_unicode_16_0_0() {
rt::testing::check(|| {
// Greek: α, Ω, ς, ΐ, ancient acrophonic; not 'A', Я, unassigned U+0378, or U+00B5 micro sign.
assert!(in_script("Greek", 0x03B1));
assert!(in_script("Greek", 0x03A9));
assert!(in_script("Greek", 0x03C2));
assert!(in_script("Greek", 0x0390));
assert!(in_script("Grek", 0x10144));
assert!(!in_script("Greek", 0x0041));
assert!(!in_script("Greek", 0x042F));
assert!(!in_script("Greek", 0x0378));
assert!(!in_script("Greek", 0x00B5));
// Cyrillic: Я, ё, Ѐ, Ꙁ, Ext-D U+1E030, and U+1C89 (added in Unicode 16.0.0).
assert!(in_script("Cyrillic", 0x042F));
assert!(in_script("Cyrillic", 0x0451));
assert!(in_script("Cyrl", 0x0400));
assert!(in_script("Cyrl", 0xA640));
assert!(in_script("Cyrl", 0x1E030));
assert!(in_script("Cyrl", 0x1C89));
assert!(!in_script("Cyrillic", 0x0041));
assert!(!in_script("Cyrillic", 0x03B1));
// Han: 中, 漢, 𠀀 (Ext B), 𱍐 (Ext H); not kana/hangul.
assert!(in_script("Han", 0x4E2D));
assert!(in_script("Han", 0x6F22));
assert!(in_script("Hani", 0x20000));
assert!(in_script("Hani", 0x31350));
assert!(!in_script("Han", 0x3042));
assert!(!in_script("Han", 0x30A2));
assert!(!in_script("Han", 0xD55C));
// Hiragana, Katakana, Hangul.
assert!(in_script("Hiragana", 0x3042)); // あ
assert!(in_script("Hira", 0x3093)); // ん
assert!(!in_script("Hiragana", 0x30A2));
assert!(in_script("Katakana", 0x30A2)); // ア
assert!(in_script("Kana", 0x30F3)); // ン
assert!(in_script("Kana", 0xFF71)); // ｱ
assert!(!in_script("Katakana", 0x3042));
assert!(in_script("Hangul", 0xD55C)); // 한
assert!(in_script("Hang", 0xAC00)); // 가
assert!(in_script("Hang", 0xD7A3)); // 힣
assert!(in_script("Hang", 0x3131)); // ㄱ
assert!(!in_script("Hangul", 0x4E2D));
// Arabic (incl. Unicode 16.0.0 U+0897 & U+10EC2), Hebrew, Devanagari, Thai.
assert!(in_script("Arabic", 0x0639)); // ع
assert!(in_script("Arab", 0x0897)); // Arabic Pepet (UCD 16.0)
assert!(in_script("Arab", 0x10EC2)); // Arabic Dal two dots below (UCD 16.0)
assert!(!in_script("Arabic", 0x05D0));
assert!(in_script("Hebrew", 0x05D0)); // א
assert!(in_script("Hebr", 0x05EA)); // ת
assert!(!in_script("Hebrew", 0x0639));
assert!(in_script("Devanagari", 0x0915)); // क
assert!(in_script("Deva", 0x0905)); // अ
assert!(!in_script("Devanagari", 0x0E01));
assert!(in_script("Thai", 0x0E01)); // ก
assert!(in_script("Thai", 0x0E2E)); // ฮ
assert!(!in_script("Thai", 0x0E3F)); // ฿ is Common, not Thai!
// Armenian, Georgian, Bengali, Tamil.
assert!(in_script("Armenian", 0x0531) && in_script("Armn", 0x0586));
assert!(in_script("Georgian", 0x10D0) && in_script("Geor", 0x1C90));
assert!(in_script("Bengali", 0x0985) && in_script("Beng", 0x0995));
assert!(in_script("Tamil", 0x0B85) && in_script("Taml", 0x0B95));
// Latin: A, é, ſ (long s), K (Kelvin sign U+212A), Å (Angstrom U+212B).
assert!(in_script("Latin", 0x0041));
assert!(in_script("Latin", 0x00E9));
assert!(in_script("Latin", 0x017F));
assert!(in_script("Latn", 0x212A));
assert!(in_script("Latn", 0x212B));
assert!(!in_script("Latin", 0x03B1));
assert!(!in_script("Latin", 0x0030));
assert!(!in_script("Latin", 0x005F));
// Common & Inherited (incl. legacy Qaai alias).
assert!(in_script("Zyyy", 0x0030) && in_script("Common", 0x00B5));
assert!(in_script("Common", 0x0E3F) && in_script("Common", 0x1F600));
assert!(in_script("Inherited", 0x0300) && in_script("Zinh", 0x200D));
assert!(in_script("Qaai", 0xFE0F));
// Binary properties: ASCII, ASCII_Hex_Digit, Hex_Digit, White_Space, Any, Assigned.
assert!(in_script("ASCII", 0x0000) && in_script("ASCII", 0x007F));
assert!(!in_script("ASCII", 0x0080));
assert!(in_script("AHex", 0x0039) && in_script("ASCII_Hex_Digit", 0x0066));
assert!(!in_script("AHex", 0xFF10));
assert!(in_script("Hex_Digit", 0x0046) && in_script("Hex", 0xFF10));
assert!(in_script("Hex", 0xFF21) && in_script("Hex", 0xFF46));
assert!(!in_script("Hex", 0x0047));
assert!(in_script("White_Space", 0x0009) && in_script("WSpace", 0x0020));
assert!(in_script("space", 0x00A0) && in_script("White_Space", 0x3000));
assert!(!in_script("White_Space", 0x200B)); // ZWSP is Cf, not White_Space
assert!(in_script("Any", 0x0000) && in_script("Any", 0xD7FF));
assert!(!in_script("Any", 0xD800) && !in_script("Any", 0xDFFF));
assert!(in_script("Any", 0xE000) && in_script("Any", 0x10FFFF));
assert!(!in_script("Any", 0x110000));
assert!(in_script("Assigned", 0x0897) && in_script("Assigned", 0x10EC2));
assert!(!in_script("Assigned", 0x0378) && !in_script("Assigned", 0xD800));
assert!(!in_script("Assigned", 0x10FFFF)); // noncharacter (Cn)
// Verify binary-search over decoded `lookup_script` agrees on Latin and Greek.
let Some(greek_rs) = lookup_script("Script=Greek") else {
assert!(false);
return Ok(());
};
assert!(ranges_contain(&greek_rs, 0x03B1) && ranges_contain(&greek_rs, 0x0390));
assert!(!ranges_contain(&greek_rs, 0x0041));
Ok(())
});
}

#[test]
fn normalization_sc_script_prefixes_aliases_unknown_rejection_and_bir_vm_const_eval() {
rt::testing::check(|| {
assert!((*UCD_SC_CONST_OK));
assert_eq!(&*normalize_prop_name("ASCII_Hex-Digit "), "asciihexdigit");
assert_eq!(&*normalize_prop_name("  __White--Space__ "), "whitespace");
assert_eq!(&*normalize_prop_name(""), "");
assert_eq!(&*normalize_prop_name("Greeκ"), "greeκ");
// Prefixed script lookups match bare lookups identically.
let Some(g1) = lookup_script("Greek") else {
assert!(false);
return Ok(());
};
let Some(g2) = lookup_script("Script=Greek") else {
assert!(false);
return Ok(());
};
let Some(g3) = lookup_script("sc=Grek") else {
assert!(false);
return Ok(());
};
let Some(g4) = lookup_script("  SCRIPT = _g-r_e_e_k ") else {
assert!(false);
return Ok(());
};
let Some(g5) = lookup_script("sc:grek") else {
assert!(false);
return Ok(());
};
assert!(g1.len() == g2.len() && g2.len() == g3.len() && g3.len() == g4.len() && g4.len() == g5.len());
for i in 0..g1.len() as u64 {
assert!(g1[i as usize] == g2[i as usize] && g2[i as usize] == g3[i as usize]);
assert!(g3[i as usize] == g4[i as usize] && g4[i as usize] == g5[i as usize]);
}
// Binary aliases resolve to identical encoded tables.
assert!(script_table("alphabetic") == script_table("alpha"));
assert!(script_table("lowercase") == script_table("lower"));
assert!(script_table("uppercase") == script_table("upper"));
assert!(script_table("whitespace") == script_table("wspace"));
assert!(script_table("whitespace") == script_table("space"));
assert!(script_table("asciihexdigit") == script_table("ahex"));
assert!(script_table("hexdigit") == script_table("hex"));
assert!(script_table("inherited") == script_table("zinh"));
assert!(script_table("inherited") == script_table("qaai"));
// Unknown names, general categories, bad prefixes, and binary properties under `sc=` return None.
let bad: [Str; 13] = [Str::lit("NoSuchScript"), Str::new(), Str::lit("   "), Str::lit("___"), Str::lit("Lu"), Str::lit("sc=ASCII"), Str::lit("Script=Hex_Digit"), Str::lit("Script=White_Space"), Str::lit("gc=Greek"), Str::lit("foo=Greek"), Str::lit("sc="), Str::lit("=Greek"), Str::lit("sc=Grek=extra")];
for i in 0..bad.len() as u64 {
assert!(!has_script(&bad[i as usize]));
assert!(matches!(lookup_script(&bad[i as usize]), None));
assert!(matches!(lookup_script_chars(&bad[i as usize]), None));
assert!(!in_script(&bad[i as usize], 0x0041));
}
assert!(matches!(script_ranges("NoSuchScript"), None));
assert!(matches!(script_ranges("Greek"), None)); // script_ranges expects already-normalized input
assert!(matches!(lookup_script("Greeκ"), None));
Ok(())
});
}

#[test]
fn white_space_assigned_alphabetic_lowercase_and_uppercase_agree_with_ucd_blood_16_0_0_tables() {
rt::testing::check(|| {
// White_Space matches ucd.space_ranges() identically (shared UCD_SPACE).
let want_ws: Vec<Chars> = space_ranges();
let Some(got_ws) = lookup_script_chars("White_Space") else {
assert!(false);
return Ok(());
};
assert_eq!(got_ws.len() as u64, want_ws.len() as u64);
for i in 0..want_ws.len() as u64 {
assert!(got_ws[i as usize].lo == want_ws[i as usize].lo && got_ws[i as usize].hi == want_ws[i as usize].hi);
}
// Assigned is the exact complement of (Cn U Cs) over [0, 0x110000).
let Some(assigned) = lookup_script_chars("Assigned") else {
assert!(false);
return Ok(());
};
let cn: Vec<Chars> = general_ranges("Cn");
let cs: Vec<Chars> = general_ranges("Cs");
assert!(chars_disjoint(&assigned, &cn));
assert!(chars_disjoint(&assigned, &cs));
let mut sum: u64 = 0;
for i in 0..assigned.len() as u64 {
sum = sum + (assigned[i as usize].hi - assigned[i as usize].lo);
}
for i in 0..cn.len() as u64 {
sum = sum + (cn[i as usize].hi - cn[i as usize].lo);
}
for i in 0..cs.len() as u64 {
sum = sum + (cs[i as usize].hi - cs[i as usize].lo);
}
assert_eq!(sum, 0x110000);
// Lowercase >= Ll (+ Other_Lowercase ⅰ U+2170), Uppercase >= Lu (+ Other_Uppercase Ⅰ U+2160, Ⓐ U+24B6),
// Alphabetic >= L and Nl (+ Other_Alphabetic ͅ U+0345).
let Some(lower) = lookup_script_chars("Lowercase") else {
assert!(false);
return Ok(());
};
let Some(upper) = lookup_script_chars("Uppercase") else {
assert!(false);
return Ok(());
};
let Some(alpha) = lookup_script_chars("Alphabetic") else {
assert!(false);
return Ok(());
};
assert!(chars_is_subset(&general_ranges("Ll"), &lower));
assert!(chars_is_subset(&general_ranges("Lu"), &upper));
assert!(chars_is_subset(&general_ranges("L"), &alpha));
assert!(chars_is_subset(&general_ranges("Nl"), &alpha));
assert!(in_script("Lowercase", 0x2170));
assert!(in_script("Uppercase", 0x2160) && in_script("Uppercase", 0x24B6));
assert!(in_script("Alphabetic", 0x0345));
Ok(())
});
}

/// Whether sorted half-open `cs` contains scalar `c`.
pub(crate) fn chars_contain(cs: &Vec<Chars>, c: u32) -> bool {
for i in 0..cs.len() as u64 {
let r = cs[i as usize];
if (c as u64) < r.lo {
return false;
}
if (c as u64) < r.hi {
return true;
}
}
false
}

#[test]
fn script_extensions_tables_bare_pcre2_scripts_extend_script_explicit_script_stays_exact() {
rt::testing::check(|| {
// Explicit `Script=` keeps the plain Scripts.txt set; bare or `scx=` selects extensions.
assert!(has_script_ext("Greek"));
assert!(has_script_ext("scx=Grek"));
assert!(has_script_ext("Script_Extensions=Greek"));
assert!(!has_script_ext("Script=Greek"));
assert!(!has_script_ext("sc=Greek"));
assert!(!has_script_ext("ASCII"));
let Some(greek_sc) = lookup_script_chars("Greek") else {
assert!(false);
return Ok(());
};
let Some(greek_scx) = lookup_script_ext_chars("Greek") else {
assert!(false);
return Ok(());
};
assert!(chars_is_subset(&greek_sc, &greek_scx));
assert_eq!(greek_scx.len() as u64, 44);
// U+0342 COMBINING GREEK PERISPOMENI is Inherited by Script, Greek only by Script_Extensions.
assert!(chars_contain(&greek_scx, 0x0342));
assert!(!chars_contain(&greek_sc, 0x0342));
assert!(chars_contain(&greek_scx, 0x03B1) && chars_contain(&greek_sc, 0x03B1));
// U+3001 IDEOGRAPHIC COMMA is Common by Script, Han by Script_Extensions.
let Some(han_sc) = lookup_script_chars("Han") else {
assert!(false);
return Ok(());
};
let Some(han_scx) = lookup_script_ext_chars("Han") else {
assert!(false);
return Ok(());
};
assert!(chars_is_subset(&han_sc, &han_scx));
assert!(chars_contain(&han_scx, 0x3001) && !chars_contain(&han_sc, 0x3001));
// Common and Inherited have listed extensions too, so their extended set is *smaller* than
// Script: U+00B7 MIDDLE DOT is Common by Script but names explicit scripts in
// ScriptExtensions.txt, so it leaves `scx=Common` (8,585 scalars over 159 ranges).
let Some(common_ext) = lookup_script_ext_chars("Common") else {
assert!(false);
return Ok(());
};
let Some(common_sc) = lookup_script_chars("Common") else {
assert!(false);
return Ok(());
};
assert!(common_sc.len() == 174 && common_ext.len() == 159);
assert!(chars_contain(&common_sc, 0x00B7) && !chars_contain(&common_ext, 0x00B7));
let Some(inherited_ext) = lookup_script_ext_chars("zinh") else {
assert!(false);
return Ok(());
};
assert_eq!(inherited_ext.len() as u64, 28);
let Some(latin_scx) = lookup_script_ext_chars("latn") else {
assert!(false);
return Ok(());
};
assert_eq!(latin_scx.len() as u64, 65);
Ok(())
});
}

pub(crate) fn packed_ucd_lookups_zero_alloc() -> bool {
let _budget = AllocBudget::new(0);
let sc_ok: bool = matches!(script_table("greek"), Some(_)) && matches!(script_table("xidstart"), Some(_)) && script_table("qaac") == script_table("coptic") && matches!(script_table("nosuch"), None);
let has_ok: bool = has_script("Script=Zanabazar_Square") && has_script("XID_Start") && has_script("Other_Default_Ignorable_Code_Point") && matches!(script_table("otherdefaultignorablecodepoint"), Some(_)) && has_script_ext("scx=Qaai") && !has_script("sc=XID_Start") && !has_script("no_such_property");
let mem_ok: bool = in_script("Greek", 0x03B1) && !in_script("Greek", 0x0041) && in_script("XID_Start", 0x03B1) && !in_script("Default_Ignorable_Code_Point", 0x0041);
let gc_ok: bool = gc_mask_long("l") == 0x1F && gc_mask_long("General_Category=Cf") == (1u64 << 26) && gc_mask_long("gc=Other") == 0x3E00_0000 && gc_mask_long("format") == (1u64 << 26) && gc_mask_long("unassigned") == (1u64 << 29) && gc_mask_long("nope") == 0;
let age_miss: bool = matches!(lookup_age_chars("age=17.0"), None);
sc_ok && has_ok && mem_ok && gc_ok && age_miss
}

#[test]
fn packed_ucd_lookups_stay_zero_alloc_and_preserve_age_and_deferred_has_upper_literal() {
rt::testing::check(|| {
// Blood packs these at compile time. Measure only the lookups, not Rust's one-time packing.
std::sync::LazyLock::force(&PACKED_PROPS);
std::sync::LazyLock::force(&PACKED_GC_LONG_ALIASES);
std::sync::LazyLock::force(&PACKED_AGE_ALIASES);
assert!(packed_ucd_lookups_zero_alloc());
assert!(matches!(lookup_age_chars("age=1.1"), Some(_)));
assert!(matches!(lookup_age_chars("age=V1_1"), Some(_)));
assert!(matches!(lookup_age_chars("age=16.0"), Some(_)));
assert!(matches!(lookup_age_chars("age=V16_0"), Some(_)));
assert!(matches!(lookup_age_chars("age=17.0"), None));
// Deferred non-ASCII uppercase check leaves Parsed.has_upper false until Parsed.info runs.
let p_upper: Parsed = parse_runtime("éΩ")?;
assert!(!p_upper.has_upper && p_upper.upper_candidates.len() == 2);
assert!(Parsed::info(&p_upper).has_upper_literal);
let p_scoped: Parsed = parse_runtime("(?i:É)ǅ")?;
assert!(!p_scoped.has_upper && p_scoped.upper_candidates.len() == 1);
assert!(Parsed::info(&p_scoped).has_upper_literal);
let p_lower: Parsed = parse_runtime("éſ(?i:ÉΩ)")?;
assert!(!p_lower.has_upper && p_lower.upper_candidates.len() == 2);
assert!(!Parsed::info(&p_lower).has_upper_literal);
let p_ascii: Parsed = parse_runtime("aBé")?;
assert!(p_ascii.has_upper && p_ascii.upper_candidates.is_empty());
assert!(Parsed::info(&p_ascii).has_upper_literal);
Ok(())
});
}
