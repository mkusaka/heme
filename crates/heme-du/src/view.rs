//! `apps/bdu/view.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarMode {
BarAndPct,
Bar,
Pct,
Off,
}
rt::shown_piece!(BarMode);
impl std::fmt::Display for BarMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BarMode::BarAndPct => f.write_str("BarMode.BarAndPct"),
BarMode::Bar => f.write_str("BarMode.Bar"),
BarMode::Pct => f.write_str("BarMode.Pct"),
BarMode::Off => f.write_str("BarMode.Off"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
None,
Filter,
ConfirmDelete(NodeId),
Help,
}
rt::shown_piece!(Modal);
impl std::fmt::Display for Modal {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Modal::None => f.write_str("Modal.None"),
Modal::Filter => f.write_str("Modal.Filter"),
Modal::ConfirmDelete(v0) => write!(f, "Modal.ConfirmDelete {{ target: {} }}", v0),
Modal::Help => f.write_str("Modal.Help"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
None,
Quit,
Delete(NodeId),
Rescan,
ClimbParent,
}
rt::shown_piece!(UiAction);
impl std::fmt::Display for UiAction {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
UiAction::None => f.write_str("UiAction.None"),
UiAction::Quit => f.write_str("UiAction.Quit"),
UiAction::Delete(v0) => write!(f, "UiAction.Delete {{ target: {} }}", v0),
UiAction::Rescan => f.write_str("UiAction.Rescan"),
UiAction::ClimbParent => f.write_str("UiAction.ClimbParent"),
}
}
}

#[derive(Debug)]
pub struct BrowserState {
pub cur_dir: NodeId,
pub cursor: u64,
pub scroll: u64,
pub anchor: Option<NodeId>,
pub pending_anchor_name: Str,
pub rows: Vec<NodeId>,
pub has_parent_row: bool,
pub sort_key: SortKey,
pub sort_order: SortOrder,
pub dirs_first: bool,
pub apparent: bool,
pub bar_mode: BarMode,
pub si: bool,
pub read_only: bool,
pub imported: bool,
pub filter: Str,
pub modal: Modal,
pub status: Str,
pub viewport_rows: u64,
/// The terminal the confirmation modal has to fit in. A delete is only offered when the
/// modal that asks for it can actually be painted, so `y` never confirms a prompt nobody saw.
pub term_cols: u64,
pub term_rows: u64,
}

/// The smallest grid the delete confirmation fits in: a 46x9 rounded box with room for the
/// name, the size and both keys.
pub const CONFIRM_MIN_COLS: u64 = 46;

pub const CONFIRM_MIN_ROWS: u64 = 9;

impl BrowserState {
pub fn set_terminal(&mut self, cols: u64, rows: u64) {
self.term_cols = cols;
self.term_rows = rows;
self.viewport_rows = if rows > 3 {
rows - 3
} else {
1
};
}
}

impl BrowserState {
pub fn can_confirm_delete(&self) -> bool {
self.term_rows >= CONFIRM_MIN_ROWS && self.term_cols >= CONFIRM_MIN_COLS
}
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserOpts {
pub apparent: bool,
pub si: bool,
pub read_only: bool,
pub imported: bool,
}

impl BrowserState {
pub fn new(opts: BrowserOpts) -> BrowserState {
BrowserState { cur_dir: ROOT_ID, cursor: 0, scroll: 0, anchor: None, pending_anchor_name: Str::new(), rows: Vec::new(), has_parent_row: false, sort_key: if opts.apparent {
SortKey::Apparent
} else {
SortKey::Size
}, sort_order: SortOrder::Desc, dirs_first: true, apparent: opts.apparent, bar_mode: BarMode::BarAndPct, si: opts.si, read_only: opts.read_only, imported: opts.imported, filter: Str::new(), modal: Modal::None, status: Str::new(), viewport_rows: 20, term_cols: 80, term_rows: 24 }
}
}

pub fn cycle_bar_mode(m: BarMode) -> BarMode {
match m {
BarMode::BarAndPct => BarMode::Bar,
BarMode::Bar => BarMode::Pct,
BarMode::Pct => BarMode::Off,
BarMode::Off => BarMode::BarAndPct,
}
}

impl BrowserState {
pub fn can_climb_above_root(&self, tree: &Tree) -> bool {
!self.imported && !is_root_path(&tree.root_path, rt::path::host_flavor())
}
}

impl BrowserState {
pub fn total_rows(&self) -> u64 {
self.rows.len() as u64 + (if self.has_parent_row {
1
} else {
0
})
}
}

impl BrowserState {
pub fn selected_node(&self) -> Option<NodeId> {
if self.has_parent_row {
if self.cursor == 0 {
return None;
}
let idx: u64 = self.cursor - 1;
if idx < self.rows.len() as u64 {
Some(self.rows[idx as usize])
} else {
None
}
} else if self.cursor < self.rows.len() as u64 {
Some(self.rows[self.cursor as usize])
} else {
None
}
}
}

impl BrowserState {
pub(crate) fn clamp_scroll(&mut self) {
let total: u64 = self.total_rows();
if total == 0 {
self.cursor = 0;
self.scroll = 0;
return;
}
if self.cursor >= total {
self.cursor = total - 1;
}
let vp: u64 = if self.viewport_rows == 0 {
1
} else {
self.viewport_rows
};
if self.cursor < self.scroll {
self.scroll = self.cursor;
} else if self.cursor >= self.scroll + vp {
self.scroll = self.cursor - vp + 1;
}
self.anchor = self.selected_node();
}
}

impl BrowserState {
pub fn refresh(&mut self, tree: &Tree) {
let first_root_paint: bool = self.cur_dir == ROOT_ID && self.rows.is_empty() && matches!(self.anchor, None) && self.cursor == 0;
self.rows.clear();
self.has_parent_row = (self.cur_dir != ROOT_ID) || self.can_climb_above_root(tree);
if tree.is_dir(self.cur_dir) {
let dm: DirMeta = tree.dirs[tree.nodes[self.cur_dir.raw as u64 as usize].aux as u64 as usize];
let cs: u64 = dm.child_start as u64;
for i in cs..(cs + dm.child_len as u64) {
let cid: NodeId = tree.children[i as usize];
if tree.is_deleted(cid) {
continue;
}
let cn: Node = tree.nodes[cid.raw as u64 as usize];
if !self.filter.is_empty() && !tree.names.contains_ci_at(cn.name_off, cn.name_len, &self.filter) {
continue;
}
self.rows.push(cid);
}
{ let key = self.sort_key; let order = self.sort_order; let dirs_first = self.dirs_first; tree.sort_ids(&mut self.rows, key, order, dirs_first) };
}
let off: u64 = if self.has_parent_row {
1
} else {
0
};
let mut matched_pending: bool = false;
if !self.pending_anchor_name.is_empty() {
for i in 0..self.rows.len() as u64 {
if tree.name_of(self.rows[i as usize]) == self.pending_anchor_name {
self.cursor = i + off;
self.anchor = Some(self.rows[i as usize]);
self.pending_anchor_name = Str::new();
matched_pending = true;
break;
}
}
}
if !matched_pending {
if let Some(want) = self.anchor {
for i in 0..self.rows.len() as u64 {
if self.rows[i as usize] == want {
self.cursor = i + off;
break;
}
}
} else if first_root_paint && self.has_parent_row && !self.rows.is_empty() {
self.cursor = 1;
}
}
self.clamp_scroll();
}
}

impl BrowserState {
pub(crate) fn set_sort(&mut self, tree: &Tree, key: SortKey, default_order: SortOrder) {
if self.sort_key == key {
self.sort_order = match self.sort_order {
SortOrder::Desc => SortOrder::Asc,
SortOrder::Asc => SortOrder::Desc,
};
} else {
self.sort_key = key;
self.sort_order = default_order;
}
self.refresh(tree);
}
}

impl BrowserState {
pub(crate) fn step_up_dir(&mut self, tree: &Tree) -> UiAction {
if self.cur_dir == ROOT_ID {
return if self.can_climb_above_root(tree) {
UiAction::ClimbParent
} else {
UiAction::None
};
}
let prev: NodeId = self.cur_dir;
self.cur_dir = tree.nodes[prev.raw as u64 as usize].parent;
self.filter = Str::new();
self.anchor = Some(prev);
self.cursor = 0;
self.scroll = 0;
self.refresh(tree);
UiAction::None
}
}

impl BrowserState {
pub(crate) fn open_selected(&mut self, tree: &Tree) -> UiAction {
if self.has_parent_row && self.cursor == 0 {
return self.step_up_dir(tree);
}
if let Some(id) = self.selected_node() {
if tree.is_dir(id) {
self.cur_dir = id;
self.filter = Str::new();
self.anchor = None;
self.cursor = 1;
self.scroll = 0;
self.refresh(tree);
}
}
UiAction::None
}
}

impl BrowserState {
pub(crate) fn move_by(&mut self, delta: i64) {
let total: u64 = self.total_rows();
if total == 0 {
return;
}
if delta < 0 {
let step: u64 = (-delta) as u64;
self.cursor = if self.cursor > step {
self.cursor - step
} else {
0
};
} else {
let next: u64 = self.cursor + delta as u64;
self.cursor = if next >= total {
total - 1
} else {
next
};
}
self.clamp_scroll();
}
}

pub(crate) fn pop_last_utf8_char(s: &str) -> Str {
if s.is_empty() {
return Str::new();
}
let mut k: u64 = s.len() as u64 - 1;
while k > 0 && !rt::text::is_char_boundary(s, k) {
k -= 1;
}
Str::from(&s[..k as usize])
}

/// Non-shift, non-lock modifier bits (Ctrl/Alt/Super/Hyper/Meta) that turn a key into a chord.
pub(crate) const CHORD_MODS: u8 = heme_terminal::MOD_ALT | heme_terminal::MOD_CTRL | heme_terminal::MOD_SUPER | heme_terminal::MOD_HYPER | heme_terminal::MOD_META;

impl BrowserState {
pub(crate) fn on_filter_key(&mut self, tree: &Tree, code: u32, mods: u8) -> UiAction {
if (mods & CHORD_MODS) != 0 {
return UiAction::None;
}
if code == heme_terminal::KEY_ESCAPE {
self.filter = Str::new();
self.modal = Modal::None;
self.refresh(tree);
} else if code == heme_terminal::KEY_ENTER {
self.modal = Modal::None;
} else if code == heme_terminal::KEY_BACKSPACE {
self.filter = pop_last_utf8_char(&self.filter);
self.cursor = 0;
self.refresh(tree);
} else if code >= 32 && code < 0x110000 && code != 127 {
let mut next: Str = self.filter.clone();
next.push_str(&rt::text::from_scalar(code));
self.filter = next;
self.cursor = 0;
self.refresh(tree);
}
UiAction::None
}
}

impl BrowserState {
pub fn on_event(&mut self, tree: &Tree, ev: heme_terminal::Event) -> UiAction {
if let heme_terminal::Event::Mouse { kind, button, row, .. } = ev {
if !matches!(self.modal, Modal::None) {
return UiAction::None;
}
if kind == heme_terminal::MOUSE_SCROLL_UP {
self.move_by(-3);
return UiAction::None;
}
if kind == heme_terminal::MOUSE_SCROLL_DOWN {
self.move_by(3);
return UiAction::None;
}
if kind == heme_terminal::MOUSE_PRESS && button == 0 && row >= 2 {
let idx: u64 = self.scroll + (row - 2) as u64;
if idx < self.total_rows() {
if self.cursor == idx {
return self.open_selected(tree);
}
self.cursor = idx;
self.clamp_scroll();
}
}
return UiAction::None;
}
let (code, mods, kind) = match ev {
heme_terminal::Event::Key { code, mods, kind, .. } => (code, mods, kind),
_ => return UiAction::None,
};
if kind == heme_terminal::KEY_RELEASE {
return UiAction::None;
}
if (mods & heme_terminal::MOD_CTRL) != 0 && (code == 99 || code == 67 || code == 100 || code == 68 || code == 32) {
return UiAction::Quit;
}
let chord: u8 = mods & CHORD_MODS;
match self.modal {
Modal::Help => {
self.modal = Modal::None;
return UiAction::None;
},
Modal::ConfirmDelete(target) => {
self.modal = Modal::None;
if chord == 0 && (ev.types(b'y' as u32) || ev.types(b'Y' as u32)) {
// The modal is only painted when it fits; if a resize hid it between the key that
// opened it and this one, `y` must not delete something nobody was shown.
if !self.can_confirm_delete() {
self.status = Str::lit("delete refused: the terminal is too small to show the confirmation");
return UiAction::None;
}
return UiAction::Delete(target);
}
self.status = Str::lit("delete cancelled");
return UiAction::None;
},
Modal::Filter => return self.on_filter_key(tree, code, mods),
Modal::None => {},
}
let page: i64 = if self.viewport_rows > 1 {
(self.viewport_rows - 1) as i64
} else {
1
};
if chord == heme_terminal::MOD_CTRL && code == 117 {
self.status = Str::new();
self.move_by(-page);
return UiAction::None;
}
if chord != 0 {
return UiAction::None;
}
self.status = Str::new();
if ev.types(b'q' as u32) {
return UiAction::Quit;
}
if ev.types(b'j' as u32) || code == heme_terminal::KEY_DOWN {
self.move_by(1);
return UiAction::None;
}
if ev.types(b'k' as u32) || code == heme_terminal::KEY_UP {
self.move_by(-1);
return UiAction::None;
}
if code == heme_terminal::KEY_PAGE_DOWN {
self.move_by(page);
return UiAction::None;
}
if code == heme_terminal::KEY_PAGE_UP {
self.move_by(-page);
return UiAction::None;
}
if code == heme_terminal::KEY_HOME {
self.cursor = 0;
self.clamp_scroll();
return UiAction::None;
}
if code == heme_terminal::KEY_END || ev.types(b'G' as u32) {
let tot: u64 = self.total_rows();
if tot > 0 {
self.cursor = tot - 1;
self.clamp_scroll();
}
return UiAction::None;
}
if code == heme_terminal::KEY_ENTER || ev.types(b'l' as u32) || code == heme_terminal::KEY_RIGHT {
return self.open_selected(tree);
}
if code == heme_terminal::KEY_BACKSPACE || ev.types(b'h' as u32) || code == heme_terminal::KEY_LEFT {
return self.step_up_dir(tree);
}
if ev.types(b's' as u32) {
self.set_sort(tree, SortKey::Size, SortOrder::Desc);
} else if ev.types(b'A' as u32) {
self.set_sort(tree, SortKey::Apparent, SortOrder::Desc);
} else if ev.types(b'n' as u32) {
self.set_sort(tree, SortKey::Name, SortOrder::Asc);
} else if ev.types(b'C' as u32) {
self.set_sort(tree, SortKey::Count, SortOrder::Desc);
} else if ev.types(b'a' as u32) {
self.apparent = !self.apparent;
self.sort_key = if self.apparent {
SortKey::Apparent
} else {
SortKey::Size
};
self.refresh(tree);
} else if ev.types(b'g' as u32) {
self.bar_mode = cycle_bar_mode(self.bar_mode);
} else if ev.types(b't' as u32) {
self.dirs_first = !self.dirs_first;
self.refresh(tree);
} else if ev.types(b'/' as u32) {
self.modal = Modal::Filter;
} else if ev.types(b'?' as u32) {
self.modal = Modal::Help;
} else if ev.types(b'r' as u32) {
if self.imported {
self.status = Str::lit("imported snapshot: rescan disabled");
} else {
return UiAction::Rescan;
}
} else if ev.types(b'd' as u32) {
if self.read_only {
self.status = Str::lit("read-only mode: delete disabled");
} else if !self.can_confirm_delete() {
self.status = rt::text(&[&"delete refused: the terminal is too small to show the confirmation (need ", &CONFIRM_MIN_COLS, &"x", &CONFIRM_MIN_ROWS, &")"]);
} else if let Some(target) = self.selected_node() {
self.modal = Modal::ConfirmDelete(target);
}
} else if code == heme_terminal::KEY_ESCAPE {
if self.filter.is_empty() {
return UiAction::Quit;
}
self.filter = Str::new();
self.refresh(tree);
}
UiAction::None
}
}
