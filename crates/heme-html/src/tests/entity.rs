//! `pkg/html/entity_tests.blood`.
use crate::*;

pub(crate) fn zero_alloc_named_probes(small: &mut [u8]) -> (u64, u64, u64, u64, u64, u64, u64) {
let _budget = AllocBudget::new(0);
let mut out: [u8; 6] = [0u8; 6];
let n1 = named_entity_into(b"amp", &mut out);
let n2 = named_entity_into(b"CounterClockwiseContourIntegral", &mut out);
let n3 = named_entity_into(b"nGt", &mut out);
let n4 = named_entity_into(b"NotAnEntity", &mut out);
let n5 = named_entity_into(b"", &mut out);
let n6 = named_entity_into(b"CounterClockwiseContourIntegralX", &mut out);
let n7 = named_entity_into(b"nGt", small);
(n1, n2, n3, n4, n5, n6, n7)
}

#[test]
fn named_entity_into_runs_with_zero_heap_allocations_and_checks_bounds() {
rt::testing::check(|| {
let mut small: [u8; 5] = [0x5A; 5];
let (n1, n2, n3, n4, n5, n6, n7) = zero_alloc_named_probes(&mut small);
assert_eq!(n1, 1);
assert_eq!(n2, 3);
assert_eq!(n3, 6);
assert_eq!(n4, 0);
assert_eq!(n5, 0);
assert_eq!(n6, 0);
assert_eq!(n7, 0);
// Undersized destination must stay untouched when returning 0.
for &b in small.iter() {
assert_eq!(b, 0x5A);
}
let mut empty: [u8; 0] = [];
assert_eq!(named_entity_into(b"amp", &mut empty), 0);
// Exact lookup is case-sensitive and rejects `&`, `;`, and non-alphanumerics.
let mut out: [u8; 6] = [0u8; 6];
assert_eq!(named_entity_into(b"amp;", &mut out), 0);
assert_eq!(named_entity_into(b"&amp", &mut out), 0);
assert_eq!(named_entity_into(b"am-p", &mut out), 0);
assert_eq!(named_entity_into(b"Amp", &mut out), 0);
assert_eq!(named_entity_into(b"AMP", &mut out), 1);
assert_eq!(out[0], b'&');
assert_eq!(named_entity_into(b"apos", &mut out), 1);
assert_eq!(out[0], b'\'');
assert_eq!(named_entity_into(b"iexcl", &mut out), 2);
assert_eq!(out[0], 0xC2);
assert_eq!(out[1], 0xA1);
Ok(())
});
}

#[test]
fn all_2125_semicolon_terminated_entries_match_93_are_dual_codepoint_and_length_bound_holds() {
rt::testing::check(|| {
let mut pop: u64 = 0;
for &word in NO_SEMI_BITS.iter() {
pop += word.count_ones() as u64;
}
assert_eq!(pop, 106);
let mut dual_count: u64 = 0;
let mut expanded_count: u64 = 0;
let mut out: [u8; 6] = [0u8; 6];
for i in 0..ENT_NAMES.len() as u64 {
let name = ENT_NAMES[i as usize];
let val = ENT_VALUES[i as usize];
assert!((name.len() as u64) <= MAX_ENTITY_NAME_LEN);
assert!(val.len() >= 1);
assert!((val.len() as u64) <= MAX_ENTITY_UTF8_LEN);
let got_len = named_entity_into(name.as_bytes(), &mut out);
assert_eq!(got_len, val.len() as u64);
for j in 0..got_len {
assert_eq!(out[j as usize], val.as_bytes()[j as usize]);
}
let enc = rt::text(&[&"&", &name, &";"]);
assert_eq!(&*decode_entities(&enc), AsRef::<str>::as_ref(&val));
assert_eq!(&*decode_entities_in(&enc, DecodeContext::Attribute), AsRef::<str>::as_ref(&val));
let chars = rt::text::char_count(val);
assert!((chars == 1 || chars == 2));
if chars == 2 {
dual_count += 1;
}
// Only &nGt; and &nLt; expand (5 encoded bytes -> 6 UTF-8 bytes); all others are <=.
if val.len() > enc.len() {
assert!((name == "nGt" || name == "nLt"));
assert_eq!(enc.len() as u64, 5);
assert_eq!(val.len() as u64, 6);
expanded_count += 1;
}
}
assert_eq!(dual_count, 93);
assert_eq!(expanded_count, 2);
Ok(())
});
}

#[test]
fn expanding_dual_codepoint_entries_decode_without_overflowing_output_buffer() {
rt::testing::check(|| {
assert_eq!(&*decode_entities("&nGt;"), "\u{226B}\u{20D2}");
assert_eq!(&*decode_entities("&nLt;"), "\u{226A}\u{20D2}");
assert_eq!(&*decode_entities("&NotSubset;"), "\u{2282}\u{20D2}");
assert_eq!(&*decode_entities("&NotSuperset;"), "\u{2283}\u{20D2}");
assert_eq!(&*decode_entities("&fjlig;"), "fj");
assert_eq!(&*decode_entities("&ThickSpace;"), "\u{205F}\u{200A}");
let mut many: Str = Str::new();
let mut want: Str = Str::new();
for _ in 0..64u64 {
many.push_str("&nGt;&nLt;");
want.push_str("\u{226B}\u{20D2}\u{226A}\u{20D2}");
}
let got = decode_entities(&many);
assert_eq!(&*got, &*want);
Ok(())
});
}

#[test]
fn all_106_semicolon_less_names_follow_whatwg_data_vs_attribute_rules() {
rt::testing::check(|| {
let mut seen_iexcl = false;
for name in NO_SEMI_NAMES.iter().copied() {
if name == "iexcl" {
seen_iexcl = true;
}
let mut out: [u8; 6] = [0u8; 6];
let vlen = named_entity_into(name.as_bytes(), &mut out);
assert!(vlen >= 1);
assert!(vlen <= 2);
let val = rt::text::from_utf8_lossy(&out[..vlen as usize]);
// Semicolon-less entries are <= encoded length (&name).
assert!((val.len() as u64) <= name.len() as u64 + 1);
// EOF, space, double quote, ampersand, underscore: decode in both Data and Attribute.
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name]), DecodeContext::Data), &*val);
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name]), DecodeContext::Attribute), &*val);
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &" "]), DecodeContext::Data), &*rt::text(&[&val, &" "]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &" "]), DecodeContext::Attribute), &*rt::text(&[&val, &" "]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"\""]), DecodeContext::Data), &*rt::text(&[&val, &"\""]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"\""]), DecodeContext::Attribute), &*rt::text(&[&val, &"\""]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"&amp;"]), DecodeContext::Data), &*rt::text(&[&val, &"&"]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"&amp;"]), DecodeContext::Attribute), &*rt::text(&[&val, &"&"]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"_"]), DecodeContext::Data), &*rt::text(&[&val, &"_"]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"_"]), DecodeContext::Attribute), &*rt::text(&[&val, &"_"]));
// Followed by `=`, ASCII letter, or ASCII digit: decode in Data, stay literal in Attribute.
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"="]), DecodeContext::Data), &*rt::text(&[&val, &"="]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &"="]), DecodeContext::Attribute), &*rt::text(&[&"&", &name, &"="]));
let with_a = rt::text(&[&"&", &name, &"a"]);
let with_1 = rt::text(&[&"&", &name, &"1"]);
assert_eq!(&*decode_entities_in(&with_a, DecodeContext::Data), &*rt::text(&[&val, &"a"]));
assert_eq!(&*decode_entities_in(&with_a, DecodeContext::Attribute), &*with_a);
assert_eq!(&*decode_entities_in(&with_1, DecodeContext::Data), &*rt::text(&[&val, &"1"]));
assert_eq!(&*decode_entities_in(&with_1, DecodeContext::Attribute), &*with_1);
// With trailing semicolon: always decodes even when followed by `=`, letter, or digit.
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &";="]), DecodeContext::Attribute), &*rt::text(&[&val, &"="]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &";a"]), DecodeContext::Attribute), &*rt::text(&[&val, &"a"]));
assert_eq!(&*decode_entities_in(&rt::text(&[&"&", &name, &";1"]), DecodeContext::Attribute), &*rt::text(&[&val, &"1"]));
}
assert!(seen_iexcl);
assert_eq!(&*decode_entities("&iexcl"), "\u{00A1}");
assert_eq!(&*decode_entities_in("&iexcl=1", DecodeContext::Attribute), "&iexcl=1");
// `apos` is NOT one of the 106 semicolon-less names.
assert_eq!(&*decode_entities("&apos"), "&apos");
assert_eq!(&*decode_entities("&apos;"), "'");
Ok(())
});
}

#[test]
fn longest_match_and_case_sensitivity_per_whatwg_13_2_5_73() {
rt::testing::check(|| {
let title = decode_entities("Tom &amp; Jerry &notit; &#x20AC; &#128; &#00000065");
assert_eq!(&*title, "Tom & Jerry ¬it; € € A");
let href = decode_entities_in("/p?a=1&copy=2&copy1=3&notin;4", DecodeContext::Attribute);
assert_eq!(&*href, "/p?a=1&copy=2&copy1=3∉4");
assert_eq!(&*decode_entities_in("&notit;", DecodeContext::Data), "¬it;");
assert_eq!(&*decode_entities_in("&notit;", DecodeContext::Attribute), "&notit;");
assert_eq!(&*decode_entities_in("&notin;", DecodeContext::Data), "∉");
assert_eq!(&*decode_entities_in("&notin;", DecodeContext::Attribute), "∉");
assert_eq!(&*decode_entities_in("&noti;", DecodeContext::Data), "¬i;");
assert_eq!(&*decode_entities_in("&noti;", DecodeContext::Attribute), "&noti;");
assert_eq!(&*decode_entities_in("&not;", DecodeContext::Data), "¬");
assert_eq!(&*decode_entities_in("&not;", DecodeContext::Attribute), "¬");
assert_eq!(&*decode_entities_in("&copy1", DecodeContext::Data), "©1");
assert_eq!(&*decode_entities_in("&copy1", DecodeContext::Attribute), "&copy1");
assert_eq!(&*decode_entities_in("&copy_1", DecodeContext::Attribute), "©_1");
assert_eq!(&*decode_entities_in("&copy-1", DecodeContext::Attribute), "©-1");
// Semicolon-less prefix followed by 40 ASCII letters (exceeds MAX_ENTITY_NAME_LEN = 31).
let tail40 = "abcdefghijklmnopqrstuvwxyzabcdefghijklmn";
let long_no_semi = rt::text(&[&"&copy", &tail40]);
let long_with_semi = rt::text(&[&"&copy", &tail40, &";"]);
assert_eq!(&*decode_entities_in(&long_no_semi, DecodeContext::Data), &*rt::text(&[&"©", &tail40]));
assert_eq!(&*decode_entities_in(&long_no_semi, DecodeContext::Attribute), &*long_no_semi);
assert_eq!(&*decode_entities_in(&long_with_semi, DecodeContext::Data), &*rt::text(&[&"©", &tail40, &";"]));
assert_eq!(&*decode_entities_in(&long_with_semi, DecodeContext::Attribute), &*long_with_semi);
assert_eq!(&*decode_entities("&AMP;&amp;&LT;&GT;&QUOT;&COPY;&REG;"), "&&<>\"©®");
assert_eq!(&*decode_entities("&AMP&LT&GT&QUOT&COPY&REG"), "&<>\"©®");
assert_eq!(&*decode_entities("&Amp;&Amp&Copy&Reg&Lt&Gt&Quot"), "&Amp;&Amp&Copy&Reg&Lt&Gt&Quot");
assert_eq!(&*decode_entities(""), "");
assert_eq!(&*decode_entities("&"), "&");
assert_eq!(&*decode_entities("&&"), "&&");
assert_eq!(&*decode_entities("&&amp;"), "&&");
assert_eq!(&*decode_entities("& &amp; &"), "& & &");
assert_eq!(&*decode_entities("no entities here at all"), "no entities here at all");
Ok(())
});
}

#[test]
fn all_32_windows_1252_c1_numeric_values_0x80_0x9f_match_whatwg_13_2_5_80() {
rt::testing::check(|| {
let expected: [u32; 32] = [0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178];
let mut want_buf = Bytes::new();
let mut hex_buf = Bytes::new();
for i in 0..32u64 {
let code = 0x80 + i;
want_buf.clear();
let _ = rt::bytes::bytes_::push_scalar(&mut want_buf, expected[i as usize]);
let want = bytes_to_str(&want_buf)?;
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &code, &";"])), &*want);
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &code])), &*want);
hex_buf.clear();
rt::push_bytes(&mut hex_buf, "&#x".as_bytes());
rt::bytes::bytes_::push_hex(&mut hex_buf, code, 2, Case::Lower);
rt::push_byte(&mut hex_buf, b';');
assert_eq!(&*decode_entities(&bytes_to_str(&hex_buf)?), &*want);
hex_buf.clear();
rt::push_bytes(&mut hex_buf, "&#X".as_bytes());
rt::bytes::bytes_::push_hex(&mut hex_buf, code, 2, Case::Upper);
assert_eq!(&*decode_entities(&bytes_to_str(&hex_buf)?), &*want);
}
Ok(())
});
}

#[test]
fn numeric_edge_cases_nul_surrogates_overflow_100_digit_refs_missing_semicolon_empty() {
rt::testing::check(|| {
assert_eq!(&*decode_entities("&#0;"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#0"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#x0;"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#xD800;"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#xDFFF;"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#xD7FF;"), "\u{D7FF}");
assert_eq!(&*decode_entities("&#xE000;"), "\u{E000}");
assert_eq!(&*decode_entities("&#x10FFFF;"), "\u{10FFFF}");
assert_eq!(&*decode_entities("&#x110000;"), "\u{FFFD}");
assert_eq!(&*decode_entities("&#xFFFF;"), "\u{FFFF}");
assert_eq!(&*decode_entities("&#65"), "A");
assert_eq!(&*decode_entities("&#65a"), "Aa");
assert_eq!(&*decode_entities("&#x41z"), "Az");
assert_eq!(&*decode_entities("&#X41&amp;"), "A&");
assert_eq!(&*decode_entities("&#65=1"), "A=1");
assert_eq!(&*decode_entities_in("&#65=1", DecodeContext::Attribute), "A=1");
assert_eq!(&*decode_entities("&#13;"), "\r");
assert_eq!(&*decode_entities("&#1;"), "\u{0001}");
// 100-digit leading zeros and overflow.
let mut zeros: Str = Str::new();
let mut nines: Str = Str::new();
let mut fs: Str = Str::new();
for _ in 0..100u64 {
zeros.push_str("0");
nines.push_str("9");
fs.push_str("F");
}
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &zeros, &"65;"])), "A");
assert_eq!(&*decode_entities(&rt::text(&[&"&#x", &zeros, &"41;"])), "A");
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &nines, &";"])), "\u{FFFD}");
assert_eq!(&*decode_entities(&rt::text(&[&"&#x", &fs, &";"])), "\u{FFFD}");
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &zeros, &"0;"])), "\u{FFFD}");
assert_eq!(&*decode_entities(&rt::text(&[&"&#", &nines])), "\u{FFFD}");
// Malformed / empty numeric references remain literal.
assert_eq!(&*decode_entities("&#"), "&#");
assert_eq!(&*decode_entities("&#;"), "&#;");
assert_eq!(&*decode_entities("&#x"), "&#x");
assert_eq!(&*decode_entities("&#X"), "&#X");
assert_eq!(&*decode_entities("&#x;"), "&#x;");
assert_eq!(&*decode_entities("&#z"), "&#z");
assert_eq!(&*decode_entities("&#&amp;"), "&#&");
assert_eq!(&*decode_entities("&#x&amp;"), "&#x&");
Ok(())
});
}

#[test]
fn decode_entities_into_preserves_invalid_utf_8_bytes_and_existing_prefix() {
rt::testing::check(|| {
let mut out = Bytes::new();
rt::push_bytes(&mut out, b"pre:");
let raw1: [u8; 7] = [0xFF, b'&', b'a', b'm', b'p', b';', 0xFE];
decode_entities_into(&raw1, DecodeContext::Data, &mut out);
let want1: [u8; 7] = [b'p', b'r', b'e', b':', 0xFF, b'&', 0xFE];
assert!(&out[..] == &want1[..]);
// Invalid UTF-8 immediately after `&` or `&#` stays literal.
let mut out2 = Bytes::new();
let raw2: [u8; 4] = [0xFF, b'&', 0xFE, b';'];
decode_entities_into(&raw2, DecodeContext::Data, &mut out2);
assert!(&out2[..] == &raw2[..]);
let mut out3 = Bytes::new();
let raw3: [u8; 3] = [b'&', b'#', 0xFF];
decode_entities_into(&raw3, DecodeContext::Data, &mut out3);
assert!(&out3[..] == &raw3[..]);
// Non-ASCII byte after semicolon-less entity is not ASCII alnum, so Attribute decodes it.
let mut out4 = Bytes::new();
let raw4: [u8; 6] = [b'&', b'c', b'o', b'p', b'y', 0xFF];
decode_entities_into(&raw4, DecodeContext::Attribute, &mut out4);
let want4: [u8; 3] = [0xC2, 0xA9, 0xFF];
assert!(&out4[..] == &want4[..]);
// No-ampersand fast path preserves invalid UTF-8 verbatim.
let mut out5 = Bytes::new();
let raw5: [u8; 3] = [0x80, b'x', 0xFF];
decode_entities_into(&raw5, DecodeContext::Data, &mut out5);
assert!(&out5[..] == &raw5[..]);
Ok(())
});
}
