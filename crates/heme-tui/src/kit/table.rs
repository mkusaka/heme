//! `pkg/tui/kit/table.blood`.
use crate::*;

/// One table column: header title, width spec, text alignment, and sortability.
/// Note: `table_header` and `table_cell` emit independent rows, so `Sizing.Hug` resolves per row
/// unless shared widths are first resolved with `table_resolve_widths` (or
/// `table_resolve_widths_with` using `v.width_method`).
#[derive(Clone, Debug)]
pub struct TableCol {
pub title: Str,
pub width: Sizing,
pub align: heme_ui_tokens::TextAlign,
pub sortable: bool,
}

/// Active sort column and direction for `TableState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSort {
pub col: u64,
pub desc: bool,
}
rt::shown_piece!(TableSort);
impl std::fmt::Display for TableSort {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TableSort {{ col: {}, desc: {} }}", self.col, self.desc)
}
}

/// Retained table selection, viewport offset, and sort state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableState {
pub selected: u64,
pub offset: u64,
pub sort: Option<TableSort>,
}
rt::shown_piece!(TableState);
impl std::fmt::Display for TableState {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TableState {{ selected: {}, offset: {}, sort: {} }}", self.selected, self.offset, rt::Shown(&self.sort))
}
}

impl TableState {
/// Creates an empty table state with no active sort column.
pub fn new() -> TableState {
TableState { selected: 0, offset: 0, sort: None }
}
}

impl TableState {
/// Clamps selection and scroll offset to `row_count` rows and `view_rows` visible rows.
pub fn clamp(&mut self, row_count: u64, view_rows: u64) {
if row_count == 0 {
self.selected = 0;
self.offset = 0;
return;
}
let max_row = row_count - 1;
if self.selected > max_row {
self.selected = max_row;
}
let vr = if view_rows == 0 {
1
} else {
view_rows
};
if self.selected < self.offset {
self.offset = self.selected;
} else {
let span = if vr > row_count {
row_count
} else {
vr
};
if self.selected - self.offset >= span {
self.offset = self.selected - span + 1;
}
}
let max_off = if row_count > vr {
row_count - vr
} else {
0
};
if self.offset > max_off {
self.offset = max_off;
}
}
}

impl TableState {
/// Selects `idx` (clamped) and scrolls the viewport so the selected row stays visible.
pub fn select(&mut self, idx: u64, row_count: u64, view_rows: u64) {
self.selected = idx;
self.clamp(row_count, view_rows);
}
}

impl TableState {
/// Moves the selection by `delta` rows (clamped to `0..row_count-1`), keeps it visible, and
/// returns whether selection or offset changed.
pub fn move_by(&mut self, delta: i64, row_count: u64, view_rows: u64) -> bool {
let (old_sel, old_off) = (self.selected, self.offset);
if row_count > 0 {
let cur = self.selected.min(row_count - 1);
self.selected = if delta >= 0 {
cur.saturating_add(delta as u64)
} else {
cur.saturating_sub(rt::i64_::unsigned_abs(delta))
};
}
self.clamp(row_count, view_rows);
self.selected != old_sel || self.offset != old_off
}
}

impl TableState {
/// Toggles sorting on `col` when in bounds and `cols[col].sortable` is true: first press selects
/// descending, pressing the same column flips direction. Returns whether sort state changed.
pub fn toggle_sort(&mut self, cols: &Vec<TableCol>, col: u64) -> bool {
if col >= cols.len() as u64 || !cols[col as usize].sortable {
return false;
}
let desc = match self.sort {
Some(cur) => if cur.col == col {
!cur.desc
} else {
true
},
None => true,
};
self.sort = Some(TableSort { col, desc });
true
}
}

impl TableState {
/// Returns the clamped `(first, end)` slice of row indices to emit for the current viewport.
pub fn visible_bounds(self, row_count: u64, view_rows: u64) -> (u64, u64) {
let first = if self.offset > row_count {
row_count
} else {
self.offset
};
if row_count == 0 || view_rows == 0 {
return (first, first);
}
let avail = row_count - first;
let end = if view_rows >= avail {
row_count
} else {
first + view_rows
};
(first, end)
}
}

impl TableState {
/// Handles navigation keys (Up/`k`, Down/`j`, PageUp/Ctrl+U, PageDown/Ctrl+D, Home/`g`,
/// End/`G`) via `tui.matches_chord`, ignoring key releases. Returns whether selection or offset
/// changed.
pub fn handle_key(&mut self, ev: heme_terminal::Event, row_count: u64, view_rows: u64) -> bool {
let page_raw = if view_rows == 0 {
1
} else {
view_rows
};
let page = if page_raw > i64::MAX as u64 {
i64::MAX
} else {
page_raw as i64
};
if matches_chord(chord(heme_terminal::KEY_UP, 0), ev) || matches_chord(chord(b'k' as u32, 0), ev) {
return self.move_by(-1, row_count, view_rows);
}
if matches_chord(chord(heme_terminal::KEY_DOWN, 0), ev) || matches_chord(chord(b'j' as u32, 0), ev) {
return self.move_by(1, row_count, view_rows);
}
if matches_chord(chord(heme_terminal::KEY_PAGE_UP, 0), ev) || matches_chord(chord(b'u' as u32, heme_terminal::MOD_CTRL), ev) {
return self.move_by(-page, row_count, view_rows);
}
if matches_chord(chord(heme_terminal::KEY_PAGE_DOWN, 0), ev) || matches_chord(chord(b'd' as u32, heme_terminal::MOD_CTRL), ev) {
return self.move_by(page, row_count, view_rows);
}
let old_sel = self.selected;
let old_off = self.offset;
if matches_chord(chord(heme_terminal::KEY_HOME, 0), ev) || matches_chord(chord(b'g' as u32, 0), ev) {
self.select(0, row_count, view_rows);
} else if matches_chord(chord(heme_terminal::KEY_END, 0), ev) || matches_chord(chord(b'G' as u32, 0), ev) {
let last = if row_count == 0 {
0
} else {
row_count - 1
};
self.select(last, row_count, view_rows);
} else {
return false;
}
self.selected != old_sel || self.offset != old_off
}
}

pub(crate) fn active_sort(col: &TableCol, st: TableState, i: u64) -> Option<bool> {
if !col.sortable {
return None;
}
match st.sort {
Some(s) => if s.col == i {
Some(s.desc)
} else {
None
},
None => None,
}
}

pub(crate) fn header_justify(align: heme_ui_tokens::TextAlign) -> Justify {
match align {
heme_ui_tokens::TextAlign::Start => Justify::Start,
heme_ui_tokens::TextAlign::Center => Justify::Center,
heme_ui_tokens::TextAlign::End => Justify::End,
}
}

pub(crate) fn cell_width(s: &str, method: heme_ui_tokens::WidthMethod) -> u64 {
let (le, _nl) = line_bounds(s, 0, s.len() as u64);
heme_ui_tokens::str_width_range_with(s, 0, le, method, 0)
}

/// Resolves every `Sizing.Hug` column in `cols` into `Sizing.fixed` covering the widest
/// single-line header (including the active sort arrow for `st`) and body cell in `rows`, measured
/// with `method` (pass `v.width_method` to match a `View`). Explicit `Fixed`, `Fill`, and `Percent`
/// column widths are returned unchanged.
pub fn table_resolve_widths_with(cols: &Vec<TableCol>, rows: &Vec<Vec<Str>>, st: TableState, method: heme_ui_tokens::WidthMethod) -> Vec<TableCol> {
let n = cols.len() as u64;
let row_n = rows.len() as u64;
let mut out = Vec::with_capacity(n as usize);
for i in 0..n {
let col = &cols[i as usize];
let width = if matches!(col.width, Sizing::Hug) {
let hw = cell_width(&col.title, method);
let arrow_w = if matches!(active_sort(col, st, i), None) {
0
} else if !col.title.is_empty() {
2
} else {
1
};
let mut best = hw.saturating_add(arrow_w);
for r in 0..row_n {
let row = &rows[r as usize];
if i < row.len() as u64 {
let cw = cell_width(&row[i as usize], method);
if cw > best {
best = cw;
}
}
}
let clamped = if best > u16::MAX as u64 {
u16::MAX
} else {
best as u16
};
Sizing::fixed(clamped)
} else {
col.width
};
out.push(TableCol { title: col.title.clone(), width, align: col.align, sortable: col.sortable });
}
out
}

/// Resolves every `Sizing.Hug` column in `cols` into `Sizing.fixed` under
/// `ui.tokens.WidthMethod.Unicode`; see `table_resolve_widths_with` to pass a view's width method.
pub fn table_resolve_widths(cols: &Vec<TableCol>, rows: &Vec<Vec<Str>>, st: TableState) -> Vec<TableCol> {
table_resolve_widths_with(cols, rows, st, heme_ui_tokens::WidthMethod::Unicode)
}

/// Emits the header `Row` (raised background, bold labels, non-shrinking arrow on the active sort
/// column so narrow columns stay distinct). `Sizing.Hug` is sized per row; call
/// `table_resolve_widths` (or `table_resolve_widths_with`) first to align `Hug` headers with body
/// cells.
pub fn table_header<Msg>(v: &mut View<Msg>, key: &str, cols: &Vec<TableCol>, st: TableState, gap: u8) {
let th = v.theme();
v.row_keyed(key, Box { width: Sizing::Fill, height: Sizing::fixed(1), gap, background: th.raised, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let n = cols.len() as u64;
for i in 0..n {
let col = &cols[i as usize];
match active_sort(col, st, i) {
Some(desc) => {
let arrow: &str = if desc {
"↓"
} else {
"↑"
};
v.indexed(i, |v| v.row_keyed("th", Box { width: col.width, height: Sizing::fixed(1), justify: header_justify(col.align), clip: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, focusable: false, selected: false }, |v| {
if !col.title.is_empty() {
v.text(&col.title, TextOptions { height: Sizing::fixed(1), foreground: th.accent.foreground, bold: true, align: col.align, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text(" ", TextOptions { height: Sizing::fixed(1), foreground: th.accent.foreground, bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}
v.box_keyed("arrow", Box { width: Sizing::fixed(1), height: Sizing::fixed(1), min_width: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text(arrow, TextOptions { width: Sizing::fixed(1), height: Sizing::fixed(1), foreground: th.accent.foreground, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}));
},
None => {
v.text(&col.title, TextOptions { width: col.width, height: Sizing::fixed(1), foreground: th.quiet.foreground, bold: true, align: col.align, background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
},
}
}
});
}

/// Declares a selectable table row with index scope and trailing-brace body.
#[inline]
pub fn table_row<E9, Msg>(v: &mut View<Msg>, row_idx: u64, selected: bool, gap: u8, body: impl FnOnce(&mut View<Msg>) -> Result<(), E9>) -> Result<(), E9> {
let sc = v.push_index(row_idx);
let end_4__ = {
let g = v.open_row_keyed("tr", Box { width: Sizing::Fill, height: Sizing::fixed(1), gap, selected, focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false });
let end_5__ = {
body(v)
};
v.end(g);
end_5__
};
v.pop_scope(sc);
end_4__
}

/// Emits one aligned table cell sized to `col.width`. `Sizing.Hug` is sized per row; call
/// `table_resolve_widths` (or `table_resolve_widths_with`) first to align `Hug` body cells with
/// the header and sibling rows.
pub fn table_cell<Msg>(v: &mut View<Msg>, text: &str, col: &TableCol, foreground: heme_ui_tokens::PackedColor, attributes: u16) {
v.text(text, TextOptions { width: col.width, height: Sizing::fixed(1), foreground, attributes, align: col.align, background: heme_ui_tokens::PackedColor::default(), cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}
