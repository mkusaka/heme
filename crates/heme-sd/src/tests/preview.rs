//! `apps/blood-sd/preview_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_sd::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PreviewHunk {
pub(crate) a_start: u64,
pub(crate) a_count: u64,
pub(crate) b_start: u64,
pub(crate) b_count: u64,
}

pub(crate) fn preview_line_starts(d: &[u8]) -> Vec<u64> {
let mut starts: Vec<u64> = Vec::new();
starts.push(0);
let mut i: u64 = 0;
let n: u64 = d.len() as u64;
while i < n {
let nl: u64 = rt::bytes::find_byte(d, i, n, NL);
i = if nl < n {
nl + 1
} else {
n
};
starts.push(i);
}
starts
}

pub(crate) fn preview_has_prefix(d: &[u8], start: u64, end: u64, lit: &[u8]) -> bool {
let m: u64 = lit.len() as u64;
end - start >= m && &d[start as usize..(start + m) as usize] == lit
}

pub(crate) fn preview_parse_u64(d: &[u8], from: u64, end: u64) -> Option<(u64, u64)> {
let mut i: u64 = from;
let mut v: u64 = 0;
while i < end && d[i as usize] >= b'0' && d[i as usize] <= b'9' {
if i - from >= 18 {
return None;
}
v = v * 10 + (d[i as usize] - b'0') as u64;
i = i + 1;
}
if i == from {
return None;
}
Some((v, i))
}

pub(crate) fn preview_parse_hunk(d: &[u8], start: u64, end: u64) -> Option<PreviewHunk> {
if !preview_has_prefix(d, start, end, b"@@ -") {
return None;
}
let (a_start, at1) = match preview_parse_u64(d, start + 4, end) {
Some(v) => v,
None => return None,
};
if at1 >= end || d[at1 as usize] != b',' {
return None;
}
let (a_count, at2) = match preview_parse_u64(d, at1 + 1, end) {
Some(v) => v,
None => return None,
};
if !preview_has_prefix(d, at2, end, b" +") {
return None;
}
let (b_start, at3) = match preview_parse_u64(d, at2 + 2, end) {
Some(v) => v,
None => return None,
};
if at3 >= end || d[at3 as usize] != b',' {
return None;
}
let (b_count, at4) = match preview_parse_u64(d, at3 + 1, end) {
Some(v) => v,
None => return None,
};
if end - at4 != 4 || !preview_has_prefix(d, at4, end, b" @@\n") {
return None;
}
Some(PreviewHunk { a_start, a_count, b_start, b_count })
}

pub(crate) fn preview_apply_unified(base: &[u8], patch: &[u8]) -> Option<Bytes> {
let bs_vec: Vec<u64> = preview_line_starts(base);
let ps_vec: Vec<u64> = preview_line_starts(patch);
let bs = &bs_vec[..];
let ps = &ps_vec[..];
let b_len: u64 = bs.len() as u64 - 1;
let p_len: u64 = ps.len() as u64 - 1;
if p_len < 2 {
return None;
}
if !preview_has_prefix(patch, ps[0], ps[1], b"--- ") {
return None;
}
if !preview_has_prefix(patch, ps[1], ps[2], b"+++ ") {
return None;
}
let mut out: Bytes = Bytes::with_capacity(base.len());
let mut bi: u64 = 0;
let mut out_lines: u64 = 0;
let mut at: u64 = 2;
let mut applied: u64 = 0;
let mut has_prev: bool = false;
let mut prev_end: u64 = 0;
let mut ended_no_nl: bool = false;
while at < p_len {
let h: PreviewHunk = match preview_parse_hunk(patch, ps[at as usize], ps[(at + 1) as usize]) {
Some(v) => v,
None => return None,
};
if (h.a_count > 0 && h.a_start == 0) || (h.b_count > 0 && h.b_start == 0) {
return None;
}
let target: u64 = if h.a_count == 0 {
h.a_start
} else {
h.a_start - 1
};
if target < bi || target > b_len {
return None;
}
if has_prev && target <= prev_end {
return None;
}
if bi < target {
if ended_no_nl {
return None;
}
rt::push_bytes(&mut out, &base[bs[bi as usize] as usize..bs[target as usize] as usize]);
if bs[target as usize] > bs[bi as usize] && base[(bs[target as usize] - 1) as usize] != NL {
ended_no_nl = true;
}
out_lines = out_lines + (target - bi);
bi = target;
}
let exp_b: u64 = if h.b_count == 0 {
out_lines
} else {
out_lines + 1
};
if h.b_start != exp_b {
return None;
}
at = at + 1;
let mut seen: u64 = 0;
let mut made: u64 = 0;
while at < p_len {
let ls: u64 = ps[at as usize];
let le: u64 = ps[(at + 1) as usize];
let tag: u8 = patch[ls as usize];
if tag != b' ' && tag != b'-' && tag != b'+' {
break;
}
if le <= ls + 1 || patch[(le - 1) as usize] != NL {
return None;
}
let mut body_end: u64 = le;
let mut next: u64 = at + 1;
let mut has_no_nl: bool = false;
if next < p_len && &patch[ps[next as usize] as usize..ps[(next + 1) as usize] as usize] == b"\\ No newline at end of file\n" {
body_end = body_end - 1;
next = next + 1;
has_no_nl = true;
}
if tag == b' ' {
if ended_no_nl || seen == h.a_count || made == h.b_count || bi >= b_len {
return None;
}
if !(&base[bs[bi as usize] as usize..bs[(bi + 1) as usize] as usize] == &patch[(ls + 1) as usize..body_end as usize]) {
return None;
}
rt::push_bytes(&mut out, &base[bs[bi as usize] as usize..bs[(bi + 1) as usize] as usize]);
bi = bi + 1;
seen = seen + 1;
made = made + 1;
out_lines = out_lines + 1;
if has_no_nl {
ended_no_nl = true;
}
} else if tag == b'-' {
if seen == h.a_count || bi >= b_len {
return None;
}
if !(&base[bs[bi as usize] as usize..bs[(bi + 1) as usize] as usize] == &patch[(ls + 1) as usize..body_end as usize]) {
return None;
}
bi = bi + 1;
seen = seen + 1;
} else {
if ended_no_nl || made == h.b_count {
return None;
}
rt::push_bytes(&mut out, &patch[(ls + 1) as usize..body_end as usize]);
made = made + 1;
out_lines = out_lines + 1;
if has_no_nl {
ended_no_nl = true;
}
}
at = next;
}
if seen != h.a_count || made != h.b_count {
return None;
}
has_prev = true;
prev_end = target + h.a_count;
applied = applied + 1;
}
if applied == 0 {
return None;
}
if bi < b_len {
if ended_no_nl {
return None;
}
rt::push_bytes(&mut out, &base[bs[bi as usize] as usize..base.len()]);
}
Some(out)
}

pub(crate) fn preview_emit_and_check(eng: &Engine, input: &[u8], max_repl: u64) -> Bytes {
let app: ReplaceOut = replace_bytes(eng, input, max_repl, WorkMode::Apply);
let prev: ReplaceOut = replace_bytes(eng, input, max_repl, WorkMode::Preview);
assert!(app.count == prev.count && prev.spans.len() as u64 == prev.count);
let mut diff: Bytes = Bytes::new();
append_preview(&mut diff, "f.txt", input, &prev.spans, &prev.caps, eng);
if app.count == 0 {
assert_eq!(diff.len() as u64, 0);
return diff;
}
match preview_apply_unified(input, &diff) {
Some(got) => { assert!(&got == &app.bytes); },
None => { assert!(false); },
}
diff
}

pub(crate) fn preview_check_case(find: &str, repl: &str, fixed: bool, flags: Flags, max_repl: u64, input: &[u8]) -> Result<Bytes, SdError> {
let eng: Engine = compile_engine(find, repl, fixed, flags)?;
Ok(preview_emit_and_check(&eng, input, max_repl))
}

#[test]
fn preview_extends_changed_block_on_joined_lines_and_matches_batch_replacement_for_deleted_and_replaced_newlines() {
rt::testing::check(|| {
// Reject a patch with a mid-file no-newline marker (the pre-fix bug output).
assert!(matches!(preview_apply_unified(b"a\nb\n", b"--- f.txt\n+++ f.txt\n@@ -1,2 +1,2 @@\n-a\n+a\n\\ No newline at end of file\n b\n"), None));
// Deleting the first newline in "a\nb\n" joins lines 1 and 2 instead of marking "+a" unterminated.
let f: Flags = Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false };
let d_join: Bytes = preview_check_case("\n", "", true, f, 1, b"a\nb\n")?;
assert!(&d_join == b"--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n-b\n+ab\n");
// Deleting a full line leaves an empty replacement block and keeps the next line as context.
let d_del_line: Bytes = preview_check_case("a\n", "", true, f, 1, b"a\nb\n")?;
assert!(&d_del_line == b"--- f.txt\n+++ f.txt\n@@ -1,2 +1,1 @@\n-a\n b\n");
// Exhaustive matrix of deleted and replaced newlines across fixed and regex modes.
for &fixed in [true, false].iter() {
let pat: Str = if fixed {
Str::lit("\n")
} else {
Str::lit("\\n")
};
for &repl in ["", "-", " ", "\r", "\r\n", "\n", "\n\n", "X\nY", "X\n", "\nY"].iter() {
let eng: Engine = compile_engine(&pat, repl, fixed, f)?;
for &max_repl in [0u64, 1u64, 2u64].iter() {
for &sample in ["a\nb\n", "a\nb", "a\nb\nc\n", "a\n\nb\n", "\nb\n", "\n", "\n\n", "a\n", "a\nb\nc\nd\n"].iter() {
let diff: Bytes = preview_emit_and_check(&eng, sample.as_bytes(), max_repl);
assert!(!diff.is_empty());
}
}
}
}
// Chained joins through deleted whole lines, multi-line matches, captures, and empty matches.
let eng_chain: Engine = compile_engine("\\n|a\\n", "", false, f)?;
for &max_repl in [0u64, 1u64, 2u64].iter() {
let d_c: Bytes = preview_emit_and_check(&eng_chain, b"x\na\nb\n", max_repl);
assert!(!d_c.is_empty());
}
let d_cap: Bytes = preview_check_case("(a)\\n|(b)\\n", "$1", false, f, 0, b"a\nb\nc\n")?;
assert!(!d_cap.is_empty());
let d_dot: Bytes = preview_check_case("(.)(.)", "$1", false, Flags { dot_all: true, ignore_case: false, whole_word: false, multiline: true }, 0, b"a\nb\nc\nd\n")?;
assert!(!d_dot.is_empty());
let d_ml: Bytes = preview_check_case("a\\nb\\n", "A\nB", false, f, 0, b"a\nb\nc\n")?;
assert!(!d_ml.is_empty());
let d_dbl: Bytes = preview_check_case("\\n\\n", " ", false, f, 0, b"a\n\n\nb\n")?;
assert!(!d_dbl.is_empty());
let d_lead: Bytes = preview_check_case("\\nb", "", false, f, 0, b"a\nb\nc\n")?;
assert!(!d_lead.is_empty());
let d_eof: Bytes = preview_check_case("\\n|$", "X", false, f, 0, b"a\nb\n")?;
assert!(!d_eof.is_empty());
let d_alt: Bytes = preview_check_case("a\\n|c\\n", "X", false, f, 0, b"a\nb\nc\nd\n")?;
assert!(!d_alt.is_empty());
// Extending a block across a joined line keeps trailing context and hunk merging accurate.
let d_merge: Bytes = preview_check_case("1\\n|7", "1,", false, f, 0, b"1\n2\n3\n4\n5\n6\n7\n")?;
assert!(&d_merge == b"--- f.txt\n+++ f.txt\n@@ -1,7 +1,6 @@\n-1\n-2\n+1,2\n 3\n 4\n 5\n 6\n-7\n+1,\n");
let d_split: Bytes = preview_check_case("1\\n|8", "1,", false, f, 0, b"1\n2\n3\n4\n5\n6\n7\n8\n")?;
assert!(&d_split == b"--- f.txt\n+++ f.txt\n@@ -1,4 +1,3 @@\n-1\n-2\n+1,2\n 3\n 4\n@@ -6,3 +5,3 @@\n 6\n 7\n-8\n+1,\n");
let d_tail: Bytes = preview_check_case("1\\n|9\\n", "X", false, f, 0, b"1\n2\n3\n4\n5\n6\n7\n8\n9\n")?;
assert!(!d_tail.is_empty());
// Non-UTF-8 bytes remain byte-exact when deleting or replacing newlines.
let raw: Bytes = vec![255, 10, 254, 10, 128, 10];
for &repl in ["", "-", "\r\n"].iter() {
let eng: Engine = compile_engine("\n", repl, true, f)?;
for &max_repl in [0u64, 1u64, 2u64].iter() {
let d_raw: Bytes = preview_emit_and_check(&eng, &raw, max_repl);
assert!(!d_raw.is_empty());
}
}
Ok(())
});
}
