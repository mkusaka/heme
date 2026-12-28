//! `pkg/tui/commands.blood`.
use crate::*;

/// A key chord: Unicode scalar / `KEY_*` code plus masked `MOD_*` bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyChord {
pub code: u32,
pub mods: u8,
}
rt::shown_piece!(KeyChord);
impl std::fmt::Display for KeyChord {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "KeyChord {{ code: {}, mods: {} }}", self.code, self.mods)
}
}

/// Builds a key chord from a key code and modifier bits.
pub fn chord(code: u32, mods: u8) -> KeyChord {
KeyChord { code, mods }
}

/// Whether an event code (or `key` under Ctrl/Alt) matches the chord's normalized code.
pub(crate) fn chord_code_match(want: u32, code: u32, key: u32, m: u8) -> bool {
let want_n = lower_ascii(want);
if lower_ascii(code) == want_n {
return true;
}
if (m & (heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT)) != 0 {
if key != 0 && lower_ascii(key) == want_n {
return true;
}
}
false
}

/// Whether `ev` is a press/repeat matching chord `c` (release events never match). Lock bits
/// (CapsLock/NumLock) are ignored. For unmodified ASCII letters (`c.mods == 0`), matching is
/// case-sensitive on `code` so legacy unmodified `'K'` stays distinct from `'k'`, while
/// `chord('K', 0)` also matches Kitty `Shift+K` and `chord('k', MOD_SHIFT)` also matches legacy
/// unmodified `'K'`. Other modifier chords match ASCII letters case-insensitively and fall back to
/// `ev.key` under `Ctrl`/`Alt`.
pub fn matches_chord(c: KeyChord, ev: heme_terminal::Event) -> bool {
if let heme_terminal::Event::Key { code, mods, kind, key, .. } = ev {
if kind == heme_terminal::KEY_RELEASE {
return false;
}
let m = mods & KEY_MOD_MASK;
let want_mods = c.mods & KEY_MOD_MASK;
if !chord_code_match(c.code, code, key, m) {
return false;
}
let want_upper = c.code >= b'A' as u32 && c.code <= b'Z' as u32;
let want_lower = c.code >= b'a' as u32 && c.code <= b'z' as u32;
if want_mods == 0 && (want_upper || want_lower) {
if want_lower {
return m == 0 && code == c.code;
}
return (m == 0 && code == c.code) || m == heme_terminal::MOD_SHIFT;
}
if want_mods == heme_terminal::MOD_SHIFT && (want_upper || want_lower) && m == 0 {
return code >= b'A' as u32 && code <= b'Z' as u32;
}
m == want_mods
} else {
false
}
}

/// A command-palette entry: stable id, labels for matching and display, and group name.
#[derive(Clone, Debug)]
pub struct CommandSpec {
pub id: u32,
pub title: Str,
pub hint: Str,
pub shortcut: Str,
pub group: Str,
}

/// Scores one folded Unicode-scalar subsequence using a reusable `pkg/fuzzy` matcher.
pub(crate) fn score_one(m: &mut heme_fuzzy::Matcher, query: &str, target: &str) -> Option<i64> {
if query.is_empty() {
return Some(0);
}
let qb = query.as_bytes();
let tb = target.as_bytes();
let base = m.score_only(qb, tb)?;
let len_pen = if target.len() > 63 {
63i64
} else {
target.len() as u64 as i64
};
Some(base * 64 - len_pen)
}

/// Case-insensitive Unicode-scalar subsequence score via `pkg/fuzzy`: higher is better; `None` when
/// `query` does not match.
pub fn fuzzy_score(query: &str, target: &str) -> Option<i64> {
if query.is_empty() {
return Some(0);
}
let mut m = heme_fuzzy::Matcher::new(heme_fuzzy::CaseMode::Insensitive);
score_one(&mut m, query, target)
}

/// Scores command `idx` against `query`: title first, then group with a small penalty.
pub(crate) fn command_try_score(m: &mut heme_fuzzy::Matcher, cmds: &Vec<CommandSpec>, idx: u64, query: &str) -> Option<i64> {
let spec = &cmds[idx as usize];
match score_one(m, query, &spec.title) {
Some(value) => Some(value),
None => match score_one(m, query, &spec.group) {
Some(value) => Some(value - 768),
None => None,
},
}
}

/// Stably sorts matching command indices in `out` (with `scores[idx]`) by descending score,
/// preserving original index order on ties, in O(M log M) time and O(M) scratch space.
pub(crate) fn sort_matches(out: &mut Vec<u64>, scores: &Vec<i64>) {
let m = out.len() as u64;
if m <= 1 {
return;
}
let mut tmp: Vec<u64> = vec![0; m as usize];
let mut width = 1u64;
while width < m {
let mut left = 0u64;
while left < m {
let mid = if m - left > width {
left + width
} else {
m
};
let right = if m - mid > width {
mid + width
} else {
m
};
let mut i = left;
let mut j = mid;
let mut k = left;
while i < mid && j < right {
let si = scores[out[i as usize] as usize];
let sj = scores[out[j as usize] as usize];
if si >= sj {
tmp[k as usize] = out[i as usize];
i += 1;
} else {
tmp[k as usize] = out[j as usize];
j += 1;
}
k += 1;
}
while i < mid {
tmp[k as usize] = out[i as usize];
i += 1;
k += 1;
}
while j < right {
tmp[k as usize] = out[j as usize];
j += 1;
k += 1;
}
left = right;
}
for p in 0..m {
out[p as usize] = tmp[p as usize];
}
width *= 2;
}
}

/// Clears `out` and pushes matching command indices in descending score order (stable).
pub fn filter_commands(cmds: &Vec<CommandSpec>, query: &str, out: &mut Vec<u64>) {
out.clear();
let n = cmds.len() as u64;
if n == 0 {
return;
}
if query.is_empty() {
for i in 0..n {
out.push(i);
}
return;
}
let mut scores: Vec<i64> = vec![0; n as usize];
let mut m = heme_fuzzy::Matcher::new(heme_fuzzy::CaseMode::Insensitive);
for i in 0..n {
if let Some(value) = command_try_score(&mut m, cmds, i, query) {
scores[i as usize] = value;
out.push(i);
}
}
sort_matches(out, &scores);
}
