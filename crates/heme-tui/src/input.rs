//! `pkg/tui/input.blood`.
use crate::*;

/// Decoded terminal key event passed to `TextInputState.handle_key`.
/// Field names and encodings match `terminal.Event.Key` (`code`, `mods`, `kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
pub code: u32,
pub mods: u8,
pub kind: u8,
}
rt::shown_piece!(KeyEvent);
impl std::fmt::Display for KeyEvent {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "KeyEvent {{ code: {}, mods: {}, kind: {} }}", self.code, self.mods, self.kind)
}
}

/// Outcome of handling one terminal key event on a `TextInputState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputAction {
None,
Changed,
Submit,
Cancel,
}
rt::shown_piece!(InputAction);
impl std::fmt::Display for InputAction {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
InputAction::None => f.write_str("InputAction.None"),
InputAction::Changed => f.write_str("InputAction.Changed"),
InputAction::Submit => f.write_str("InputAction.Submit"),
InputAction::Cancel => f.write_str("InputAction.Cancel"),
}
}
}

/// Direction of a committed document edit recorded by `TextInputState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
Replace,
Undo,
Redo,
}
rt::shown_piece!(EditKind);
impl std::fmt::Display for EditKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
EditKind::Replace => f.write_str("EditKind.Replace"),
EditKind::Undo => f.write_str("EditKind.Undo"),
EditKind::Redo => f.write_str("EditKind.Redo"),
}
}
}

/// One committed edit produced by `TextInputState`, carrying its kind and exact `ui.doc` byte delta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputEdit {
pub kind: EditKind,
pub delta: heme_ui_doc::EditDelta,
}

/// Editable text input state: a committed UTF-8 document, caret byte offset,
/// multi-line flag, viewport scroll offsets, and a revision-synchronized text cache.
#[derive(Clone, Debug)]
pub struct TextInputState {
pub(crate) doc: heme_ui_doc::Document,
pub(crate) caret_pos: u64,
pub(crate) multiline: bool,
pub(crate) scroll_x: u32,
pub(crate) scroll_y: u32,
pub(crate) last_view_w: u16,
pub(crate) last_view_h: u16,
pub(crate) cache: Str,
pub(crate) cache_rev: u64,
pub(crate) cache_valid: bool,
pub(crate) width_method: heme_ui_tokens::WidthMethod,
pub(crate) goal_col: Option<u64>,
pub(crate) last_edit: Option<InputEdit>,
pub(crate) history_limit: heme_ui_doc::HistoryLimit,
}

impl TextInputState {
/// Sets the grapheme width method used for caret column, vertical movement, and scroll calculations.
pub fn set_width_method(&mut self, method: heme_ui_tokens::WidthMethod) {
if self.width_method != method {
self.width_method = method;
self.goal_col = None;
}
}
}

pub(crate) fn input_state_new(multiline: bool, limit: heme_ui_doc::HistoryLimit) -> TextInputState {
TextInputState { doc: heme_ui_doc::Document::new(Str::new(), limit), caret_pos: 0, multiline, scroll_x: 0, scroll_y: 0, cache: Str::new(), cache_rev: 0, cache_valid: false, history_limit: limit, last_view_w: 0, last_view_h: 0, width_method: heme_ui_tokens::WidthMethod::Unicode, goal_col: None, last_edit: None }
}

impl TextInputState {
/// Creates an empty single-line input with the default `ui.doc` history limit.
pub fn single_line() -> TextInputState {
input_state_new(false, heme_ui_doc::HistoryLimit { edits: 64, bytes: 1_048_576 })
}
}

impl TextInputState {
/// Creates an empty multi-line input with the default `ui.doc` history limit.
pub fn multiline() -> TextInputState {
input_state_new(true, heme_ui_doc::HistoryLimit { edits: 64, bytes: 1_048_576 })
}
}

impl TextInputState {
/// Returns `s` with a custom `ui.doc` history limit (preserved across subsequent `set_text` and
/// `clear` calls), resetting retained undo/redo history and revision to 0 while keeping the current
/// text and caret.
pub fn with_history_limit(self, limit: heme_ui_doc::HistoryLimit) -> TextInputState {
let mut out = self;
out.set_history_limit(limit);
out
}
}

impl TextInputState {
/// Updates the `ui.doc` history limit (preserved across `set_text` and `clear`), resetting retained
/// undo/redo history and revision to 0 while keeping the current text and caret.
pub fn set_history_limit(&mut self, limit: heme_ui_doc::HistoryLimit) {
let pos = self.caret_pos;
self.history_limit = limit;
self.doc = heme_ui_doc::Document::new(self.doc.to_str(), limit);
self.caret_pos = pos;
self.cache_valid = false;
self.last_edit = None;
}
}

pub(crate) fn has_newline(s: &str) -> bool {
let bs = s.as_bytes();
rt::bytes::find_byte2(bs, 0, bs.len() as u64, b'\n', b'\r') < bs.len() as u64
}

/// Applies the single-line newline policy (matching `terminal.push_sanitized`: drop CR, map LF to space).
pub(crate) fn normalize_single_line(s: &str) -> Str {
let bs = s.as_bytes();
let n = bs.len() as u64;
let mut out = Str::with_capacity(n as usize);
let mut i = 0u64;
while i < n {
let hit = rt::bytes::find_byte2(bs, i, n, b'\r', b'\n');
if hit > i {
out.push_str(&s[i as usize..hit as usize]);
}
if hit >= n {
break;
}
if bs[hit as usize] == b'\n' {
out.push_str(" ");
}
i = hit + 1;
}
out
}

/// Normalizes CRLF and bare CR line breaks to LF for multi-line pastes before sanitization.
pub(crate) fn normalize_multiline_cr(s: &str) -> Str {
let bs = s.as_bytes();
let n = bs.len() as u64;
let mut out = Str::with_capacity(n as usize);
let mut i: u64 = 0;
while i < n {
let hit = rt::bytes::find_byte(bs, i, n, b'\r');
if hit > i {
out.push_str(&s[i as usize..hit as usize]);
}
if hit >= n {
break;
}
out.push_str("\n");
i = if hit + 1 < n && bs[(hit + 1) as usize] == b'\n' {
hit + 2
} else {
hit + 1
};
}
out
}

impl TextInputState {
/// Returns `s` seeded with `text`, placing the caret at the end and resetting scroll, undo/redo
/// history, revision, and any pending edit delta while preserving single/multi-line mode,
/// `width_method`, and `history_limit`.
pub fn with_text(self, text: Str) -> TextInputState {
let mut out = self;
out.set_text(text);
out
}
}

/// Saturates a `u64` to `u32`.
pub(crate) fn saturate_u32(v: u64) -> u32 {
if v > 0xFFFF_FFFF {
0xFFFF_FFFF
} else {
v as u32
}
}

/// Clamps `at` into `text` and floors it to a scalar boundary.
pub(crate) fn clamp_offset(text: &str, at: u64) -> u64 {
if at >= text.len() as u64 {
text.len() as u64
} else {
rt::text::floor_char_boundary(text, at)
}
}

/// Refreshes `s.cache` from the document only when revision or validity changed.
pub(crate) fn sync_cache(s: &mut TextInputState) {
let rev = heme_ui_doc::Document::rev(&s.doc);
if !s.cache_valid || s.cache_rev != rev {
s.cache.clear();
s.doc.push_text(&mut s.cache);
s.cache_rev = rev;
s.cache_valid = true;
}
}

/// Refreshes `s.cache` and returns `s.caret_pos` clamped to a scalar boundary.
pub(crate) fn sync_caret(s: &mut TextInputState) -> u64 {
sync_cache(s);
clamp_offset(&s.cache, s.caret_pos)
}

/// Converts an operation result to `Changed` or `None`.
pub(crate) fn input_action(ok: bool) -> InputAction {
if ok {
InputAction::Changed
} else {
InputAction::None
}
}

/// Applies `edit` at the current revision, refreshes `s.cache`, and moves the caret to the
/// caret recorded by `ui.doc.Document` for that step.
pub(crate) fn apply_input_edit(s: &mut TextInputState, kind: EditKind, edit: &heme_ui_doc::Edit) -> bool {
s.last_edit = None;
let rev = heme_ui_doc::Document::rev(&s.doc);
let Some(delta) = s.doc.apply(rev, edit) else {
return false;
};
s.cache_valid = false;
sync_cache(s);
let target = s.doc.last_caret().unwrap_or_else(|| (delta.at + delta.inserted_len));
s.caret_pos = heme_ui_doc::boundary(&s.cache, target, heme_ui_doc::Edge::After);
s.goal_col = None;
s.last_edit = Some(InputEdit { kind, delta });
true
}

/// Applies a replacement over `Selection { anchor, caret }` (reversed selections keep `caret` at
/// the start for undo), then moves the caret to the insertion end.
pub(crate) fn input_replace(s: &mut TextInputState, anchor: u64, caret: u64, text: &str) -> bool {
let sel = heme_ui_doc::Selection { anchor, caret };
let stored = if !s.multiline && has_newline(text) {
normalize_single_line(text)
} else {
rt::owned(&text)
};
apply_input_edit(s, EditKind::Replace, &heme_ui_doc::Edit::Replace { selection: sel, text: stored })
}

/// Applies undo or redo and restores the caret recorded for that edit.
pub(crate) fn step_history(s: &mut TextInputState, redo: bool) -> bool {
let (kind, edit) = if redo {
(EditKind::Redo, heme_ui_doc::Edit::Redo)
} else {
(EditKind::Undo, heme_ui_doc::Edit::Undo)
};
apply_input_edit(s, kind, &edit)
}

/// Matches a Ctrl+letter chord by typed scalar, uppercase, or C0 fallback byte.
pub(crate) fn ctrl_key_matches(code: u32, letter: u32) -> bool {
let want = lower_ascii(letter);
if lower_ascii(code) == want {
return true;
}
if letter >= b'a' as u32 && letter <= b'z' as u32 && code == letter - 96 {
return true;
}
false
}

/// Whitespace scalar predicate (ASCII plus common Unicode breaks).
pub(crate) fn is_space_cp(c: u32) -> bool {
c == 32 || c == 9 || c == 10 || c == 13 || c == 11 || c == 12 || c == 0x85 || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000
}

/// Word scalar predicate: ASCII alphanumerics/underscore and non-space, non-symbol Unicode.
pub(crate) fn is_word_cp(c: u32) -> bool {
if c >= b'a' as u32 && c <= b'z' as u32 {
return true;
}
if c >= b'A' as u32 && c <= b'Z' as u32 {
return true;
}
if c >= b'0' as u32 && c <= b'9' as u32 {
return true;
}
if c == b'_' as u32 {
return true;
}
if c < 128 {
return false;
}
if is_space_cp(c) {
return false;
}
if (c >= 0x2000 && c <= 0x206F) || (c >= 0x2190 && c <= 0x2BFF) || (c >= 0x3000 && c <= 0x303F) || (c >= 0x1F000 && c <= 0x1FAFF) {
return false;
}
true
}

/// Character class at a scalar boundary: 1 space, 2 word, 3 symbol, 0 end.
pub(crate) fn char_class_at(text: &str, at: u64) -> u8 {
if at >= text.len() as u64 {
return 0;
}
let c = rt::text::scalar_at(text, at);
if is_space_cp(c) {
1
} else if is_word_cp(c) {
2
} else {
3
}
}

/// Start of the word before `at` (skips trailing spaces first).
pub(crate) fn prev_word(text: &str, at: u64) -> u64 {
let mut p = clamp_offset(text, at);
while p > 0 {
let q = rt::text::prev_grapheme(text, p);
if char_class_at(text, q) != 1 {
break;
}
p = q;
}
if p == 0 {
return 0;
}
let q0 = rt::text::prev_grapheme(text, p);
let cls = char_class_at(text, q0);
while p > 0 {
let q = rt::text::prev_grapheme(text, p);
if char_class_at(text, q) != cls {
break;
}
p = q;
}
p
}

/// End of the word after `at` (skips leading spaces first).
pub(crate) fn next_word(text: &str, at: u64) -> u64 {
let n = text.len() as u64;
let mut p = clamp_offset(text, at);
while p < n {
if char_class_at(text, p) != 1 {
break;
}
p = rt::text::next_grapheme(text, p);
}
if p >= n {
return n;
}
let cls = char_class_at(text, p);
while p < n {
if char_class_at(text, p) != cls {
break;
}
p = rt::text::next_grapheme(text, p);
}
p
}

/// Byte offset of the first byte on the line containing `at`.
pub(crate) fn input_line_start(text: &str, at: u64) -> u64 {
let p = at.min(text.len() as u64);
let bs = text.as_bytes();
match rt::bytes::rfind_byte(&bs[..p as usize], b'\n') {
Some(idx) => idx + 1,
None => 0,
}
}

/// Returns `(content_end, nl_pos)` for the line containing `at` (without splitting CRLF).
pub(crate) fn input_line_bounds(text: &str, at: u64) -> (u64, u64) {
line_bounds(text, input_line_start(text, at), text.len() as u64)
}

/// Maps a terminal cell column inside `start..end` to the nearest grapheme boundary.
pub(crate) fn col_to_offset(text: &str, start: u64, end: u64, target_col: u64, wm: heme_ui_tokens::WidthMethod) -> u64 {
let mut pos = start;
let mut col = 0u64;
while pos < end {
if col >= target_col {
break;
}
let next = rt::text::next_grapheme(text, pos);
let stop = if next > end {
end
} else {
next
};
let w = heme_ui_tokens::cluster_width_with(text, pos, stop, wm);
if col + w > target_col {
break;
}
col += w;
pos = stop;
}
pos
}

/// Computes wide logical `(col, row)` in terminal cells for byte offset `caret` within `text`.
pub(crate) fn caret_coords(text: &str, caret: u64, wm: heme_ui_tokens::WidthMethod) -> (u64, u64) {
let p = clamp_offset(text, caret);
let bs = text.as_bytes();
let row = if p > 0 {
rt::bytes::count_byte(&bs[..p as usize], 10)
} else {
0
};
let line_start = if row == 0 {
0u64
} else {
input_line_start(text, p)
};
let col = heme_ui_tokens::str_width_range_with(text, line_start, p, wm, 0);
(col, row)
}

/// Moves the caret left by one grapheme or word step.
pub(crate) fn move_left(s: &mut TextInputState, word: bool) {
let p = sync_caret(s);
s.caret_pos = if word {
prev_word(&s.cache, p)
} else if p == 0 {
0
} else {
rt::text::prev_grapheme(&s.cache, p)
};
s.goal_col = None;
}

/// Moves the caret right by one grapheme or word step.
pub(crate) fn move_right(s: &mut TextInputState, word: bool) {
let p = sync_caret(s);
let n = s.cache.len() as u64;
s.caret_pos = if word {
next_word(&s.cache, p)
} else if p >= n {
n
} else {
rt::text::next_grapheme(&s.cache, p)
};
s.goal_col = None;
}

/// Moves the caret to the start of the current line (or document in single-line mode).
pub(crate) fn move_home(s: &mut TextInputState) {
let p = sync_caret(s);
s.caret_pos = if s.multiline {
input_line_start(&s.cache, p)
} else {
0
};
s.goal_col = None;
}

/// Moves the caret to the end of the current line content (before CRLF/LF), or document end in
/// single-line mode.
pub(crate) fn move_end(s: &mut TextInputState) {
let p = sync_caret(s);
s.caret_pos = if s.multiline {
let (ce, _nl) = input_line_bounds(&s.cache, p);
ce
} else {
s.cache.len() as u64
};
s.goal_col = None;
}

/// Moves the caret to the previous or next line while preserving cell column and CRLF boundaries.
pub(crate) fn move_vertical(s: &mut TextInputState, up: bool) -> bool {
let p = sync_caret(s);
let start = input_line_start(&s.cache, p);
let (_ce, nl) = line_bounds(&s.cache, start, s.cache.len() as u64);
if up && start == 0 {
return false;
}
if !up && nl >= s.cache.len() as u64 {
return false;
}
let col = match s.goal_col {
Some(c) => c,
None => heme_ui_tokens::str_width_range_with(&s.cache, start, p, s.width_method, 0),
};
let target_start = if up {
input_line_start(&s.cache, start - 1)
} else {
nl + 1
};
let (target_ce, _tnl) = line_bounds(&s.cache, target_start, s.cache.len() as u64);
s.caret_pos = col_to_offset(&s.cache, target_start, target_ce, col, s.width_method);
s.goal_col = Some(col);
true
}

/// Deletes the grapheme cluster before the caret.
pub(crate) fn backspace(s: &mut TextInputState) -> bool {
let p = sync_caret(s);
if p == 0 {
s.last_edit = None;
return false;
}
let q = rt::text::prev_grapheme(&s.cache, p);
input_replace(s, q, p, "")
}

/// Deletes the grapheme cluster after the caret.
pub(crate) fn delete_forward(s: &mut TextInputState) -> bool {
let p = sync_caret(s);
if p >= s.cache.len() as u64 {
return input_replace(s, p, p, "");
}
let q = rt::text::next_grapheme(&s.cache, p);
input_replace(s, q, p, "")
}

/// Kills from the caret to the end of the line content (preserving CRLF/LF), or deletes the entire
/// line terminator when already at content end.
pub(crate) fn kill_to_end(s: &mut TextInputState) -> bool {
let p = sync_caret(s);
let (ce, nl) = input_line_bounds(&s.cache, p);
let end = if p < ce {
ce
} else if nl < s.cache.len() as u64 {
nl + 1
} else {
ce
};
if end <= p {
s.last_edit = None;
return false;
}
input_replace(s, end, p, "")
}

/// Kills from the start of the current line to the caret.
pub(crate) fn kill_to_start(s: &mut TextInputState) -> bool {
let p = sync_caret(s);
let start = input_line_start(&s.cache, p);
if start >= p {
s.last_edit = None;
return false;
}
input_replace(s, start, p, "")
}

/// Deletes the previous word before the caret.
pub(crate) fn kill_word(s: &mut TextInputState) -> bool {
let p = sync_caret(s);
let target = prev_word(&s.cache, p);
if target >= p {
s.last_edit = None;
return false;
}
input_replace(s, target, p, "")
}

impl TextInputState {
/// Replaces the whole document and resets caret, history, and any pending edit delta.
pub fn set_text(&mut self, text: Str) {
let stored = if !self.multiline && has_newline(&text) {
normalize_single_line(&text)
} else {
text
};
self.doc = heme_ui_doc::Document::new(stored, self.history_limit);
self.caret_pos = heme_ui_doc::Document::len(&self.doc);
self.goal_col = None;
self.scroll_x = 0;
self.scroll_y = 0;
self.cache_valid = false;
self.last_edit = None;
}
}

impl TextInputState {
/// Current committed document revision (0 for the initial text, incremented on every edit).
pub fn rev(&self) -> u64 {
heme_ui_doc::Document::rev(&self.doc)
}
}

impl TextInputState {
/// Number of undo entries currently retained by the underlying `ui.doc.Document`.
pub fn undo_len(&self) -> u64 {
heme_ui_doc::Document::undo_len(&self.doc)
}
}

impl TextInputState {
/// Number of redo entries currently retained by the underlying `ui.doc.Document`.
pub fn redo_len(&self) -> u64 {
heme_ui_doc::Document::redo_len(&self.doc)
}
}

impl TextInputState {
/// Consumes and returns the most recent committed edit since the last call, `set_text`, or edit attempt.
pub fn take_last_edit(&mut self) -> Option<InputEdit> {
let ev = self.last_edit;
self.last_edit = None;
ev
}
}

impl TextInputState {
/// Replaces byte range `start..end` (snapped to grapheme clusters by `ui.doc`) as one undoable edit.
/// Reversed ranges are accepted; undo restores the caret to the snapped `end` offset.
pub fn replace_range(&mut self, start: u64, end: u64, text: &str) -> bool {
input_replace(self, start, end, text)
}
}

impl TextInputState {
/// Returns a cloned copy of the committed document text.
pub fn text(&self) -> Str {
heme_ui_doc::Document::to_str(&self.doc)
}
}

impl TextInputState {
/// Whether the document has no bytes.
pub fn is_empty(&self) -> bool {
heme_ui_doc::Document::len(&self.doc) == 0
}
}

impl TextInputState {
/// Number of newline-delimited lines in the document (at least 1), without cloning.
pub fn line_count(&self) -> u64 {
heme_ui_doc::Document::line_count(&self.doc)
}
}

impl TextInputState {
/// Current caret byte offset in the document.
pub fn caret(&self) -> u64 {
self.caret_pos
}
}

impl TextInputState {
/// Clears the input and resets the caret to zero.
pub fn clear(&mut self) {
self.set_text(Str::new());
}
}

impl TextInputState {
/// Inserts `text` at the caret and returns whether the document changed.
pub fn insert(&mut self, text: &str) -> bool {
let p = self.caret_pos;
input_replace(self, p, p, text)
}
}

impl TextInputState {
/// Sanitizes untrusted clipboard text and inserts it in one document edit.
/// Multi-line inputs normalize CR and CRLF line breaks to LF before sanitization.
pub fn paste(&mut self, raw: &str) -> bool {
if heme_terminal::has_term_hazard(raw) {
let mut b = Bytes::with_capacity(raw.len());
let bs = raw.as_bytes();
if self.multiline && rt::bytes::find_byte(bs, 0, bs.len() as u64, b'\r') < bs.len() as u64 {
let norm = normalize_multiline_cr(raw);
heme_terminal::push_sanitized(&mut b, &norm, true);
} else {
heme_terminal::push_sanitized(&mut b, raw, self.multiline);
}
let clean = rt::bytes::bytes_::into_str_lossy(b);
self.insert(&clean)
} else {
self.insert(raw)
}
}
}

impl TextInputState {
/// Returns the caret position as wide logical `(col, row)` in terminal cells.
pub fn cursor_coords(&mut self) -> (u64, u64) {
sync_cache(self);
caret_coords(&self.cache, self.caret_pos, self.width_method)
}
}

impl TextInputState {
/// Handles one decoded terminal key event (`press`, `repeat`, or `release`).
pub fn handle_key(&mut self, key: KeyEvent) -> InputAction {
let KeyEvent { code, mods, kind } = key;
if kind == heme_terminal::KEY_RELEASE {
return InputAction::None;
}
if code == heme_terminal::KEY_ESCAPE {
if (mods & KEY_MOD_MASK) != 0 {
return InputAction::None;
}
return InputAction::Cancel;
}
// Note: `ti_control` in `pkg/terminal/input.blood` decodes legacy LF (0x0A) as Ctrl-J
// (`'j'` with `MOD_CTRL`, handled below); this branch handles direct numeric `code == 10`.
let extra_mods = KEY_EXTRA_MODS;
if code == 10 {
if (mods & (heme_terminal::MOD_SHIFT | extra_mods)) != 0 {
return InputAction::None;
}
if (mods & heme_terminal::MOD_CTRL) != 0 {
if self.multiline {
return input_action(self.insert("\n"));
}
return InputAction::None;
}
if !self.multiline {
return InputAction::Submit;
}
return input_action(self.insert("\n"));
}
if code == heme_terminal::KEY_ENTER {
if (mods & (KEY_MOD_MASK & !(heme_terminal::MOD_SHIFT | heme_terminal::MOD_ALT))) != 0 {
return InputAction::None;
}
if !self.multiline {
return InputAction::Submit;
}
if (mods & (heme_terminal::MOD_SHIFT | heme_terminal::MOD_ALT)) != 0 {
return input_action(self.insert("\n"));
}
return InputAction::Submit;
}
let ctrl = (mods & heme_terminal::MOD_CTRL) != 0;
if ctrl && (mods & extra_mods) == 0 {
let shift = (mods & heme_terminal::MOD_SHIFT) != 0;
if ctrl_key_matches(code, b'z' as u32) {
return input_action(step_history(self, shift));
}
if !shift {
if ctrl_key_matches(code, b'j' as u32) {
if self.multiline {
return input_action(self.insert("\n"));
}
return InputAction::None;
}
if ctrl_key_matches(code, b'a' as u32) {
move_home(self);
return InputAction::None;
}
if ctrl_key_matches(code, b'e' as u32) {
move_end(self);
return InputAction::None;
}
if ctrl_key_matches(code, b'k' as u32) {
return input_action(kill_to_end(self));
}
if ctrl_key_matches(code, b'u' as u32) {
return input_action(kill_to_start(self));
}
if ctrl_key_matches(code, b'w' as u32) {
return input_action(kill_word(self));
}
if ctrl_key_matches(code, b'y' as u32) {
return input_action(step_history(self, true));
}
}
}
let word_mods = heme_terminal::MOD_ALT | heme_terminal::MOD_CTRL;
if code == heme_terminal::KEY_LEFT || code == heme_terminal::KEY_RIGHT {
if (mods & (KEY_MOD_MASK & !word_mods)) == 0 {
let word_step = (mods & word_mods) != 0;
if code == heme_terminal::KEY_LEFT {
move_left(self, word_step);
} else {
move_right(self, word_step);
}
}
return InputAction::None;
}
let plain = (mods & KEY_MOD_MASK) == 0;
if code == heme_terminal::KEY_UP || code == heme_terminal::KEY_DOWN {
if plain && self.multiline {
let _ = move_vertical(self, code == heme_terminal::KEY_UP);
}
return InputAction::None;
}
if code == heme_terminal::KEY_HOME || code == heme_terminal::KEY_END {
if plain {
if code == heme_terminal::KEY_HOME {
move_home(self);
} else {
move_end(self);
}
}
return InputAction::None;
}
if code == heme_terminal::KEY_BACKSPACE {
return if plain {
input_action(backspace(self))
} else {
InputAction::None
};
}
if code == heme_terminal::KEY_DELETE {
return if plain {
input_action(delete_forward(self))
} else {
InputAction::None
};
}
// Reject all non-shift, non-lock Kitty modifier bits (including Hyper=16 and Meta=32).
if code >= 32 && code != 127 && code <= 0x10FFFF && !(code >= 0x80 && code <= 0x9F) && !(code >= 0xD800 && code <= 0xDFFF) && !(code >= 0xE000 && code <= 0xF8FF) && !heme_terminal::is_term_hazard(code) && (mods & (heme_terminal::MOD_CTRL | extra_mods)) == 0 {
let ch = rt::text::from_scalar(code);
return input_action(self.insert(&ch));
}
InputAction::None
}
}

pub(crate) fn sync_scroll_at(s: &mut TextInputState, view_w: u16, view_h: u16, x: u64, y: u64) {
let p = sync_caret(s);
s.last_view_w = view_w;
s.last_view_h = view_h;
let w = if view_w == 0 {
1u64
} else {
view_w as u64
};
let h = if view_h == 0 {
1u64
} else {
view_h as u64
};
let ls = input_line_start(&s.cache, p);
let (ce, _nl) = line_bounds(&s.cache, ls, s.cache.len() as u64);
let caret_w = if p < ce {
let cl_end = rt::text::cluster_bounded(&s.cache, p, ce).end;
if cl_end > p {
let (_ps, _pe, cw, _np) = heme_terminal::next_cluster_piece(&s.cache, p, cl_end, s.width_method);
cw.min(w).max(1u64)
} else {
1
}
} else {
1
};
let sx = s.scroll_x as u64;
let sy = s.scroll_y as u64;
let right_span = w - caret_w;
let nx0 = if x < sx {
x
} else if x - sx > right_span {
x - right_span
} else {
sx
};
let ny0 = if y < sy {
y
} else if y >= sy + h {
y - h + 1
} else {
sy
};
let line_cols0 = if p >= ce {
x
} else {
heme_ui_tokens::str_width_range_with(&s.cache, ls, ce, s.width_method, 0)
};
let line_cols = if line_cols0 > x {
line_cols0
} else {
x
};
let max_sx = if line_cols + 1 > w {
line_cols + 1 - w
} else {
0
};
let nx = if nx0 > max_sx {
max_sx
} else {
nx0
};
let doc_lines = s.line_count();
let num_lines = if doc_lines > y + 1 {
doc_lines
} else {
y + 1
};
let max_sy = if num_lines > h {
num_lines - h
} else {
0
};
let ny = if ny0 > max_sy {
max_sy
} else {
ny0
};
s.scroll_x = saturate_u32(nx);
s.scroll_y = saturate_u32(ny);
}

impl TextInputState {
/// Adjusts `scroll_x` / `scroll_y` so the caret stays inside `view_w` by `view_h` cells.
pub fn sync_scroll(&mut self, view_w: u16, view_h: u16) {
let (x, y) = self.cursor_coords();
sync_scroll_at(self, view_w, view_h, x, y);
}
}

impl TextInputState {
/// Sets `method` and adjusts `scroll_x` / `scroll_y` so the caret stays inside `view_w` by `view_h`.
pub fn sync_scroll_with(&mut self, view_w: u16, view_h: u16, method: heme_ui_tokens::WidthMethod) {
self.set_width_method(method);
self.sync_scroll(view_w, view_h);
}
}

/// Flat visual and sizing options for `text_input` and `text_input_themed` (`size_of <= 40`, `Copy`).
#[derive(Clone, Copy, Debug)]
pub struct TextInputOptions {
pub foreground: heme_ui_tokens::PackedColor,
pub background: heme_ui_tokens::PackedColor,
pub border_color: heme_ui_tokens::PackedColor,
pub placeholder_color: heme_ui_tokens::PackedColor,
pub padding: Insets,
pub width: Sizing,
pub height: Sizing,
pub attributes: u16,
pub border: Border,
pub bold: bool,
pub dim: bool,
pub italic: bool,
pub underline: bool,
pub reverse: bool,
pub strike: bool,
pub disabled: bool,
}
rt::shown_piece!(TextInputOptions);
impl std::fmt::Display for TextInputOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TextInputOptions {{ foreground: {}, background: {}, border_color: {}, placeholder_color: {}, padding: {}, width: {}, height: {}, attributes: {}, border: {}, bold: {}, dim: {}, italic: {}, underline: {}, reverse: {}, strike: {}, disabled: {} }}", rt::Shown(&self.foreground), rt::Shown(&self.background), rt::Shown(&self.border_color), rt::Shown(&self.placeholder_color), self.padding, self.width, self.height, self.attributes, self.border, self.bold, self.dim, self.italic, self.underline, self.reverse, self.strike, self.disabled)
}
}
impl Default for TextInputOptions {
fn default() -> Self {
TextInputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }
}
}

impl TextInputOptions {
#[inline]
pub fn resolved_attributes(self) -> u16 {
(Style { attributes: self.attributes, bold: self.bold, dim: self.dim, italic: self.italic, underline: self.underline, reverse: self.reverse, strike: self.strike, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default() }).resolved_attributes()
}
}

impl PartialEq for TextInputOptions {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.foreground == other.foreground && self.background == other.background && self.border_color == other.border_color && self.placeholder_color == other.placeholder_color && self.padding == other.padding && self.width == other.width && self.height == other.height && self.resolved_attributes() == other.resolved_attributes() && self.border == other.border && self.disabled == other.disabled
}
}
impl Eq for TextInputOptions {}

/// Declares a text input box styled and sized by `options`.
/// If `v.width_method` differs from `state.width_method` and `sync_scroll` ran previously, scroll
/// offsets are recomputed once under `v.width_method` so scroll and caret agree on the first frame.
/// Read `v.last_id()` (or `v.child_id(key)`) when you need its identity.
pub fn text_input<Msg>(v: &mut View<Msg>, key: &str, state: &mut TextInputState, placeholder: &str, options: TextInputOptions) {
let method_changed = state.width_method != v.width_method;
state.set_width_method(v.width_method);
let (cx, cy) = state.cursor_coords();
if method_changed && (state.last_view_w > 0 || state.last_view_h > 0) {
{ let view_w = state.last_view_w; let view_h = state.last_view_h; sync_scroll_at(state, view_w, view_h, cx, cy) };
}
let empty = state.is_empty();
let opts = InputOptions { width: options.width, height: options.height, foreground: options.foreground, background: options.background, border_color: options.border_color, placeholder_color: options.placeholder_color, padding: options.padding, attributes: options.resolved_attributes(), border: options.border, cursor_col: saturate_u32(cx), cursor_row: saturate_u32(cy), scroll_x: state.scroll_x, scroll_y: state.scroll_y, multiline: state.multiline, is_placeholder: empty, disabled: options.disabled, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false };
if empty {
v.input_box(key, placeholder, opts);
} else {
v.input_box(key, &state.cache, opts);
}
}

/// Declares a themed text input box for `state`, showing `placeholder` when empty.
/// Unset colors default to the active `v.theme`.
pub fn text_input_themed<Msg>(v: &mut View<Msg>, key: &str, state: &mut TextInputState, placeholder: &str, options: TextInputOptions) {
let focused = { let id = v.child_id(key); v.is_focused(id) };
let foreground = if options.foreground.is_default() {
v.theme.text.foreground
} else {
options.foreground
};
let background = if options.background.is_default() {
v.theme.sunken
} else {
options.background
};
let border_color = if !options.border_color.is_default() {
options.border_color
} else if focused {
v.theme.border_focus
} else {
v.theme.border
};
let placeholder_color = if options.placeholder_color.is_default() {
v.theme.faint.foreground
} else {
options.placeholder_color
};
text_input(v, key, state, placeholder, TextInputOptions { foreground, background, border_color, placeholder_color, ..options });
}
