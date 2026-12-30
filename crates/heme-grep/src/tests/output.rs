//! `apps/bgrep/output_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_types::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

#[test]
fn a_leading_literal_drops_the_byte_a_following_or_0_makes_optional() {
rt::testing::check(|| {
let https: Vec<Str> = literal_hints("https?://")?;
assert!(https.len() == 1 && https[0] == "http");
let ab: Vec<Str> = literal_hints("ab?c")?;
assert!(ab.len() == 1 && ab[0] == "a");
assert_eq!(literal_hints("a*b")?.len() as u64, 0);
let brace: Vec<Str> = literal_hints("ab{0,3}c")?;
assert!(brace.len() == 1 && brace[0] == "a");
let got: Scan = regex_scan("http://a\nhttps://b\n", "https?://")?;
assert_eq!(got.lines.len() as u64, 2);
assert_eq!(got.lines[0].matches[0].start, 0);
assert_eq!(got.lines[0].matches[0].end, 7);
let ac: Scan = regex_scan("ac\nabc\n", "ab?c")?;
assert_eq!(ac.lines.len() as u64, 2);
let b: Scan = regex_scan("b\n", "a*b")?;
assert_eq!(b.lines.len() as u64, 1);
Ok(())
});
}

#[test]
fn human_and_json_renderers_carry_the_line_text_and_offsets() {
rt::testing::check(|| {
let data: Vec<u8> = text("x\nfoo foo\n");
let needle_foo: Vec<u8> = text("foo");
let got: Scan = lit_scan(&data, &needle_foo, false);
let human: Bytes = human_of(&data, &got, ":");
assert_eq!(&*bytes_to_str(&human)?, "a.txt:2:foo foo\n");
let sink: Bytes = json_of(&data, &got);
let json: Str = bytes_to_str(&sink)?;
assert!(json.contains("\"type\":\"begin\""));
assert!(json.contains("\"lines\":{\"text\":\"foo foo\\n\"}"));
assert!(json.contains("\"line_number\":2"));
assert!(json.contains("\"absolute_offset\":2"));
assert!(json.contains("\"submatches\":[{\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3}"));
assert!(json.contains("\"type\":\"end\""));
for line in rt::text::split(&json, "\n").iter() {
if !line.is_empty() {
let _ = rt::json::decode::<Value>(line)?;
}
}
Ok(())
});
}

#[test]
fn context_windows_merge_overlapping_and_adjacent_groups_and_separate_the_rest() {
rt::testing::check(|| {
let data: Vec<u8> = text("l1\nl2\nfoo l3\nl4\nl5\nl6\nl7\nfoo l8\nl9\nl10\nl11\nl12\nfoo l13\n");
let needle: Vec<u8> = text("foo");
let got: Scan = lit_scan(&data, &needle, false);
let all: Bytes = context_of(&data, &got, 2, 2, 13)?;
assert_eq!(&*bytes_to_str(&all)?, "a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n");
let after: Bytes = context_of(&data, &got, 0, 2, 13)?;
assert_eq!(&*bytes_to_str(&after)?, "a.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\n--\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\n--\na.txt:13:foo l13\n");
let before: Bytes = context_of(&data, &got, 2, 0, 13)?;
assert_eq!(&*bytes_to_str(&before)?, "a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\n--\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\n--\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n");
Ok(())
});
}

#[test]
fn context_stops_after_the_last_match_a_budget_still_needs() {
rt::testing::check(|| {
let data: Vec<u8> = text("a\nb\nfoo c\nd\ne\nf\ng\n");
let needle: Vec<u8> = text("foo");
let got: Scan = lit_scan(&data, &needle, false);
let out: Bytes = context_of(&data, &got, 0, 2, 5)?;
assert_eq!(&*bytes_to_str(&out)?, "a.txt:3:foo c\na.txt-4-d\na.txt-5-e\n");
Ok(())
});
}

#[test]
fn a_max_count_budget_with_after_context_labels_matches_inside_window_as_without_extending() {
rt::testing::check(|| {
let mut o: Options = fixed_query("a");
o.limit = Some(2);
o.after = 2;
assert_eq!(&*whole_out("a\na\na\na\na\na\n", &o)?, "a.txt:1:a\na.txt:2:a\na.txt:3:a\na.txt:4:a\n");
o.limit = Some(1);
o.after = 2;
assert_eq!(&*whole_out("1\na A\na B\n4\n5\n", &o)?, "a.txt:2:a A\na.txt:3:a B\na.txt-4-4\n");
o.after = 0;
assert_eq!(&*whole_out("a\na\na\n", &o)?, "a.txt:1:a\n");
Ok(())
});
}

#[test]
fn after_max_count_the_selected_line_searcher_decides_whether_context_can_match() {
rt::testing::check(|| {
let data: Str = Str::lit("import a\nimport b\nimport c\nimport d\nimport e\n");
let slow: Str = Str::lit("1:import a\n2-import b\n3-import c\n4-import d\n");
let fast: Str = Str::lit("1:import a\n2:import b\n3:import c\n4:import d\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-F"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import(?= )")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-nv"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("absent")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-nvo"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import b")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "1:import\n2-import b\n3-import c\n4-import d\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "1\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("--count-matches"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "1\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--auto-hybrid-regex"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--auto-hybrid-regex"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import(?= )")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, "1\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"import .\z")])?)?, &*slow);
let gap: Str = Str::lit("import a\nx\nimport b\ny\nimport c\n");
assert_eq!(&*whole_out(&gap, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "1:import a\n2-x\n3-import b\n4-y\n");
assert_eq!(&*whole_out(&gap, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m2"), Str::lit("-A2"), Str::lit("import")])?)?, "1:import a\n2-x\n3:import b\n4-y\n5-import c\n");
let j: Str = whole_out(&data, &argv_opts(&[Str::lit("-P"), Str::lit("--json"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?;
assert!(rt::text::count(&j, "\"type\":\"match\"") == 1 && rt::text::count(&j, "\"type\":\"context\"") == 3);
assert!(j.contains("\"line_number\":4,\"absolute_offset\":27,\"submatches\":[]"));
assert!(j.contains("\"bytes_searched\":36,") && j.contains("\"matched_lines\":1,\"matches\":1"));
{
let _layer_4 = rt::tasks::deterministic();
let _layer_5 = rt::sys::SystemFs::provide();

let root: Str = t_fresh("bgrep_context_limit")?;
let end_2__ = 'defer_2: {
let path: Str = match t_text(&root, "a.txt", &data) { Ok(v) => v, Err(e) => break 'defer_2 Err(e.into()) };
for &flag in ["--mmap", "--no-mmap"].iter() {
let (_, out) = match t_search(&path, &[rt::owned(&flag), Str::lit("-I"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_2 Err(e.into()) };
assert_eq!(&*out, &*slow);
}
Ok(())
};
t_cleanup(&root);
end_2__
}
});
}

#[test]
fn after_max_count_multiline_context_tests_each_remaining_line_independently() {
rt::testing::check(|| {
let data: Str = Str::lit("import a\nimport b\nimport c\nimport d\nimport e\n");
let fast: Str = Str::lit("1:import a\n2:import b\n3:import c\n4:import d\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import(?= )")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, "1:import\n2:import b\n3:import c\n4:import d\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, "1:import\n2:import\n3:import\n4:import\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, "4\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-U"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, "4\n");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--count-matches"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, "4\n");
let short: Str = Str::lit("import\nimport\nimport\nimport");
assert_eq!(&*whole_out(&short, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import$")])?)?, "1:import\n2:import\n3:import\n4:import\n");
let gap: Str = Str::lit("import a\nx\nimport b\ny\nimport c\n");
assert_eq!(&*whole_out(&gap, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?, "1:import a\n2-x\n3:import b\n4-y\n");
assert_eq!(&*whole_out(&gap, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-r"), Str::lit("X"), Str::lit("^import")])?)?, "1:X a\r\n2-x\n3:X b\r\n4-y\n");
let pairs: Str = Str::lit("a\nb\na\nb\na\nb\n");
let cross: Str = Str::lit("1:a\n2:b\n3-a\n4-b\n5-a\n");
assert_eq!(&*whole_out(&pairs, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"a\nb")])?)?, &*cross);
assert_eq!(&*whole_out(&pairs, &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"a\nb")])?)?, &*cross);
assert_eq!(&*whole_out(&pairs, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--multiline-dotall"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("a.b")])?)?, &*cross);
assert_eq!(&*whole_out(&pairs, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"a\nb|a")])?)?, "1:a\n2:b\n3:a\n4-b\n5:a\n");
assert_eq!(&*whole_out(&pairs, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"a\nb|a")])?)?, "3\n");
assert_eq!(&*whole_out("aa\naa\naa\n", &argv_opts(&[Str::lit("-I"), Str::lit("-P"), Str::lit("-U"), Str::lit("--count-matches"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("a")])?)?, "4\n");
let j: Str = whole_out(&data, &argv_opts(&[Str::lit("-U"), Str::lit("--json"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^import")])?)?;
assert!(rt::text::count(&j, "\"type\":\"match\"") == 4 && !j.contains("\"type\":\"context\""));
for i in 0u64..4 {
assert!(j.contains(&*rt::text(&[&"\"line_number\":", &(i + 1), &",\"absolute_offset\":", &(i * 9), &","])));
}
assert_eq!(rt::text::count(&j, "\"match\":{\"text\":\"import\"},\"start\":0,\"end\":6"), 4);
assert!(j.contains("\"matched_lines\":4,\"matches\":4"));
Ok(())
});
}

#[test]
fn after_max_count_nul_records_retain_the_requested_multiline_search_mode() {
rt::testing::check(|| {
let data: Str = rt::text::from_utf8_lossy(b"import\x00import\x00import\x00import\x00import\x00");
let slow: Str = rt::text::from_utf8_lossy(b"1:import\x002-import\x003-import\x004-import\x00");
let fast: Str = rt::text::from_utf8_lossy(b"1:import\x002:import\x003:import\x004:import\x00");
let j: Str = whole_out(&data, &argv_opts(&[Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("--json"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("^imp(?=ort)")])?)?;
assert!(rt::text::count(&j, "\"type\":\"match\"") == 4 && j.contains("\"matched_lines\":4,\"matches\":1"));
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, &*slow);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, &*fast);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("--auto-hybrid-regex"), Str::lit("-n"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"import|\x00")])?)?, &*slow);
assert!(t_record(&whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "1"));
assert!(t_record(&whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "4"));
assert!(t_record(&whole_out("import import", &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("import")])?)?, "2"));
assert!(t_record(&whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-c"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?)?, "4"));
Ok(())
});
}

#[test]
fn after_max_count_nul_tail_spans_use_the_file_offset_including_across_reads() {
rt::testing::check(|| {
let internal: Str = rt::text::from_utf8_lossy(b"import a\x00foo\nimport b\x00");
let adjacent: Str = rt::text::from_utf8_lossy(b"import a\x00import b\x00");
let whole: Str = rt::text::from_utf8_lossy(b"1:import\x002:import b\x00");
let only: Str = rt::text::from_utf8_lossy(b"1:import\x002:import\x00");
let replaced: Str = rt::text::from_utf8_lossy(b"1:X a\x002:foo\nX b\x00");
for &engine in ["--engine=default", "-P"].iter() {
assert_eq!(&*whole_out(&internal, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::lit("^import")])?)?, &*only);
assert_eq!(&*whole_out(&internal, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("^import")])?)?, &*replaced);
let j: Str = whole_out(&internal, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("--json"), Str::lit("^import")])?)?;
assert!(j.contains(r#""match":{"text":"import"},"start":4,"end":10"#) && j.contains(r#""matched_lines":2,"matches":2"#));
assert_eq!(&*whole_out(&adjacent, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::lit("(?m)^import")])?)?, &*whole);
}
assert_eq!(&*whole_out(&adjacent, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::lit("(?-m)^import")])?)?, &*whole);
{
let (_, _, out) = stream_two(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::lit("^imp(?=ort)|x")], b"import a\x00", b"import b\x00foo\nimport c\x00")?;
assert_eq!(&*out, &*rt::text::from_utf8_lossy(b"1:imp\x002:import b\x003:imp\x00"));
Ok(())
}
});
}

#[test]
fn after_max_count_nul_tail_end_anchors_follow_the_selected_engine() {
rt::testing::check(|| {
let data: Str = rt::text::from_utf8_lossy(b"foo\nbar\x00foo\x00");
let both: Str = rt::text::from_utf8_lossy(b"1:X\nbar\x002:X\x00");
let first: Str = rt::text::from_utf8_lossy(b"1:X\nbar\x002:foo\x00");
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("foo$")])?)?, &*both);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("--auto-hybrid-regex"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("foo$")])?)?, &*both);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-P"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("foo$")])?)?, &*first);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("--auto-hybrid-regex"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("foo(?=$)")])?)?, &*first);
Ok(())
});
}

#[test]
fn after_max_count_nul_tail_spans_keep_the_file_start_and_record_end() {
rt::testing::check(|| {
let data: Str = rt::text::from_utf8_lossy(b"import a\x00foo\nimport b\x00");
let ends: Str = rt::text::from_utf8_lossy(b"1:import\x002:b\x00");
assert!(t_record(&whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("--count-matches"), Str::lit("^import|b$")])?)?, "3"));
assert!(t_record(&whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("--count-matches"), Str::lit("^import|b$")])?)?, "2"));
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::lit("^import|b$")])?)?, &*rt::text::from_utf8_lossy(b"1:import\x002:import\x002:b\x00"));
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::from(r"\Aimport|b\z")])?)?, &*ends);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::from(r"\Aimport|b\z")])?)?, &*ends);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-no"), Str::from(r"\Aimport|b\z")])?)?, &*rt::text::from_utf8_lossy(b"1:import\x002:foo\nimport b\x00"));
Ok(())
});
}

#[test]
fn after_max_count_an_empty_match_before_nul_differs_from_one_at_eof() {
rt::testing::check(|| {
let data: Str = rt::text::from_utf8_lossy(b"foo\nbar\x00foo\x00");
let opts: Options = argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("$")])?;
assert_eq!(&*whole_out(&data, &opts)?, &*rt::text::from_utf8_lossy(b"1:fooX\nbarX\x002:fooX\x00"));
assert_eq!(&*whole_out(&rt::text::from_utf8_lossy(b"foo\nbar\x00foo"), &opts)?, &*rt::text::from_utf8_lossy(b"1:fooX\nbarX\x002:foo\x00"));
for &pat in [r"foo\nbar|\z", r"foo\nbar|(?-m)$"].iter() {
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), Str::lit("--null-data"), Str::lit("-U"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), rt::owned(&pat)])?)?, &*rt::text::from_utf8_lossy(b"1:X\x002:fooX\x00"));
}
Ok(())
});
}

#[test]
fn after_max_count_multiline_tail_keeps_only_real_spans_and_prints_rows_without_columns() {
rt::testing::check(|| {
let data: Str = Str::lit("import a\nimport b\nimport c\n");
let only: Str = Str::lit("1:import\n2:import b\n3:import c\n");
for &engine in ["--engine=default", "-P"].iter() {
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("-U"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport|import b")])?)?, &*only);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("-U"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::lit("-e"), Str::from(r"\Aimport"), Str::lit("-e"), Str::lit("other")])?)?, &*only);
assert_eq!(&*whole_out(&data, &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("-U"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport|import b")])?)?, "1:X a\n2:X\n3:import c\n");
let mut vim: Options = argv_opts(&[rt::owned(&engine), Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport")])?;
apply_output_defaults(&mut vim, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert_eq!(&*whole_out(&data, &vim)?, "a.txt:1:1:import a\na.txt:2:import b\na.txt:3:import c\n");
let end: Options = argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("-U"), Str::lit("-no"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"\Aimport|b\z")])?;
assert!(whole_out(&data, &end)? == only && whole_out("import a\nimport b", &end)? == "1:import\n2:b\n");
assert_eq!(&*whole_out("import a\nimport b\nimport c\nimport d", &argv_opts(&[Str::lit("-I"), rt::owned(&engine), Str::lit("-U"), Str::lit("-c"), Str::lit("--stats"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"$")])?)?, "4\n");
}
let j: Str = whole_out("a\nb\na\nb\na\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--json"), Str::lit("-m1"), Str::lit("-A3"), Str::from(r"a\nb|a")])?)?;
assert_eq!(rt::text::count(&j, r#""match":{"text":"a"},"start":0,"end":1"#), 2);
Ok(())
});
}

#[test]
fn count_and_file_list_modes_never_print_context() {
rt::testing::check(|| {
let mut o: Options = fixed_query("a");
o.after = 2;
o.mode = Mode::Count;
assert_eq!(&*whole_out("a\nb\na\n", &o)?, "a.txt:2
");
o.mode = Mode::List;
assert_eq!(&*whole_out("a\nb\na\n", &o)?, "a.txt
");
o.mode = Mode::Count;
o.before = 1;
o.after = 0;
assert_eq!(&*whole_out("a\nb\na\n", &o)?, "a.txt:2
");
Ok(())
});
}

#[test]
fn a_count_argument_past_u64_fails_cleanly_and_accepts_optional_leading() {
rt::testing::check(|| {
let ovf1: bool = match 'try_10: {
let _ = match count_value("999999999999999999999", "-m") { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, };
let ovf2: bool = match 'try_11: {
let _ = match count_value("18446744073709551616", "-m") { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, };
let bad_plus: bool = match 'try_12: {
let _ = match count_value("+", "-m") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, };
let bad_pp: bool = match 'try_13: {
let _ = match count_value("++1", "-m") { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, };
assert!(ovf1 && ovf2 && bad_plus && bad_pp);
assert_eq!(count_value("18446744073709551615", "-m")?, u64::MAX);
assert_eq!(count_value("+1", "-m")?, 1);
assert_eq!(count_value("+0", "-m")?, 0);
assert_eq!(count_value("0", "-m")?, 0);
assert_eq!(count_value("18", "-m")?, 18);
Ok(())
});
}

#[test]
fn a_n_bound_is_refused_and_0_n_makes_the_byte_before_it_optional_in_a_hint() {
rt::testing::check(|| {
let o_bad_bnd: Options = argv_opts(&[Str::lit("ab{,3}c")])?;
assert!((match 'try_14: {
let _ = match Engine::new(&o_bad_bnd) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
let h: Vec<Str> = literal_hints("ab{0,3}c")?;
assert!(h.len() == 1 && h[0] == "a");
let got: Scan = regex_scan("ac\nabc\nabbbc\nabbbbc\n", "ab{0,3}c")?;
assert_eq!(got.lines.len() as u64, 3);
assert_eq!(got.lines[0].number, 1);
Ok(())
});
}

#[test]
fn a_streamed_budget_keeps_its_trailing_context_across_a_read_boundary() {
rt::testing::check(|| {
{
let _layer_18 = rt::tasks::deterministic();
let _layer_19 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_ctx")?;
let path: Str = rt::path::join(&root, "big.log");
let mut line: Vec<u8> = vec![97; 63];
line.push(10);
let mut hit_line: Vec<u8> = text("hit here");
for _i in 0u64..55 {
hit_line.push(32);
}
hit_line.push(10);
let mut body: Vec<u8> = Vec::with_capacity(5400000);
for _i in 0u64..65663 {
body.extend_from_slice(&line);
}
assert_eq!(body.len() as u64, 4202432);
body.extend_from_slice(&hit_line);
assert_eq!(body.len() as u64, 4202496);
let ctx_lines: Vec<u8> = text("c1\nc2\nc3\n");
body.extend_from_slice(&ctx_lines);
while body.len() < 4500000 {
body.extend_from_slice(&line);
}
rt::sys::fs::write(&path, &body)?;
let mut opts: Options = Options::new();
opts.query = Str::lit("hit here");
opts.fixed = true;
opts.limit = Some(1);
opts.after = 2;
let e: Engine = Engine::new(&opts)?;
let mut scratch: Bytes = Bytes::with_capacity(65536);
let mut sink: Bytes = Bytes::with_capacity(65536);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, false, PathOrigin::Walked, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer)?;
let streamed: Str = bytes_to_str(&sink)?;
assert!(streamed.contains("hit here"));
assert!(streamed.contains("c1"));
assert!(streamed.contains("c2"));
assert!(!streamed.contains("c3"));
let data: Vec<u8> = rt::sys::fs::read(&path)?;
let mut want_scratch: Bytes = Bytes::with_capacity(data.len() + 1);
rt::push_bytes(&mut want_scratch, &data);
let mut want: Bytes = Bytes::with_capacity(65536);
let mut want_ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = t_paint(&path, ":", false, false, false, true, true);
let whole: FileHit = search_whole(&path, &opts, &e, false, &want_scratch, &mut want, &mut want_ctx, &paint, file_shape(&opts))?;
assert_eq!(&*streamed, &*bytes_to_str(&want)?);
assert_eq!(hit.matched_lines, whole.matched_lines);
rt::os::remove_all(&root)?;
Ok(())
}
});
}

#[test]
fn u64_max_context_and_max_count_values_saturate_instead_of_overflow_trapping() {
rt::testing::check(|| {
let max: u64 = u64::MAX;
// Literal with -A u64.MAX and -m 1.
let mut o: Options = fixed_query("a");
o.after = max;
o.limit = Some(1);
assert_eq!(&*whole_out("a\na\nb\n", &o)?, "a.txt:1:a\na.txt:2:a\na.txt-3-b\n");
// -C u64.MAX and -m u64.MAX (no limit cap reached).
o.before = max;
o.limit = Some(max);
assert_eq!(&*whole_out("x\na\ny\n", &o)?, "a.txt-1-x\na.txt:2:a\na.txt-3-y\n");
// Empty query, invert, regex prefix, alternation, and unhinted regex with -A u64.MAX.
let mut emp: Options = fixed_query("");
emp.after = max;
emp.limit = Some(1);
assert_eq!(&*whole_out("one\ntwo\n", &emp)?, "a.txt:1:one\na.txt:2:two\n");
let mut inv: Options = fixed_query("z");
inv.invert = true;
inv.after = max;
inv.limit = Some(1);
assert_eq!(&*whole_out("one\ntwo\n", &inv)?, "a.txt:1:one\na.txt:2:two\n");
let mut rp: Options = Options::new();
rp.query = Str::lit("fn [a-z]+");
rp.after = max;
rp.limit = Some(1);
assert_eq!(&*whole_out("fn a\nfn b\n", &rp)?, "a.txt:1:fn a\na.txt:2:fn b\n");
let mut alt: Options = Options::new();
alt.query = Str::lit("ERR|WARN");
alt.after = max;
alt.limit = Some(1);
assert_eq!(&*whole_out("ERR 1\nWARN 2\n", &alt)?, "a.txt:1:ERR 1\na.txt:2:WARN 2\n");
let mut raw: Options = Options::new();
raw.query = Str::lit("[a-z]+");
raw.after = max;
raw.limit = Some(1);
assert_eq!(&*whole_out("aa\nbb\n", &raw)?, "a.txt:1:aa\na.txt:2:bb\n");
// window_end and stream_part starting past line 1 both saturate at u64.MAX.
let data: Vec<u8> = text("a\nb\n");
let na: Vec<u8> = text("a");
let scan: Scan = lit_scan(&data, &na, false);
assert_eq!(window_end(&scan, Some(1), max), max);
assert_eq!(window_end(&scan, None, max), max);
let mut so: Options = fixed_query("a");
so.after = max;
so.limit = Some(1);
let eng: Engine = Engine::new(&so)?;
let mut st: StreamState = StreamState { base: 500, line_no: 100, remaining: so.limit, matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::with_capacity(128);
let mut ctx: Ctx = Ctx::new(0, max);
let paint: Paint = t_paint("a.txt", ":", false, false, false, true, true);
stream_part(b"a.txt", &so, &eng, &mut st, &mut sink, &mut ctx, &paint, Shape::Context, &data)?;
assert_eq!(st.stop_line, max);
assert!(!st.done);
Ctx::finish_with(&mut ctx, &mut sink, &paint, &t_empty_engine())?;
assert_eq!(&*bytes_to_str(&sink)?, "a.txt:100:a\na.txt-101-b\n");
Ok(())
});
}

#[test]
fn count_mode_with_m_and_a_counts_matches_inside_the_after_context_window_rg_parity() {
rt::testing::check(|| {
let mut o: Options = fixed_query("a");
o.mode = Mode::Count;
o.limit = Some(1);
o.after = 2;
assert_eq!(&*whole_out("a\na\na\na\n", &o)?, "a.txt:3\n");
o.limit = Some(2);
assert_eq!(&*whole_out("a\na\na\na\n", &o)?, "a.txt:4\n");
let mut alt: Options = Options::new();
alt.query = Str::lit("ERR|WARN");
alt.mode = Mode::Count;
alt.limit = Some(1);
alt.after = 3;
assert_eq!(&*whole_out("ERR 1\nWARN 2\nERR 3\n", &alt)?, "a.txt:3\n");
Ok(())
});
}

#[test]
fn color_on_queries_std_sys_stdio_is_tty_1_only_for_colormode_auto() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.color = ColorMode::Auto;
assert!({
let _layer_20 = XtermEnv::provide();
let _layer_21 = FakeTty::provide();

color_on(&o)
});
assert!(!({
let _layer_22 = XtermEnv::provide();
let _layer_23 = FakePipe::provide();

color_on(&o)
}));
o.color = ColorMode::Always;
assert!({
let _layer_24 = EmptyEnv::provide();
let _layer_25 = FakePipe::provide();

color_on(&o)
});
o.color = ColorMode::Never;
assert!(!({
let _layer_26 = XtermEnv::provide();
let _layer_27 = FakeTty::provide();

color_on(&o)
}));
Ok(())
});
}

#[test]
fn color_on_matches_rg_color_auto_no_color_clicolor_0_term_and_a_pipe_beats_clicolor_force() {
rt::testing::check(|| {
let mut o: Options = Options::new();
o.color = ColorMode::Auto;
// NO_COLOR is presence-only (empty or `0` still disables on a TTY).
assert!(!({
let _layer_28 = EnvNoColor::provide();
let _layer_29 = FakeTty::provide();

color_on(&o)
}));
assert!(!({
let _layer_30 = EnvNoColorEmpty::provide();
let _layer_31 = FakeTty::provide();

color_on(&o)
}));
assert!(!({
let _layer_32 = EnvCliColorZero::provide();
let _layer_33 = FakeTty::provide();

color_on(&o)
}));
// CLICOLOR_FORCE never colors a pipe, matching `rg`; it is irrelevant on a TTY.
assert!(!({
let _layer_34 = EnvCliColorForce::provide();
let _layer_35 = FakePipe::provide();

color_on(&o)
}));
assert!({
let _layer_36 = EnvCliColorForce::provide();
let _layer_37 = FakeTty::provide();

color_on(&o)
});
// TERM=dumb suppresses color everywhere; unset TERM suppresses on POSIX, allowed on Windows.
let unset_term_color: bool = {
let _layer_38 = EmptyEnv::provide();
let _layer_39 = FakeTty::provide();

color_on(&o)
};
assert!(unset_term_color == false);
assert!(!({
let _layer_40 = EnvTermDumb::provide();
let _layer_41 = FakeTty::provide();

color_on(&o)
}));
// Explicit --color=always / --color=never override every environment rule.
o.color = ColorMode::Always;
assert!({
let _layer_42 = EnvNoColor::provide();
let _layer_43 = FakePipe::provide();

color_on(&o)
});
o.color = ColorMode::Never;
assert!(!({
let _layer_44 = XtermEnv::provide();
let _layer_45 = FakeTty::provide();

color_on(&o)
}));
Ok(())
});
}

#[test]
fn smart_case_folds_lowercase_patterns_keeps_uppercase_sensitive_and_lets_the_last_flag_win() {
rt::testing::check(|| {
assert!(argv_opts(&[Str::lit("-S"), Str::lit("foo")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("Foo")])?.ignore_case);
assert!(argv_opts(&[Str::lit("--smart-case"), Str::lit("foo\\s+")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("foo\\D")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("foo\\p{Lu}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("Foo\\p{Lu}")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("foo\\\\D")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("foo[A-Z]")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("-F"), Str::lit("foo\\D")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("-i"), Str::lit("Foo")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-i"), Str::lit("-S"), Str::lit("Foo")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-i"), Str::lit("-S"), Str::lit("foo")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-i"), Str::lit("-s"), Str::lit("foo")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("--case-sensitive"), Str::lit("foo")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-s"), Str::lit("-S"), Str::lit("foo")])?.ignore_case);
assert!(argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::lit("bar")])?.ignore_case);
assert!(!argv_opts(&[Str::lit("-S"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::lit("Bar")])?.ignore_case);
Ok(())
});
}

#[test]
fn o_emits_each_match_span_on_its_own_line_and_matches_rg_across_flags() {
rt::testing::check(|| {
let sample: Str = Str::lit("foo bar foo\nFOO baz\nhello world\nfoobar barfoo\nfoo");
let basic: Options = argv_opts(&[Str::lit("-o"), Str::lit("foo")])?;
assert_eq!(&*whole_out(&sample, &basic)?, "a.txt:1:foo\na.txt:1:foo\na.txt:4:foo\na.txt:4:foo\na.txt:5:foo\n");
let folded: Options = argv_opts(&[Str::lit("--only-matching"), Str::lit("-i"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foo FOO\n", &folded)?, "a.txt:1:foo\na.txt:1:FOO\n");
let worded: Options = argv_opts(&[Str::lit("-o"), Str::lit("-w"), Str::lit("foo")])?;
assert_eq!(&*whole_out(&sample, &worded)?, "a.txt:1:foo\na.txt:1:foo\na.txt:5:foo\n");
let fixed: Options = argv_opts(&[Str::lit("-o"), Str::lit("-F"), Str::lit("-e"), Str::lit("a+b"), Str::lit("-e"), Str::lit("c*d")])?;
assert_eq!(&*whole_out("x a+b y c*d z\n", &fixed)?, "a.txt:1:a+b\na.txt:1:c*d\n");
// -o -m N stops at the Nth matching line after emitting all spans on that line.
let lim: Options = argv_opts(&[Str::lit("-o"), Str::lit("-m"), Str::lit("1"), Str::lit("foo")])?;
assert_eq!(&*whole_out(&sample, &lim)?, "a.txt:1:foo\na.txt:1:foo\n");
// -o -c behaves like --count-matches (total individual matches, 0 on inverted matching lines).
let cnt: Options = argv_opts(&[Str::lit("-o"), Str::lit("-c"), Str::lit("foo")])?;
assert_eq!(&*whole_out(&sample, &cnt)?, "a.txt:5\n");
let cnt_lim: Options = argv_opts(&[Str::lit("-o"), Str::lit("-c"), Str::lit("-m"), Str::lit("1"), Str::lit("foo")])?;
assert_eq!(&*whole_out(&sample, &cnt_lim)?, "a.txt:2\n");
// -v -o matches ripgrep: prints full non-matching lines; -v -o -c counts non-matching lines.
let inv: Options = argv_opts(&[Str::lit("-v"), Str::lit("-o"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foo bar\nFOO baz\nhello\n", &inv)?, "a.txt:2:FOO baz\na.txt:3:hello\n");
let inv_cnt: Options = argv_opts(&[Str::lit("-v"), Str::lit("-o"), Str::lit("-c"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foo\nbar\n", &inv_cnt)?, "a.txt:1\n");
assert_eq!(&*whole_out("a\nfoo\nb\n", &inv_cnt)?, "a.txt:2\n");
assert_eq!(&*whole_out("foo\n", &inv_cnt)?, "");
// -o with --color=always wraps non-empty spans in ANSI_MATCH and omits it for zero-length spans.
let colored: Str = whole_out_color("foo\n", &basic, true)?;
assert_eq!(&*colored, &*rt::text(&[&ANSI_PATH, &"a.txt", &ANSI_RESET, &":", &ANSI_NUMBER, &"1", &ANSI_RESET, &":", &ANSI_MATCH, &"foo", &ANSI_RESET, &"\n"]));
let zopts: Options = argv_opts(&[Str::lit("-o"), Str::lit("^")])?;
let zcol: Str = whole_out_color("ab\n", &zopts, true)?;
assert_eq!(&*zcol, &*rt::text(&[&ANSI_PATH, &"a.txt", &ANSI_RESET, &":", &ANSI_NUMBER, &"1", &ANSI_RESET, &":\n"]));
// -o with --json matches ripgrep (JSON keeps full line records and ignores -o).
let jo: Options = argv_opts(&[Str::lit("--json"), Str::lit("-o"), Str::lit("foo")])?;
let jplain: Options = argv_opts(&[Str::lit("--json"), Str::lit("foo")])?;
assert_eq!(&*strip_json_elapsed(&whole_out("foo bar foo\n", &jo)?)?, &*strip_json_elapsed(&whole_out("foo bar foo\n", &jplain)?)?);
// -o with context prints context lines whole and match lines one span per line.
let ctx_o: Options = argv_opts(&[Str::lit("-o"), Str::lit("-C"), Str::lit("1"), Str::lit("foo")])?;
assert_eq!(&*whole_out("c1\nfoo bar foo\nc2\nskip\nc3\nfoo\n", &ctx_o)?, "a.txt-1-c1\na.txt:2:foo\na.txt:2:foo\na.txt-3-c2\n--\na.txt-5-c3\na.txt:6:foo\n");
// -o respects --field-match-separator and streaming blocks.
let sep_o: Options = argv_opts(&[Str::lit("-o"), Str::lit("--field-match-separator=|"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foo x foo\n", &sep_o)?, "a.txt|1|foo\na.txt|1|foo\n");
let so: Options = argv_opts(&[Str::lit("-o"), Str::lit("foo")])?;
let eng: Engine = Engine::new(&so)?;
let mut st: StreamState = StreamState { base: 0, line_no: 10, remaining: None, matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::with_capacity(128);
let mut ctx: Ctx = Ctx::new(0, 0);
let paint: Paint = t_paint("a.txt", ":", false, false, true, true, true);
let sdata: Vec<u8> = text("foo bar foo\n");
stream_part(b"a.txt", &so, &eng, &mut st, &mut sink, &mut ctx, &paint, Shape::Plain, &sdata)?;
assert_eq!(&*bytes_to_str(&sink)?, "a.txt:10:foo\na.txt:10:foo\n");
assert_eq!(st.matches, 2);
Ok(())
});
}

#[test]
fn matchflags_word_true_with_spans_false_never_silently_drops_word_boundaries() {
rt::testing::check(|| {
let none: Option<u64> = None;
let wf: MatchFlags = MatchFlags { fold: false, word: true, spans: false, pike_spans: false, crlf: false, ascii_fold: false, anchor_hit: u64::MAX };
let d: Vec<u8> = text("foobar\nfoo bar\n");
// Literal
let lit_n: Vec<u8> = text("foo");
let r_lit: Scan = scan_literal(&d, &lit_n, wf, none);
assert!(r_lit.lines.len() == 1 && r_lit.lines[0].number == 2 && r_lit.lines[0].matches.is_empty());
// Alternation (each & dispatch)
let small: AltPlan = AltPlan::build(&vec![text("foo"), text("foo-")], false);
let d_alt: Vec<u8> = text("xfoo-bar\nfoo-bar\n");
let r_sm: Scan = scan_alternation_plan(&d_alt, &small, wf, none);
assert!(r_sm.lines.len() == 1 && r_sm.lines[0].number == 2 && r_sm.lines[0].matches.is_empty());
let big: AltPlan = AltPlan::build(&vec![text("foo"), text("foo-"), text("qux"), text("quux")], false);
let r_bg: Scan = scan_alternation_plan(&d_alt, &big, wf, none);
assert!(r_bg.lines.len() == 1 && r_bg.lines[0].number == 2 && r_bg.lines[0].matches.is_empty());
// Regex prefix, prefilter, lines, and all (whole-word boundaries compiled via Matcher.compile_with_unicode)
let m_pre: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("foo[0-9]*", &heme_regex::ascii(), heme_regex::CompileOptions { word: true, unicode: true, ucp: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let r_pre: Scan = scan_regex_prefix(&d, &m_pre, &None, &lit_n, false, wf, none);
assert!(r_pre.lines.len() == 1 && r_pre.lines[0].number == 2 && r_pre.lines[0].matches.is_empty());
let m_pf: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("[0-9]{4}-[0-9]{2}-[0-9]{2}", &heme_regex::ascii(), heme_regex::CompileOptions { word: true, unicode: true, ucp: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let d_pf: Vec<u8> = text("x2026-01-01y\n 2026-01-02 \n");
let r_pf: Scan = scan_regex_prefilter(&d_pf, &m_pf, &None, m_pf.prefilter(), wf, none);
assert!(r_pf.lines.len() == 1 && r_pf.lines[0].number == 2 && r_pf.lines[0].matches.is_empty());
let m_ln: heme_regex::Matcher = heme_regex::Matcher::compile_with_unicode("foo[0-9]*|baz[0-9]*", &heme_regex::ascii(), heme_regex::CompileOptions { word: true, unicode: true, ucp: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let r_ln: Scan = scan_regex_lines(&d, &m_ln, &None, &vec![text("foo"), text("baz")], &None, false, wf, none);
assert!(r_ln.lines.len() == 1 && r_ln.lines[0].number == 2 && r_ln.lines[0].matches.is_empty());
let r_all: Scan = scan_regex_all(&d, &m_pre, &None, wf, none);
assert!(r_all.lines.len() == 1 && r_all.lines[0].number == 2 && r_all.lines[0].matches.is_empty());
Ok(())
});
}

#[test]
fn colors_consumes_its_argument_and_rejects_unknown_colors_prefixes() {
rt::testing::check(|| {
let eq_argv: Vec<Str> = vec![Str::lit("--colors=match:fg:red"), Str::lit("needle"), Str::lit("a.txt")];
let eq_opts: Options = parse_argv(&eq_argv)?;
assert!(eq_opts.patterns.len() == 1 && eq_opts.patterns[0] == "needle");
assert!(eq_opts.roots.len() == 1 && root_is(&eq_opts, 0, "a.txt"));
let sp_argv: Vec<Str> = vec![Str::lit("--colors"), Str::lit("match:fg:red"), Str::lit("needle"), Str::lit("a.txt")];
let sp_opts: Options = parse_argv(&sp_argv)?;
assert!(sp_opts.patterns.len() == 1 && sp_opts.patterns[0] == "needle");
assert!(sp_opts.roots.len() == 1 && root_is(&sp_opts, 0, "a.txt"));
let bp_argv: Vec<Str> = vec![Str::lit("--colorsfoo"), Str::lit("needle")];
let bm_argv: Vec<Str> = vec![Str::lit("--colors")];
let bad_prefix: bool = match 'try_46: {
let _ = match parse_argv(&bp_argv) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
let bad_missing: bool = match 'try_47: {
let _ = match parse_argv(&bm_argv) { Ok(v) => v, Err(e) => break 'try_47 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad_prefix && bad_missing);
Ok(())
});
}

#[test]
fn ctx_with_before_0_emits_matches_and_a_context_without_buffering_lines() {
rt::testing::check(|| {
let mut ctx: Ctx = Ctx::new(0, 1);
let mut out: Bytes = Bytes::new();
let paint: Paint = t_paint("f.txt", ":", false, false, false, true, true);
let mut sub: Vec<Submatch> = Vec::new();
sub.push(Submatch { start: 0, end: 3 });
let l1: Vec<u8> = "skip\n".as_bytes().to_vec();
let l2: Vec<u8> = "hit\n".as_bytes().to_vec();
let l3: Vec<u8> = "after\n".as_bytes().to_vec();
let l4: Vec<u8> = "later\n".as_bytes().to_vec();
Ctx::push_with(&mut ctx, &mut out, &paint, &t_empty_engine(), 1, 0, &l1, false, &Vec::new())?;
Ctx::push_with(&mut ctx, &mut out, &paint, &t_empty_engine(), 2, 5, &l2, true, &sub)?;
Ctx::push_with(&mut ctx, &mut out, &paint, &t_empty_engine(), 3, 9, &l3, false, &Vec::new())?;
Ctx::push_with(&mut ctx, &mut out, &paint, &t_empty_engine(), 4, 15, &l4, false, &Vec::new())?;
assert!(ctx.ring.is_empty() && ctx.count == 0);
Ctx::finish_with(&mut ctx, &mut out, &paint, &t_empty_engine())?;
assert_eq!(&*bytes_to_str(&out)?, "f.txt:2:hit\nf.txt-3-after\n");
Ok(())
});
}

#[test]
fn clustered_short_flags_h_help_v_version_i_no_filename_n_no_line_number_a_line_buffered() {
rt::testing::check(|| {
let fi: Options = argv_opts(&[Str::lit("-Fi"), Str::lit("foo[0]")])?;
assert!(fi.fixed && fi.ignore_case && fi.implicit_root);
let inc: Options = argv_opts(&[Str::lit("-ci"), Str::lit("foo"), Str::lit("dir")])?;
assert!(matches!(inc.mode, Mode::Count) && inc.ignore_case && !inc.implicit_root);
let rn: Options = argv_opts(&[Str::lit("-rn"), Str::lit("foo")])?;
assert!((match &rn.replace {
Some(v) => v == "n",
None => false,
}));
let in_o: Options = argv_opts(&[Str::lit("-in"), Str::lit("foo")])?;
assert!(in_o.ignore_case && in_o.line_number && in_o.explicit_line_number);
let af: Options = argv_opts(&[Str::lit("-aFIN."), Str::lit("foo")])?;
assert!(af.text && af.fixed && !af.with_filename && !af.line_number && af.hidden);
let trail: Options = argv_opts(&[Str::lit("-Fiefoo"), Str::lit("bar")])?;
assert!(trail.fixed && trail.ignore_case && trail.patterns.len() == 1 && trail.patterns[0] == "foo" && trail.roots.len() == 1 && root_is(&trail, 0, "bar"));
let trail_sp: Options = argv_opts(&[Str::lit("-inm"), Str::lit("3"), Str::lit("pat"), Str::lit("-")])?;
assert!(trail_sp.ignore_case && trail_sp.line_number && root_is(&trail_sp, 0, "-"));
assert!((match trail_sp.limit {
Some(v) => v == 3,
None => false,
}));
let lb: Options = argv_opts(&[Str::lit("--line-buffered"), Str::lit("pat")])?;
assert!(matches!(lb.buffer, BufferMode::Line));
let bb: Options = argv_opts(&[Str::lit("--line-buffered"), Str::lit("--block-buffered"), Str::lit("pat")])?;
assert!(matches!(bb.buffer, BufferMode::Block));
let long_flags: Options = argv_opts(&[Str::lit("--text"), Str::lit("--no-filename"), Str::lit("--no-line-number"), Str::lit("pat")])?;
assert!(long_flags.text && !long_flags.with_filename && !long_flags.line_number);
let dash_last: Options = argv_opts(&[Str::lit("-I"), Str::lit("-H"), Str::lit("-N"), Str::lit("-n"), Str::lit("pat")])?;
assert!(dash_last.with_filename && dash_last.line_number);
let h_short: bool = match 'try_48: {
let _ = match argv_opts(&[Str::lit("-h")]) { Ok(v) => v, Err(e) => break 'try_48 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Help) => true, Err(Fault::Usage(..) | Fault::Version | Fault::TypeList) => false, };
let h_long: bool = match 'try_49: {
let _ = match argv_opts(&[Str::lit("--help")]) { Ok(v) => v, Err(e) => break 'try_49 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Help) => true, Err(Fault::Usage(..) | Fault::Version | Fault::TypeList) => false, };
let v_short: bool = match 'try_50: {
let _ = match argv_opts(&[Str::lit("-V")]) { Ok(v) => v, Err(e) => break 'try_50 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Version) => true, Err(Fault::Usage(..) | Fault::Help | Fault::TypeList) => false, };
let v_long: bool = match 'try_51: {
let _ = match argv_opts(&[Str::lit("--version")]) { Ok(v) => v, Err(e) => break 'try_51 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Version) => true, Err(Fault::Usage(..) | Fault::Help | Fault::TypeList) => false, };
assert!(h_short && h_long && v_short && v_long);
assert_eq!(&*t_dp(b"./src/a.blood", true), "src/a.blood");
assert_eq!(&*t_dp(b"./src/a.blood", false), "./src/a.blood");
assert_eq!(&*t_dp(b"plain.blood", true), "plain.blood");
assert_eq!(&*whole_out("alpha\nbeta\n", &argv_opts(&[Str::lit("-I"), Str::lit("beta")])?)?, "2:beta\n");
assert_eq!(&*whole_out("alpha\nbeta\n", &argv_opts(&[Str::lit("-N"), Str::lit("beta")])?)?, "a.txt:beta\n");
assert_eq!(&*whole_out("alpha\nbeta\n", &argv_opts(&[Str::lit("-IN"), Str::lit("beta")])?)?, "beta\n");
assert_eq!(&*whole_out("alpha\nbeta\n", &argv_opts(&[Str::lit("-Ic"), Str::lit("beta")])?)?, "1\n");
Ok(())
});
}

#[test]
fn json_line_record_emits_rfc_4648_base64_bytes_object_for_invalid_utf_8() {
rt::testing::check(|| {
let raw: Vec<u8> = vec![255, 32, 32, 32, 102, 111, 111, 10];
let subs: Vec<Submatch> = vec![Submatch { start: 4, end: 7 }];
let mut out: Bytes = Bytes::new();
json_line_record(&mut out, b"bad.txt", true, 1, 0, &raw, &subs, LineKind::Match, &None, &t_empty_engine());
let js: Str = bytes_to_str(&out)?;
assert!(js.contains("\"lines\":{\"bytes\":\"/yAgIGZvbwo=\"}"));
assert!(js.contains("\"match\":{\"text\":\"foo\"}"));
assert!(js.contains("\"start\":4,\"end\":7"));
assert!(!js.contains("<non-utf8>"));
Ok(())
});
}

#[test]
fn has_empty_with_non_empty_literal_preserves_non_empty_spans_under_o_color_and_json() {
rt::testing::check(|| {
let o_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("-F"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::new()])?;
assert_eq!(&*whole_out("foo\nbar\nafoob\n", &o_only)?, "a.txt:1:foo\na.txt:2:\na.txt:2:\na.txt:2:\na.txt:2:\na.txt:3:\na.txt:3:foo\na.txt:3:\n");
let o_emp_first: Options = argv_opts(&[Str::lit("-o"), Str::lit("-F"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("foo")])?;
assert_eq!(&*whole_out("foo\n", &o_emp_first)?, "a.txt:1:\na.txt:1:\na.txt:1:\na.txt:1:\n");
let o_col: Options = argv_opts(&[Str::lit("-F"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::new()])?;
let colored: Str = whole_out_color("foo\nbar\n", &o_col, true)?;
assert!(colored.contains(&*rt::text(&[&ANSI_MATCH, &"foo", &ANSI_RESET])));
let o_js: Options = argv_opts(&[Str::lit("--json"), Str::lit("-F"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::new()])?;
let js: Str = whole_out("foo\nbar\n", &o_js)?;
assert!(js.contains("\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3"));
Ok(())
});
}

#[test]
fn regex_matches_valid_utf_8_spans_on_lines_with_invalid_utf_8_across_default_o_c_w_v_and_json() {
rt::testing::check(|| {
let mut raw: Bytes = Bytes::new();
rt::push_byte(&mut raw, 0xff);
rt::push_bytes(&mut raw, " caf\u{e9} ".as_bytes());
rt::push_byte(&mut raw, 0xfe);
rt::push_bytes(&mut raw, " caf\u{e9}s\n".as_bytes());
rt::push_bytes(&mut raw, "plain ".as_bytes());
rt::push_byte(&mut raw, 0x80);
rt::push_bytes(&mut raw, "\n".as_bytes());
rt::push_bytes(&mut raw, "2026-12-07 ".as_bytes());
rt::push_byte(&mut raw, 0xff);
rt::push_byte(&mut raw, 10);
let d = &raw[..];
// Leading-literal prefix path (`caf\w+`) with invalid UTF-8 BEFORE the match.
let o_only: Options = argv_opts(&[Str::lit("-o"), Str::lit("caf\\w+")])?;
let e_caf: Engine = Engine::new(&o_only)?;
let mut out_o: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"bad.txt", &o_only, &e_caf, false, d, BinaryCheck::Checked, &mut out_o, &mut ctx, &make_paint(b"bad.txt", &o_only, false, file_shape(&o_only)), file_shape(&o_only))?;
assert_eq!(&*bytes_to_str(&out_o)?, "bad.txt:1:caf\u{e9}\nbad.txt:1:caf\u{e9}s\n");
// `-c` (zero-alloc count_regex_prefix) and `-v` (invert) agree on count.
let o_cnt: Options = argv_opts(&[Str::lit("-c"), Str::lit("caf\\w+")])?;
assert_eq!(count_block(d, &o_cnt, &e_caf, None)?, 1);
let o_inv: Options = argv_opts(&[Str::lit("-c"), Str::lit("-v"), Str::lit("caf\\w+")])?;
assert_eq!(count_block(d, &o_inv, &e_caf, None)?, 2);
// `-w` on a line containing invalid UTF-8.
let o_word: Options = argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("caf\\w+")])?;
let e_word: Engine = Engine::new(&o_word)?;
let s_word: Scan = scan_block(d, &o_word, &e_word, None, true)?;
assert!(s_word.lines.len() == 1 && s_word.lines[0].matches.len() == 2);
// `--json` emits base64 `bytes` for the invalid line and valid UTF-8 submatch `text`.
let o_json: Options = argv_opts(&[Str::lit("--json"), Str::lit("2026-12-\\d+")])?;
let e_date: Engine = Engine::new(&o_json)?;
let mut out_j: Bytes = Bytes::new();
let _ = search_slice(b"bad.txt", &o_json, &e_date, false, d, BinaryCheck::Checked, &mut out_j, &mut ctx, &make_paint(b"bad.txt", &o_json, false, file_shape(&o_json)), file_shape(&o_json))?;
let js: Str = bytes_to_str(&out_j)?;
assert!(js.contains("\"bytes\":\"MjAyNi0xMi0wNyD/Cg==\""));
assert!(js.contains("\"match\":{\"text\":\"2026-12-07\"}"));
assert!(js.contains("\"start\":0,\"end\":10"));
Ok(())
});
}

#[test]
fn regex_w_covers_unicode_words_non_word_edges_invalid_utf_8_o_c_and_json() {
rt::testing::check(|| {
assert_eq!(&*whole_out("xx café! yy\ncaféx\nécafé\n", &argv_opts(&[Str::lit("-w"), Str::lit("caf[éè]")])?)?, "a.txt:1:xx café! yy\n");
assert_eq!(&*whole_out("éfoo\nfooé\n—foo—\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("fo[o0]")])?)?, "a.txt:3:foo\n");
assert_eq!(&*whole_out("foo- bar\nfoo-bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("fo[o]-")])?)?, "a.txt:1:foo-\n");
assert_eq!(&*whole_out("xx café!\ncafé!\ncaféx\n", &argv_opts(&[Str::lit("-w"), Str::lit("-c"), Str::lit("caf[éè]")])?)?, "a.txt:2\n");
let j: Str = whole_out("éfoo foo- bar\n", &argv_opts(&[Str::lit("-w"), Str::lit("--json"), Str::lit("fo[o]-?")])?)?;
assert!(j.contains("\"text\":\"foo-\""));
assert!(j.contains("\"start\":6,\"end\":10"));
// Whole-word `-w` requires valid UTF-8 non-word scalars or BOF/EOF on both sides (matching `rg 16.0.0`),
// while explicit `\b` still treats invalid UTF-8 as non-word and `-P -w` uses `(?<!\w)...(?!\w)`.
let mut bad: Vec<u8> = Vec::new();
bad.push(0xff);
for &b in "foo".as_bytes().to_vec().iter() {
bad.push(b);
}
bad.push(0xff);
bad.push(10);
bad.push(97);
bad.push(0xff);
for &b in "foo".as_bytes().to_vec().iter() {
bad.push(b);
}
bad.push(10);
bad.push(97);
for &b in "foo".as_bytes().to_vec().iter() {
bad.push(b);
}
bad.push(10);
bad.push(97);
bad.push(0xff);
bad.push(32);
for &b in "foo".as_bytes().to_vec().iter() {
bad.push(b);
}
bad.push(10);
let o_w: Options = argv_opts(&[Str::lit("-w"), Str::lit("-o"), Str::lit("fo[o]")])?;
let e_w: Engine = Engine::new(&o_w)?;
let sc: Scan = scan_block(&bad, &o_w, &e_w, None, true)?;
assert_eq!(sc.lines.len() as u64, 1);
assert!(sc.lines[0].number == 4 && sc.lines[0].matches[0].start == 3 && sc.lines[0].matches[0].end == 6);
let o_pw: Options = argv_opts(&[Str::lit("-P"), Str::lit("-w"), Str::lit("-o"), Str::lit("fo[o]")])?;
let sc_pw: Scan = scan_block(&bad, &o_pw, &Engine::new(&o_pw)?, None, true)?;
assert_eq!(sc_pw.lines.len() as u64, 3);
Ok(())
});
}

#[test]
fn apply_output_defaults_matches_rg_tty_pipe_single_file_heading_and_column_rules() {
rt::testing::check(|| {
// Piped multi-file: path on, line numbers off, heading off.
let mut pm: Options = argv_opts(&[Str::lit("pat"), Str::lit("dir")])?;
apply_output_defaults(&mut pm, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert!(pm.with_filename && !pm.line_number && !pm.heading);
// Piped single-file: path off, line numbers off, heading off.
let mut ps: Options = argv_opts(&[Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut ps, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert!(!ps.with_filename && !ps.line_number && !ps.heading);
// TTY multi-file: path on, line numbers on, heading on.
let mut tm: Options = argv_opts(&[Str::lit("pat"), Str::lit("dir")])?;
apply_output_defaults(&mut tm, OutputEnv { stdout_tty: true, single_file: false, sole_stdin: false });
assert!(tm.with_filename && tm.line_number && tm.heading);
// TTY single-file: path off, line numbers on, heading off.
let mut ts: Options = argv_opts(&[Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut ts, OutputEnv { stdout_tty: true, single_file: true, sole_stdin: false });
assert!(!ts.with_filename && ts.line_number && !ts.heading);
// Explicit overrides always win.
let mut ov: Options = argv_opts(&[Str::lit("-H"), Str::lit("-n"), Str::lit("--no-heading"), Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut ov, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert!(ov.with_filename && ov.line_number && !ov.heading);
let mut hd: Options = argv_opts(&[Str::lit("--heading"), Str::lit("pat"), Str::lit("dir")])?;
apply_output_defaults(&mut hd, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert!(hd.with_filename && !hd.line_number && hd.heading);
// --column implies -n unless -N was passed in either order.
let mut col: Options = argv_opts(&[Str::lit("--column"), Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut col, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert!(col.line_number);
let mut col_n1: Options = argv_opts(&[Str::lit("--column"), Str::lit("-N"), Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut col_n1, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert!(!col_n1.line_number);
let mut col_n2: Options = argv_opts(&[Str::lit("-N"), Str::lit("--column"), Str::lit("pat"), Str::lit("one.txt")])?;
apply_output_defaults(&mut col_n2, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
assert!(!col_n2.line_number);
Ok(())
});
}

#[test]
fn unknown_flags_and_missing_invalid_values_name_the_exact_flag() {
rt::testing::check(|| {
assert_eq!(&*usage_msg(&vec![Str::lit("--no-such-flag"), Str::lit("pat")]), "hgrep: unrecognized flag '--no-such-flag'");
assert_eq!(&*usage_msg(&vec![Str::lit("--bogus=123"), Str::lit("pat")]), "hgrep: unrecognized flag '--bogus'");
assert_eq!(&*usage_msg(&vec![Str::lit("-Z"), Str::lit("pat")]), "hgrep: unrecognized flag '-Z'");
assert_eq!(&*usage_msg(&vec![Str::lit("-iZ"), Str::lit("pat")]), "hgrep: unrecognized flag '-Z'");
assert_eq!(&*usage_msg(&vec![Str::lit("-r")]), "hgrep: flag '-r' requires a value");
assert_eq!(&*usage_msg(&vec![Str::lit("--replace")]), "hgrep: flag '--replace' requires a value");
assert_eq!(&*usage_msg(&vec![Str::lit("--after-context")]), "hgrep: flag '--after-context' requires a value");
assert!(usage_msg(&vec![Str::lit("-m"), Str::lit("abc"), Str::lit("pat")]).contains("'-m'"));
assert!(usage_msg(&vec![Str::lit("--color"), Str::lit("purple"), Str::lit("pat")]).contains("purple"));
Ok(())
});
}

#[test]
fn r_and_replace_expand_literal_0_captures_o_c_color_and_json() {
rt::testing::check(|| {
assert_eq!(&*whole_out("alpha\nfoo bar foo\nbaz\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$0]"), Str::lit("foo")])?)?, "a.txt:2:[foo] bar [foo]\n");
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("--replace=[${0}]"), Str::lit("foo")])?)?, "a.txt:1:[foo] bar [foo]\n");
assert_eq!(&*whole_out("foo bar\n", &argv_opts(&[Str::lit("-r"), Str::lit("$$"), Str::lit("foo")])?)?, "a.txt:1:$ bar\n");
assert_eq!(&*whole_out("foo bar\n", &argv_opts(&[Str::lit("-r"), Str::new(), Str::lit("foo")])?)?, "a.txt:1: bar\n");
assert_eq!(&*whole_out("foo bar\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1][$9]"), Str::lit("foo")])?)?, "a.txt:1:[][] bar\n");
assert_eq!(&*whole_out("foo bar\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1]"), Str::lit("f(oo)")])?)?, "a.txt:1:[oo] bar\n");
assert_eq!(&*whole_out("2026-12\n", &argv_opts(&[Str::lit("-r"), Str::lit("${m}/${y}"), Str::lit("(?P<y>[0-9]{4})-(?P<m>[0-9]{2})")])?)?, "a.txt:1:12/2026\n");
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("-o"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("foo")])?)?, "a.txt:1:[foo]\na.txt:1:[foo]\n");
assert_eq!(&*whole_out("foo\nbaz\n", &argv_opts(&[Str::lit("-r"), Str::lit("X"), Str::lit("-A1"), Str::lit("foo")])?)?, "a.txt:1:X\na.txt-2-baz\n");
let col_out: Str = whole_out_color("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("foo")])?, true)?;
assert_eq!(&*col_out, "\x1b[0m\x1b[1m\x1b[31m[foo]\x1b[0m\n");
let js_out: Str = whole_out("foo\n", &argv_opts(&[Str::lit("--json"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("foo")])?)?;
assert!(js_out.contains("\"replacement\":{\"text\":\"[foo]\"}"));
Ok(())
});
}

#[test]
fn r_leftmost_first_regex_replacement_and_non_utf_8_capture_preservation_match_rg_15_2_0() {
rt::testing::check(|| {
// 1. Alternation divergence: (a*|b) on "aba\n", (a|ab) on "ab\n", unparenthesized a|ab, and leading-literal foo(a|ab).
assert_eq!(&*whole_out("aba\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a*|b)")])?)?, "a.txt:1:[a]b[a]\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|ab)")])?)?, "a.txt:1:[a]b\n");
assert_eq!(&*whole_out("abab\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|ab)")])?)?, "a.txt:1:[a]b[a]b\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$0]"), Str::lit("a|ab")])?)?, "a.txt:1:[a]b\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$0]"), Str::lit("-e"), Str::lit("a"), Str::lit("-e"), Str::lit("ab")])?)?, "a.txt:1:[a]b\n");
assert_eq!(&*whole_out("a.bc\n", &argv_opts(&[Str::lit("-F"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-e"), Str::lit("a.b"), Str::lit("-e"), Str::lit("a.bc")])?)?, "a.txt:1:[a.b]c\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-F"), Str::lit("-r"), Str::lit("X"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("a")])?)?, "a.txt:1:XaXbX\n");
assert_eq!(&*whole_out("xx fooab yy\n", &argv_opts(&[Str::lit("-r"), Str::lit("[$1]"), Str::lit("foo(a|ab)")])?)?, "a.txt:1:xx [a]b yy\n");
assert_eq!(&*whole_out("aba\n", &argv_opts(&[Str::lit("-o"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a*|b)")])?)?, "a.txt:1:[a]\na.txt:1:[a]\n");
assert_eq!(&*whole_out("ab\n", &argv_opts(&[Str::lit("-o"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|ab)")])?)?, "a.txt:1:[a]\n");
let js_ab: Str = whole_out("ab\n", &argv_opts(&[Str::lit("--json"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|ab)")])?)?;
assert!(js_ab.contains("\"match\":{\"text\":\"a\"},\"replacement\":{\"text\":\"[a]\"},\"start\":0,\"end\":1"));
assert!(js_ab.contains("\"matches\":1"));
// 2. Non-UTF-8 line preserves numbered ($1) and named (${x}) captures across plain, -o, and --json.
let mut raw: Bytes = Bytes::new();
rt::push_byte(&mut raw, b'a');
rt::push_byte(&mut raw, 0xff);
rt::push_byte(&mut raw, b'b');
rt::push_byte(&mut raw, NL);
let d = &raw[..];
let o_num: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|b)")])?;
let e_num: Engine = Engine::new(&o_num)?;
let mut out_num: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let _ = search_slice(b"bad.txt", &o_num, &e_num, false, d, BinaryCheck::Checked, &mut out_num, &mut ctx, &make_paint(b"bad.txt", &o_num, false, file_shape(&o_num)), file_shape(&o_num))?;
let v_num = &out_num[..];
assert!(v_num.len() == 8 && v_num[0] == b'[' && v_num[1] == b'a' && v_num[2] == b']' && v_num[3] == 0xff && v_num[4] == b'[' && v_num[5] == b'b' && v_num[6] == b']' && v_num[7] == NL);
let o_nam: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("-r"), Str::lit("[${x}]"), Str::lit("(?P<x>a|b)")])?;
let e_nam: Engine = Engine::new(&o_nam)?;
let mut out_nam: Bytes = Bytes::new();
let _ = search_slice(b"bad.txt", &o_nam, &e_nam, false, d, BinaryCheck::Checked, &mut out_nam, &mut ctx, &make_paint(b"bad.txt", &o_nam, false, file_shape(&o_nam)), file_shape(&o_nam))?;
assert_eq!(&*bytes_to_str(&out_nam)?, "[a]\n[b]\n");
let o_js: Options = argv_opts(&[Str::lit("--json"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a|b)")])?;
let e_js: Engine = Engine::new(&o_js)?;
let mut out_js: Bytes = Bytes::new();
let _ = search_slice(b"bad.txt", &o_js, &e_js, false, d, BinaryCheck::Checked, &mut out_js, &mut ctx, &make_paint(b"bad.txt", &o_js, false, file_shape(&o_js)), file_shape(&o_js))?;
let js_bad: Str = bytes_to_str(&out_js)?;
assert!(js_bad.contains("\"bytes\":\"Yf9iCg==\""));
assert!(js_bad.contains("\"replacement\":{\"text\":\"[a]\"}"));
assert!(js_bad.contains("\"replacement\":{\"text\":\"[b]\"}"));
Ok(())
});
}

#[test]
fn rg_15_2_0_parity_c_v_o_empty_pattern_spans_0_heading_m_o_00_00_and_z_y_y_refusal() {
rt::testing::check(|| {
// 1. -c -v -o and --count-matches -v -o return inverted matched line count.
assert_eq!(&*whole_out("a\nfoo\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("-v"), Str::lit("-o"), Str::lit("foo")])?)?, "2\n");
assert_eq!(&*whole_out("a\nfoo foo\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("--count-matches"), Str::lit("-v"), Str::lit("-o"), Str::lit("foo")])?)?, "2\n");
// 2. Empty pattern "" steps byte boundaries (0..=len) matching rg 16.0.0 when spans are collected.
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("--count-matches"), Str::new()])?)?, "4\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-F"), Str::lit("--count-matches"), Str::new()])?)?, "4\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("-o"), Str::new()])?)?, "4\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("X"), Str::new()])?)?, "XaXbXcX\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("X"), Str::new()])?)?, "XaXbXcX\n");
assert_eq!(&*whole_out("aé\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("-b"), Str::new()])?)?, "0:\n1:\n2:\n3:\n");
assert_eq!(&*whole_out("aé\n", &argv_opts(&[Str::lit("-I"), Str::lit("--count-matches"), Str::new()])?)?, "4\n");
assert_eq!(&*whole_out("\n", &argv_opts(&[Str::lit("-I"), Str::lit("--count-matches"), Str::new()])?)?, "1\n");
assert_eq!(&*whole_out("\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("X"), Str::new()])?)?, "X\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("--column"), Str::lit("-b"), Str::lit("-o"), Str::new()])?)?, "1:1:0:\n1:2:1:\n1:3:2:\n1:4:3:\n");
// 3. -0 with --heading emits NUL-terminated file heading once per file + blank line between files (matching rg 15.2.0).
let o_nh: Options = argv_opts(&[Str::lit("-0"), Str::lit("--heading"), Str::lit("-n"), Str::lit("foo")])?;
let e_nh: Engine = Engine::new(&o_nh)?;
let s_nh: Shape = file_shape(&o_nh);
let mut sink_nh: Bytes = Bytes::new();
let mut ctx_nh: Ctx = Ctx::new(0, 0);
let f1: Vec<u8> = text("foo 1\nbar\nfoo 2\n");
let f2: Vec<u8> = text("foo 3\n");
let _ = search_slice(b"a.txt", &o_nh, &e_nh, false, &f1, BinaryCheck::Checked, &mut sink_nh, &mut ctx_nh, &make_paint(b"a.txt", &o_nh, false, s_nh), s_nh)?;
let _ = search_slice(b"b.txt", &o_nh, &e_nh, false, &f2, BinaryCheck::Checked, &mut sink_nh, &mut ctx_nh, &make_paint(b"b.txt", &o_nh, false, s_nh), s_nh)?;
let mut want_nh: Bytes = Bytes::new();
rt::push_bytes(&mut want_nh, "a.txt".as_bytes());
rt::push_byte(&mut want_nh, 0);
rt::push_bytes(&mut want_nh, "1:foo 1\n3:foo 2\n\nb.txt".as_bytes());
rt::push_byte(&mut want_nh, 0);
rt::push_bytes(&mut want_nh, "1:foo 3\n".as_bytes());
assert!(&sink_nh == &want_nh);
// 4. -M -o checks each printed span (or replaced span) against max_columns.
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("2"), Str::lit("-o"), Str::lit("foo")])?)?, "[Omitted long matching line]\n");
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("5"), Str::lit("-o"), Str::lit("foo")])?)?, "foo\nfoo\n");
assert_eq!(&*whole_out("foo bar foobar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-M"), Str::lit("5"), Str::lit("-n"), Str::lit("--column"), Str::lit("-b"), Str::lit("-o"), Str::lit("foo\\w*")])?)?, "1:1:0:foo\n1:9:8:[Omitted long matching line]\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("4"), Str::lit("-o"), Str::lit("-r"), Str::lit("12345"), Str::lit("foo")])?)?, "[Omitted long matching line]\n");
assert_eq!(&*whole_out("foobar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("4"), Str::lit("-o"), Str::lit("-r"), Str::lit("x"), Str::lit("foobar")])?)?, "x\n");
assert_eq!(&*whole_out("foobar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("4"), Str::lit("-r"), Str::lit("x"), Str::lit("foobar")])?)?, "x\n");
// 5. Literal and regex -r '$00' / '${00}' expand group 0 via pkg/regex expand_template_into.
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("$00"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("${00}"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("$00"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("${00}"), Str::lit("foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("$0a"), Str::lit("foo")])?)?, "\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-r"), Str::lit("${}"), Str::lit("foo")])?)?, "${}\n");
// 6. \A and \z are supported; \Z, \y, and \Y are refused.
assert_eq!(&*whole_out("foo\nbar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("\\Afoo\\z")])?)?, "foo\n");
let o_bad_z: Options = argv_opts(&[Str::lit("foo\\Z")])?;
let o_bad_y: Options = argv_opts(&[Str::lit("\\yfoo")])?;
let o_bad_yy: Options = argv_opts(&[Str::lit("\\Yfoo")])?;
assert!((match 'try_56: {
let _ = match Engine::new(&o_bad_z) { Ok(v) => v, Err(e) => break 'try_56 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!((match 'try_57: {
let _ = match Engine::new(&o_bad_y) { Ok(v) => v, Err(e) => break 'try_57 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
assert!((match 'try_58: {
let _ = match Engine::new(&o_bad_yy) { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
Ok(())
});
}

#[test]
fn torture_test_fixes_utf_8_escape_regex_leftmost_first_empty_alt_m_terminator_color_merge_eof_empty_step_cli_validation() {
rt::testing::check(|| {
// 1. P0 Panic #1: escape_regex must not trap on non-ASCII UTF-8 bytes under -F -x and -F -e ... -r.
assert_eq!(&*whole_out("café\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-x"), Str::lit("café")])?)?, "café\n");
assert_eq!(&*whole_out("café.1\ncaféX1\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-x"), Str::lit("café.1")])?)?, "café.1\n");
assert_eq!(&*whole_out("café\nbar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-e"), Str::lit("café"), Str::lit("-e"), Str::lit("bar"), Str::lit("-r"), Str::lit("X")])?)?, "X\nX\n");
// 3. Multi-literal leftmost-first tie-breaking (both small <= 3 and SlimTeddy >= 4).
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo|foo bar")])?)?, "foo\nfoo\n");
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo bar|foo")])?)?, "foo bar\nfoo\n");
assert_eq!(&*whole_out("foo bar baz\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("foo|foo bar|baz|qux|quux|zap")])?)?, "foo\nbaz\n");
assert_eq!(&*whole_out("foo bar foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::lit("foo bar")])?)?, "foo\nfoo\n");
// 4. Empty + non-empty literal alternation branch order & shadowing.
assert_eq!(&*whole_out("afoob\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("b")])?)?, "\nfoo\n\n");
assert_eq!(&*whole_out("afoob\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-e"), Str::lit("b"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("foo")])?)?, "\n\n\n\nb\n");
assert_eq!(&*whole_out("afoob", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::new()])?)?, "\nfoo\n");
assert_eq!(&*whole_out("foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-F"), Str::lit("-o"), Str::lit("-w"), Str::lit("-e"), Str::new(), Str::lit("-e"), Str::lit("foo")])?)?, "foo\n");
// 6. -M / --max-columns includes trailing \n / \r\n in line length.
assert_eq!(&*whole_out("12345\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("5"), Str::lit("1")])?)?, "[Omitted long matching line]\n");
assert_eq!(&*whole_out("12345\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("6"), Str::lit("1")])?)?, "12345\n");
assert_eq!(&*whole_out("12345", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("5"), Str::lit("1")])?)?, "12345\n");
assert_eq!(&*whole_out("12345\r\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("6"), Str::lit("1")])?)?, "[Omitted long matching line]\n");
assert_eq!(&*whole_out("12345\r\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("7"), Str::lit("1")])?)?, "12345\r\n");
assert_eq!(&*whole_out("12345\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("5"), Str::lit("-r"), Str::lit("12345"), Str::lit("12345")])?)?, "[Omitted long line with 1 matches]\n");
assert_eq!(&*whole_out("12345\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("6"), Str::lit("-r"), Str::lit("12345"), Str::lit("12345")])?)?, "12345\n");
// 8. AnchorWindow soundness on > 1 KiB single line (including overlapping greedy NEEDLE runs).
let mut big_line: Bytes = Bytes::with_capacity(4200);
for _i in 0u64..4000 {
rt::push_byte(&mut big_line, 97);
}
rt::push_bytes(&mut big_line, "FOO_123NEEDLEbarXNEEDLENEEDLEz\n".as_bytes());
let big_str: Str = bytes_to_str(&big_line)?;
assert_eq!(&*whole_out(&big_str, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("[A-Z0-9_]+NEEDLE")])?)?, "FOO_123NEEDLE\nXNEEDLENEEDLE\n");
// 11. --color=always adjacent span merge (plain and -r) & empty-match EOF without trailing \n.
assert_eq!(&*whole_out_color("quxqux\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("qux")])?, true)?, &*rt::text(&[&ANSI_MATCH, &"quxqux", &ANSI_RESET, &"\n"]));
assert_eq!(&*whole_out_color("quxqux\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("XY"), Str::lit("qux")])?, true)?, &*rt::text(&[&ANSI_MATCH, &"XYXY", &ANSI_RESET, &"\n"]));
assert_eq!(&*whole_out("abc", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::new()])?)?, "\n\n\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::new()])?)?, "\n\n\n\n");
assert_eq!(&*whole_out("abc", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("a*")])?)?, "a\n\n");
assert_eq!(&*whole_out("abc", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("$")])?)?, "abc\n");
assert_eq!(&*whole_out("abc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("$")])?)?, "\n");
assert_eq!(&*whole_out("abc", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--count-matches"), Str::lit("$")])?)?, "1\n");
assert_eq!(&*whole_out("abc", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("X"), Str::new()])?)?, "XaXbXc\n");
// 12. CLI validation: overflow, leading +, empty --colors, invalid -g globs, strerror format, --help.
assert!((match 'try_60: {
let _ = match argv_opts(&[Str::lit("-j"), Str::lit("99999999999999999999"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_60 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_61: {
let _ = match argv_opts(&[Str::lit("--colors="), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_61 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_62: {
let _ = match argv_opts(&[Str::lit("--colors"), Str::new(), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_62 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_63: {
let _ = match argv_opts(&[Str::lit("-g"), Str::lit("[z-a]"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_63 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_64: {
let _ = match argv_opts(&[Str::lit("-g"), Str::lit("[unclosed"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_64 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_65: {
let _ = match argv_opts(&[Str::lit("-g"), Str::lit("{a,b"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_65 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_66: {
let _ = match argv_opts(&[Str::lit("-g"), Str::lit("a,b}"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_66 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert!((match 'try_67: {
let _ = match argv_opts(&[Str::lit("-g"), Str::lit("foo\\"), Str::lit("a")]) { Ok(v) => v, Err(e) => break 'try_67 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, }));
assert_eq!(argv_opts(&[Str::lit("-g"), Str::lit("[]a]"), Str::lit("-g"), Str::lit("[a-]"), Str::lit("-g"), Str::lit("[-a]"), Str::lit("-g"), Str::new(), Str::lit("a")])?.globs.len() as u64, 4);
assert!(fmt_errno_msg(b"/x", libc::EACCES).starts_with("hgrep: /x: "));
assert!(!fmt_errno_msg(b"/x", libc::EACCES).contains("errno "));
assert!(HELP_TEXT.contains("never, always, auto, or ansi"));
assert!(HELP_TEXT.contains("-uuu binary"));
Ok(())
});
}

#[test]
fn regression_t_type_t_type_not_type_list_and_streaming_v_invert_parity() {
rt::testing::check(|| {
let tl_err: bool = match 'try_68: {
let _ = match argv_opts(&[Str::lit("--type-list")]) { Ok(v) => v, Err(e) => break 'try_68 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::TypeList) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::Usage(..)) => false, };
assert!(tl_err);
let tl: Str = format_type_list();
assert!(tl.contains("blood: *.blood") && tl.contains("rust: *.rs") && tl.contains("ts: *.cts, *.mts, *.ts, *.tsx"));
let bad_t: bool = match 'try_69: {
let _ = match argv_opts(&[Str::lit("-t"), Str::lit("not_a_real_type_xyz"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'try_69 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help) => false, Err(Fault::Version) => false, Err(Fault::TypeList) => false, };
assert!(bad_t);
{
let _layer_71 = rt::tasks::deterministic();
let _layer_72 = rt::sys::SystemFs::provide();
let _layer_73 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_types")?;
let end_70__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_70: {
rt::Flow::Value({
match rt::sys::fs::write(&rt::path::join(&root, "a.rs"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&rt::path::join(&root, "b.blood"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&rt::path::join(&root, "c.py"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&rt::path::join(&root, "d.h"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&rt::path::join(&root, "e.c"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&rt::path::join(&root, "Dockerfile.dev"), &"HIT\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
let (m1, _, _, o1) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("-t"), Str::lit("rs"), Str::lit("-tblood"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
assert!(m1 && o1.contains("a.rs") && o1.contains("b.blood") && !o1.contains("c.py"));
let (m2, _, _, o2) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--type=c"), Str::lit("--type-not=h"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
assert!(m2 && o2.contains("e.c") && !o2.contains("d.h"));
let (m3, _, _, o3) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("-tdocker"), Str::lit("--sort=none"), Str::lit("HIT")]) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) }), false, 2) { Ok(v) => v, Err(e) => break 'defer_70 rt::Flow::Return(Err(e.into())) };
assert!(m3 && o3.contains("Dockerfile.dev") && !o3.contains("a.rs"));
})
};
t_cleanup(&root);
match end_70__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
let mut big_v: Bytes = Bytes::new();
for i in 0u64..40 {
if i % 5 == 0 {
rt::push_bytes(&mut big_v, "plain_row_without_mark_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big_v, i);
rt::push_byte(&mut big_v, 10);
} else if i % 5 == 1 {
rt::push_bytes(&mut big_v, "UPPER_E_ROW_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big_v, i);
rt::push_byte(&mut big_v, 10);
} else {
rt::push_bytes(&mut big_v, "contains_e_here_padding_0123456789_".as_bytes());
rt::bytes::bytes_::push_u64(&mut big_v, i);
rt::push_byte(&mut big_v, 10);
}
}
rt::push_bytes(&mut big_v, "tail_no_nl".as_bytes());
let bv = &big_v[..];
let ov1: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("e")])?;
assert_eq!(count_block(bv, &ov1, &Engine::new(&ov1)?, None)?, 17);
let (hh1, out1) = scan_human_block(bv, b"x", 1, &ov1, &Engine::new(&ov1)?, None, Bytes::new())?;
assert!(hh1.matched_lines == 17 && rt::text::contains(&bytes_to_str(&out1)?, "tail_no_nl\n"));
let ovi: Options = argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-i"), Str::lit("-v"), Str::lit("-m3"), Str::lit("e")])?;
let (hhi, outi) = scan_human_block(bv, b"x", 1, &ovi, &Engine::new(&ovi)?, Some(3), Bytes::new())?;
assert!(hhi.matched_lines == 3 && bytes_to_str(&outi)? == "1:plain_row_without_mark_0\n6:plain_row_without_mark_5\n11:plain_row_without_mark_10\n");
let ovm: Options = argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-v"), Str::lit("contains_e")])?;
let (hhm, _) = scan_human_block(bv, b"x", 1, &ovm, &Engine::new(&ovm)?, None, Bytes::new())?;
assert_eq!(hhm.matched_lines, 17);
Ok(())
});
}

#[test]
fn final_crush_parity_i_literal_fold_a_b_vs_c_m_0_json_json_n_x_foo_w_empty_m_count_v_ctx_i_heading() {
rt::testing::check(|| {
// 1. Hoisted (?i) literal carries `fold: true` across -v, -c, count_block, and scan_human_block.
assert_eq!(&*whole_out("FOO\nbar\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("(?i)foo")])?)?, "bar\n");
assert_eq!(&*whole_out("FOO\nbar\nfoo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("(?i)foo")])?)?, "2\n");
let o_ci: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("(?i)foo")])?;
let d_ci: Vec<u8> = text("FOO\nbar\nfoo\n");
assert_eq!(count_block(&d_ci, &o_ci, &Engine::new(&o_ci)?, None)?, 1);
// 2. -A / -B always override -C regardless of CLI order.
let c_before: Options = argv_opts(&[Str::lit("-C"), Str::lit("3"), Str::lit("-A"), Str::lit("1"), Str::lit("foo")])?;
assert!(c_before.before == 3 && c_before.after == 1);
let c_after: Options = argv_opts(&[Str::lit("-A"), Str::lit("1"), Str::lit("-C"), Str::lit("3"), Str::lit("foo")])?;
assert!(c_after.before == 3 && c_after.after == 1);
let b_after: Options = argv_opts(&[Str::lit("-B"), Str::lit("0"), Str::lit("-C"), Str::lit("2"), Str::lit("foo")])?;
assert!(b_after.before == 0 && b_after.after == 2);
// 3. --json defaults line_number = true and honors -N ("line_number":null).
let j_def: Str = whole_out("foo\n", &argv_opts(&[Str::lit("--json"), Str::lit("foo")])?)?;
assert!(j_def.contains("\"line_number\":1"));
let j_no_ln: Str = whole_out("foo\n", &argv_opts(&[Str::lit("--json"), Str::lit("-N"), Str::lit("foo")])?)?;
assert!(j_no_ln.contains("\"line_number\":null"));
// 4. -x strips redundant top-level ^ / $ anchors per alternation branch.
assert_eq!(&*whole_out("foo\nfoobar\nbar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("^foo")])?)?, "foo\n");
assert_eq!(&*whole_out("foo\nfoobar\nbar\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("-e"), Str::lit("^foo$"), Str::lit("-e"), Str::lit("bar$")])?)?, "foo\nbar\n");
// 5. -w with empty pattern compiles cleanly via Matcher.compile(..., word: true) (matches rg: 0 on "a b", 1 on "a  b").
let o_we: Options = argv_opts(&[Str::lit("-I"), Str::lit("-c"), Str::lit("-w"), Str::new()])?;
let e_we: Engine = Engine::new(&o_we)?;
let d_we0: Vec<u8> = text("a b\n");
let d_we1: Vec<u8> = text("a  b\n");
assert_eq!(count_block(&d_we0, &o_we, &e_we, None)?, 0);
assert_eq!(count_block(&d_we1, &o_we, &e_we, None)?, 1);
// 6. -M omits long matching lines with `[Omitted long line with N matches]` when spans are active.
assert_eq!(&*whole_out("foo foo foo foo foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("10"), Str::lit("--column"), Str::lit("foo")])?)?, "1:[Omitted long line with 5 matches]\n");
assert_eq!(&*whole_out("foo foo foo foo foo\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("10"), Str::lit("foo")])?)?, "[Omitted long matching line]\n");
// 7. -v context lines populate submatches across --json, -o, -r, --color=always, and --column.
assert_eq!(&*whole_out("hello world\nfoo bar baz bar\nline3\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("-o"), Str::lit("-C"), Str::lit("1"), Str::lit("bar")])?)?, "hello world\nbar\nbar\nline3\n");
assert_eq!(&*whole_out("hello world\nfoo bar baz\nline3\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-C"), Str::lit("1"), Str::lit("bar")])?)?, "hello world\nfoo [bar] baz\nline3\n");
assert_eq!(&*whole_out("hello world\nfoo bar baz\nline3\n", &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("-v"), Str::lit("--column"), Str::lit("-C"), Str::lit("1"), Str::lit("bar")])?)?, "1:hello world\n2-5-foo bar baz\n3:line3\n");
let j_vc: Str = whole_out("hello world\nfoo bar baz\nline3\n", &argv_opts(&[Str::lit("--json"), Str::lit("-v"), Str::lit("-C"), Str::lit("1"), Str::lit("bar")])?)?;
assert!(j_vc.contains("\"type\":\"context\"") && j_vc.contains("\"text\":\"bar\""));
// 8. -I --heading still emits blank line separators between files without printing filenames.
let o_ih: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--heading"), Str::lit("foo")])?;
let e_ih: Engine = Engine::new(&o_ih)?;
let s_ih: Shape = file_shape(&o_ih);
let mut sink_ih: Bytes = Bytes::new();
let mut ctx_ih: Ctx = Ctx::new(0, 0);
let f1: Vec<u8> = text("foo 1\n");
let f2: Vec<u8> = text("foo 2\n");
let _ = search_slice(b"a.txt", &o_ih, &e_ih, false, &f1, BinaryCheck::Checked, &mut sink_ih, &mut ctx_ih, &make_paint(b"a.txt", &o_ih, false, s_ih), s_ih)?;
let _ = search_slice(b"b.txt", &o_ih, &e_ih, false, &f2, BinaryCheck::Checked, &mut sink_ih, &mut ctx_ih, &make_paint(b"b.txt", &o_ih, false, s_ih), s_ih)?;
assert_eq!(&*bytes_to_str(&sink_ih)?, "foo 1\n\nfoo 2\n");
Ok(())
});
}

#[test]
fn drop_in_parity_vimgrep_passthru_crlf_stats_and_max_filesize_cli() {
rt::testing::check(|| {
// 1. --vimgrep implies -n, --column, --no-heading, -H and emits one line per match.
let mut o_vg: Options = argv_opts(&[Str::lit("--vimgrep"), Str::lit("foo")])?;
apply_output_defaults(&mut o_vg, OutputEnv { stdout_tty: true, single_file: false, sole_stdin: false });
assert!(o_vg.vimgrep && o_vg.line_number && o_vg.column && !o_vg.heading && o_vg.with_filename);
assert_eq!(&*whole_out("foo bar foo\nno match\nfoo\n", &o_vg)?, "a.txt:1:1:foo bar foo\na.txt:1:9:foo bar foo\na.txt:3:1:foo\n");
let mut o_vg_r: Options = argv_opts(&[Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("XX"), Str::lit("foo")])?;
apply_output_defaults(&mut o_vg_r, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("foo bar foo\n", &o_vg_r)?, "a.txt:1:1:XX bar XX\na.txt:1:8:XX bar XX\n");
let mut o_vg_c: Options = argv_opts(&[Str::lit("--vimgrep"), Str::lit("-C"), Str::lit("1"), Str::lit("baz")])?;
apply_output_defaults(&mut o_vg_c, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("one\nbaz\ntwo\n", &o_vg_c)?, "a.txt-1-one\na.txt:2:1:baz\na.txt-3-two\n");
// 2. --passthru prints every line (matches with ':', non-matches with '-') without '--' separators.
let o_pt: Options = argv_opts(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("foo")])?;
assert_eq!(&*whole_out("a\nfoo\nb\nfoo\nc\n", &o_pt)?, "a.txt-1-a\na.txt:2:foo\na.txt-3-b\na.txt:4:foo\na.txt-5-c\n");
let o_pt_m: Options = argv_opts(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-m"), Str::lit("1"), Str::lit("foo")])?;
assert_eq!(&*whole_out("a\nfoo\nb\nfoo\n", &o_pt_m)?, "a.txt-1-a\na.txt:2:foo\na.txt-3-b\na.txt-4-foo\n");
let o_pt_v: Options = argv_opts(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("foo")])?;
assert_eq!(&*whole_out("a\nfoo\nb\n", &o_pt_v)?, "a.txt:1:a\na.txt-2-foo\na.txt:3:b\n");
// 3. --crlf treats \r\n as terminator for $ and -x while preserving \r\n in output (matching rg).
let crlf_data: Str = Str::lit("alpha\r\nbeta\r\ngamma\r\n");
let o_no_crlf: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("beta$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_no_crlf)?, "");
let o_crlf: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("beta$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf)?, "beta\r\n");
let o_crlf_x: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-x"), Str::lit("-F"), Str::lit("beta")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf_x)?, "beta\r\n");
let o_crlf_c: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-c"), Str::lit("a$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf_c)?, "3\r\n");
let o_crlf_o: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("beta$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf_o)?, "beta\r\n");
let o_crlf_v: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("beta$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf_v)?, "alpha\r\ngamma\r\n");
let o_crlf_pt: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("--passthru"), Str::lit("beta$")])?;
assert_eq!(&*whole_out(&crlf_data, &o_crlf_pt)?, "alpha\r\nbeta\r\ngamma\r\n");
// 4. --stats footer formatting and --max-filesize K/M/G (case-insensitive) parsing.
let mut s_out: Bytes = Bytes::new();
push_human_stats(&mut s_out, Totals { searches: 2, matched_files: 1, bytes: 120, lines: 3, matches: 5, bytes_printed: 42, elapsed_ns: 1_234_567 }, 2_000_000);
let stxt: Str = bytes_to_str(&s_out)?;
assert_eq!(&*stxt, "\n5 matches\n3 matched lines\n1 files contained matches\n2 files searched\n42 bytes printed\n120 bytes searched\n0.001235 seconds spent searching\n0.002000 seconds total\n");
let o_mf1: Options = argv_opts(&[Str::lit("--max-filesize"), Str::lit("512"), Str::lit("x")])?;
assert!(matches!(o_mf1.max_filesize, Some(512)));
let o_mfk: Options = argv_opts(&[Str::lit("--max-filesize=2k"), Str::lit("x")])?;
assert!(matches!(o_mfk.max_filesize, Some(2048)));
let o_mfm: Options = argv_opts(&[Str::lit("--max-filesize"), Str::lit("1M"), Str::lit("x")])?;
assert!(matches!(o_mfm.max_filesize, Some(1048576)));
let o_mfg: Options = argv_opts(&[Str::lit("--max-filesize"), Str::lit("1g"), Str::lit("x")])?;
assert!(matches!(o_mfg.max_filesize, Some(1073741824)));
assert!(matches!(parse_argv(&[Str::lit("--max-filesize"), Str::lit("bad"), Str::lit("x")]), Err(_)));
assert!(matches!(parse_argv(&[Str::lit("-d"), Str::lit("nope"), Str::lit("x")]), Err(_)));
Ok(())
});
}

#[test]
fn p1_1_p1_3_p1_6_p1_8_and_torture_8_crlf_preservation_pwd_g_prefix_vimgrep_b_r_v_ctx_and_color_always() {
rt::testing::check(|| {
// P1-1: --crlf preserves \r\n across plain, color, -C, --passthru, -r, -o, --vimgrep, and EOF no-NL.
let d: Str = Str::lit("alpha\r\nbeta\r\ngamma\r\n");
assert_eq!(&*whole_out(&d, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-r"), Str::lit("XX"), Str::lit("beta$")])?)?, "XX\r\n");
assert_eq!(&*whole_out(&d, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-o"), Str::lit("-r"), Str::lit("XX"), Str::lit("beta$")])?)?, "XX\r\n");
assert_eq!(&*whole_out_color(&d, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("--color"), Str::lit("always"), Str::lit("beta$")])?, true)?, "\x1b[0m\x1b[1m\x1b[31mbeta\x1b[0m\r\n");
assert_eq!(&*whole_out_color(&d, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("--color"), Str::lit("always"), Str::lit("-r"), Str::lit("XX"), Str::lit("beta$")])?, true)?, "\x1b[0m\x1b[1m\x1b[31mXX\x1b[0m\r\n");
assert_eq!(&*whole_out(&d, &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-C"), Str::lit("1"), Str::lit("beta$")])?)?, "alpha\r\nbeta\r\ngamma\r\n");
assert_eq!(&*whole_out("hit\r\na\r\nb\r\nc\r\nhit\r\n", &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-C"), Str::lit("1"), Str::lit("hit$")])?)?, "hit\r\na\r\n--\r\nc\r\nhit\r\n");
assert_eq!(&*whole_out("beta", &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("beta$")])?)?, "beta\r\n");
assert_eq!(&*whole_out("beta\r\n", &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("5"), Str::lit("beta")])?)?, "[Omitted long matching line]\r\n");
assert_eq!(&*whole_out("beta\r\n", &argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-M"), Str::lit("6"), Str::lit("beta")])?)?, "beta\r\n");
let mut o_vcrlf: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("XX"), Str::lit("beta$")])?;
apply_output_defaults(&mut o_vcrlf, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out(&d, &o_vcrlf)?, "a.txt:2:1:XX\r\n");
// P1-3: glob_prefix_with_cwd strips $PWD/ and repeated ./ prefixes without dropping absolute roots.
assert_eq!(&*glob_prefix_with_cwd("/work/repo/apps/bgrep/", "/work/repo", rt::path::host_flavor()), "apps/bgrep");
assert_eq!(&*glob_prefix_with_cwd("/work/repo/", "/work/repo", rt::path::host_flavor()), "");
assert_eq!(&*glob_prefix_with_cwd("/other/dir/apps/bgrep/", "/work/repo", rt::path::host_flavor()), "/other/dir/apps/bgrep");
assert_eq!(&*glob_prefix_with_cwd("././apps/bgrep/", "", rt::path::host_flavor()), "apps/bgrep");
let gp_under: Str = make_glob_parent(&glob_prefix_with_cwd("/work/repo/apps/bgrep/", "/work/repo", rt::path::host_flavor()), b"");
let mut gs1: heme_walk::EntryScratch = heme_walk::EntryScratch::new();
let o_g1: Options = argv_opts(&[Str::lit("-g"), Str::lit("apps/bgrep/cli.blood"), Str::lit("x")])?;
assert!(heme_walk::allowed_entry(&o_g1.globs, gp_under.as_bytes(), b"cli.blood", heme_walk::EntryKind::File, &mut gs1));
let o_g2: Options = argv_opts(&[Str::lit("-g"), Str::lit("/cli.blood"), Str::lit("x")])?;
gs1.reset();
assert!(!heme_walk::allowed_entry(&o_g2.globs, gp_under.as_bytes(), b"cli.blood", heme_walk::EntryKind::File, &mut gs1));
// P1-6: --vimgrep -b -r pairs post-replacement column with post-replacement byte offset.
let mut o_vbr: Options = argv_opts(&[Str::lit("--vimgrep"), Str::lit("-b"), Str::lit("-r"), Str::lit("X"), Str::lit("foo")])?;
apply_output_defaults(&mut o_vbr, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("ééfoo bar foo\n", &o_vbr)?, "a.txt:1:5:4:ééX bar X\na.txt:1:11:10:ééX bar X\n");
// P1-8: -v context preserves crlf, replace, patterns, and fixed in probe_opts (leftmost-first PikeVM).
let o_vpike: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("-C"), Str::lit("1"), Str::lit("-r"), Str::lit("XXX"), Str::lit("-e"), Str::lit("foo"), Str::lit("-e"), Str::lit("foobar")])?;
assert_eq!(&*whole_out("keep1\nfoobar\nkeep2\n", &o_vpike)?, "keep1\nXXXbar\nkeep2\n");
let o_vc: Options = argv_opts(&[Str::lit("--crlf"), Str::lit("-I"), Str::lit("-N"), Str::lit("-v"), Str::lit("-C"), Str::lit("1"), Str::lit("-r"), Str::lit("XXX"), Str::lit("bar$")])?;
assert_eq!(&*whole_out("keep1\r\nfoo bar\r\nkeep2\r\n", &o_vc)?, "keep1\r\nfoo XXX\r\nkeep2\r\n");
// Torture #8: --color always adds magenta path codes to -c/--count-matches/-l/--files-without-match/--files
// and highlights only that row's submatch in --vimgrep (with and without -r).
let mp: Str = Str::lit("\x1b[0m\x1b[35ma.txt\x1b[0m");
assert_eq!(&*whole_out_color("foo bar foo\n", &argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("-H"), Str::lit("-c"), Str::lit("foo")])?, true)?, &*rt::text(&[&mp, &":1\n"]));
assert_eq!(&*whole_out_color("foo bar foo\n", &argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("-H"), Str::lit("--count-matches"), Str::lit("foo")])?, true)?, &*rt::text(&[&mp, &":2\n"]));
assert_eq!(&*whole_out_color("foo bar foo\n", &argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("-l"), Str::lit("foo")])?, true)?, &*rt::text(&[&mp, &"\n"]));
assert_eq!(&*whole_out_color("baz\n", &argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("--files-without-match"), Str::lit("foo")])?, true)?, &*rt::text(&[&mp, &"\n"]));
let mut fp_out: Bytes = Bytes::new();
push_path(&mut fp_out, b"a.txt", &argv_opts(&[Str::lit("--files")])?, true);
assert_eq!(&*bytes_to_str(&fp_out)?, &*rt::text(&[&mp, &"\n"]));
let mut o_vc1: Options = argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("--vimgrep"), Str::lit("foo")])?;
apply_output_defaults(&mut o_vc1, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out_color("foo bar foo\n", &o_vc1, true)?, &*rt::text(&[&mp, &":\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m bar foo\n", &mp, &":\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m9\x1b[0m:foo bar \x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\n"]));
let mut o_vcr: Options = argv_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("XX"), Str::lit("foo")])?;
apply_output_defaults(&mut o_vcr, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out_color("foo bar foo\n", &o_vcr, true)?, &*rt::text(&[&mp, &":\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mXX\x1b[0m bar XX\n", &mp, &":\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m8\x1b[0m:XX bar \x1b[0m\x1b[1m\x1b[31mXX\x1b[0m\n"]));
Ok(())
});
}

#[test]
fn help_advertises_short_flag_parsing_accepts_alone_and_help_heads_with_0_1_6() {
rt::testing::check(|| {
assert_eq!(VERSION_TEXT, &*rt::text(&[&"hgrep ", &VERSION_TRIPLE]));
assert!(help_text().starts_with(&*rt::text(&[&VERSION_TEXT, &"\n"])));
assert!(HELP_TEXT.contains("\n  -., --hidden"));
assert!(!HELP_TEXT.contains("-.  --hidden"));
assert!(argv_opts(&[Str::lit("-."), Str::lit("pat")])?.hidden);
assert!(argv_opts(&[Str::lit("-a."), Str::lit("pat")])?.text && argv_opts(&[Str::lit("-a."), Str::lit("pat")])?.hidden);
assert!(usage_msg(&vec![Str::lit("-.,"), Str::lit("pat")]).starts_with("hgrep: unrecognized flag"));
Ok(())
});
}

#[test]
fn trim_trims_leading_ascii_whitespace_on_match_context_o_and_passthru_lines() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("alpha")])?;
assert!(o.trim);
assert_eq!(&*whole_out("   alpha one\n\t beta two\nno indent alpha\n", &o)?, "alpha one\nno indent alpha\n");
let ctx: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("-A1"), Str::lit("a")])?;
assert_eq!(&*whole_out("  a\n\t ctx\n  a\n", &ctx)?, "a\nctx\na\n");
let om: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("-o"), Str::lit(" alpha")])?;
assert_eq!(&*whole_out("   alpha beta\n", &om)?, "alpha\n");
let pass: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("--passthru"), Str::lit("a")])?;
assert_eq!(&*whole_out("  a\n  other\n", &pass)?, "a\nother\n");
// Columns stay based on the original line, like `rg --trim --column`.
let col: Options = argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("--column"), Str::lit("--trim"), Str::lit("alpha")])?;
assert_eq!(&*whole_out("   alpha\n", &col)?, "1:4:alpha\n");
Ok(())
});
}

#[test]
fn context_separator_and_no_context_separator_control_only_the_group_separator() {
rt::testing::check(|| {
let def: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &def)?, "a\nx\n--\nb\n");
let custom: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("--context-separator=~~"), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &custom)?, "a\nx\n~~\nb\n");
let empty: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("--context-separator="), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &empty)?, "a\nx\n\nb\n");
let none: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("--no-context-separator"), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &none)?, "a\nx\nb\n");
// A later --context-separator wins over --no-context-separator, and vice versa.
let back: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("--no-context-separator"), Str::lit("--context-separator=%%"), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &back)?, "a\nx\n%%\nb\n");
let off: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-A1"), Str::lit("--context-separator=%%"), Str::lit("--no-context-separator"), Str::lit("a|b")])?;
assert_eq!(&*whole_out("a\nx\ny\nb\n", &off)?, "a\nx\nb\n");
Ok(())
});
}

#[test]
fn trim_with_r_replaces_against_the_original_body_then_trims_the_replacement_output() {
rt::testing::check(|| {
// The capture sees the indentation that --trim later removes.
let caps: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("-r"), Str::lit("$1"), Str::lit("^\\s+(\\w+)")])?;
assert_eq!(&*whole_out("   alpha beta\n", &caps)?, "alpha beta\n");
// Whitespace introduced by the replacement template is trimmed too.
let lead: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("-r"), Str::lit("   X"), Str::lit("alpha")])?;
assert_eq!(&*whole_out("   alpha one\n", &lead)?, "X one\n");
// Trim happens before --max-columns measures the replaced line.
let maxed: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--trim"), Str::lit("-r"), Str::lit("abcdef"), Str::lit("-M"), Str::lit("7"), Str::lit("alpha")])?;
assert_eq!(&*whole_out("   alpha\n", &maxed)?, "abcdef\n");
Ok(())
});
}

#[test]
fn trim_shortens_vimgrep_bodies_before_max_columns_and_its_preview() {
rt::testing::check(|| {
let mut o_plain: Options = argv_opts(&[Str::lit("--trim"), Str::lit("--vimgrep"), Str::lit("abcdef")])?;
apply_output_defaults(&mut o_plain, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("   abcdef\n", &o_plain)?, "a.txt:1:4:abcdef\n");
let mut o_omit: Options = argv_opts(&[Str::lit("--trim"), Str::lit("--vimgrep"), Str::lit("-M"), Str::lit("7"), Str::lit("abcdef")])?;
apply_output_defaults(&mut o_omit, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("   abcdef\n", &o_omit)?, "a.txt:1:4:abcdef\n");
let mut o_prev: Options = argv_opts(&[Str::lit("--trim"), Str::lit("--vimgrep"), Str::lit("-M"), Str::lit("5"), Str::lit("--max-columns-preview"), Str::lit("abcdef")])?;
apply_output_defaults(&mut o_prev, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert_eq!(&*whole_out("   abcdef\n", &o_prev)?, "a.txt:1:4:abcde [... 0 more matches]\n");
Ok(())
});
}

#[test]
fn vimgrep_v_emits_one_row_per_match_on_context_lines() {
rt::testing::check(|| {
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:b\na.txt-2-1-aa\na.txt-2-2-aa\n");
assert_eq!(&*whole_out("aa\nb\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-B1"), Str::lit("a")])?)?, "a.txt-1-1-aa\na.txt-1-2-aa\na.txt:2:b\n");
assert_eq!(&*whole_out("aa\nb\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-C1"), Str::lit("a")])?)?, "a.txt-1-1-aa\na.txt-1-2-aa\na.txt:2:b\na.txt-3-1-aa\na.txt-3-2-aa\n");
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("--no-column"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:b\na.txt-2-aa\na.txt-2-aa\n");
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-o"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:b\na.txt-2-1-a\na.txt-2-2-a\n");
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("-r"), Str::lit("XX"), Str::lit("a")])?)?, "a.txt:1:b\na.txt-2-1-XXXX\na.txt-2-3-XXXX\n");
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("--field-context-separator"), Str::lit("|"), Str::lit("a")])?)?, "a.txt:1:b\na.txt|2|1|aa\na.txt|2|2|aa\n");
assert_eq!(&*whole_out("b\naa\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("-b"), Str::lit("a")])?)?, "a.txt:1:0:b\na.txt-2-1-2-aa\na.txt-2-2-3-aa\n");
assert_eq!(&*whole_out("b\naa\nc\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-C1"), Str::lit("a")])?)?, "a.txt-1-b\na.txt:2:1:aa\na.txt:2:2:aa\na.txt-3-c\n");
Ok(())
});
}

#[test]
fn null_data_v_context_probes_full_nul_delimited_records() {
rt::testing::check(|| {
let two = "b\x00a\na\x00";
let lead_nl = "b\x00x\na\x00";
let one = "b\x00a\x00";
assert_eq!(&*whole_out(two, &t_opts(&[Str::lit("--null-data"), Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:b\x00a.txt-2-1-a\na\x00a.txt-2-3-a\na\x00");
assert_eq!(&*whole_out(lead_nl, &t_opts(&[Str::lit("--null-data"), Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:b\x00a.txt-2-3-x\na\x00");
assert_eq!(&*whole_out(lead_nl, &t_opts(&[Str::lit("--null-data"), Str::lit("--vimgrep"), Str::lit("-b"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "a.txt:1:0:b\x00a.txt-2-3-4-x\na\x00");
assert_eq!(&*whole_out(two, &argv_opts(&[Str::lit("-I"), Str::lit("-n"), Str::lit("--null-data"), Str::lit("-o"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?, "1:b\x002-a\x002-a\x00");
assert_eq!(&*whole_out(two, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--null-data"), Str::lit("-v"), Str::lit("-A1"), Str::lit("-r"), Str::lit("X"), Str::lit("a")])?)?, "b\x00X\nX\x00");
assert_eq!(&*whole_out(one, &t_opts(&[Str::lit("--null-data"), Str::lit("--vimgrep"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a$")])?)?, "a.txt:1:b\x00a.txt-2-1-a\x00");
let col_opts = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--null-data"), Str::lit("--color=always"), Str::lit("-v"), Str::lit("-A1"), Str::lit("[^b]")])?;
assert_eq!(&*whole_out_color(one, &col_opts, true)?, "b\x00\x1b[0m\x1b[1m\x1b[31ma\x1b[0m\x00");
let js = whole_out(lead_nl, &t_opts(&[Str::lit("--null-data"), Str::lit("--json"), Str::lit("-v"), Str::lit("-A1"), Str::lit("a")])?)?;
assert!(js.contains("\"submatches\":[{\"match\":{\"text\":\"a\"},\"start\":2,\"end\":3}]"));
// Dense PCRE2 matches in a single trailing context record after `-m1` stay linear and exact.
let mut dense = Bytes::with_capacity(4104);
rt::push_bytes(&mut dense, b"b\x00a\n");
for _ in 0u64..4096 {
rt::push_byte(&mut dense, b'a');
}
rt::push_byte(&mut dense, 0);
let pcre_opts = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("--null-data"), Str::lit("-P"), Str::lit("-v"), Str::lit("-m1"), Str::lit("-A1"), Str::lit("-o"), Str::lit("a")])?;
let dense_out = whole_out(&bytes_to_str(&dense)?, &pcre_opts)?;
assert_eq!(dense_out.len() as u64, 2 + 4097 * 2);
// Reusing `block_end` keeps exact enclosing line ends across same-line and cross-line hits.
let ml_opts = argv_opts(&[Str::lit("-U"), Str::lit("a")])?;
let ml_e = Engine::new(&ml_opts)?;
let ml_spans = collect_multiline_spans(b"aa\na", &ml_opts, &ml_e)?;
assert_eq!(ml_spans.len() as u64, 3);
assert!(ml_spans[0].block_end == 3 && ml_spans[1].block_end == 3 && ml_spans[2].block_end == 4);
Ok(())
});
}

#[test]
fn u_o_trim_trims_each_multi_line_segment_before_max_columns() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-o"), Str::lit("--trim"), Str::lit("alpha\n +beta")])?;
assert_eq!(&*whole_out("   alpha\n   beta\n", &o)?, "alpha\nbeta\n");
let maxed: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("-o"), Str::lit("--trim"), Str::lit("-M"), Str::lit("5"), Str::lit("alpha\n +beta")])?;
assert_eq!(&*whole_out("   alpha\n   beta\n", &maxed)?, "alpha\nbeta\n");
Ok(())
});
}

#[test]
fn context_separator_consumes_a_following_no_config_as_its_value_config_scan() {
rt::testing::check(|| {
assert!(long_flag_takes_value(&cli_spec(), b"--context-separator"));
assert!(!argv_has_no_config(&[Str::lit("hgrep"), Str::lit("--context-separator"), Str::lit("--no-config"), Str::lit("pat")]));
assert!(argv_has_no_config(&[Str::lit("hgrep"), Str::lit("--no-config"), Str::lit("pat")]));
let o: Options = argv_opts(&[Str::lit("--context-separator"), Str::lit("--no-config"), Str::lit("pat")])?;
assert!((match &o.context_separator {
Some(s) => s == "--no-config",
None => false,
}));
Ok(())
});
}

#[test]
fn uo_trim_emits_whitespace_only_segments_instead_of_dropping_them() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-Uo"), Str::lit("--trim"), Str::lit("   ")])?;
assert_eq!(&*whole_out("   foo\n", &o)?, "\n");
assert_eq!(&*whole_out("foo\n   \nbar\n", &o)?, "\n");
let n: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-Uo"), Str::lit("--trim"), Str::lit("-n"), Str::lit("   ")])?;
assert_eq!(&*whole_out("foo\n   \nbar\n", &n)?, "2:\n");
// A newline-only match still emits nothing, matching rg.
let nl: Options = argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-Uo"), Str::lit("--trim"), Str::lit("\\n")])?;
assert_eq!(&*whole_out("foo\nbar\n", &nl)?, "");
Ok(())
});
}

#[test]
fn color_on_windows_term_policy_allows_unset_term_on_windows_tty_while_still_honoring_term_dumb() {
rt::testing::check(|| {
// Windows target (2u8): unset TERM does not disable --color=auto; TERM=dumb still disables it.
assert!(!term_disables_color(&None, 2));
assert!(term_disables_color(&Some(Str::lit("dumb")), 2));
assert!(!term_disables_color(&Some(Str::lit("xterm-256color")), 2));
// Unix targets (0u8 Linux, 1u8 macOS): unset TERM or TERM=dumb disables --color=auto.
assert!(term_disables_color(&None, 0));
assert!(term_disables_color(&None, 1));
assert!(term_disables_color(&Some(Str::lit("dumb")), 0));
assert!(!term_disables_color(&Some(Str::lit("xterm-256color")), 1));
// display_path strips leading ./ everywhere, and .\ only on Windows (never on Unix).
assert_eq!(&*t_dp_for(b"./a/b.txt", true, 0), "a/b.txt");
assert_eq!(&*t_dp_for(b".\\a\\b.txt", true, 0), ".\\a\\b.txt");
assert_eq!(&*t_dp_for(b".\\a\\b.txt", true, 2), "a\\b.txt");
assert_eq!(&*t_dp_for(b".\\a\\b.txt", false, 2), ".\\a\\b.txt");
// Non-Windows enable_vt_out() is a safe true no-op.
{
assert!(rt::sys::enable_vt_out());
Ok(())
}
});
}

#[test]
fn regression_crlf_terminates_c_count_matches_and_l_records_with_crlf() {
rt::testing::check(|| {
{
let _layer_77 = rt::tasks::deterministic();
let _layer_78 = rt::sys::SystemFs::provide();
let _layer_79 = rt::sys::SystemStdio::provide();
let _layer_80 = EmptyEnv::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_crlf")?;
let end_76__ = 'defer_76: {
let f: Str = t_host_join(&root, "c.txt");
match rt::sys::fs::write(&f, &text("x\r\nneedle\r\n")) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let o_c: Options = match argv_opts(&[Str::lit("--crlf"), Str::lit("-c"), Str::lit("--no-filename"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
let _hc: FileHit = match search_file(f.clone().as_bytes(), &o_c, &(match Engine::new(&o_c) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
assert_eq!(&*(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), "1\r\n");
sink.clear();
let o_m: Options = match argv_opts(&[Str::lit("--crlf"), Str::lit("--count-matches"), Str::lit("--no-filename"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
let _hm: FileHit = match search_file(f.clone().as_bytes(), &o_m, &(match Engine::new(&o_m) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
assert_eq!(&*(match bytes_to_str(&sink) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), "1\r\n");
let (m_l, err_l, _t, out_l) = match run_par_dir(&root.clone(), &(match argv_opts(&[Str::lit("--crlf"), Str::lit("-l"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
assert!(m_l && !err_l && out_l == rt::text(&[&f, &"\r\n"]));
// --files keeps its plain '\n' under --crlf, matching ripgrep.
let (m_f, err_f, _tf, out_f) = match run_par_dir(&root, &(match argv_opts(&[Str::lit("--crlf"), Str::lit("--files")]) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) }), false, 1) { Ok(v) => v, Err(e) => break 'defer_76 Err(e.into()) };
assert!(m_f && !err_f && out_f == rt::text(&[&f, &"\n"]));
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_76__
}
});
}

#[test]
fn short_attached_x_value_strips_one_leading_so_every_rg_spelled_flag_parses() {
rt::testing::check(|| {
let o: Options = argv_opts(&[Str::lit("-e=alpha"), Str::lit("-g=*.txt"), Str::lit("-t=txt"), Str::lit("-T=rs"), Str::lit("-E=utf-8"), Str::lit("-r=REPL"), Str::lit("-f=pat.txt"), Str::lit("dir")])?;
assert!(o.patterns.len() == 1 && o.patterns[0] == "alpha");
assert!(o.globs.len() == 1 && o.globs[0].pattern == "*.txt");
assert!(o.pattern_files.len() == 1 && o.pattern_files[0] == "pat.txt");
assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
assert!(matches!(o.encoding, Encoding::Utf8));
assert!((match &o.replace {
Some(v) => v == "REPL",
None => false,
}));
assert!(type_filter_allows_bytes(&o.types, b"a.txt") && !type_filter_allows_bytes(&o.types, b"a.rs"));
let a: Options = argv_opts(&[Str::lit("-A=1"), Str::lit("x")])?;
assert!(a.after == 1 && a.before == 0);
let b: Options = argv_opts(&[Str::lit("-B=1"), Str::lit("x")])?;
assert!(b.before == 1 && b.after == 0);
let c: Options = argv_opts(&[Str::lit("-C=1"), Str::lit("x")])?;
assert!(c.before == 1 && c.after == 1);
let m: Options = argv_opts(&[Str::lit("-m=1"), Str::lit("x")])?;
assert!((match m.limit {
Some(v) => v == 1,
None => false,
}));
assert_eq!(argv_opts(&[Str::lit("-j=1"), Str::lit("x")])?.threads, 1);
let d: Options = argv_opts(&[Str::lit("-d=1"), Str::lit("x")])?;
assert!((match d.max_depth {
Some(v) => v == 1,
None => false,
}));
let cols: Options = argv_opts(&[Str::lit("-M=10"), Str::lit("x")])?;
assert!((match cols.max_columns {
Some(v) => v == 10,
None => false,
}));
// Exactly one leading '=' is stripped; a value that really starts with '=' keeps the rest.
assert_eq!(&*argv_opts(&[Str::lit("-e==lit")])?.patterns[0], "=lit");
assert_eq!(&*argv_opts(&[Str::lit("-e===-x")])?.patterns[0], "==-x");
assert_eq!(&*argv_opts(&[Str::lit("-e"), Str::lit("=lit")])?.patterns[0], "=lit");
let empty: Options = argv_opts(&[Str::lit("-e="), Str::lit("dir")])?;
assert!(empty.patterns.len() == 1 && empty.patterns[0].is_empty() && root_is(&empty, 0, "dir"));
// A malformed count still fails instead of becoming a stray value.
assert!(parse_fails(&vec![Str::lit("-m="), Str::lit("x")]));
// `--` stops rewriting: everything after it is a pattern or a path, `=` and all.
let dd_pat: Options = argv_opts(&[Str::lit("--"), Str::lit("-e=alpha"), Str::lit("file")])?;
assert!(dd_pat.query == "-e=alpha" && dd_pat.patterns.len() == 1 && dd_pat.patterns[0] == "-e=alpha");
assert!(dd_pat.roots.len() == 1 && root_is(&dd_pat, 0, "file"));
let dd_path: Options = argv_opts(&[Str::lit("pat"), Str::lit("--"), Str::lit("-e=alpha")])?;
assert!(dd_path.query == "pat" && dd_path.roots.len() == 1 && root_is(&dd_path, 0, "-e=alpha"));
// A flag's separate value is data: `-e -e=alpha` is the pattern, `-g -e=alpha` and
// `--glob -e=alpha` are globs, and none of them splits the `=`.
let sep_pat: Options = argv_opts(&[Str::lit("-e"), Str::lit("-e=alpha"), Str::lit("file")])?;
assert!(sep_pat.patterns.len() == 1 && sep_pat.patterns[0] == "-e=alpha");
assert!(sep_pat.roots.len() == 1 && root_is(&sep_pat, 0, "file"));
let sep_glob: Options = argv_opts(&[Str::lit("-g"), Str::lit("-e=alpha"), Str::lit("pat"), Str::lit("file")])?;
assert!(sep_glob.globs.len() == 1 && sep_glob.globs[0].pattern == "-e=alpha");
assert!(sep_glob.query == "pat" && sep_glob.roots.len() == 1 && root_is(&sep_glob, 0, "file"));
let long_glob: Options = argv_opts(&[Str::lit("--glob"), Str::lit("-e=alpha"), Str::lit("pat"), Str::lit("file")])?;
assert!(long_glob.globs.len() == 1 && long_glob.globs[0].pattern == "-e=alpha");
assert_eq!(&*long_glob.query, "pat");
// A clustered short flag ending in a value-taking flag still splits after that flag.
let cluster: Options = argv_opts(&[Str::lit("-ie=alpha"), Str::lit("file")])?;
assert!(cluster.ignore_case && cluster.patterns.len() == 1 && cluster.patterns[0] == "alpha");
assert!(cluster.roots.len() == 1 && root_is(&cluster, 0, "file"));
Ok(())
});
}

#[test]
fn invalid_utf_8_argv_in_e_positional_patterns_and_r_fails_closed_instead_of_lossy_u_fffd() {
rt::testing::check(|| {
let mut e_bad: Vec<Bytes> = Vec::new();
e_bad.push(raw_str("-e"));
e_bad.push(raw_token("", 0xFF));
assert!(argv_utf8_msg(&e_bad).contains("pattern given is not valid UTF-8"));
let mut pos_bad: Vec<Bytes> = Vec::new();
pos_bad.push(raw_token("", 0xFE));
assert!(argv_utf8_msg(&pos_bad).contains("pattern given is not valid UTF-8"));
let mut r_bad: Vec<Bytes> = Vec::new();
r_bad.push(raw_str("-r"));
r_bad.push(raw_token("", 0xFD));
assert!(argv_utf8_msg(&r_bad).contains("replacement value is not valid UTF-8"));
let mut eq_bad: Vec<Bytes> = Vec::new();
eq_bad.push(raw_token("-e=", 0xFF));
assert!(argv_utf8_msg(&eq_bad).contains("pattern given is not valid UTF-8"));
let mut lr_bad: Vec<Bytes> = Vec::new();
lr_bad.push(raw_token("--regexp=", 0xFE));
assert!(argv_utf8_msg(&lr_bad).contains("pattern given is not valid UTF-8"));
let mut lrep_bad: Vec<Bytes> = Vec::new();
lrep_bad.push(raw_token("--replace=", 0xFD));
assert!(argv_utf8_msg(&lrep_bad).contains("replacement value is not valid UTF-8"));
// A positional after -- is still the pattern when no -e/-f was given.
let mut dd_bad: Vec<Bytes> = Vec::new();
dd_bad.push(raw_str("--"));
dd_bad.push(raw_token("", 0xFF));
assert!(argv_utf8_msg(&dd_bad).contains("pattern given is not valid UTF-8"));
// Paths, globs, and -f file names stay arbitrary bytes, and valid argv still passes.
let mut path_bad: Vec<Bytes> = Vec::new();
path_bad.push(raw_str("-e"));
path_bad.push(raw_str("x"));
path_bad.push(raw_token("dir", 0xFF));
assert_eq!(&*argv_utf8_msg(&path_bad), "<ok>");
let mut f_bad: Vec<Bytes> = Vec::new();
f_bad.push(raw_str("-f"));
f_bad.push(raw_token("pat", 0xFF));
assert_eq!(&*argv_utf8_msg(&f_bad), "<ok>");
let mut files_bad: Vec<Bytes> = Vec::new();
files_bad.push(raw_str("--files"));
files_bad.push(raw_token("dir", 0xFE));
assert_eq!(&*argv_utf8_msg(&files_bad), "<ok>");
// Offsets come from raw bytes, never from a lossy `str`: a token like `-` + 0xFF + `e=` is not
// a flag, so it is an ill-formed positional pattern, and no offset may run off the slice end.
let mut lead_bad: Vec<Bytes> = Vec::new();
let mut t_eq: Bytes = raw_str("-");
rt::push_byte(&mut t_eq, 0xFF);
rt::push_bytes(&mut t_eq, "e=".as_bytes());
lead_bad.push(t_eq);
assert!(argv_utf8_msg(&lead_bad).contains("pattern given is not valid UTF-8"));
let mut lead_fe: Vec<Bytes> = Vec::new();
let mut t_fe: Bytes = raw_str("-");
rt::push_byte(&mut t_fe, 0xFF);
rt::push_bytes(&mut t_fe, "e".as_bytes());
rt::push_byte(&mut t_fe, 0xFE);
lead_fe.push(t_fe);
assert!(argv_utf8_msg(&lead_fe).contains("pattern given is not valid UTF-8"));
// `-e` as the value of `-g` is not a pattern flag: the ill-formed positional is still a pattern.
let mut g_then_e: Vec<Bytes> = Vec::new();
g_then_e.push(raw_str("-g"));
g_then_e.push(raw_str("-e"));
g_then_e.push(raw_token("", 0xFF));
assert!(argv_utf8_msg(&g_then_e).contains("pattern given is not valid UTF-8"));
// `--files` as the value of `--glob` does not turn positionals into paths either.
let mut glob_then_files: Vec<Bytes> = Vec::new();
glob_then_files.push(raw_str("--glob"));
glob_then_files.push(raw_str("--files"));
glob_then_files.push(raw_token("", 0xFF));
assert!(argv_utf8_msg(&glob_then_files).contains("pattern given is not valid UTF-8"));
// A glob value stays arbitrary bytes, and a valid positional still passes after it.
let mut glob_bad_value: Vec<Bytes> = Vec::new();
glob_bad_value.push(raw_str("-g"));
glob_bad_value.push(raw_token("", 0xFF));
glob_bad_value.push(raw_str("pat"));
assert_eq!(&*argv_utf8_msg(&glob_bad_value), "<ok>");
Ok(())
});
}

pub(crate) fn cli_run_slice(args: &[Str], input: &str, path: &str, single_file: bool) -> Result<(FileHit, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let mut opts: Options = argv_opts(args).map_err(rt::OneOf4::B)?;
apply_output_defaults(&mut opts, OutputEnv { stdout_tty: false, single_file, sole_stdin: false });
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(shape, Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let paint: Paint = make_paint(path.as_bytes(), &opts, color, shape);
let mut sink: Bytes = Bytes::new();
let data: Vec<u8> = input.as_bytes().to_vec();
let hit: FileHit = search_slice(path.as_bytes(), &opts, &e, color, &data, BinaryCheck::Needed, &mut sink, &mut ctx, &paint, shape).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, rt::text::from_utf8_lossy(&sink)))
}

/// Runs `-l`-style directory search over `root` through the live parallel walker, returning
/// `(matched, stdout)` so hidden/ignore parity can be asserted end to end.
pub(crate) fn cli_dir_list(root: &str, args: &[Str]) -> Result<(bool, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let mut opts: Options = argv_opts(args).map_err(rt::OneOf3::B)?;
apply_output_defaults(&mut opts, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let res: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &Engine::new(&opts).map_err(rt::OneOf3::C)?, false, 2, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((res.matched, rt::text::from_utf8_lossy(&sink)))
}

#[test]
fn top8_2_u_multiline_and_multiline_dotall_across_plain_n_o_c_count_matches_l_c_json_vimgrep_r_v() {
rt::testing::check(|| {
// Basic multiline match across \n (without -U, \n is refused; with -U, it matches).
let (h1, o1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("alpha\\nbeta")], "alpha\nbeta\ngamma\ndelta\n", "f.txt", true)?;
assert!(h1.matched && o1 == "1:alpha\n2:beta\n");
// -U alone does NOT make `.` match `\n`; `--multiline-dotall` enables it; `--multiline-dotall` alone does NOT enable multiline.
let (h_nodot, _) = cli_run_slice(&[Str::lit("-U"), Str::lit("alpha.beta")], "alpha\nbeta\n", "f.txt", true)?;
assert!(!h_nodot.matched);
let (h_dot, o_dot) = cli_run_slice(&[Str::lit("-U"), Str::lit("--multiline-dotall"), Str::lit("alpha.beta")], "alpha\nbeta\n", "f.txt", true)?;
assert!(h_dot.matched && o_dot == "alpha\nbeta\n");
let (h_dot_only, _) = cli_run_slice(&[Str::lit("--multiline-dotall"), Str::lit("alpha.beta")], "alpha\nbeta\n", "f.txt", true)?;
assert!(!h_dot_only.matched);
// -o splits multiline match spans per line with line numbers.
let (_, o_only) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-o"), Str::lit("bar\\nbaz")], "foo bar\nbaz qux\n", "f.txt", true)?;
assert_eq!(&*o_only, "1:bar\n2:baz\n");
// -c vs --count-matches on multiline spans.
let (_, o_cnt) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("a.\\nb.")], "a1\nb1\na2\nb2\nc3\n", "f.txt", true)?;
assert_eq!(&*o_cnt, "2\n");
let (_, o_cm) = cli_run_slice(&[Str::lit("-U"), Str::lit("--count-matches"), Str::lit("a.\\nb.")], "a1\nb1\na2\nb2\nc3\n", "f.txt", true)?;
assert_eq!(&*o_cm, "2\n");
let (_, o_cnt3) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("a1\\nb1\\nc1")], "a1\nb1\nc1\n", "f.txt", true)?;
assert_eq!(&*o_cnt3, "1\n");
// -l and --files-without-match.
let (hl_yes, ol_yes) = cli_run_slice(&[Str::lit("-U"), Str::lit("-l"), Str::lit("alpha\\nbeta")], "alpha\nbeta\n", "f.txt", true)?;
assert!(hl_yes.matched && ol_yes == "f.txt\n");
let (hl_no, ol_no) = cli_run_slice(&[Str::lit("-U"), Str::lit("--files-without-match"), Str::lit("zzz\\nyyy")], "alpha\nbeta\n", "f.txt", true)?;
assert!(hl_no.matched && ol_no == "f.txt\n");
// -C context lines and `--` group separator.
let (_, o_ctx) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-C"), Str::lit("1"), Str::lit("beta\\ngamma")], "alpha\nbeta\ngamma\ndelta\n", "f.txt", true)?;
assert_eq!(&*o_ctx, "1-alpha\n2:beta\n3:gamma\n4-delta\n");
let (_, o_sep) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-C"), Str::lit("1"), Str::lit("a.\\nb.")], "l1\na1\nb1\nl2\nl3\nl4\na2\nb2\nl5\n", "f.txt", true)?;
assert_eq!(&*o_sep, "1-l1\n2:a1\n3:b1\n4-l2\n--\n6-l4\n7:a2\n8:b2\n9-l5\n");
// --json emits one match record spanning lines with exact offsets and stats.
let (_, o_json) = cli_run_slice(&[Str::lit("-U"), Str::lit("--json"), Str::lit("alpha\\nbeta")], "alpha\nbeta\ngamma\n", "f.txt", true)?;
assert!(o_json.contains("\"lines\":{\"text\":\"alpha\\nbeta\\n\"}"));
assert!(o_json.contains("\"line_number\":1,\"absolute_offset\":0"));
assert!(o_json.contains("\"match\":{\"text\":\"alpha\\nbeta\"},\"start\":0,\"end\":10"));
assert!(o_json.contains("\"matched_lines\":2,\"matches\":1"));
// --vimgrep prints first line of each submatch.
let (_, o_vg) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("alpha\\nbeta")], "alpha\nbeta\ngamma\n", "f.txt", true)?;
assert_eq!(&*o_vg, "f.txt:1:1:alpha\n");
// -r replacement across newlines (including capture groups).
let (_, o_rep) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("bar\\nbaz")], "foo bar\nbaz qux\n", "f.txt", true)?;
assert_eq!(&*o_rep, "1:foo X qux\n");
let (_, o_cap) = cli_run_slice(&[Str::lit("-U"), Str::lit("-r"), Str::lit("$2-$1"), Str::lit("(alpha)\\n(beta)")], "alpha\nbeta\n", "f.txt", true)?;
assert_eq!(&*o_cap, "beta-alpha\n");
// -v invert omits all lines covered by multiline matches.
let (_, o_inv) = cli_run_slice(&[Str::lit("-U"), Str::lit("-v"), Str::lit("-n"), Str::lit("alpha\\nbeta")], "alpha\nbeta\ngamma\n", "f.txt", true)?;
assert_eq!(&*o_inv, "3:gamma\n");
// -F literal with embedded newline under -U.
let (_, o_fix) = cli_run_slice(&[Str::lit("-U"), Str::lit("-F"), Str::lit("alpha\nbeta")], "alpha\nbeta\ngamma\n", "f.txt", true)?;
assert_eq!(&*o_fix, "alpha\nbeta\n");
Ok(())
});
}

#[test]
fn multiline_output_keeps_shown_and_json_paths_across_match_context_replace_and_json() {
rt::testing::check(|| {
let input: Str = Str::lit("head\nfoo\nbar\ntail\n");
let pat: Str = Str::lit("foo\\nbar");
let (_, o_m1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_m1, "dir/f.txt:2:foo\ndir/f.txt:3:bar\n");
let (_, o_m2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_m2, "2:foo\n3:bar\n");
let (_, o_m3) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), Str::lit("--path-separator"), Str::lit("|"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_m3, "dir|f.txt:2:foo\ndir|f.txt:3:bar\n");
let (_, o_c1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), Str::lit("-C"), Str::lit("1"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_c1, "dir/f.txt-1-head\ndir/f.txt:2:foo\ndir/f.txt:3:bar\ndir/f.txt-4-tail\n");
let (_, o_c2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-C"), Str::lit("1"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_c2, "1-head\n2:foo\n3:bar\n4-tail\n");
let (_, o_c3) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), Str::lit("-C"), Str::lit("1"), Str::lit("--path-separator"), Str::lit("|"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_c3, "dir|f.txt-1-head\ndir|f.txt:2:foo\ndir|f.txt:3:bar\ndir|f.txt-4-tail\n");
let (_, o_r1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_r1, "dir/f.txt:2:X\n");
let (_, o_r2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_r2, "2:X\n");
let (_, o_r3) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::lit("--path-separator"), Str::lit("|"), pat.clone()], &input, "dir/f.txt", true)?;
assert_eq!(&*o_r3, "dir|f.txt:2:X\n");
let (_, o_j1) = cli_run_slice(&[Str::lit("-U"), Str::lit("--json"), pat.clone()], &input, "dir/f.txt", true)?;
assert!(o_j1.contains("\"path\":{\"text\":\"dir/f.txt\"}"));
let (_, o_j2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-H"), Str::lit("--json"), Str::lit("--path-separator"), Str::lit("|"), pat.clone()], &input, "dir/f.txt", true)?;
assert!(o_j2.contains("\"path\":{\"text\":\"dir/f.txt\"}") && !o_j2.contains("dir|f.txt"));
let (_, o_j3) = cli_run_slice(&[Str::lit("-U"), Str::lit("--json"), Str::lit("-C"), Str::lit("1"), Str::lit("--path-separator"), Str::lit("|"), pat.clone()], &input, "dir/f.txt", true)?;
let ctx_prefix: Str = Str::lit("{\"type\":\"context\",\"data\":{\"path\":{\"text\":\"dir/f.txt\"}");
assert!(o_j3.contains(&*ctx_prefix) && !o_j3.contains("dir|f.txt"));
let mut ctx_seen: u64 = 0;
for line in rt::text::split(&o_j3, "\n").iter() {
if line.contains("\"type\":\"context\"") {
assert!(line.starts_with(&*ctx_prefix));
assert!(line.contains("\"path\":{\"text\":\"dir/f.txt\"}"));
ctx_seen += 1;
}
}
assert_eq!(ctx_seen, 2);
Ok(())
});
}

#[test]
fn top8_3_4_p_pcre2_auto_hybrid_regex_engine_and_no_config() {
rt::testing::check(|| {
// -P routes PCRE-only constructs through Engine.Pcre, while non-PCRE stays on fast SIMD/DFA!
let e_pcre: Engine = Engine::new(&argv_opts(&[Str::lit("-P"), Str::lit("foo(?=\\d+)")])?)?;
assert!(matches!(e_pcre, Engine::Pcre { .. }));
let e_fast_lit: Engine = Engine::new(&argv_opts(&[Str::lit("-P"), Str::lit("hello")])?)?;
assert!(matches!(e_fast_lit, Engine::Literal { .. }));
let e_fast_dfa: Engine = Engine::new(&argv_opts(&[Str::lit("-P"), Str::lit("[a-z]+[0-9]+")])?)?;
assert!(matches!(e_fast_dfa, Engine::Regex { .. }));
// Lookahead, negative lookahead, lookbehind, negative lookbehind, backreferences.
let (_, o_la) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("foo(?=\\d+)")], "foo123 fooabc\n", "f.txt", true)?;
assert_eq!(&*o_la, "foo\n");
let (_, o_nla) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("foo(?!\\d+)")], "foo123 fooabc\n", "f.txt", true)?;
assert_eq!(&*o_nla, "foo\n");
let (_, o_lb) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("(?<=foo)\\d+")], "foo123 bar456\n", "f.txt", true)?;
assert_eq!(&*o_lb, "123\n");
let (_, o_nlb) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("(?<!foo)\\d+")], "foo123 bar456\n", "f.txt", true)?;
assert_eq!(&*o_nlb, "23\n456\n");
let (_, o_br) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("(\\w+) \\1")], "hello hello world world!\n", "f.txt", true)?;
assert_eq!(&*o_br, "hello hello\nworld world\n");
// -P with -i, -S smart-case, -r captures, -w, and -U multiline!
let (_, o_ci) = cli_run_slice(&[Str::lit("-P"), Str::lit("-i"), Str::lit("-o"), Str::lit("(\\w+) \\1")], "Hello hello\n", "f.txt", true)?;
assert_eq!(&*o_ci, "Hello hello\n");
let (_, o_sc) = cli_run_slice(&[Str::lit("-P"), Str::lit("-S"), Str::lit("-o"), Str::lit("foo(?=\\d+)")], "FOO123\n", "f.txt", true)?;
assert_eq!(&*o_sc, "FOO\n");
let (_, o_rep) = cli_run_slice(&[Str::lit("-P"), Str::lit("-r"), Str::lit("$1=$2"), Str::lit("([a-z]+)(\\d+)(?=\\s|$)")], "foo123 bar456\n", "f.txt", true)?;
assert_eq!(&*o_rep, "foo=123 bar=456\n");
let (_, o_mu) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("foo(?=\\nbar)")], "foo\nbar\nbaz\n", "f.txt", true)?;
assert_eq!(&*o_mu, "1:foo\n");
let (_, o_mui) = cli_run_slice(&[Str::lit("-P"), Str::lit("-i"), Str::lit("-U"), Str::lit("-n"), Str::lit("foo(?=\\nbar)")], "FOO\nbar\n", "f.txt", true)?;
assert_eq!(&*o_mui, "1:FOO\n");
// --no-config, --auto-hybrid-regex, --engine auto|default|pcre2, invalid --engine -> Usage.
let (h_nc, o_nc) = cli_run_slice(&[Str::lit("--no-config"), Str::lit("--auto-hybrid-regex"), Str::lit("-o"), Str::lit("foo(?=\\d+)")], "foo123\n", "f.txt", true)?;
assert!(h_nc.matched && o_nc == "foo\n");
let (h_ea, o_ea) = cli_run_slice(&[Str::lit("--engine"), Str::lit("auto"), Str::lit("-o"), Str::lit("(?<=foo)\\d+")], "foo99\n", "f.txt", true)?;
assert!(h_ea.matched && o_ea == "99\n");
let bad_eng: bool = match 'try_82: {
let _ = match argv_opts(&[Str::lit("--engine"), Str::lit("bogus"), Str::lit("foo")]) { Ok(v) => v, Err(e) => break 'try_82 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(bad_eng);
Ok(())
});
}

#[test]
fn top8_6_include_zero_under_c_and_count_matches_across_single_multi_file_and_multiline() {
rt::testing::check(|| {
// Single file with 0 matches emits "0\n" and matched == false (exit 1).
let (h0, o0) = cli_run_slice(&[Str::lit("-c"), Str::lit("--include-zero"), Str::lit("zzzz")], "hello\nworld\n", "a.txt", true)?;
assert!(!h0.matched && o0 == "0\n");
// Multi-file with 0 matches emits "a.txt:0\n" and matched == false.
let (h0m, o0m) = cli_run_slice(&[Str::lit("-c"), Str::lit("--include-zero"), Str::lit("zzzz")], "hello\n", "a.txt", false)?;
assert!(!h0m.matched && o0m == "a.txt:0\n");
// --count-matches with --include-zero emits "a.txt:0\n" on miss and "a.txt:2\n" on hit.
let (hcm0, ocm0) = cli_run_slice(&[Str::lit("--count-matches"), Str::lit("--include-zero"), Str::lit("zzzz")], "hello\n", "a.txt", false)?;
assert!(!hcm0.matched && ocm0 == "a.txt:0\n");
let (hcm2, ocm2) = cli_run_slice(&[Str::lit("--count-matches"), Str::lit("--include-zero"), Str::lit("hi")], "hi hi\n", "a.txt", false)?;
assert!(hcm2.matched && ocm2 == "a.txt:2\n");
// Multiline -U -c --include-zero.
let (hu0, ou0) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("--include-zero"), Str::lit("foo\\nbar")], "hello\nworld\n", "a.txt", false)?;
assert!(!hu0.matched && ou0 == "a.txt:0\n");
// Walked directory: emits path:0 for text misses, skips binary files.
{
let _layer_84 = rt::tasks::deterministic();
let _layer_85 = rt::sys::SystemFs::provide();
let _layer_86 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_top8_iz")?;
let end_83__ = 'defer_83: {
match rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &"hello\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&root, "b.txt"), &"world\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
let bin: Vec<u8> = vec![97, 0, 98, 10];
match rt::sys::fs::write(&rt::path::join(&root, "bin.dat"), &bin) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
let mut opts: Options = match argv_opts(&[Str::lit("-c"), Str::lit("--include-zero"), Str::lit("hello"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
apply_output_defaults(&mut opts, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
let mut tot: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let res: ParDirOutcome = match par_search_dir(root.as_bytes(), RootPrefix::Keep, &None, &[], &opts, &(match Engine::new(&opts) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) }), false, 1, SinkMode::Buffer, &mut tot, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_83 Err(e.into()) };
let out: Str = rt::text::from_utf8_lossy(&sink);
assert!(res.matched);
assert!(out.contains("a.txt:1\n") && out.contains("b.txt:0\n") && !out.contains("bin.dat"));
Ok(())
};
t_cleanup(&root);
end_83__
}
});
}

#[test]
fn top8_7_max_columns_preview_exact_ripgrep_suffix_color_clipping_utf_8_boundaries_r_c_o_vimgrep_crlf() {
rt::testing::check(|| {
let long_line: Str = Str::lit("0123456789abcdefghijKLMNOabcPQabcVWXYZ\n");
// Plain (no submatches collected): [... omitted end of long line]
let (_, o_plain) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("abc")], &long_line, "f.txt", true)?;
assert_eq!(&*o_plain, "0123456789abcdefghij [... omitted end of long line]\n");
// Color always: counts remaining matches after preview cut (0 / 1 / 2 -> plural/singular).
let (_, o_c0) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("--color"), Str::lit("always"), Str::lit("abc")], "0123456789abcdefghijKLMNOPQRSTUVWXYZ\n", "f.txt", true)?;
assert_eq!(&*o_c0, "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 0 more matches]\n");
let (_, o_c1) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("--color"), Str::lit("always"), Str::lit("abc")], "0123456789abcdefghijKLMNOabcPQRSTUVWXYZ\n", "f.txt", true)?;
assert_eq!(&*o_c1, "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 1 more match]\n");
let (_, o_c2) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("--color"), Str::lit("always"), Str::lit("abc")], &long_line, "f.txt", true)?;
assert_eq!(&*o_c2, "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 2 more matches]\n");
// Match straddling the preview boundary is clipped cleanly inside the ANSI highlight.
let (_, o_split) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("--color"), Str::lit("always"), Str::lit("ABC")], "0123456789abcdefghiABC_SPLIT_XYZ\n", "f.txt", true)?;
assert_eq!(&*o_split, "0123456789abcdefghi\x1b[0m\x1b[1m\x1b[31mA\x1b[0m [... 0 more matches]\n");
// -r replace preview and --column preview.
let (_, o_rep) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("-r"), Str::lit("REP"), Str::lit("abc")], &long_line, "f.txt", true)?;
assert_eq!(&*o_rep, "0123456789REPdefghij [... 2 more matches]\n");
let (_, o_col) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("--column"), Str::lit("abc")], &long_line, "f.txt", true)?;
assert_eq!(&*o_col, "1:11:0123456789abcdefghij [... 2 more matches]\n");
// UTF-8 char boundary (2-byte é and 3-byte €): never splits a multibyte sequence.
let (_, o_u2) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("17"), Str::lit("--max-columns-preview"), Str::lit("abc")], "0123456789abcdefééééé\n", "f.txt", true)?;
assert_eq!(&*o_u2, "0123456789abcdefé [... omitted end of long line]\n");
let (_, o_u3) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("18"), Str::lit("--max-columns-preview"), Str::lit("abc")], "0123456789abcdef€€€\n", "f.txt", true)?;
assert_eq!(&*o_u3, "0123456789abcdef€€ [... omitted end of long line]\n");
// Context line preview, -o preview, --vimgrep preview, and --crlf terminator.
let (_, o_ctx) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("-C"), Str::lit("1"), Str::lit("line2")], "0123456789abcdefghijKLMNOPQRSTUVWXYZ\nline2_short\n", "f.txt", true)?;
assert_eq!(&*o_ctx, "0123456789abcdefghij [... omitted end of long line]\nline2_short\n");
let (_, o_only) = cli_run_slice(&[Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("-o"), Str::lit("0123456789abcdefghijKLMNO")], "0123456789abcdefghijKLMNOPQRSTUVWXYZ\n", "f.txt", true)?;
assert_eq!(&*o_only, "0123456789abcdefghij [... 0 more matches]\n");
let (_, o_crlf) = cli_run_slice(&[Str::lit("--crlf"), Str::lit("--max-columns"), Str::lit("20"), Str::lit("--max-columns-preview"), Str::lit("abc")], "0123456789abcdefghijKLMNOPQRSTUVWXYZ\r\n", "f.txt", true)?;
assert_eq!(&*o_crlf, "0123456789abcdefghij [... omitted end of long line]\r\n");
Ok(())
});
}

#[test]
fn top8_8_p_pretty_shorthand_flag_overrides_and_help_documentation() {
rt::testing::check(|| {
let mut o_p: Options = argv_opts(&[Str::lit("-p"), Str::lit("hello"), Str::lit("a.txt"), Str::lit("b.txt")])?;
apply_output_defaults(&mut o_p, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert!(matches!(o_p.color, ColorMode::Always) && o_p.heading && o_p.line_number);
let mut o_long: Options = argv_opts(&[Str::lit("--pretty"), Str::lit("hello"), Str::lit("a.txt"), Str::lit("b.txt")])?;
apply_output_defaults(&mut o_long, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert!(matches!(o_long.color, ColorMode::Always) && o_long.heading && o_long.line_number);
// Later explicit flags override -p / --pretty.
let mut o_nh: Options = argv_opts(&[Str::lit("-p"), Str::lit("--no-heading"), Str::lit("--color"), Str::lit("never"), Str::lit("-N"), Str::lit("hello"), Str::lit("a.txt"), Str::lit("b.txt")])?;
apply_output_defaults(&mut o_nh, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
assert!(matches!(o_nh.color, ColorMode::Never) && !o_nh.heading && !o_nh.line_number);
// End-to-end rendered output under -p (heading + color + line-number).
let (_, rendered) = cli_run_slice(&[Str::lit("-p"), Str::lit("hello")], "hello\n", "a.txt", false)?;
assert_eq!(&*rendered, "\x1b[0m\x1b[35ma.txt\x1b[0m\n\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mhello\x1b[0m\n");
// --help documents all 8 new flags.
assert!(HELP_TEXT.contains("--type-add"));
assert!(HELP_TEXT.contains("--multiline"));
assert!(HELP_TEXT.contains("--multiline-dotall"));
assert!(HELP_TEXT.contains("--pcre2"));
assert!(HELP_TEXT.contains("--no-config"));
assert!(HELP_TEXT.contains("--encoding"));
assert!(HELP_TEXT.contains("--include-zero"));
assert!(HELP_TEXT.contains("--max-columns-preview"));
assert!(HELP_TEXT.contains("--pretty"));
Ok(())
});
}

#[test]
fn pass2_fixes_p0_p1_p2_audit_12_u_blocks_crlf_bin_col_p_named_syntax_t_all_include_x_p_stats_e_s() {
rt::testing::check(|| {
// P0: adjacent non-overlapping `-U` blocks never coalesce (`-m 1`, `-m 2`, `--json`).
let adj: Str = Str::lit("a1\nb1\na2\nb2\na3\nb3\nc4\n");
let (_, o_m1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-m"), Str::lit("1"), Str::lit("a[0-9]\\nb[0-9]")], &adj, "ml_adj.txt", true)?;
assert_eq!(&*o_m1, "a1\nb1\n");
let (_, o_m2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-m"), Str::lit("2"), Str::lit("a[0-9]\\nb[0-9]")], &adj, "ml_adj.txt", true)?;
assert_eq!(&*o_m2, "a1\nb1\na2\nb2\n");
let (_, o_jadj) = cli_run_slice(&[Str::lit("-U"), Str::lit("--json"), Str::lit("a[0-9]\\nb[0-9]")], &adj, "ml_adj.txt", true)?;
assert!(o_jadj.contains("\"line_number\":1"));
assert!(o_jadj.contains("\"line_number\":3"));
assert!(o_jadj.contains("\"line_number\":5"));
// P1-1: `-U --crlf` matches `$` before `\r\n`, excludes `\r` from `.`, and works with `-P` and `-x`.
let crlf_ml: Str = Str::lit("foo\r\nbar\r\nbaz\rqux\r\n");
let (_, o_c1) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("^foo$")], &crlf_ml, "c.txt", true)?;
assert_eq!(&*o_c1, "foo\r\n");
let (_, o_c2) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("^foo$\\r?\\n^bar$")], &crlf_ml, "c.txt", true)?;
assert_eq!(&*o_c2, "foo\r\nbar\r\n");
let (h_cdot, _) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("foo.")], &crlf_ml, "c.txt", true)?;
assert!(!h_cdot.matched);
let (_, o_cp) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("-P"), Str::lit("^foo$")], &crlf_ml, "c.txt", true)?;
assert_eq!(&*o_cp, "foo\r\n");
let (_, o_cx) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("-x"), Str::lit("foo")], &crlf_ml, "c.txt", true)?;
assert_eq!(&*o_cx, "foo\r\n");
// P1-2: `-P` named capture groups wired into `--replace` (`${tag}`, `$k`, `\K` + `$1`).
let pcre_in: Str = Str::lit("<b>hi</b> <i>yo</i>\nhello hello\nabcdef\n");
let (_, o_tag) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-r"), Str::lit("${tag}"), Str::lit("<(?<tag>[a-z]+)>.*?</\\k<tag>>")], &pcre_in, "p.txt", true)?;
assert_eq!(&*o_tag, "b\ni\n");
let (_, o_k) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-r"), Str::lit("$k"), Str::lit("(?P<k>\\w+) \\k<k>")], &pcre_in, "p.txt", true)?;
assert_eq!(&*o_k, "hello\n");
let (_, o_kr) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-r"), Str::lit("$1"), Str::lit("(abc)\\K(def)")], &pcre_in, "p.txt", true)?;
assert_eq!(&*o_kr, "abc\n");
// P2-2: `-x` does not strip `^` when followed by a quantifier (`?`/`+`/`*`/`{`).
let basic: Str = Str::lit("alpha 10\nbeta 20\n");
let (_, o_xq) = cli_run_slice(&[Str::lit("-x"), Str::lit("^?alpha 10")], &basic, "b.txt", true)?;
assert_eq!(&*o_xq, "alpha 10\n");
let (_, o_xp) = cli_run_slice(&[Str::lit("-x"), Str::lit("^+alpha 10")], &basic, "b.txt", true)?;
assert_eq!(&*o_xp, "alpha 10\n");
let (_, o_xs) = cli_run_slice(&[Str::lit("-x"), Str::lit("^*alpha 10")], &basic, "b.txt", true)?;
assert_eq!(&*o_xs, "alpha 10\n");
let (_, o_xb) = cli_run_slice(&[Str::lit("-x"), Str::lit("^{0,1}alpha 10")], &basic, "b.txt", true)?;
assert_eq!(&*o_xb, "alpha 10\n");
// P2-3: `-p --stats` counts visible uncolored bytes only (excluding ANSI SGR escape sequences).
let (h_ps, _) = cli_run_slice(&[Str::lit("-p"), Str::lit("--stats"), Str::lit("hit")], "hit one\nmiss\nhit two\n", "h.txt", true)?;
assert_eq!(h_ps.bytes_printed, 20);
let (h_ph, _) = cli_run_slice(&[Str::lit("--color"), Str::lit("always"), Str::lit("--stats"), Str::lit("-H"), Str::lit("--heading"), Str::lit("-n"), Str::lit("hit")], "hit one\nmiss\nhit two\n", "h.txt", false)?;
assert_eq!(h_ph.bytes_printed, 26);
let (h_pm, _) = cli_run_slice(&[Str::lit("-p"), Str::lit("--stats"), Str::lit("-U"), Str::lit("hit one\\nmiss")], "hit one\nmiss\nhit two\n", "h.txt", true)?;
assert_eq!(h_pm.bytes_printed, 17);
// P2-5: `-P` `(?P=name)`, `\k'name'`, `(?>...)`, and `\K`.
let (_, o_py) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?P<w>\\w+) (?P=w)")], "foo foo\nbar baz\n", "p2.txt", true)?;
assert_eq!(&*o_py, "foo foo\n");
let (_, o_sq) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?<w>\\w+) \\k'w'")], "foo foo\nbar baz\n", "p2.txt", true)?;
assert_eq!(&*o_sq, "foo foo\n");
let (h_at, _) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?>a+)ab")], "aaab\n", "p2.txt", true)?;
assert!(!h_at.matched);
let (_, o_kk) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-b"), Str::lit("abc\\Kdef")], "abcdef\n", "p2.txt", true)?;
assert_eq!(&*o_kk, "3:def\n");
// P2-6: `-U` continuation lines repeat match start offset (`-o -b`) and start column (`--column`).
let ml_c: Str = Str::lit("123456alpha\nline2 beta\n");
let (_, o_obc) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("-b"), Str::lit("--column"), Str::lit("alpha\\nline2 beta")], &ml_c, "mc.txt", true)?;
assert_eq!(&*o_obc, "1:7:6:alpha\n2:7:6:line2 beta\n");
let (_, o_nc) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("--column"), Str::lit("alpha\\nline2 beta")], &ml_c, "mc.txt", true)?;
assert_eq!(&*o_nc, "1:7:123456alpha\n2:7:line2 beta\n");
let (_, o_nb) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-b"), Str::lit("alpha\\nline2 beta")], &ml_c, "mc.txt", true)?;
assert_eq!(&*o_nb, "1:0:123456alpha\n2:12:line2 beta\n");
// A12-P1-3: `[0-9](?!\s)` matches digits right before `\n` (not skipped by whole_buf_ok).
let (_, o_eol) = cli_run_slice(&[Str::lit("[0-9](?!\\s)")], "x1\ny2 \nz3\n", "eol.txt", true)?;
assert_eq!(&*o_eol, "x1\nz3\n");
// A12-P2-3: `pkg/regex`'s PCRE break scan handles nested brackets and `(?x)` comments.
assert!(matches!(heme_regex::pcre_literal_nl_at("[[a-z]--[x]]"), None));
// PCRE2 closes `[^a[b]` at the first `]`, leaving `\n` at byte 6 outside the class.
assert!(matches!(heme_regex::pcre_literal_nl_at("[^a[b]\n]"), Some(6)));
assert!(matches!(heme_regex::pcre_literal_nl_at("[^a[b\n]"), None));
assert!(matches!(heme_regex::pcre_literal_nl_at("(?x) foo # comment\n bar"), None));
// File-backed tests: P1-3 (`-U --json` binary), P2-1 (`include:html,css` & `-t all`), P2-4 (`-E` edge cases).
{
let _layer_89 = rt::tasks::deterministic();
let _layer_90 = rt::sys::SystemFs::provide();
let _layer_91 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_pass2")?;
let end_87__ = 'defer_87: {
// P1-3: `-U --json` on explicit binary file preserves real line numbers, binary_offset, and bytes_searched.
let p_bin: Str = rt::path::join(&root, "ml_bin.bin");
let mut bin_bytes: Vec<u8> = "pre1\npre2\nfoo\nbar\n".as_bytes().to_vec();
bin_bytes.push(0);
for &b in "after_nul\nfoo\nbar\n".as_bytes().to_vec().iter() {
bin_bytes.push(b);
}
match rt::sys::fs::write(&p_bin, &bin_bytes) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let mut o_bj: Options = match argv_opts(&[Str::lit("-U"), Str::lit("--json"), Str::lit("foo\\nbar"), p_bin.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
apply_output_defaults(&mut o_bj, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let h_bj: FileHit = match search_file(p_bin.as_bytes(), &o_bj, &(match Engine::new(&o_bj) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let js_out: Str = rt::text::from_utf8_lossy(&sink);
assert!(h_bj.matched && h_bj.searched == 18);
assert!(js_out.contains("\"line_number\":3"));
assert!(js_out.contains("\"line_number\":6"));
assert!(js_out.contains("\"binary_offset\":18"));
assert!(js_out.contains("\"bytes_searched\":18"));
// P2-1: `--type-add web2:include:html,css` and `-t all` / `-T all`.
let tdir: Str = rt::path::join(&root, "tdir");
match rt::sys::fs::create_dir(&tdir) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&tdir, "a.html"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&tdir, "b.css"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&tdir, "c.rs"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
match rt::sys::fs::write(&rt::path::join(&tdir, "d.unknownext"), &"needle\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
let o_web2: Options = match argv_opts(&[Str::lit("--type-add"), Str::lit("web2:include:html,css"), Str::lit("-t"), Str::lit("web2"), Str::lit("needle"), tdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(type_filter_allows_bytes(&o_web2.types, b"a.html"));
assert!(type_filter_allows_bytes(&o_web2.types, b"b.css"));
assert!(!type_filter_allows_bytes(&o_web2.types, b"c.rs"));
let o_tall: Options = match argv_opts(&[Str::lit("-t"), Str::lit("all"), Str::lit("--files"), tdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(type_filter_allows_bytes(&o_tall.types, b"a.html"));
assert!(type_filter_allows_bytes(&o_tall.types, b"b.css"));
assert!(type_filter_allows_bytes(&o_tall.types, b"c.rs"));
assert!(!type_filter_allows_bytes(&o_tall.types, b"d.unknownext"));
let o_notall: Options = match argv_opts(&[Str::lit("-T"), Str::lit("all"), Str::lit("--files"), tdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(!type_filter_allows_bytes(&o_notall.types, b"a.html"));
assert!(type_filter_allows_bytes(&o_notall.types, b"d.unknownext"));
// P2-4: `-E latin1` (`0x80 -> €`), `-E ascii`, `-E utf-8` invalid -> U+FFFD, UTF-16 BOM precedence.
let p_l1: Str = rt::path::join(&root, "l1.txt");
let l1_raw: Vec<u8> = vec![0x80, 10];
match rt::sys::fs::write(&p_l1, &l1_raw) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
sink.clear();
let mut o_l1: Options = match argv_opts(&[Str::lit("-E"), Str::lit("latin1"), Str::lit("€"), p_l1.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
apply_output_defaults(&mut o_l1, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_l1: FileHit = match search_file(p_l1.clone().as_bytes(), &o_l1, &(match Engine::new(&o_l1) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(h_l1.matched && rt::text::from_utf8_lossy(&sink) == "€\n");
sink.clear();
let mut o_asc: Options = match argv_opts(&[Str::lit("-E"), Str::lit("ascii"), Str::lit("€"), p_l1.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
apply_output_defaults(&mut o_asc, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_asc: FileHit = match search_file(p_l1.as_bytes(), &o_asc, &(match Engine::new(&o_asc) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(h_asc.matched && rt::text::from_utf8_lossy(&sink) == "€\n");
let p_badu8: Str = rt::path::join(&root, "bad_u8.txt");
let bad_raw: Vec<u8> = vec![111, 107, 0xFF, 0x80, 104, 105, 116, 10];
match rt::sys::fs::write(&p_badu8, &bad_raw) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
sink.clear();
let mut o_u8: Options = match argv_opts(&[Str::lit("-E"), Str::lit("utf-8"), Str::lit("hit"), p_badu8.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
apply_output_defaults(&mut o_u8, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_u8: FileHit = match search_file(p_badu8.as_bytes(), &o_u8, &(match Engine::new(&o_u8) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(h_u8.matched && rt::text::from_utf8_lossy(&sink) == "ok\u{FFFD}\u{FFFD}hit\n");
// UTF-16BE BOM overrides explicit `-E utf-16le` and `-E utf-8`.
let p_be: Str = rt::path::join(&root, "bom_be.txt");
let be_raw: Vec<u8> = vec![0xFE, 0xFF, 0, 104, 0, 105, 0, 10];
match rt::sys::fs::write(&p_be, &be_raw) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
sink.clear();
let mut o_be: Options = match argv_opts(&[Str::lit("-E"), Str::lit("utf-16le"), Str::lit("hi"), p_be.clone()]) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
apply_output_defaults(&mut o_be, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_be: FileHit = match search_file(p_be.as_bytes(), &o_be, &(match Engine::new(&o_be) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_87 Err(e.into()) };
assert!(h_be.matched && rt::text::from_utf8_lossy(&sink) == "hi\n");
Ok(())
};
t_cleanup(&root);
end_87__
}
});
}

#[test]
fn top8_9_p_simd_prefilter_soundness_across_lookbehind_i_long_s_kelvin_o_v_c_m_e_crlf() {
rt::testing::check(|| {
let sample: Str = Str::lit("fn alpha()\nmut fn beta_new()\nfn gamma_new()\nſtruct PcreUni\nSTRUCT PcreAsc\nthe the word\nαβ αβ uni\nlet x = VeryLongCamelCaseIdent;\nfoo\n");
// 1. Positive lookbehind + `-o` exact spans.
let (h1, o1) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("(?<=fn )[a-z_]+(?=\\()")], &sample, "s.blood", true)?;
assert!(h1.matched && o1 == "alpha\nbeta_new\ngamma_new\n");
// 2. Negative lookbehind skips `mut fn beta_new()` and hits `fn gamma_new()`.
let (h2, o2) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?<!mut )\\bfn [a-z_]+_new\\b")], &sample, "s.blood", true)?;
assert!(h2.matched && o2 == "fn gamma_new()\n");
// 3. `-P -i` lookbehind matches both `ſtruct PcreUni` and `STRUCT PcreAsc`.
let (h3, o3) = cli_run_slice(&[Str::lit("-P"), Str::lit("-i"), Str::lit("(?<=struct )pcre[a-z]+")], &sample, "s.blood", true)?;
assert!(h3.matched && o3 == "ſtruct PcreUni\nSTRUCT PcreAsc\n");
// 4. Backreference word-dup matches both ASCII and Unicode lines.
let (h4, o4) = cli_run_slice(&[Str::lit("-P"), Str::lit("\\b(\\w+)\\s+\\1\\b")], &sample, "s.blood", true)?;
assert!(h4.matched && o4 == "the the word\nαβ αβ uni\n");
// 5. No-literal StartSkip + pos_masks lookahead.
let (h5, o5) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?=[A-Z][a-z]+[A-Z])[A-Za-z]{20,}")], &sample, "s.blood", true)?;
assert!(h5.matched && o5 == "let x = VeryLongCamelCaseIdent;\n");
// 6. `-P -c`, `-P -m 1`, `-P -e ... -e ...`, and `-P -v -c`.
let (h6, o6) = cli_run_slice(&[Str::lit("-P"), Str::lit("-c"), Str::lit("(?<=fn )[a-z_]+")], &sample, "s.blood", true)?;
assert!(h6.matched && o6 == "3\n");
let (h7, o7) = cli_run_slice(&[Str::lit("-P"), Str::lit("-m"), Str::lit("1"), Str::lit("(?<=fn )[a-z_]+")], &sample, "s.blood", true)?;
assert!(h7.matched && o7 == "fn alpha()\n");
let (h8, o8) = cli_run_slice(&[Str::lit("-P"), Str::lit("-e"), Str::lit("(?<=fn )alpha"), Str::lit("-e"), Str::lit("(?<=STRUCT )PcreAsc")], &sample, "s.blood", true)?;
assert!(h8.matched && o8 == "fn alpha()\nSTRUCT PcreAsc\n");
let (h9, o9) = cli_run_slice(&[Str::lit("-P"), Str::lit("-v"), Str::lit("-c"), Str::lit("(?<=fn )[a-z_]+")], &sample, "s.blood", true)?;
assert!(h9.matched && o9 == "6\n");
// 7. `-P --crlf` with CRLF line endings.
let (h10, o10) = cli_run_slice(&[Str::lit("-P"), Str::lit("--crlf"), Str::lit("(?<=fn )[a-z]+$")], "fn one\r\nfn two\r\nother\r\n", "crlf.txt", true)?;
assert!(h10.matched && o10 == "fn one\r\nfn two\r\n");
Ok(())
});
}

#[test]
fn top8_10_skeptical_pass_3_all_8_regressions_p3_p0_1_5_p3_p2_1_3() {
rt::testing::check(|| {
// P3-P0-1: \K inside lookarounds is rejected cleanly (Refused -> exit 2).
let o_k1: Options = argv_opts(&[Str::lit("-P"), Str::lit("-o"), Str::lit("ab(?=cd\\K)c")])?;
assert!((match 'try_92: {
let _ = match Engine::new(&o_k1) { Ok(v) => v, Err(e) => break 'try_92 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
let o_k2: Options = argv_opts(&[Str::lit("-P"), Str::lit("-o"), Str::lit("(?=a\\K)")])?;
assert!((match 'try_93: {
let _ = match Engine::new(&o_k2) { Ok(v) => v, Err(e) => break 'try_93 Err(e) };
Ok(false)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, }));
// P3-P0-2: exact repeat {20} >= 17 followed by literal + lookahead.
let (h_p02, o_p02) = cli_run_slice(&[Str::lit("-P"), Str::lit("x_{20}y(?=z)")], "x____________________yz\n", "p02.txt", true)?;
assert!(h_p02.matched && o_p02 == "x____________________yz\n");
// P3-P0-3: auto-possessification before \1 when group 1 uses zero-width PosAhead.
let (h_p03a, o_p03a) = cli_run_slice(&[Str::lit("-P"), Str::lit("((?=[0-9]))0[a-z]+\\1[a-z]")], "0abc\n", "p03.txt", true)?;
assert!(h_p03a.matched && o_p03a == "0abc\n");
let (h_p03b, o_p03b) = cli_run_slice(&[Str::lit("-P"), Str::lit("((?=[0-9])[a-z]*)0[a-z]+\\1[a-z]")], "0abc\n", "p03.txt", true)?;
assert!(h_p03b.matched && o_p03b == "0abc\n");
// P3-P0-4: wrapped PosAhead + Backref minimum byte span (both short lines and near-EOL long lines).
let (h_p04a, o_p04a) = cli_run_slice(&[Str::lit("-P"), Str::lit("((?=foobar))foobar")], "xxxxxxxxxxfoobar\n", "p04.txt", true)?;
assert!(h_p04a.matched && o_p04a == "xxxxxxxxxxfoobar\n");
let (h_p04b, o_p04b) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?:(?=foobar)^)foobar")], "foobar\n", "p04.txt", true)?;
assert!(h_p04b.matched && o_p04b == "foobar\n");
let (h_p04c, o_p04c) = cli_run_slice(&[Str::lit("-P"), Str::lit("((?=foobar))foobar\\1")], "foobar\n", "p04.txt", true)?;
assert!(h_p04c.matched && o_p04c == "foobar\n");
// P3-P0-5: wrapped PosAhead 4-byte position masks.
let (h_p05a, o_p05a) = cli_run_slice(&[Str::lit("-P"), Str::lit("((?=ab))ab_+")], "ab________\n", "p05.txt", true)?;
assert!(h_p05a.matched && o_p05a == "ab________\n");
let (h_p05b, o_p05b) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?>(?=ab))ab_+")], "ab________\n", "p05.txt", true)?;
assert!(h_p05b.matched && o_p05b == "ab________\n");
let (h_p05c, o_p05c) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?:(?=ab)^)ab_+")], "ab________\n", "p05.txt", true)?;
assert!(h_p05c.matched && o_p05c == "ab________\n");
// P3-P2-1: AltLits whole-buffer prefilter across multiple buffers.
let (h_p21a, o_p21a) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?:alpha|beta)(?=[0-9])")], "                beta1\n", "a.txt", true)?;
assert!(h_p21a.matched && o_p21a == "                beta1\n");
let (h_p21b, o_p21b) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?:alpha|beta)(?=[0-9])")], "  alpha2             \n", "b.txt", true)?;
assert!(h_p21b.matched && o_p21b == "  alpha2             \n");
// P3-P2-2: -P -r capture alignment after zero-width \K match.
let (h_p22a, o_p22a) = cli_run_slice(&[Str::lit("-P"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(a)?a\\K")], "aaaa\n", "p22.txt", true)?;
assert!(h_p22a.matched && o_p22a == "aa[a]aa[]\n");
let (h_p22b, o_p22b) = cli_run_slice(&[Str::lit("-P"), Str::lit("-r"), Str::lit("[$1]"), Str::lit("(?:(a)b\\K|(b)?(?=a))")], "aba\n", "p22.txt", true)?;
assert!(h_p22b.matched && o_p22b == "ab[a]a\n");
// P3-P2-3: raw-NUL multiline slice behavior matching rg (-U '^bar\nbaz' misses on "foo\0bar\nbaz\n",
// while preserving -a/--text and binary file matches notice semantics).
{
let _layer_96 = rt::tasks::deterministic();
let _layer_97 = rt::sys::SystemFs::provide();
let _layer_98 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_pass3")?;
let end_94__ = 'defer_94: {
let p_nul: Str = rt::path::join(&root, "nul_ml.dat");
let mut raw_nul: Vec<u8> = "foo".as_bytes().to_vec();
raw_nul.push(0);
for &b in "bar\nbaz\n".as_bytes().to_vec().iter() {
raw_nul.push(b);
}
match rt::sys::fs::write(&p_nul, &raw_nul) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
// 1. -U '^bar\nbaz' must NOT match after mid-line NUL (human, -c, and -a).
let mut o_miss: Options = match argv_opts(&[Str::lit("-U"), Str::lit("^bar\\nbaz"), p_nul.clone()]) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
apply_output_defaults(&mut o_miss, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_miss: FileHit = match search_file(p_nul.clone().as_bytes(), &o_miss, &(match Engine::new(&o_miss) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
assert!(!h_miss.matched && sink.is_empty());
sink.clear();
let mut o_mc: Options = match argv_opts(&[Str::lit("-U"), Str::lit("-c"), Str::lit("^bar\\nbaz"), p_nul.clone()]) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
apply_output_defaults(&mut o_mc, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_mc: FileHit = match search_file(p_nul.clone().as_bytes(), &o_mc, &(match Engine::new(&o_mc) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
assert!(!h_mc.matched && sink.is_empty());
sink.clear();
let mut o_ma: Options = match argv_opts(&[Str::lit("-U"), Str::lit("-a"), Str::lit("^bar\\nbaz"), p_nul.clone()]) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
apply_output_defaults(&mut o_ma, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_ma: FileHit = match search_file(p_nul.clone().as_bytes(), &o_ma, &(match Engine::new(&o_ma) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
assert!(!h_ma.matched && sink.is_empty());
// 2. -U 'bar\nbaz' DOES match and emits the binary file matches notice (without raw NULs), and -a prints raw text.
sink.clear();
let mut o_hit: Options = match argv_opts(&[Str::lit("-U"), Str::lit("bar\\nbaz"), p_nul.clone()]) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
apply_output_defaults(&mut o_hit, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_hit: FileHit = match search_file(p_nul.clone().as_bytes(), &o_hit, &(match Engine::new(&o_hit) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
assert!(h_hit.matched);
assert!(rt::text::contains(&rt::text::from_utf8_lossy(&sink), "binary file matches"));
sink.clear();
let mut o_ha: Options = match argv_opts(&[Str::lit("-U"), Str::lit("-a"), Str::lit("bar\\nbaz"), p_nul.clone()]) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
apply_output_defaults(&mut o_ha, OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false });
let h_ha: FileHit = match search_file(p_nul.as_bytes(), &o_ha, &(match Engine::new(&o_ha) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) }), false, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer) { Ok(v) => v, Err(e) => break 'defer_94 Err(e.into()) };
assert!(h_ha.matched && sink.len() == 12);
Ok(())
};
t_cleanup(&root);
end_94__
}
});
}

#[test]
fn top8_rg_16_built_in_file_types_resolve_csharp_zsh_fish_elm_julia_gleam_typst_svg_jsonl_verilog_vhdl_d_fortran_blood() {
rt::testing::check(|| {
let names: Vec<Str> = vec![Str::lit("csharp"), Str::lit("zsh"), Str::lit("fish"), Str::lit("elm"), Str::lit("julia"), Str::lit("gleam"), Str::lit("typst"), Str::lit("svg"), Str::lit("jsonl"), Str::lit("verilog"), Str::lit("vhdl"), Str::lit("d"), Str::lit("fortran"), Str::lit("blood")];
let tl: Str = format_type_list();
let mut listed: Vec<Str> = Vec::new();
for line in rt::text::split(&tl, "\n").iter() {
let colon: u64 = rt::bytes::find_byte(line.as_bytes(), 0, line.len() as u64, 58);
if colon > 0 {
listed.push(Str::from(&line[..colon as usize]));
}
}
// 231 types from `rg 16.0.0 --type-list` plus bgrep's long-standing aliases and `blood`.
assert_eq!(listed.len() as u64, 249);
for name in names.iter() {
assert!(listed.iter().any(|item__| item__ == name));
let _ = argv_opts(&[Str::lit("-t"), rt::owned(&name), Str::lit("needle")])?;
}
// Spot-check rg's exact glob lists for types that changed or were previously missing.
assert!(tl.contains("jsonl: *.jsonl"));
assert!(tl.contains("svg: *.svg"));
assert!(tl.contains("verilog: *.sv, *.svh, *.v, *.vh"));
assert!(tl.contains("fortran: *.F, *.F77, *.F90, *.F95, *.f, *.f77, *.f90, *.f95, *.pfo"));
assert!(tl.contains("blood: *.blood"));
Ok(())
});
}

#[test]
fn v016_parity_pcre_buf_tag_p0_p_nesting_backref_class_u_empty_line_p_o_z_byte_step_b_invalid_utf_8() {
rt::testing::check(|| {
// 1. P0 pcre_buf_tag bounds crash repros (8-byte and 12-byte blocks).
let (h1a, o1a) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?=x)|(?=y)")], "qqq\nqqq\n", "p0.txt", true)?;
assert!(!h1a.matched && o1a == "");
let (h1b, o1b) = cli_run_slice(&[Str::lit("-P"), Str::lit("(?|e|o)")], "hello world\n", "p0.txt", true)?;
assert!(h1b.matched && o1b == "hello world\n");
let (h1c, o1c) = cli_run_slice(&[Str::lit("-P"), Str::lit("-e"), Str::lit("a(?!b)"), Str::lit("-e"), Str::lit("line")], "zzz\nqqq\n", "p0.txt", true)?;
assert!(!h1c.matched && o1c == "");
let (h1d, o1d) = cli_run_slice(&[Str::lit("--auto-hybrid-regex"), Str::lit("(?=x)|(?=y)")], "qqq\nqqq\n", "p0.txt", true)?;
assert!(!h1d.matched && o1d == "");
// 2. P1 -P semantic: multi-digit backref \10 and literal [a&&b] / [a~~b].
let (h3a, o3a) = cli_run_slice(&[Str::lit("-P"), Str::lit("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10")], "abcdefghijj\n", "p3.txt", true)?;
assert!(h3a.matched && o3a == "abcdefghijj\n");
let (h3af, _) = cli_run_slice(&[Str::lit("-P"), Str::lit("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10")], "abcdefghija0\n", "p3.txt", true)?;
assert!(!h3af.matched);
let (h3b, o3b) = cli_run_slice(&[Str::lit("-P"), Str::lit("[a&&b]")], "ab\n", "p3.txt", true)?;
assert!(h3b.matched && o3b == "ab\n");
let (h3bt, o3bt) = cli_run_slice(&[Str::lit("-P"), Str::lit("[a~~b]")], "~\n", "p3.txt", true)?;
assert!(h3bt.matched && o3bt == "~\n");
// 3. P1 -U '\w*\s*$' includes empty line 2 in plain/-n output while keeping -c/-o at 2.
let (h4a, o4a) = cli_run_slice(&[Str::lit("-U"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert!(h4a.matched && o4a == "x\n\ny\n");
let (_, o4a_n) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4a_n, "1:x\n2:\n3:y\n");
let (_, o4a_c) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4a_c, "2\n");
let (_, o4a_o) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-b"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4a_o, "0:x\n3:y\n");
let (h4ap, o4ap) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-n"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert!(h4ap.matched && o4ap == "1:x\n2:\n3:y\n");
let (_, o4ap_c) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-c"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4ap_c, "2\n");
let (_, o4a_neg) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("x\\n")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4a_neg, "1:x\n");
let (_, o4a_pos) = cli_run_slice(&[Str::lit("-U"), Str::lit("-n"), Str::lit("x\\n|q*")], "x\nyz\n", "u.txt", true)?;
assert_eq!(&*o4a_pos, "1:x\n2:yz\n");
// 3b. -U unterminated EOF count & -o, and -U -m budget (both default and -P).
let (_, o4u_c) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("\\w*\\s*$")], "x\n!", "u.txt", true)?;
assert_eq!(&*o4u_c, "1\n");
let (_, o4u_cm) = cli_run_slice(&[Str::lit("-U"), Str::lit("--count-matches"), Str::lit("\\w*\\s*$")], "x\n!", "u.txt", true)?;
assert_eq!(&*o4u_cm, "1\n");
let (_, o4u_o) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-b"), Str::lit("\\w*\\s*$")], "x\n!", "u.txt", true)?;
assert_eq!(&*o4u_o, "0:x\n");
let (_, o4pu_c) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-c"), Str::lit("\\w*\\s*$")], "x\n!", "u.txt", true)?;
assert_eq!(&*o4pu_c, "1\n");
let (_, o4pu_o) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-o"), Str::lit("-b"), Str::lit("\\w*\\s*$")], "x\n!", "u.txt", true)?;
assert_eq!(&*o4pu_o, "0:x\n");
let (_, o4m1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-m"), Str::lit("1"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4m1, "x\n");
let (_, o4m2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-m"), Str::lit("2"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4m2, "x\n\n");
let (_, o4pm1) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-m"), Str::lit("1"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4pm1, "x\n");
let (_, o4pm2) = cli_run_slice(&[Str::lit("-P"), Str::lit("-U"), Str::lit("-m"), Str::lit("2"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4pm2, "x\n\n");
let (_, o4cm2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-c"), Str::lit("-m"), Str::lit("2"), Str::lit("\\w*\\s*$")], "x\n\ny\n", "u.txt", true)?;
assert_eq!(&*o4cm2, "1\n");
// 4. P1 -P -o '\Z' on unterminated last line matches rg (prints whole line, rc=0).
let (h4b, o4b) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("\\Z")], "abc", "z.txt", true)?;
assert!(h4b.matched && o4b == "abc\n");
let (h4bb, o4bb) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-b"), Str::lit("\\Z")], "abc", "z.txt", true)?;
assert!(h4bb.matched && o4bb == "0:abc\n");
let (_, o4bc) = cli_run_slice(&[Str::lit("-P"), Str::lit("--count-matches"), Str::lit("\\Z")], "abc", "z.txt", true)?;
assert_eq!(&*o4bc, "1\n");
// 5. P1 zero-width matches step per byte on multi-byte UTF-8.
let (_, o4c1) = cli_run_slice(&[Str::lit("-o"), Str::lit("-b"), Str::lit("-e"), Str::new()], "xßy\n", "z.txt", true)?;
assert_eq!(&*o4c1, "0:\n1:\n2:\n3:\n4:\n");
let (_, o4c2) = cli_run_slice(&[Str::lit("--count-matches"), Str::lit("a|")], "xßy\n", "z.txt", true)?;
assert_eq!(&*o4c2, "5\n");
let (_, o4c3) = cli_run_slice(&[Str::lit("-P"), Str::lit("-o"), Str::lit("-b"), Str::lit("a|")], "xßy\n", "z.txt", true)?;
assert_eq!(&*o4c3, "0:\n1:\n2:\n3:\n4:\n");
let (_, o4c4) = cli_run_slice(&[Str::lit("-P"), Str::lit("--count-matches"), Str::lit("a|")], "xßy\n", "z.txt", true)?;
assert_eq!(&*o4c4, "5\n");
// 6. P1 --null-data trailing '\n' does not drop '\z' match; --stats --count-matches keeps floor 1.
let (h_nd, o_nd) = cli_run_slice(&[Str::lit("-P"), Str::lit("--null-data"), Str::lit("-o"), Str::lit("-b"), Str::lit("\\z")], "ab\n\0", "z.txt", true)?;
assert!(h_nd.matched && o_nd == "3:\0");
let (h_stcm, o_stcm) = cli_run_slice(&[Str::lit("-P"), Str::lit("--stats"), Str::lit("--count-matches"), Str::lit("\\Z")], "abc", "z.txt", true)?;
assert!(h_stcm.matched && o_stcm == "1\n" && h_stcm.matches == 1);
Ok(())
});
}

#[test]
fn p1_a_refused_stdout_write_is_the_documented_i_o_status_2_epipe_included() {
rt::testing::check(|| {
// `flush` writes through `std.os.write_raw_all`, so a reader that closes the pipe surfaces as
// the kernel's EPIPE and every write path -- values, -c lines, --version, help -- lands here.
{
let _layer_101 = rt::sys::stdio::BrokenPipe::provide();

assert_eq!(errno_exit(libc::EPIPE), 2);
}
// The full-disk errno takes the same status: a write that did not happen is an I/O error.
{
let _layer_102 = rt::sys::stdio::Full::provide();

assert_eq!(errno_exit(libc::ENOSPC), 2);
Ok(())
}
});
}

/// `ch` repeated `n` times.
pub(crate) fn flags_repeat(ch: &str, n: u64) -> Str {
let mut out: Str = Str::with_capacity(n as usize);
for _i in 0..n {
out.push_str(ch);
}
out
}

/// Runs a metadata-sorted search and returns `(matched, stdout)`.
pub(crate) fn flags_sorted(args: &Vec<Str>) -> Result<(bool, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let mut status: RunResult = RunResult { quiet: false, matched: false, had_error: false };
let out: TimeSortOutcome = search_time_sorted(&opts, &Engine::new(&opts).map_err(rt::OneOf4::D)?, false, &mut totals, &mut sink, &mut ctx, SinkMode::Buffer, &mut status).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((out.matched, rt::text::from_utf8_lossy(&sink)))
}

/// Sets `path`'s mtime to `stamp` (`yyyyMMddHHmm` UTC/local: `touch -t` on POSIX, PowerShell on Windows).
pub(crate) fn flags_touch(path: &str, stamp: &str) -> Result<(), IoError> {
let mut cmd: Command = rt::sys::command("touch");
rt::sys::arg(&mut cmd, "-t");
rt::sys::arg(&mut cmd, stamp);
rt::sys::arg(&mut cmd, path);
let outs: Vec<Output> = rt::sys::run_batch(&vec![cmd], 1)?;
if outs.len() != 1 || !matches!(outs[0].status, Exit::Code(0)) {
return Err(IoError { kind: IoKind::Other(1), path: rt::owned(&path) });
};
Ok(())
}

/// Explicitly stamps `path`'s creation, modification, and access times (`yyyyMMddHHmm`) so
/// `--sort accessed` and `--sort created` tests stay deterministic even when NTFS disables
/// automatic `LastAccessTime` updates or APFS uses `relatime`.
pub(crate) fn flags_stamp_times(path: &str, created: &str, modified: &str, accessed: &str) -> Result<(), IoError> {
// POSIX: move birthtime backwards first (macOS APFS/HFS+), then set mtime and atime separately.
let mut c1: Command = rt::sys::command("touch");
rt::sys::arg(&mut c1, "-t");
rt::sys::arg(&mut c1, created);
rt::sys::arg(&mut c1, path);
let outs1: Vec<Output> = rt::sys::run_batch(&vec![c1], 1)?;
if outs1.len() != 1 || !matches!(outs1[0].status, Exit::Code(0)) {
return Err(IoError { kind: IoKind::Other(1), path: rt::owned(&path) });
}
let mut c2: Command = rt::sys::command("touch");
rt::sys::arg(&mut c2, "-m");
rt::sys::arg(&mut c2, "-t");
rt::sys::arg(&mut c2, modified);
rt::sys::arg(&mut c2, path);
let outs2: Vec<Output> = rt::sys::run_batch(&vec![c2], 1)?;
if outs2.len() != 1 || !matches!(outs2[0].status, Exit::Code(0)) {
return Err(IoError { kind: IoKind::Other(1), path: rt::owned(&path) });
}
let mut c3: Command = rt::sys::command("touch");
rt::sys::arg(&mut c3, "-a");
rt::sys::arg(&mut c3, "-t");
rt::sys::arg(&mut c3, accessed);
rt::sys::arg(&mut c3, path);
let outs3: Vec<Output> = rt::sys::run_batch(&vec![c3], 1)?;
if outs3.len() != 1 || !matches!(outs3[0].status, Exit::Code(0)) {
return Err(IoError { kind: IoKind::Other(1), path: rt::owned(&path) });
};
Ok(())
}

#[test]
fn v0_1_5_r1_no_unicode_makes_w_ascii_only() {
rt::testing::check(|| {
{
let _layer_105 = rt::tasks::deterministic();
let _layer_106 = rt::sys::SystemFs::provide();
let _layer_107 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_uni")?;
let end_104__ = 'defer_104: {
let p: Str = match t_text(&root, "u.txt", "café word\n") { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
let (h_def, out_def) = match t_search(&p, &[Str::lit("-I"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_def.matched && out_def == "café\nword\n");
let (h_asc, out_asc) = match t_search(&p, &[Str::lit("-I"), Str::lit("-o"), Str::lit("--no-unicode"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_asc.matched && out_asc == "caf\nword\n");
// `--no-pcre2-unicode` scopes PCRE2's `\w` to ASCII (`(?-u)`), and `--no-unicode` makes
// `-w`'s boundary ASCII and `-i` fold ASCII-only.
let o_np: Options = match t_opts(&[Str::lit("--no-pcre2-unicode"), Str::lit("x")]) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(o_np.no_unicode);
let p_pw: Str = match t_text(&root, "p.txt", "café\n") { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
let (h_p, out_p) = match t_search(&p_pw, &[Str::lit("-I"), Str::lit("-P"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_p.matched && out_p == "café\n");
let (h_pn, out_pn) = match t_search(&p_pw, &[Str::lit("-I"), Str::lit("-P"), Str::lit("--no-pcre2-unicode"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_pn.matched && out_pn == "caf\n");
let p_w2: Str = match t_text(&root, "w2.txt", "aé\n") { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
let (h_wu, out_wu) = match t_search(&p_w2, &[Str::lit("-I"), Str::lit("-w"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(!h_wu.matched && out_wu.is_empty());
let (h_wa, out_wa) = match t_search(&p_w2, &[Str::lit("-I"), Str::lit("--no-unicode"), Str::lit("-w"), Str::lit("a")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_wa.matched && out_wa == "aé\n");
let p_sk: Str = match t_text(&root, "sk.txt", "ſſ\nss\n") { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
let (h_sk, out_sk) = match t_search(&p_sk, &[Str::lit("-I"), Str::lit("-i"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_sk.matched && out_sk == "ſſ\nss\n");
let (h_skn, out_skn) = match t_search(&p_sk, &[Str::lit("-I"), Str::lit("--no-unicode"), Str::lit("-i"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_skn.matched && out_skn == "ss\n");
let (h_fix, out_fix) = match t_search(&p, &[Str::lit("-I"), Str::lit("-F"), Str::lit("--no-unicode"), Str::lit("café")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_104 Err(e.into()) };
assert!(h_fix.matched && out_fix.contains("café"));
Ok(())
};
t_cleanup(&root);
end_104__
}
});
}

#[test]
fn v0_1_5_r1_g_accepts_a_posix_class_inside_a_character_class_and_rejects_an_unclosed_one() {
rt::testing::check(|| {
assert!(!t_parse_fails(&[Str::lit("-g"), Str::lit("[[:alpha:]}]*"), Str::lit("needle")]));
assert!(!t_parse_fails(&[Str::lit("-g"), Str::lit("[[:alpha:]]*"), Str::lit("needle")]));
assert!(!t_parse_fails(&[Str::lit("-g"), Str::lit("[[:alpha:]]"), Str::lit("needle")]));
assert!(t_parse_fails(&[Str::lit("-g"), Str::lit("[[:alpha:]"), Str::lit("needle")]));
assert!(t_parse_fails(&[Str::lit("-g"), Str::lit("[[:alpha:]}"), Str::lit("needle")]));
Ok(())
});
}

/// Searches `paths` in order through one [[Ctx]], as `main` does for explicit roots.
pub(crate) fn flags_search_seq(paths: &Vec<Str>, args: &Vec<Str>) -> Result<(bool, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let color: bool = matches!(opts.color, ColorMode::Always);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let mut matched: bool = false;
for i in 0..paths.len() as u64 {
let hit: FileHit = search_file(paths[i as usize].as_bytes(), &opts, &e, color, PathOrigin::Explicit, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
if hit.matched {
matched = true;
}
}
Ok((matched, rt::text::from_utf8_lossy(&sink)))
}

/// Runs a directory search the way `main` does, globs and ignore files included.
pub(crate) fn flags_dir_filtered(root: &str, args: &Vec<Str>) -> Result<(bool, Str), rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let opts: Options = t_opts(args).map_err(rt::OneOf3::B)?;
let wo: heme_walk::Options = walk_opts(&vec![rt::owned(&root)], &opts, gitignore_policy(&opts));
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let res: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &wo.global_ignore, &wo.excludes, &opts, &Engine::new(&opts).map_err(rt::OneOf3::C)?, false, 2, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok((res.matched, rt::text::from_utf8_lossy(&sink)))
}

#[test]
fn v0_1_5_r1_r4_p_no_pcre2_unicode_folds_ascii_only_never_rebuilding_a_unicode_needle() {
rt::testing::check(|| {
{
let _layer_110 = rt::tasks::deterministic();
let _layer_111 = rt::sys::SystemFs::provide();
let _layer_112 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v015_pcrefold")?;
let end_109__ = 'defer_109: {
let p: Str = match t_text(&root, "sk.txt", "ſſ\n") { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
// `MatchFlags.ascii_fold` has to read [[query_no_unicode]]: the literal engine is already
// built ASCII-only, so a false flag here would rebuild a Unicode fold needle and match
// `ſſ`. `--no-pcre2-unicode` is the PCRE2-scoped alias, and the Unicode default still folds.
let (h_np, out_np) = match t_search(&p, &[Str::lit("-I"), Str::lit("-P"), Str::lit("--no-pcre2-unicode"), Str::lit("-i"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
assert!(!h_np.matched && out_np.is_empty());
let (h_nu, out_nu) = match t_search(&p, &[Str::lit("-I"), Str::lit("-P"), Str::lit("--no-unicode"), Str::lit("-i"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
assert!(!h_nu.matched && out_nu.is_empty());
let (h_u, out_u) = match t_search(&p, &[Str::lit("-I"), Str::lit("-P"), Str::lit("-i"), Str::lit("ss")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_109 Err(e.into()) };
assert!(h_u.matched && out_u == "ſſ\n");
Ok(())
};
t_cleanup(&root);
end_109__
}
});
}

pub(crate) fn bgrep_env_map_jfhome() -> EnvMap {
bgrep_env_map(&[(Str::lit("HOME"), Str::lit("/tmp/b2_bgrep_jf_home"))])
}

/// `HOME` fixed to the global-gitignore home each ignore test prepares; every other var is unset.
pub struct JFHome;
impl JFHome {
pub fn provide() -> rt::service::Provided {
rt::sys::ENV.provide_fixed(&(&Self as &dyn rt::sys::Env))
}
}
impl rt::sys::Env for JFHome {
fn var(&self, name: &str) -> Option<Str> {
bgrep_env_map_jfhome().get(name)
}
fn var_bytes(&self, name: &str) -> Option<Bytes> {
bgrep_env_map_jfhome().get_bytes(name)
}
fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
bgrep_env_map_jfhome().entries_bytes()
}
fn arg(&self, _i: u64) -> Option<Str> {
None
}
fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
None
}
fn hostname(&self) -> Result<Str, IoError> {
Ok(Str::lit("test"))
}
}

/// Parses `argv` exactly as `main` does (config expansion excluded), leaving the options raw:
/// each helper builds its engine on that parse first and settles [[normalize_multiline]] and the
/// pipe defaults afterwards, which is `run_with_args`' order.
pub(crate) fn config_opts(argv: &Vec<Str>) -> Result<Options, Fault> {
parse_argv(argv)
}

/// `rg`'s pipe output defaults, applied after [[normalize_multiline]] as `run_with_args` does.
pub(crate) fn config_output_defaults(opts: &mut Options) {
apply_output_defaults(opts, OutputEnv { stdout_tty: false, single_file: false, sole_stdin: false });
}

pub(crate) fn config_put(path: &str, text: &str) -> Result<(), IoError> {
rt::sys::fs::write(path, &text.as_bytes().to_vec())
}

/// Runs one directory search through `par_search_dir` at `workers` and returns its stdout.
pub(crate) fn config_files_par(root: &str, args: &Vec<Str>, workers: u64) -> Result<Str, rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let mut opts: Options = config_opts(args).map_err(rt::OneOf3::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
normalize_multiline(&mut opts);
config_output_defaults(&mut opts);
let wo: heme_walk::Options = walk_opts(&vec![rt::owned(&root)], &opts, gitignore_policy(&opts));
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let _out: ParDirOutcome = par_search_dir(root.as_bytes(), RootPrefix::Keep, &wo.global_ignore, &wo.excludes, &opts, &e, false, workers, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok(rt::text::from_utf8_lossy(&sink))
}

/// Runs one directory search through the unsorted multi-root walker and returns its stdout.
pub(crate) fn config_files_unsorted(root: &str, args: &Vec<Str>) -> Result<Str, rt::OneOf3<Errno, Fault, heme_regex::Refused>> {
let mut opts: Options = config_opts(args).map_err(rt::OneOf3::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf3::C)?;
normalize_multiline(&mut opts);
config_output_defaults(&mut opts);
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let _out: ParDirOutcome = par_search_dirs_unsorted(&[path_bytes(root.as_bytes())], RootPrefix::Keep, &opts, &e, false, 2, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx).map_err(rt::OneOf3::A)?;
Ok(rt::text::from_utf8_lossy(&sink))
}

/// Runs one `--sort modified` (`--files` collection) search and returns its stdout.
pub(crate) fn config_files_time(root: &str, args: &Vec<Str>) -> Result<Str, rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let mut opts: Options = config_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
normalize_multiline(&mut opts);
config_output_defaults(&mut opts);
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let mut status: RunResult = RunResult { matched: false, had_error: false, quiet: false };
let _out: TimeSortOutcome = search_time_sorted(&opts, &e, false, &mut totals, &mut sink, &mut ctx, SinkMode::Buffer, &mut status).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok(rt::text::from_utf8_lossy(&sink))
}

/// Searches one explicit file after loading `-f`/`--file` patterns, as `main` does.
pub(crate) fn config_search(path: &str, args: &Vec<Str>, origin: PathOrigin) -> Result<(FileHit, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let mut opts: Options = config_opts(args).map_err(rt::OneOf4::B)?;
if !opts.pattern_files.is_empty() {
let _ = load_pattern_files(&mut opts).map_err(rt::OneOf4::B)?;
}
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
normalize_multiline(&mut opts);
config_output_defaults(&mut opts);
let color: bool = matches!(opts.color, ColorMode::Always);
let shape: Shape = file_shape(&opts);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
if matches!(shape, Shape::Context) {
Ctx::begin_file(&mut ctx);
}
let mut scratch: Bytes = Bytes::with_capacity(READ_BLOCK as usize);
let mut sink: Bytes = Bytes::new();
let hit: FileHit = search_file(path.as_bytes(), &opts, &e, color, origin, &mut scratch, &mut sink, &mut ctx, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, rt::text::from_utf8_lossy(&sink)))
}

#[test]
fn v0_1_5_windows_roots_format_with_backslash_separators_and_posix_roots_keep_slashes() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
let px: PathFlavor = PathFlavor::Posix;
// 1. The shown root gains the platform separator exactly once (drive, forward-slash drive, UNC).
assert_eq!(&*t_msp_in(b"C:\\dir", RootPrefix::Keep, win), "C:\\dir\\");
assert_eq!(&*t_msp_in(b"C:/dir", RootPrefix::Keep, win), "C:/dir\\");
assert_eq!(&*t_msp_in(b"\\\\server\\share", RootPrefix::Keep, win), "\\\\server\\share\\");
assert_eq!(&*t_msp_in(b"C:\\dir\\", RootPrefix::Keep, win), "C:\\dir\\");
assert_eq!(&*t_msp_in(b".", RootPrefix::StripDot, win), "");
assert_eq!(&*t_msp_in(b"d", RootPrefix::Keep, px), "d/");
assert_eq!(&*t_msp_in(b"/abs/dir", RootPrefix::Keep, px), "/abs/dir/");
// 2. Displayed leaves join with the flavor separator (never `C:\dir/sub/file.txt`).
assert_eq!(&*t_fsl_in(b"C:\\dir\\", b"sub", b"file.txt", true, win), "C:\\dir\\sub\\file.txt");
assert_eq!(&*t_fsl_in(b"d\\", b"a/b", b"c.txt", true, win), "d\\a\\b\\c.txt");
assert_eq!(&*t_fsl_in(b"", b"", b"top.txt", true, win), "top.txt");
assert_eq!(&*t_fsl_in(b"", b"a/b", b"c.txt", true, win), "a\\b\\c.txt");
assert_eq!(&*t_fsl_in(b"C:\\dir\\", b"sub", b"file.txt", false, win), "");
assert_eq!(&*t_fsl_in(b"dir/", b"sub", b"file.txt", true, px), "dir/sub/file.txt");
assert_eq!(&*t_fsl_in(b"", b"", b"top.txt", true, px), "top.txt");
Ok(())
});
}

/// Writes `xs` verbatim and returns the path.
pub(crate) fn stream_raw(root: &str, name: &str, xs: &[u8]) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
let mut v: Vec<u8> = "".as_bytes().to_vec();
for i in 0..xs.len() as u64 {
v.push(xs[i as usize]);
}
rt::sys::fs::write(&p, &v)?;
Ok(p.clone())
}

/// Writes `parts` as UTF-16 code units, each part followed by one NUL unit, with an optional BOM.
pub(crate) fn stream_utf16(root: &str, name: &str, parts: &[Str], be: bool, bom: bool) -> Result<Str, IoError> {
let p: Str = t_host_join(root, name);
let mut v: Vec<u8> = "".as_bytes().to_vec();
if bom {
if be {
v.push(0xFE);
v.push(0xFF);
} else {
v.push(0xFF);
v.push(0xFE);
}
}
for k in 0..parts.len() as u64 {
let t = &parts[k as usize];
for i in 0..t.len() as u64 {
let c: u8 = t.as_bytes()[i as usize];
if be {
v.push(0);
v.push(c);
} else {
v.push(c);
v.push(0);
}
}
v.push(0);
v.push(0);
}
rt::sys::fs::write(&p, &v)?;
Ok(p.clone())
}

/// Whether `out` is exactly `n` NUL-terminated records holding no bytes.
pub(crate) fn stream_nul_records(out: &str, n: u64) -> bool {
if out.len() as u64 != n {
return false;
}
for i in 0..out.len() as u64 {
if out.as_bytes()[i as usize] != 0 {
return false;
}
}
true
}

/// Whether `Engine.new` refuses `argv`'s query with `regex.Refused` (the exit-2 pattern errors).
pub(crate) fn stream_engine_refuses(argv: &Vec<Str>) -> Result<bool, Fault> {
Ok(match 'try_117: {
let o: Options = match t_opts(argv) { Ok(v) => v, Err(e) => break 'try_117 Err(rt::OneOf2::A(e)) };
let _e: Engine = match Engine::new(&o) { Ok(v) => v, Err(e) => break 'try_117 Err(rt::OneOf2::B(e)) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::B(heme_regex::Refused { .. })) => true, Err(rt::OneOf2::A(Fault::Usage(..))) => false, Err(rt::OneOf2::A(Fault::Help) | rt::OneOf2::A(Fault::Version) | rt::OneOf2::A(Fault::TypeList)) => false, })
}

/// The single value of `--path-separator` in `o` as text, or `""` when unset (one byte, printed
/// as the scalar of the same value; the output itself writes the raw byte).
pub(crate) fn stream_sep(o: &Options) -> Str {
match o.path_separator {
Some(b) => rt::text::from_scalar(b as u32),
None => Str::new(),
}
}

#[test]
fn v0_1_6_no_unicode_matches_raw_bytes_and_u_restores_unicode() {
rt::testing::check(|| {
{
let _layer_119 = rt::tasks::deterministic();
let _layer_120 = rt::sys::SystemFs::provide();
let _layer_121 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_nouni")?;
let end_118__ = 'defer_118: {
let ff: Str = match stream_raw(&root, "ff", b"\xff\n") { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
let cafe: Str = match t_text(&root, "cafe", "café\n") { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
let eacute: Str = match t_text(&root, "eacute", "é\n") { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
// `\xff` matches the raw byte in byte mode only (rg writes 377, not U+00FF's UTF-8).
let (h_ff, out_ff) = match t_search(&ff, &[Str::lit("--no-unicode"), Str::lit("-a"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit("\\xff")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_ff.matched && out_ff == "1\n");
let (h_ffu, out_ffu) = match t_search(&ff, &[Str::lit("-a"), Str::lit("-I"), Str::lit("\\xff")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(!h_ffu.matched && out_ffu.is_empty());
// Dot and a negated class step single bytes: `é` is two matches, not one.
let (h_d, out_d) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit(".")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_d.matched && out_d == "2\n");
let (h_du, out_du) = match t_search(&eacute, &[Str::lit("-I"), Str::lit("--count-matches"), Str::lit(".")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_du.matched && out_du == "1\n");
let (h_n, out_n) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit("[^a]")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_n.matched && out_n == "2\n");
// `\w+` is ASCII-only until an inline `(?u)` widens it back over `café`.
let (h_w, out_w) = match t_search(&cafe, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_w.matched && out_w == "caf\n");
let (h_u, out_u) = match t_search(&cafe, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-o"), Str::lit("(?u)\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_u.matched && out_u == "café\n");
let (h_us, out_us) = match t_search(&cafe, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-o"), Str::lit("(?u:\\w+)")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_us.matched && out_us == "café\n");
// `--pcre2-unicode` and `--unicode` re-enable the Unicode fold/classes, last-flag-wins.
let (h_p, out_p) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("--pcre2-unicode"), Str::lit("-I"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(h_p.matched && out_p == "é\n");
let (h_r, out_r) = match t_search(&eacute, &[Str::lit("--pcre2-unicode"), Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-o"), Str::lit("\\w+")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_118 Err(e.into()) };
assert!(!h_r.matched && out_r.is_empty());
Ok(())
};
t_cleanup(&root);
end_118__
}
});
}

#[test]
fn v0_1_6_r3a_f_stays_literal_under_byte_mode_w() {
rt::testing::check(|| {
{
let _layer_123 = rt::tasks::deterministic();
let _layer_124 = rt::sys::SystemFs::provide();
let _layer_125 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_r3a")?;
let end_122__ = 'defer_122: {
let axb: Str = match t_text(&root, "axb", "axb\n") { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
let adotb: Str = match t_text(&root, "adotb", "a.b\n") { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
let abr: Str = match t_text(&root, "abr", "a[0\n") { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
let iflag: Str = match t_text(&root, "iflag", "(?i)ABC\n(?i)abc\n") { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
// \`-F\` under byte-mode \`-w\` escapes the literal before the regex engine sees it, so \`a.b\`
// is three bytes (not "any byte") and \`a[0\` compiles instead of exiting 2.
let (h_bad, out_bad) = match t_search(&axb, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-w"), Str::lit("-F"), Str::lit("--count-matches"), Str::lit("a.b")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
assert!(h_bad.matched == false);
assert_eq!(out_bad.len() as u64, 0);
let (h_dot, out_dot) = match t_search(&adotb, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-w"), Str::lit("-F"), Str::lit("--count-matches"), Str::lit("a.b")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
assert!(h_dot.matched && out_dot == "1\n");
let (h_br, out_br) = match t_search(&abr, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-w"), Str::lit("-F"), Str::lit("--count-matches"), Str::lit("a[0")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
assert!(h_br.matched && out_br == "1\n");
let (h_cs, out_cs) = match t_search(&iflag, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-w"), Str::lit("-F"), Str::lit("-s"), Str::lit("--count-matches"), Str::lit("(?i)ABC")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
assert!(h_cs.matched && out_cs == "1\n");
let (h_ci, out_ci) = match t_search(&iflag, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-w"), Str::lit("-F"), Str::lit("-i"), Str::lit("--count-matches"), Str::lit("(?i)ABC")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_122 Err(e.into()) };
assert!(h_ci.matched && out_ci == "2\n");
Ok(())
};
t_cleanup(&root);
end_122__
}
});
}

#[test]
fn v0_1_6_r3b_byte_mode_w_accepts_an_ill_formed_byte_as_a_non_word_neighbour() {
rt::testing::check(|| {
{
let _layer_127 = rt::tasks::deterministic();
let _layer_128 = rt::sys::SystemFs::provide();
let _layer_129 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_r3b")?;
let end_126__ = 'defer_126: {
let ff1: Str = match stream_raw(&root, "ff1", b"\xfffoo\n") { Ok(v) => v, Err(e) => break 'defer_126 Err(e.into()) };
let ff2: Str = match stream_raw(&root, "ff2", b"foo\xff\n") { Ok(v) => v, Err(e) => break 'defer_126 Err(e.into()) };
// An ill-formed byte next to the match is a non-word byte in byte mode, so \`-w\` matches
// (rg counts one for each).
let (h_ff1, out_ff1) = match t_search(&ff1, &[Str::lit("--no-unicode"), Str::lit("-a"), Str::lit("-I"), Str::lit("-w"), Str::lit("--count-matches"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_126 Err(e.into()) };
assert!(h_ff1.matched && out_ff1 == "1\n");
let (h_ff2, out_ff2) = match t_search(&ff2, &[Str::lit("--no-unicode"), Str::lit("-a"), Str::lit("-I"), Str::lit("-w"), Str::lit("--count-matches"), Str::lit("foo")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_126 Err(e.into()) };
assert!(h_ff2.matched && out_ff2 == "1\n");
Ok(())
};
t_cleanup(&root);
end_126__
}
});
}

#[test]
fn v0_1_6_r3c_crlf_pcre2_fallback_validates_the_byte_dialect() {
rt::testing::check(|| {
{
let _layer_130 = rt::tasks::deterministic();
let _layer_131 = rt::sys::SystemFs::provide();
let _layer_132 = rt::sys::SystemStdio::provide();

// A non-ASCII class is refused under \`--no-unicode\` (rg exits 2) instead of silently
// compiling in PCRE2, which is where the \`--crlf\` multiline shortcut sends the pattern.
assert!(stream_engine_refuses(&vec![Str::lit("--crlf"), Str::lit("-x"), Str::lit("--no-unicode"), Str::lit("[é]")])?);
Ok(())
}
});
}

#[test]
fn v0_1_6_r3d_byte_mode_empty_matches_step_one_byte_lazy_or_replaced() {
rt::testing::check(|| {
{
let _layer_134 = rt::tasks::deterministic();
let _layer_135 = rt::sys::SystemFs::provide();
let _layer_136 = rt::sys::SystemStdio::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_v016_r3d")?;
let end_133__ = 'defer_133: {
let eacute: Str = match t_text(&root, "eacute", "é\n") { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
// \`a*?\` takes the PikeVM, whose scan must not round the start up to a scalar boundary in
// byte mode: \`é\n\` holds three empty matches, and the replacement prints each byte.
let (h_lazy, out_lazy) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("--count-matches"), Str::lit("a*?")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(h_lazy.matched && out_lazy == "3\n");
let (h_rep, out_rep) = match t_search(&eacute, &[Str::lit("--no-unicode"), Str::lit("-I"), Str::lit("-r"), Str::lit("X"), Str::lit("a*")], PathOrigin::Explicit) { Ok(v) => v, Err(e) => break 'defer_133 Err(e.into()) };
assert!(h_rep.matched && out_rep == rt::text::from_utf8_lossy(b"X\xc3X\xa9X\n"));
Ok(())
};
t_cleanup(&root);
end_133__
}
});
}

#[test]
fn p0_vimgrep_emits_one_exact_row_per_match_on_a_2048_match_line_buffered_and_live() {
rt::testing::check(|| {
let mut line: Vec<u8> = vec![65; 2048];
line.push(10);
let data = &line[..];
let o: Options = t_opts(&[Str::lit("--vimgrep"), Str::lit(".")])?;
let e: Engine = Engine::new(&o)?;
let found: Scan = scan_block(data, &o, &e, None, true)?;
assert_eq!(found.lines.len() as u64, 1);
assert_eq!(found.lines[0].matches.len() as u64, 2048);
let mut buf: Bytes = Bytes::new();
render_scan_block(&mut buf, b"a.txt", data, &found, 1, 0, &o, &e, false);
let rendered: Str = bytes_to_str(&buf)?;
assert_eq!(rt::text::count(&rendered, "\n"), 2048);
assert!(rendered.starts_with("a.txt:1:1:AAAA"));
assert!(rendered.contains("a.txt:1:2048:"));
// The in-memory (Buffer) route through search_slice_live is the same renderer, byte for byte.
let bshape: Shape = file_shape(&o);
let mut bsink: Bytes = Bytes::new();
let mut bctx: Ctx = Ctx::new(0, 0);
let _bh: FileHit = search_slice_live(b"a.txt", &o, &e, false, data, BinaryCheck::Checked, &mut bsink, &mut bctx, &make_paint(b"a.txt", &o, false, bshape), bshape, SinkMode::Buffer)?;
assert_eq!(&*bytes_to_str(&bsink)?, &*rendered);
// The live row loop stays under OUT_CHUNK here, so no row flush ever reaches fd 1 while
// its bytes still have to match the buffered twin exactly.
let mut small: Vec<u8> = vec![65; 200];
small.push(10);
let sdata = &small[..];
let sfound: Scan = scan_block(sdata, &o, &e, None, true)?;
let mut sbuf: Bytes = Bytes::new();
render_scan_block(&mut sbuf, b"a.txt", sdata, &sfound, 1, 0, &o, &e, false);
let want: Str = bytes_to_str(&sbuf)?;
let mut live: Bytes = Bytes::new();
let emitted: u64 = render_scan_block_live(&mut live, b"a.txt", sdata, &sfound, 1, 0, &o, &e, false, SinkMode::Flush)?;
let got: Str = bytes_to_str(&live)?;
assert_eq!(emitted, got.len() as u64);
assert_eq!(&*got, &*want);
assert_eq!(rt::text::count(&got, "\n"), 200);
assert!(got.starts_with("a.txt:1:1:AAAA"));
assert!(got.contains("a.txt:1:200:"));
Ok(())
});
}

#[test]
fn p1_json_base64s_an_invalid_utf_8_giant_line_identically_buffered_and_streamed() {
rt::testing::check(|| {
let mut pad: Vec<u8> = vec![128; 6000];
let hitv: Vec<u8> = "hit\n".as_bytes().to_vec();
pad.extend_from_slice(&hitv);
let data = &pad[..];
let o: Options = t_opts(&[Str::lit("-a"), Str::lit("--json"), Str::lit("hit")])?;
let e: Engine = Engine::new(&o)?;
let mut b64: Str = Str::new();
rt::enc::push_base64(&mut b64, data, data.len() as u64, Base64::Standard);
let want: Str = rt::text(&[&"{\"type\":\"match\",\"data\":{\"path\":{\"text\":\"a.txt\"},\"lines\":{\"bytes\":\"", &b64, &"\"},\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{\"match\":{\"text\":\"hit\"},\"start\":6000,\"end\":6003}]}}\n"]);
let found: Scan = scan_block(data, &o, &e, None, true)?;
assert!(found.lines.len() == 1 && found.lines[0].matches.len() == 1);
let mut buf: Bytes = Bytes::new();
render_scan_block(&mut buf, b"a.txt", data, &found, 1, 0, &o, &e, false);
assert_eq!(&*bytes_to_str(&buf)?, &*want);
let mut live: Bytes = Bytes::new();
let emitted: u64 = render_scan_block_live(&mut live, b"a.txt", data, &found, 1, 0, &o, &e, false, SinkMode::Flush)?;
assert_eq!(emitted, want.len() as u64);
assert_eq!(&*bytes_to_str(&live)?, &*want);
Ok(())
});
}

#[test]
fn p1_u_r_keeps_a_replacement_s_newline_and_json_sees_0_across_the_block() {
rt::testing::check(|| {
let o_a: Options = argv_opts(&[Str::lit("-U"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-I"), Str::lit("-N")])?;
assert_eq!(&*whole_out("ab\ncb\n", &o_a)?, "a[b\n]c[b\n]\n");
// `-N` is no-line-number; only `-I` drops the filename prefix.
let o_n: Options = argv_opts(&[Str::lit("-U"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-N")])?;
assert!(rt::text::starts_with(&whole_out("ab\ncb\n", &o_n)?, "a.txt:"));
let o_x: Options = argv_opts(&[Str::lit("-U"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("X"), Str::lit("-I"), Str::lit("-N")])?;
assert_eq!(&*whole_out("ab\ncb\n", &o_x)?, "aXcX\n");
let o_na: Options = argv_opts(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-I")])?;
assert_eq!(&*whole_out("ab\ncb\n", &o_na)?, "1:a[b\n2:]c[b\n3:]\n");
let o_nb: Options = argv_opts(&[Str::lit("-U"), Str::lit("-n"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("[$0]"), Str::lit("-I")])?;
assert_eq!(&*whole_out("ab\ncd\ncb\n", &o_nb)?, "1:a[b\n2:]\n3:c[b\n4:]\n");
// A multiline replacement expands $0 against the whole block, newline included.
let o_j: Options = argv_opts(&[Str::lit("--json"), Str::lit("-U"), Str::lit("-F"), Str::lit("-e"), Str::lit("b\n"), Str::lit("-r"), Str::lit("[$0]")])?;
assert!(rt::text::contains(&whole_out("ab\ncb\n", &o_j)?, "\"replacement\":{\"text\":\"[b\\n]\"}"));
// open_line replaces into a continued line: line 1 has no path prefix, line 2 does.
let o_ol: Options = t_opts(&[Str::lit("-U"), Str::lit("-F"), Str::lit("-N"), Str::lit("ab")])?;
let e_ol: Engine = Engine::new(&o_ol)?;
let fmt_ol: Format = fmt_for(&o_ol, false);
assert!(fmt_ol.show_path && !fmt_ol.show_line);
let data_ol: Vec<u8> = text("ab\ncd\n");
let d_ol = &data_ol[..];
let blk_ol: MultiBlock = MultiBlock { start: 0, full_end: d_ol.len() as u64, first_line: 1, line_count: 2, subs: vec![Submatch { start: 0, end: d_ol.len() as u64 }] };
let p_ol: &[u8] = b"dir/f.txt";
let mut out_ol: Bytes = Bytes::new();
let open_ol: bool = emit_multi_replace_block(&mut out_ol, p_ol, d_ol, &blk_ol, "X\nY\n", &o_ol, fmt_ol, &e_ol, true);
assert!(!open_ol && bytes_to_str(&out_ol)? == "X\ndir/f.txt:Y\n");
let mut empty_ol: Bytes = Bytes::new();
let empty_open: bool = emit_multi_replace_block(&mut empty_ol, p_ol, d_ol, &blk_ol, "", &o_ol, fmt_ol, &e_ol, true);
assert!(empty_open && empty_ol.is_empty());
let empty_stay: bool = emit_multi_replace_block(&mut empty_ol, p_ol, d_ol, &blk_ol, "", &o_ol, fmt_ol, &e_ol, false);
assert!(!empty_stay && empty_ol.is_empty());
Ok(())
});
}

#[test]
fn p1_passthru_v_keeps_o_r_json_and_vimgrep_spans() {
rt::testing::check(|| {
let base: Str = Str::lit("foobar\nbaz\n");
assert_eq!(&*whole_out(&base, &argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-o"), Str::lit("-I"), Str::lit("foo")])?)?, "1-foo\n2:baz\n");
assert_eq!(&*whole_out(&base, &argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-r"), Str::lit("X"), Str::lit("-I"), Str::lit("foo")])?)?, "1-Xbar\n2:baz\n");
assert_eq!(&*whole_out(&base, &argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-o"), Str::lit("-r"), Str::lit("X"), Str::lit("-I"), Str::lit("foo")])?)?, "1-X\n2:baz\n");
assert_eq!(&*whole_out(&base, &argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-n"), Str::lit("-o"), Str::lit("-I"), Str::lit("foo")])?)?, "1-foo\n2:baz\n");
let j: Str = whole_out(&base, &argv_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("--json"), Str::lit("foo")])?)?;
assert_eq!(rt::text::count(&j, "\"type\":\"context\""), 1);
assert_eq!(rt::text::count(&j, "\"type\":\"match\""), 1);
assert!(j.contains("\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3}]"));
assert!(j.contains("\"line_number\":2,\"absolute_offset\":7,\"submatches\":[]"));
assert_eq!(&*whole_out(&base, &t_opts(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("--vimgrep"), Str::lit("foo")])?)?, "a.txt-1-1-foobar\na.txt:2:baz\n");
// `-U -v --passthru` prints every line once in order; the -v-selected line keeps its context
// separator and the pattern line keeps the match separator.
assert_eq!(&*whole_out(&base, &argv_opts(&[Str::lit("-U"), Str::lit("-v"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-I"), Str::lit("foo")])?)?, "1-foobar\n2:baz\n");
Ok(())
});
}

pub(crate) fn passthru_opt_eq(got: Option<u64>, want: u64) -> bool {
match got {
Some(v) => v == want,
None => false,
}
}

pub(crate) fn stream_two(args: &[Str], p1: &[u8], p2: &[u8]) -> Result<(FileHit, StreamState, Str), rt::OneOf4<Errno, Fault, NotFound, heme_regex::Refused>> {
let opts: Options = argv_opts(args).map_err(rt::OneOf4::B)?;
let e: Engine = Engine::new(&opts).map_err(rt::OneOf4::D)?;
let shape: Shape = file_shape(&opts);
let mut st: StreamState = StreamState { base: 0, line_no: 1, remaining: file_limit(&opts), matched_lines: 0, matches: 0, started: false, stopped: None, stop_line: 0, done: false, binary_offset: None, bytes_printed: 0, start_ns: 0, last_match_end: 0, keep_summary_after: false };
let mut sink: Bytes = Bytes::with_capacity(256);
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let paint: Paint = make_paint(b"a.txt", &opts, false, shape);
stream_part(b"a.txt", &opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, p1).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
if !st.done {
stream_part(b"a.txt", &opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, p2).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
}
let hit: FileHit = finish_stream_ok(b"a.txt", &opts, &e, st, p1.len() as u64 + p2.len() as u64, &mut sink, &mut ctx, &paint, shape, SinkMode::Buffer).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::C(e) })?;
Ok((hit, st, rt::text::from_utf8_lossy(&sink)))
}

#[test]
fn passthru_v_m_shares_inverted_match_budget_across_whole_null_data_and_streamed_output() {
rt::testing::check(|| {
let doc: Str = Str::lit("a\nx\nb\nc\n");
let (hw, ow) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x")], &doc, "a.txt", true)?;
assert!(hw.matched && hw.matched_lines == 1 && hw.matches == 0);
assert_eq!(&*ow, "1:a\n2-x\n3-b\n4-c\n");
let (hwp, owp) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("x")], &doc, "a.txt", false)?;
assert!(hwp.matched && hwp.matched_lines == 1);
assert_eq!(&*owp, "a.txt:1:a\na.txt-2-x\na.txt-3-b\na.txt-4-c\n");
let (hw2, ow2) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("2"), Str::lit("-I"), Str::lit("x")], &doc, "a.txt", true)?;
assert!(hw2.matched && hw2.matched_lines == 2);
assert_eq!(&*ow2, "1:a\n2-x\n3:b\n4-c\n");
let (hw0, ow0) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("0"), Str::lit("-I"), Str::lit("x")], &doc, "a.txt", true)?;
assert!(!hw0.matched && hw0.matched_lines == 0 && ow0 == "");
let (hall, oall) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x")], "x\nx\n", "a.txt", true)?;
assert!(!hall.matched && hall.matched_lines == 0 && oall == "1-x\n2-x\n");
let (hq, oq) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-q"), Str::lit("-m"), Str::lit("1"), Str::lit("x")], &doc, "a.txt", true)?;
assert!(hq.matched && hq.matched_lines == 1 && oq == "");
let (hj, oj) = cli_run_slice(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("--json"), Str::lit("x")], &doc, "a.txt", true)?;
assert!(hj.matched && hj.matched_lines == 1 && hj.matches == 0);
assert_eq!(rt::text::count(&oj, "\"type\":\"match\""), 1);
assert_eq!(rt::text::count(&oj, "\"type\":\"context\""), 3);
assert!(oj.contains("\"matched_lines\":1,\"matches\":0"));
// True multiline (crossing pattern) keeps uncovered lines as matches under -m > 0 and reports
// the rendered count, while still suppressing output under -m 0 (matching rg 16.0.0).
let mdoc: Str = Str::lit("a\nx\ny\nb\nc\n");
let (hml, oml) = cli_run_slice(&[Str::lit("-U"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x\\ny")], &mdoc, "a.txt", true)?;
assert!(hml.matched && hml.matched_lines == 3 && hml.matches == 0);
assert_eq!(&*oml, "1:a\n2-x\n3-y\n4:b\n5:c\n");
let (hmlj, omlj) = cli_run_slice(&[Str::lit("-U"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("--json"), Str::lit("x\\ny")], &mdoc, "a.txt", true)?;
assert!(hmlj.matched && hmlj.matched_lines == 3 && hmlj.matches == 0);
assert_eq!(rt::text::count(&omlj, "\"type\":\"match\""), 3);
assert_eq!(rt::text::count(&omlj, "\"type\":\"context\""), 2);
assert!(omlj.contains("\"matched_lines\":3,\"matches\":0"));
let (hml0, oml0) = cli_run_slice(&[Str::lit("-U"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("0"), Str::lit("-I"), Str::lit("x\\ny")], &mdoc, "a.txt", true)?;
assert!(!hml0.matched && hml0.matched_lines == 0 && oml0 == "");
let (hml0j, oml0j) = cli_run_slice(&[Str::lit("-U"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("0"), Str::lit("--json"), Str::lit("x\\ny")], &mdoc, "a.txt", true)?;
assert!(!hml0j.matched && hml0j.matched_lines == 0 && oml0j == "");
let (hml_all, oml_all) = cli_run_slice(&[Str::lit("-U"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x\\ny")], "x\ny\n", "a.txt", true)?;
assert!(!hml_all.matched && hml_all.matched_lines == 0 && oml_all == "1-x\n2-y\n");
// NUL-delimited records share the same inverted-match budget.
let nd: &[u8] = b"a\x00x\x00b\x00c\x00";
let o_nd: Options = argv_opts(&[Str::lit("--null-data"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x")])?;
let e_nd: Engine = Engine::new(&o_nd)?;
let sh_nd: Shape = file_shape(&o_nd);
let mut sink_nd: Bytes = Bytes::new();
let mut ctx_nd: Ctx = Ctx::new(0, 0);
let h_nd: FileHit = search_slice(b"a.txt", &o_nd, &e_nd, false, nd, BinaryCheck::Checked, &mut sink_nd, &mut ctx_nd, &make_paint(b"a.txt", &o_nd, false, sh_nd), sh_nd)?;
let want_nd: &[u8] = b"1:a\x002-x\x003-b\x004-c\x00";
assert!(h_nd.matched && h_nd.matched_lines == 1 && &sink_nd == want_nd);
let o_ndj: Options = argv_opts(&[Str::lit("--null-data"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("--json"), Str::lit("x")])?;
let e_ndj: Engine = Engine::new(&o_ndj)?;
let sh_ndj: Shape = file_shape(&o_ndj);
let mut sink_ndj: Bytes = Bytes::new();
let mut ctx_ndj: Ctx = Ctx::new(0, 0);
let h_ndj: FileHit = search_slice(b"a.txt", &o_ndj, &e_ndj, false, nd, BinaryCheck::Checked, &mut sink_ndj, &mut ctx_ndj, &make_paint(b"a.txt", &o_ndj, false, sh_ndj), sh_ndj)?;
let out_ndj: Str = rt::text::from_utf8_lossy(&sink_ndj);
assert!(h_ndj.matched && h_ndj.matched_lines == 1);
assert_eq!(rt::text::count(&out_ndj, "\"type\":\"match\""), 1);
assert_eq!(rt::text::count(&out_ndj, "\"type\":\"context\""), 3);
assert!(out_ndj.contains("\"matched_lines\":1,\"matches\":0"));
// Streamed blocks split after line 1 carry the remaining budget without debiting positive hits.
{
let (hs, sts, os) = stream_two(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x")], b"a\n", b"x\nb\nc\n")?;
assert!(hs.matched && hs.matched_lines == 1 && hs.matches == 0);
assert!(sts.matched_lines == 1 && passthru_opt_eq(sts.remaining, 0) && !sts.done);
assert_eq!(&*os, "1:a\n2-x\n3-b\n4-c\n");
let (hsj, stj, osj) = stream_two(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("--json"), Str::lit("x")], b"a\n", b"x\nb\nc\n")?;
assert!(hsj.matched && hsj.matched_lines == 1 && stj.matched_lines == 1);
assert_eq!(rt::text::count(&osj, "\"type\":\"begin\""), 1);
assert_eq!(rt::text::count(&osj, "\"type\":\"match\""), 1);
assert_eq!(rt::text::count(&osj, "\"type\":\"context\""), 3);
assert_eq!(rt::text::count(&osj, "\"type\":\"end\""), 1);
assert!(osj.contains("\"matched_lines\":1,\"matches\":0"));
// Positive hits in the first block must not spend the inverted-match budget.
let (hp, stp, op) = stream_two(&[Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("2"), Str::lit("-I"), Str::lit("x")], b"x\nx\na\n", b"b\nc\n")?;
assert!(hp.matched && hp.matched_lines == 2 && passthru_opt_eq(stp.remaining, 0));
assert_eq!(&*op, "1-x\n2-x\n3:a\n4:b\n5-c\n");
let (hsq, stq, osq) = stream_two(&[Str::lit("--passthru"), Str::lit("-v"), Str::lit("-q"), Str::lit("-m"), Str::lit("1"), Str::lit("x")], b"a\n", b"x\nb\nc\n")?;
assert!(hsq.matched && hsq.matched_lines == 1 && passthru_opt_eq(stq.remaining, 0) && osq == "");
let (hsnd, stnd, osnd) = stream_two(&[Str::lit("--null-data"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-v"), Str::lit("-m"), Str::lit("1"), Str::lit("-I"), Str::lit("x")], b"a\x00", b"x\x00b\x00c\x00")?;
assert!(hsnd.matched && hsnd.matched_lines == 1 && passthru_opt_eq(stnd.remaining, 0));
let bsnd: Vec<u8> = osnd.as_bytes().to_vec();
assert!(&bsnd == want_nd);
Ok(())
}
});
}

#[test]
fn p1_vimgrep_o_columns_and_offsets_follow_the_rewritten_line() {
rt::testing::check(|| {
assert_eq!(&*whole_out("aba\n", &t_opts(&[Str::lit("--vimgrep"), Str::lit("-o"), Str::lit("-r"), Str::lit("XX"), Str::lit("a")])?)?, "a.txt:1:1:XX\na.txt:1:4:XX\n");
assert_eq!(&*whole_out("xabyab\n", &argv_opts(&[Str::lit("-N"), Str::lit("-r"), Str::lit("$1"), Str::lit("-o"), Str::lit("-b"), Str::lit("(a)b")])?)?, "a.txt:1:a\na.txt:3:a\n");
assert_eq!(&*whole_out("aXbXc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-o"), Str::lit("-b"), Str::lit("--column"), Str::lit("-r"), Str::lit("ZZZZ"), Str::lit("X")])?)?, "1:2:1:ZZZZ\n1:7:6:ZZZZ\n");
Ok(())
});
}

#[test]
fn p1_crlf_counts_a_final_on_an_unterminated_eof_line() {
rt::testing::check(|| {
assert_eq!(&*whole_out("a\r\nb", &argv_opts(&[Str::lit("--crlf"), Str::lit("--count-matches"), Str::lit("-I"), Str::lit("$")])?)?, "2\r\n");
assert_eq!(&*whole_out("a\r\nb", &argv_opts(&[Str::lit("--crlf"), Str::lit("-c"), Str::lit("-I"), Str::lit("$")])?)?, "2\r\n");
let j: Str = whole_out("a\r\nb", &argv_opts(&[Str::lit("--crlf"), Str::lit("--json"), Str::lit("$")])?)?;
assert!(j.contains("\"matched_lines\":2"));
assert!(j.contains("\"line_number\":2,\"absolute_offset\":3,\"submatches\":[]"));
assert_eq!(rt::text::count(&j, "\"type\":\"match\""), 2);
Ok(())
});
}

#[test]
fn p1_c_count_matches_count_a_match_inside_the_after_context_window() {
rt::testing::check(|| {
assert_eq!(&*whole_out("a\na\na\n", &argv_opts(&[Str::lit("-I"), Str::lit("-C"), Str::lit("1"), Str::lit("-c"), Str::lit("-m"), Str::lit("2"), Str::lit("a")])?)?, "3\n");
assert_eq!(&*whole_out("a\nx\na\nx\na\n", &argv_opts(&[Str::lit("-I"), Str::lit("-C"), Str::lit("1"), Str::lit("-c"), Str::lit("-m"), Str::lit("2"), Str::lit("a")])?)?, "2\n");
assert_eq!(&*whole_out("a\na\na\n", &argv_opts(&[Str::lit("-I"), Str::lit("-A"), Str::lit("2"), Str::lit("-c"), Str::lit("-m"), Str::lit("1"), Str::lit("a")])?)?, "3\n");
assert_eq!(&*whole_out("a\na\na\n", &argv_opts(&[Str::lit("-I"), Str::lit("-B"), Str::lit("1"), Str::lit("-c"), Str::lit("-m"), Str::lit("2"), Str::lit("a")])?)?, "2\n");
assert_eq!(&*whole_out("a\na\na\n", &argv_opts(&[Str::lit("-I"), Str::lit("-C"), Str::lit("1"), Str::lit("--count-matches"), Str::lit("-m"), Str::lit("2"), Str::lit("a")])?)?, "3\n");
Ok(())
});
}

#[test]
fn p1_true_multiline_u_v_passthru_matches_rg_16_0_0() {
rt::testing::check(|| {
let doc: Str = Str::lit("aa\na\nb\ncc\n");
assert_eq!(&*whole_out(&doc, &argv_opts(&[Str::lit("-U"), Str::lit("-v"), Str::lit("--passthru"), Str::lit("-n"), Str::lit("-I"), Str::lit("a\\nb")])?)?, "1:aa\n2-a\n3-b\n4:cc\n");
assert_eq!(&*whole_out(&doc, &argv_opts(&[Str::lit("-U"), Str::lit("-v"), Str::lit("--passthru"), Str::lit("-o"), Str::lit("-I"), Str::lit("-N"), Str::lit("a\\nb")])?)?, "aa\na\nb\ncc\n");
assert_eq!(&*whole_out(&doc, &argv_opts(&[Str::lit("-U"), Str::lit("-v"), Str::lit("--passthru"), Str::lit("-r"), Str::lit("X"), Str::lit("-I"), Str::lit("-N"), Str::lit("a\\nb")])?)?, "aa\na\nb\ncc\n");
let j: Str = whole_out(&doc, &argv_opts(&[Str::lit("-U"), Str::lit("-v"), Str::lit("--passthru"), Str::lit("--json"), Str::lit("a\\nb")])?)?;
assert_eq!(rt::text::count(&j, "\"type\":\"match\""), 2);
assert_eq!(rt::text::count(&j, "\"type\":\"context\""), 2);
assert!(j.contains("\"matched_lines\":2,\"matches\":0"));
Ok(())
});
}

#[test]
fn homebrew_tap_36_mmap_no_mmap_parse_last_wins_and_the_run_settles_ripgrep_s_map_choice() {
rt::testing::check(|| {
{
let _layer_138 = rt::sys::SystemFs::provide();

assert!(matches!(parse_argv(&[Str::lit("x")])?.mmap, MmapMode::Auto));
assert!(matches!(parse_argv(&[Str::lit("--mmap"), Str::lit("x")])?.mmap, MmapMode::Always));
assert!(matches!(parse_argv(&[Str::lit("--mmap"), Str::lit("--no-mmap"), Str::lit("x")])?.mmap, MmapMode::Never));
assert!(matches!(parse_argv(&[Str::lit("--no-mmap"), Str::lit("--mmap"), Str::lit("x")])?.mmap, MmapMode::Always));
let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_run")?;
let end_137__ = 'defer_137: {
let file: Bytes = match named_put(&root, b"a.txt", b"needle\n") { Ok(v) => v, Err(e) => break 'defer_137 Err(e.into()) };
let mut o: Options = named_opts(MmapMode::Auto);
o.roots = vec![rt::clone_vec(&file)];
// Linux (0) and Windows (2) map up to 10 named regular files; macOS (1) never maps.
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Always));
assert!(matches!(mmap_for_run(&o, 2), MmapMode::Always));
assert!(matches!(mmap_for_run(&o, 1), MmapMode::Never));
o.mmap = MmapMode::Always;
assert!(matches!(mmap_for_run(&o, 1), MmapMode::Never));
o.mmap = MmapMode::Never;
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
// Default census: a directory, stdin, an 11th path or the implicit `.` turns maps off.
o.mmap = MmapMode::Auto;
o.roots = vec![rt::clone_vec(&file), path_bytes(root.as_bytes())];
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
o.roots = vec![path_bytes(b"-")];
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
o.roots = vec![rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file), rt::clone_vec(&file)];
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Always));
o.roots.push(rt::clone_vec(&file));
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
o.implicit_root = true;
o.roots = vec![path_bytes(b".")];
assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
Ok(())
};
t_cleanup(&root);
end_137__
}
});
}

#[test]
fn homebrew_tap_36_a_mapped_stop_prints_owed_b_lines_and_counts_its_match_like_rg_stats() {
rt::testing::check(|| {
{
let _layer_142 = rt::tasks::deterministic();
let _layer_143 = rt::sys::SystemFs::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_n36_stop")?;
let end_139__ = 'defer_139: {
// 6000 `filler NNNNNN` lines (84000 bytes), then the lines under test.
let mut fill: Bytes = Bytes::new();
for i in 1u64..6001 {
rt::push_bytes(&mut fill, "filler ".as_bytes());
let mut digits: Bytes = Bytes::new();
rt::bytes::bytes_::push_u64(&mut digits, i);
for _k in digits.len() as u64..6 {
rt::push_byte(&mut fill, 48);
}
rt::push_bytes(&mut fill, &digits);
rt::push_byte(&mut fill, NL);
}
let mut bm: Bytes = rt::clone_vec(&fill);
rt::push_bytes(&mut bm, b"ctx_before_1\nctx_before_2\nneedle \x00 match\nneedle after\n");
let bm_path: Bytes = match named_put(&root, b"bm.txt", &bm) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let mut b2: Bytes = rt::clone_vec(&fill);
rt::push_bytes(&mut b2, b"pre line\nctx \x00 line\nneedle x\n");
let b2_path: Bytes = match named_put(&root, b"b2.txt", &b2) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let mut o: Options = named_opts(MmapMode::Always);
o.line_number = true;
o.before = 2;
// The NUL line matches: its two `-B` lines print, then the notice.
let got_bm: Bytes = match named_search(&bm_path, &o) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let mut want_bm: Bytes = Bytes::new();
rt::push_bytes(&mut want_bm, b"6001-ctx_before_1\n6002-ctx_before_2\n");
let notice_bm: Bytes = named_notice(84033);
rt::push_bytes(&mut want_bm, &notice_bm);
assert!(&got_bm == &want_bm);
// The NUL line is `-B` context of the next match: the owed line before it prints, no
// match ever did, so no notice and no match.
let (hit_b2, got_b2) = match named_hit(&b2_path, &o) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
assert!(!hit_b2.matched);
assert!(&got_b2 == b"6001-pre line\n");
// `--stats`: a mapped stop counts the NUL match line and searches up to its NUL; the
// read buffer counts its first match too and searches up to the buffer's start.
let body: Bytes = named_late2();
let late2: Bytes = match named_put(&root, b"late2.txt", &body) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
let mut st_map: Options = named_opts(MmapMode::Always);
st_map.stats = true;
let (hit_map, _out_map) = match named_hit(&late2, &st_map) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
assert!(hit_map.matched_lines == 10001 && hit_map.searched == 118901);
let mut st_read: Options = named_opts(MmapMode::Never);
st_read.stats = true;
let (hit_read, _out_read) = match named_hit(&late2, &st_read) { Ok(v) => v, Err(e) => break 'defer_139 Err(e.into()) };
assert!(hit_read.matched_lines == 5554 && hit_read.searched == 65529);
Ok(())
};
t_cleanup(&root);
end_139__
}
});
}

#[test]
fn push_path_styled_percent_encodes_esc_bel_c1_and_uri_unsafe_bytes_in_osc_8_urls() {
rt::testing::check(|| {
let opts: Options = t_opts(&[Str::lit("--color"), Str::lit("always"), Str::lit("--hyperlink-format"), Str::lit("default"), Str::lit("needle")])?;
let fmt: Format = fmt_for(&opts, true);
// Path containing ESC (0x1b), BEL (0x07), ST (0x1b 0x5c), C1 CSI (0x9b), space, #, ?, %.
let bad: Vec<u8> = vec![b'.', b'/', b'b', b'a', b'd', 0x1B, 0x5C, b'x', 0x07, b'y', 0x9B, b' ', b'#', b'?', b'%', b'.', b't', b'x', b't'];
let mut out: Bytes = Bytes::new();
push_path_styled(&mut out, &bad, fmt);
let raw = &out[..];
// Extract the OSC-8 URL between `\x1b]8;;file://` and the first `\x1b\\` terminator.
let prefix: Str = Str::lit("\x1b]8;;file://");
assert!(raw.len() > prefix.len());
assert!(&raw[..prefix.len()] == prefix.as_bytes());
let mut end_url: u64 = prefix.len() as u64;
while end_url + 1 < raw.len() as u64 {
if raw[end_url as usize] == 0x1B && raw[(end_url + 1) as usize] == 0x5C {
break;
}
end_url += 1;
}
assert!(end_url + 1 < raw.len() as u64);
let url: Str = bytes_to_str(&raw[prefix.len()..end_url as usize])?;
// Windows reads `\` as a path separator and links it as `/`; elsewhere 0x5C is a name byte.
let want: Str = {
Str::lit("./bad%1B%5Cx%07y%9B%20%23%3F%25.txt")
};
assert_eq!(&*url, &*want);
// Every byte inside the OSC-8 URL must be printable ASCII (no C0/ESC/BEL/DEL/C1).
for &b in (&raw[prefix.len()..end_url as usize]).iter() {
assert!(b >= 0x21 && b <= 0x7E);
}
Ok(())
});
}

#[test]
fn hyperlink_value_allowlist_and_q_with_stats_json_summary_behavior() {
rt::testing::check(|| {
assert!(HELP_TEXT.contains("  -q, --quiet                 Suppress match/path output; exit 0 on first match (--stats/--json\n                              scan all and print summary unless -m 0 or zero total patterns from\n                              -f without -v; --files --stats still scans and prints no summary)\n"));
assert!(matches!(hyperlink_value("none")?, HyperlinkFormat::None));
for &fmt in ["default", "file", "grep+", "kitty", "vscode", "vscode-insiders", "file://localhost/tmp", "file://"].iter() {
assert!(matches!(hyperlink_value(fmt)?, HyperlinkFormat::Default));
}
for &bad in ["", "unknown", "always", "vscode://file/{path}:{line}", "http://example.com"].iter() {
let bad_ok: bool = match 'try_148: {
let _fmt: HyperlinkFormat = match hyperlink_value(bad) { Ok(v) => v, Err(e) => break 'try_148 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(other) => return Err(other.into()), };
assert!(bad_ok);
}
{
let _layer_150 = rt::tasks::deterministic();
let _layer_151 = rt::sys::SystemFs::provide();
let _layer_152 = FakePipe::provide();

let root: Str = rt::os::temp_dir("/tmp", "b2_bgrep_quiet_sum")?;
let end_149__ = 'defer_149: {
match rt::sys::fs::write(&t_host_join(&root, "a.txt"), &"needle one\nneedle two\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&root, "b.txt"), &"plain\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
match rt::sys::fs::make_dir_all(&t_host_join(&root, "sub")) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
match rt::sys::fs::write(&t_host_join(&t_host_join(&root, "sub"), "c.txt"), &"needle three\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let o_q: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mq, eq, tq, out_q) = match run_par_dir(&root, &o_q, false, 1) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
// stop_on_match() skips sorting and 2 of 3 files match, so stopping on first match searches at most 2 files.
assert!(mq && !eq && out_q == "" && tq.matched_files == 1 && tq.searches <= 2);
let o_q2: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mq2, eq2, _, out_q2) = match run_par_dir(&root, &o_q2, false, 2) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mq2 && !eq2 && out_q2 == "");
let mut s_q: Bytes = Bytes::new();
push_run_summary(&mut s_q, &o_q, tq, 1000);
assert_eq!(s_q.len() as u64, 0);
let o_qs: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("--stats"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mqs, eqs, tqs, out_qs) = match run_par_dir(&root, &o_qs, false, 1) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mqs && !eqs && out_qs == "" && tqs.searches == 3 && tqs.matched_files == 2 && tqs.lines == 3 && tqs.matches == 3);
let o_qs2: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--stats"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mqp, eqp, tqp, out_qp) = match run_par_dir(&root, &o_qs2, false, 2) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mqp && !eqp && out_qp == "" && tqp.searches == 3 && tqp.matched_files == 2 && tqp.lines == 3 && tqp.matches == 3);
let mut s_stats: Bytes = Bytes::new();
push_run_summary(&mut s_stats, &o_qs, tqs, 1000);
let stats_txt: Str = rt::text::from_utf8_lossy(&s_stats);
assert!(stats_txt.contains("2 files contained matches"));
assert!(stats_txt.contains("3 files searched"));
assert!(stats_txt.contains("3 matched lines"));
assert!(stats_txt.contains("3 matches"));
let o_qj: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("--sort=path"), Str::lit("-q"), Str::lit("--json"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mqj1, eqj1, tqj, out_qj1) = match run_par_dir(&root, &o_qj, false, 1) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mqj1 && !eqj1 && out_qj1 == "" && tqj.searches == 3 && tqj.matched_files == 2 && tqj.lines == 3 && tqj.matches == 3);
let o_qj2: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--json"), Str::lit("needle")]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
let (mqj2, eqj2, tqj2, out_qj2) = match run_par_dir(&root, &o_qj2, false, 2) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mqj2 && !eqj2 && out_qj2 == "" && tqj2.searches == 3 && tqj2.matched_files == 2 && tqj2.lines == 3 && tqj2.matches == 3);
let mut s_json: Bytes = Bytes::new();
push_run_summary(&mut s_json, &o_qj, tqj, 1000);
let json_txt: Str = rt::text::from_utf8_lossy(&s_json);
assert!(json_txt.contains("\"type\":\"summary\""));
assert!(json_txt.contains("\"searches\":3"));
assert!(json_txt.contains("\"searches_with_match\":2"));
assert!(json_txt.contains("\"matched_lines\":3"));
assert!(json_txt.contains("\"matches\":3"));
let o_qfs: Options = match argv_opts(&[Str::lit("--no-ignore"), Str::lit("-q"), Str::lit("--files"), Str::lit("--stats"), root.clone()]) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(!o_qfs.stop_on_match());
let (mqfs, eqfs, _, out_qfs) = match run_par_dir(&root, &o_qfs, false, 1) { Ok(v) => v, Err(e) => break 'defer_149 Err(e.into()) };
assert!(mqfs && !eqfs && out_qfs == "");
let mut s_qfs: Bytes = Bytes::new();
push_run_summary(&mut s_qfs, &o_qfs, Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 }, 1000);
assert_eq!(s_qfs.len() as u64, 0);
Ok(())
};
t_cleanup(&root);
end_149__
}
});
}

#[test]
fn multiline_crlf_zero_span_fallback_terminators_and_vimgrep_ansi_clamp_match_ripgrep() {
rt::testing::check(|| {
// 1. Zero-span after-`-m` tail fallback preserves existing LF under --crlf (for --vimgrep,
//    -o, --column, -r, and --color always), matching ripgrep 16.0.0, while appending CRLF at EOF
//    when the trailing line has no terminator.
let lf_data: Str = Str::lit("import a\nimport b\n");
let env: OutputEnv = OutputEnv { stdout_tty: false, single_file: true, sole_stdin: false };
let mut o_vim: Options = argv_opts(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?;
apply_output_defaults(&mut o_vim, env);
assert_eq!(&*whole_out(&lf_data, &o_vim)?, "a.txt:1:1:import a\r\na.txt:2:import b\n");
assert_eq!(&*whole_out(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-o"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "import\r\nimport b\n");
assert_eq!(&*whole_out(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--column"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "1:1:import a\r\n2:import b\n");
assert_eq!(&*whole_out_color(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--color"), Str::lit("always"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?, true)?, "\x1b[0m\x1b[1m\x1b[31mimport\x1b[0m a\r\nimport b\n");
assert_eq!(&*whole_out(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-r"), Str::lit("X"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "X a\r\nimport b\n");
let no_nl: Str = Str::lit("import a\nimport b");
assert_eq!(&*whole_out(&no_nl, &o_vim)?, "a.txt:1:1:import a\r\na.txt:2:import b\r\n");
assert_eq!(&*whole_out(&no_nl, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-o"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "import\r\nimport b\r\n");
assert_eq!(&*whole_out(&no_nl, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-r"), Str::lit("X"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "X a\r\nimport b\r\n");
assert_eq!(&*whole_out("import a\r\nimport b\r\n", &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-r"), Str::lit("X"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport")])?)?, "X a\r\nimport b\r\n");
// When the tail line has a real submatch, both -o and --vimgrep still emit CRLF;
// when a single block spans an empty middle line, every line in the block emits CRLF.
assert_eq!(&*whole_out(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-o"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport|import b")])?)?, "import\r\nimport b\r\n");
assert_eq!(&*whole_out(&lf_data, &argv_opts(&[Str::lit("-I"), Str::lit("-N"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("-r"), Str::lit("X"), Str::lit("-m1"), Str::lit("-A1"), Str::from(r"\Aimport|import b")])?)?, "X a\r\nX\r\n");
assert_eq!(&*whole_out("a\n\nc\n", &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--column"), Str::from(r"a\n\nc")])?)?, "1:1:a\r\n2:1:\r\n3:1:c\r\n");
assert_eq!(&*whole_out("a\nb\n", &argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--column"), Str::lit("-v"), Str::lit("z")])?)?, "1:a\n2:b\n");
// 2. --vimgrep --crlf --color always clamps rel_hi to crlf_text_end so spans crossing CR
//    keep their ANSI highlight, while matches starting at CR or LF stay unhighlighted with
//    their 1-based column preserved.
let crlf_data: Str = Str::lit("foo\r\nbar\r\n");
let mut o_vcol: Options = argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("--color"), Str::lit("always"), Str::from(r"foo\s+bar")])?;
apply_output_defaults(&mut o_vcol, env);
assert_eq!(&*whole_out_color(&crlf_data, &o_vcol, true)?, "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\r\n");
let mut o_vcol2: Options = argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("--color"), Str::lit("always"), Str::from(r"foo\r\nbar")])?;
apply_output_defaults(&mut o_vcol2, env);
assert_eq!(&*whole_out_color(&crlf_data, &o_vcol2, true)?, "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\r\n");
let mut o_vpart: Options = argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("--color"), Str::lit("always"), Str::from(r"o\r\nb")])?;
apply_output_defaults(&mut o_vpart, env);
assert_eq!(&*whole_out_color(&crlf_data, &o_vpart, true)?, "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m3\x1b[0m:fo\x1b[0m\x1b[1m\x1b[31mo\x1b[0m\r\n");
let mut o_vcr: Options = argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("--color"), Str::lit("always"), Str::from(r"\r\n")])?;
apply_output_defaults(&mut o_vcr, env);
assert_eq!(&*whole_out_color(&crlf_data, &o_vcr, true)?, "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m4\x1b[0m:foo\r\n\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m4\x1b[0m:bar\r\n");
let mut o_vlf: Options = argv_opts(&[Str::lit("-I"), Str::lit("-U"), Str::lit("--crlf"), Str::lit("--vimgrep"), Str::lit("--color"), Str::lit("always"), Str::from(r"\n")])?;
apply_output_defaults(&mut o_vlf, env);
assert_eq!(&*whole_out_color(&crlf_data, &o_vlf, true)?, "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m5\x1b[0m:foo\r\n\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m5\x1b[0m:bar\r\n");
Ok(())
});
}

#[test]
fn null_data_drops_trailing_empty_span_on_unterminated_last_record() {
rt::testing::check(|| {
let body = "a\nb\na\n";
let (_, cm_unterm) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("--count-matches"), Str::lit("a?")], body, "f", true)?;
assert!(t_record(&cm_unterm, "4"));
let term_body = rt::text::from_utf8_lossy(b"a\nb\na\n\x00");
let (_, cm_term) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("--count-matches"), Str::lit("a?")], &term_body, "f", true)?;
assert!(t_record(&cm_term, "5"));
let (h_end, o_end) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-o"), Str::lit("-b"), Str::from(r"$")], "abc", "f", true)?;
assert!(h_end.matched);
assert_eq!(&*o_end, &*rt::text::from_utf8_lossy(b"0:abc\x00"));
let (_, cm_end) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("--count-matches"), Str::from(r"$")], "abc", "f", true)?;
assert!(t_record(&cm_end, "1"));
let (_, c_end) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-c"), Str::from(r"$")], "abc", "f", true)?;
assert!(t_record(&c_end, "1"));
let (h_inv, o_inv) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-v"), Str::from(r"$")], "abc", "f", true)?;
assert!(!h_inv.matched);
assert_eq!(&*o_inv, "");
let (_, j_end) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("--json"), Str::from(r"$")], "abc", "f", true)?;
assert!(j_end.contains(r#""submatches":[]"#));
assert!(j_end.contains(r#""matched_lines":1,"matches":0"#));
let term_abc = rt::text::from_utf8_lossy(b"abc\x00");
let (_, o_term) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-o"), Str::lit("-b"), Str::from(r"$")], &term_abc, "f", true)?;
assert_eq!(&*o_term, &*rt::text::from_utf8_lossy(b"3:\x00"));
let two = rt::text::from_utf8_lossy(b"a\x00b");
let (_, o_two) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-o"), Str::lit("-b"), Str::lit("a?")], &two, "f", true)?;
assert_eq!(&*o_two, &*rt::text::from_utf8_lossy(b"0:a\x002:\x00"));
let (_, o_pcre) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-P"), Str::lit("-o"), Str::lit("-b"), Str::from(r"$")], "abc", "f", true)?;
assert_eq!(&*o_pcre, &*rt::text::from_utf8_lossy(b"0:abc\x00"));
let (_, cm_lit) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-F"), Str::lit("--count-matches"), Str::new()], "abc", "f", true)?;
assert!(t_record(&cm_lit, "3"));
let (_, cm_lterm) = cli_run_slice(&[Str::lit("--null-data"), Str::lit("-F"), Str::lit("--count-matches"), Str::new()], &term_abc, "f", true)?;
assert!(t_record(&cm_lterm, "4"));
Ok(())
});
}

#[test]
fn multiline_only_matching_skips_empty_segments_including_replacements() {
rt::testing::check(|| {
let (h1, o1) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::from(r"foo\nbar|$")], "foo\nbar\nother\n", "f", true)?;
assert!(h1.matched);
assert_eq!(&*o1, "1:foo\n2:bar\n");
let (h2, o2) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("^")], "foo\nbar\nother\n", "f", true)?;
assert!(h2.matched);
assert_eq!(&*o2, "");
let doc = "ab\ncd\n";
let (_, o_w) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::from(r"\W*")], doc, "f", true)?;
assert_eq!(&*o_w, "");
let (_, o_s) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::from(r"\s*")], doc, "f", true)?;
assert_eq!(&*o_s, "");
let (_, o_d) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::from(r"$")], doc, "f", true)?;
assert_eq!(&*o_d, "");
let (_, o_ab) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("[^ab]*")], doc, "f", true)?;
assert_eq!(&*o_ab, "cd\n");
let (_, o_ncd) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::from(r"\ncd|")], doc, "f", true)?;
assert_eq!(&*o_ncd, "cd\n");
let (_, o_bnl) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::from(r"b\n|")], doc, "f", true)?;
assert_eq!(&*o_bnl, "b\n");
let (_, o_cd) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("[^cd]*")], doc, "f", true)?;
assert_eq!(&*o_cd, "ab\n");
let (_, o_pcre) = cli_run_slice(&[Str::lit("-U"), Str::lit("-P"), Str::lit("-o"), Str::lit("a?")], doc, "f", true)?;
assert_eq!(&*o_pcre, "a\n");
let (_, o_rep) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("-r"), Str::lit("X"), Str::from(r"foo|$")], "foo\nbar\n", "f", true)?;
assert_eq!(&*o_rep, "1:X\n2:X\n");
let (h_empty, o_empty) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("-r"), Str::new(), Str::from(r"foo|$")], "foo\nbar\n", "f", true)?;
assert!(h_empty.matched);
assert_eq!(&*o_empty, "");
let (_, o_cap) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("-r"), Str::lit("$1"), Str::from(r"(foo)\nbar|$")], "foo\nbar\nx\n", "f", true)?;
assert_eq!(&*o_cap, "1:foo\n");
let (_, o_gap) = cli_run_slice(&[Str::lit("-U"), Str::lit("-o"), Str::lit("-n"), Str::lit("-r"), Str::lit("X\n\nY"), Str::from(r"a\nb")], "a\nb\n", "f", true)?;
assert_eq!(&*o_gap, "1:X\n3:Y\n");
let (_, o_crlf) = cli_run_slice(&[Str::lit("-U"), Str::lit("--crlf"), Str::lit("-o"), Str::lit("-n"), Str::lit("-r"), Str::lit("\r\n"), Str::from(r"a\r\nb")], "a\r\nb\r\n", "f", true)?;
assert_eq!(&*o_crlf, "");
Ok(())
});
}

#[test]
fn multiline_vimgrep_skips_zero_width_matches_at_column_1() {
rt::testing::check(|| {
let doc = "ab\ncd\n";
let (_, o_w) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"\W*")], doc, "f", true)?;
assert_eq!(&*o_w, "f:1:2:ab\nf:1:3:ab\nf:2:2:cd\nf:2:3:cd\n");
let (_, o_s) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"\s*")], doc, "f", true)?;
assert_eq!(&*o_s, "f:1:2:ab\nf:1:3:ab\nf:2:2:cd\nf:2:3:cd\n");
let (_, o_bnl) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"b\n|")], doc, "f", true)?;
assert_eq!(&*o_bnl, "f:1:2:ab\nf:2:2:cd\nf:2:3:cd\n");
let (h_hat, o_hat) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("^")], doc, "f", true)?;
assert!(h_hat.matched);
assert_eq!(&*o_hat, "");
let (_, o_end) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"$")], doc, "f", true)?;
assert_eq!(&*o_end, "f:1:3:ab\nf:2:3:cd\n");
let (_, o_pcre) = cli_run_slice(&[Str::lit("-U"), Str::lit("-P"), Str::lit("--vimgrep"), Str::lit("a?")], doc, "f", true)?;
assert_eq!(&*o_pcre, "f:1:1:ab\nf:1:3:ab\nf:2:2:cd\nf:2:3:cd\n");
let (_, o_ne) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"^\w*")], doc, "f", true)?;
assert_eq!(&*o_ne, "f:1:1:ab\nf:2:1:cd\n");
let (_, o_fb) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::from(r"$")], "abc", "f", true)?;
assert_eq!(&*o_fb, "f:1:abc\n");
let (_, o_bo) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-b"), Str::from(r"o\nb|a")], "foo\nbar\n", "f", true)?;
assert_eq!(&*o_bo, "f:1:3:0:foo\nf:2:2:4:bar\n");
let (_, o_bw) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-b"), Str::from(r"\W*")], doc, "f", true)?;
assert_eq!(&*o_bw, "f:1:2:0:ab\nf:1:3:0:ab\nf:2:2:3:cd\nf:2:3:3:cd\n");
let (_, o_bp) = cli_run_slice(&[Str::lit("-U"), Str::lit("-P"), Str::lit("--vimgrep"), Str::lit("-b"), Str::lit("a?")], doc, "f", true)?;
assert_eq!(&*o_bp, "f:1:1:0:ab\nf:1:3:0:ab\nf:2:2:3:cd\nf:2:3:3:cd\n");
let (_, o_rx) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("X"), Str::lit("^")], "ab\n", "f", true)?;
assert_eq!(&*o_rx, "f:1:1:ab\n");
let (_, o_rm) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("X"), Str::lit("^|b")], "\nab\n", "f", true)?;
assert_eq!(&*o_rm, "f:1:1:\nf:2:1:ab\nf:2:2:ab\n");
let (_, o_re) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::new(), Str::lit("^")], "ab\n", "f", true)?;
assert_eq!(&*o_re, "");
let (_, o_r0) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::from(r"$0"), Str::lit("^")], "ab\n", "f", true)?;
assert_eq!(&*o_r0, "");
let (_, o_r1) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::from(r"$1"), Str::lit("^(z?)")], "ab\n", "f", true)?;
assert_eq!(&*o_r1, "");
let (_, o_rd) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::from(r"$$"), Str::lit("^")], "ab\n", "f", true)?;
assert_eq!(&*o_rd, "f:1:1:ab\n");
let (_, o_rn) = cli_run_slice(&[Str::lit("-U"), Str::lit("--vimgrep"), Str::lit("-r"), Str::lit("\n"), Str::lit("^")], "ab\n", "f", true)?;
assert_eq!(&*o_rn, "f:1:1:ab\n");
let (_, o_rp) = cli_run_slice(&[Str::lit("-U"), Str::lit("-P"), Str::lit("--vimgrep"), Str::lit("-r"), Str::from(r"$1"), Str::lit("(?=(a))")], "ab\n", "f", true)?;
assert_eq!(&*o_rp, "f:1:1:ab\n");
let (_, o_ru) = cli_run_slice(&[Str::lit("-U"), Str::lit("-P"), Str::lit("--vimgrep"), Str::lit("-r"), Str::from(r"$1"), Str::lit("(?=a)(b)?")], "ab\n", "f", true)?;
assert_eq!(&*o_ru, "");
Ok(())
});
}
