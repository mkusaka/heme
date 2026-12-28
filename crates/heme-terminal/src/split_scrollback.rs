//! `pkg/terminal/split_scrollback.blood`.
use crate::*;

/// Whether a published split-scrollback row terminates with a newline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEnd {
/// Leave the tail cursor on the current row without emitting a newline.
Continue,
/// Terminate the row with a newline and reset `tail_column` to `0`.
Newline,
}
rt::shown_piece!(RowEnd);
impl std::fmt::Display for RowEnd {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RowEnd::Continue => f.write_str("RowEnd.Continue"),
RowEnd::Newline => f.write_str("RowEnd.Newline"),
}
}
}

/// Scrollback state for a split footer: `published_rows` counts rows published above the footer,
/// seeded with the pinned surface rows, and `tail_column` is the occupied cell count on the last
/// published row (`0` at a line start). The last row wraps only on the next printed cell, not on
/// an explicit newline or viewport scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitScrollback {
/// Rows published into scrollback above the footer, including rows seeded by `reset`.
pub published_rows: u32,
/// Occupied cells on the last published row, `0` when the tail is at a line start.
pub tail_column: u32,
}
rt::shown_piece!(SplitScrollback);
impl std::fmt::Display for SplitScrollback {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "SplitScrollback {{ published_rows: {}, tail_column: {} }}", self.published_rows, self.tail_column)
}
}

impl SplitScrollback {
/// Returns empty split scrollback state with no published rows and no tail column.
pub fn new() -> SplitScrollback {
SplitScrollback { published_rows: 0, tail_column: 0 }
}
}

impl SplitScrollback {
/// Resets the state to `seed_rows` published rows and a clear tail column.
pub fn reset(&mut self, seed_rows: u32) {
self.published_rows = seed_rows;
self.tail_column = 0;
}
}

impl SplitScrollback {
/// Returns the split output offset for `surface_offset`: the lesser of `published_rows` and
/// `surface_offset` (`0` when `surface_offset` is `0`). A gap created by growth is preserved until
/// output fills it.
pub fn render_offset(self, surface_offset: u32) -> u32 {
self.published_rows.min(surface_offset)
}
}

impl SplitScrollback {
/// Returns the split output offset for a terminal of `viewport_height` rows with a footer of
/// `footer_height` rows. Subtracts `footer_height` from `viewport_height` (saturating at `0`)
/// before clamping `published_rows`.
pub fn render_offset_for_viewport(self, viewport_height: u32, footer_height: u32) -> u32 {
self.render_offset(viewport_height.saturating_sub(footer_height))
}
}

impl SplitScrollback {
/// Removes up to `lines` published rows after a viewport scroll and clears the tail column when
/// no published rows remain.
pub fn note_viewport_scroll(&mut self, lines: u32) {
self.published_rows = self.published_rows.saturating_sub(lines);
if self.published_rows == 0 {
self.tail_column = 0;
}
}
}

impl SplitScrollback {
/// Advances to a new line. Starting from empty first seeds one published row and then adds the new
/// row, yielding two published rows with a clear tail column. Saturates at `std.u32.MAX`.
pub fn note_newline(&mut self) {
self.published_rows = self.published_rows.max(1).saturating_add(1);
self.tail_column = 0;
}
}

impl SplitScrollback {
/// Publishes `row_count` snapshot rows of `columns` cells against `width`. Every row except the
/// last ends in a newline; the last row ends in a newline only when `ending` is `.Newline`. A zero
/// `row_count` does nothing. `published_rows` saturates at `std.u32.MAX`.
pub fn publish_snapshot_rows(&mut self, row_count: u32, columns: u32, width: u32, ending: RowEnd) {
if row_count == 0 {
return;
}
if row_count == 1 {
self.publish_row(columns, width, ending);
return;
}
// First row accounts for any existing tail_column, then ends in a newline (tail_column = 0).
self.publish_row(columns, width, RowEnd::Newline);
// Middle (row_count - 2) rows each start at tail_column == 0 with published_rows >= 1.
let middle = (row_count - 2) as u64;
if middle > 0 {
let safe_width: u64 = width.max(1) as u64;
let wraps_per_row: u64 = if columns == 0 {
0
} else {
(columns as u64 - 1) / safe_width
};
let inc_per_row = wraps_per_row + 1;
// Both `middle` (<= u32.MAX - 2) and `inc_per_row` (<= u32.MAX) keep the product plus
// `published_rows` below `u64.MAX`.
let next_rows = self.published_rows as u64 + middle * inc_per_row;
self.published_rows = next_rows.min(u32::MAX as u64) as u32;
}
self.publish_row(columns, width, ending);
}
}

impl SplitScrollback {
/// Publishes one row of `columns` cells against `width`, then emits a newline when `ending` is
/// `.Newline`. `published_rows` saturates at `std.u32.MAX`.
pub fn publish_row(&mut self, columns: u32, width: u32, ending: RowEnd) {
self.publish_columns(columns, width);
match ending {
RowEnd::Continue => {},
RowEnd::Newline => self.note_newline(),
}
}
}

impl SplitScrollback {
/// Publishes `columns` cells against `width`, wrapping to the next row only when another cell
/// still needs publishing. Starting from empty seeds `published_rows` from `0` to `1`; if a prior
/// width shrink left `tail_column >= max(width, 1)`, this performs one non-reflowing entry wrap
/// before placing the new cells. A zero `width` is treated as `1`, and zero `columns` does
/// nothing. `published_rows` saturates at `std.u32.MAX`.
pub fn publish_columns(&mut self, columns: u32, width: u32) {
if columns == 0 {
return;
}
let safe_width: u64 = width.max(1) as u64;
let mut rows: u64 = self.published_rows.max(1) as u64;
let mut tail = self.tail_column as u64;
if tail >= safe_width {
rows += 1;
tail = 0;
}
let rem = columns as u64;
let avail = safe_width - tail;
if rem <= avail {
tail += rem;
} else {
let after_first = rem - avail;
let extra_rows = (after_first - 1) / safe_width + 1;
rows += extra_rows;
tail = ((after_first - 1) % safe_width) + 1;
}
self.published_rows = rows.min(u32::MAX as u64) as u32;
self.tail_column = tail as u32;
}
}

/// 1-based `u16` bottom-row sentinel (`65535`, matching `GRID_MAX_DIM` and `std.u16.MAX`, distinct
/// from `MAX_TERM_ROWS = 512`). Moving here and emitting LF keeps scrolled rows in scrollback on
/// terminals such as xterm.js that delete them on `CSI S`; this constant also caps emitted CSI
/// row/line counts and LF repetitions.
pub const SPLIT_FOOTER_BOTTOM_ROW: u32 = GRID_MAX_DIM as u32;

/// Appends `CSI n T` (SD) to scroll `lines` rows down (clamped to `SPLIT_FOOTER_BOTTOM_ROW`). Does
/// nothing when `lines` is `0`. Assumes no active DECSTBM scroll region, DECOM off, and
/// caller-owned SGR/BCE and synchronized-output framing.
pub fn write_split_scroll_down(out: &mut Bytes, lines: u32) {
if lines == 0 {
return;
}
let clamped: u32 = lines.min(SPLIT_FOOTER_BOTTOM_ROW);
td_csi(out);
td_decimal(out, clamped as u64);
rt::push_byte(out, b'T');
}

/// Appends `CSI 65535 H` followed by `lines` line feeds (clamped to `SPLIT_FOOTER_BOTTOM_ROW`) to
/// scroll rows up into scrollback without `CSI S` (which xterm.js treats as deleting top rows).
/// Assumes no active DECSTBM scroll region, DECOM off, and caller-owned SGR/BCE and
/// synchronized-output framing; callers repaint the footer after scrolling. Does nothing when
/// `lines` is `0`.
pub fn write_split_linefeeds_at_bottom(out: &mut Bytes, lines: u32) {
if lines == 0 {
return;
}
let clamped: u32 = lines.min(SPLIT_FOOTER_BOTTOM_ROW);
td_csi(out);
td_decimal(out, SPLIT_FOOTER_BOTTOM_ROW as u64);
rt::push_byte(out, b'H');
out.resize((out.len() as u64 + clamped as u64) as usize, 10);
}

/// Appends `CSI 2K` to clear the whole current line.
pub fn write_split_clear_line(out: &mut Bytes) {
td_csi(out);
rt::push_bytes(out, "2K".as_bytes());
}

/// Moves to column 1 of 1-based `row` (`CSI row ; 1 H`, clamped into `1..=SPLIT_FOOTER_BOTTOM_ROW`)
/// and appends `CSI 2K` to clear it. `row` is 1-based (matching OpenTUI parity, unlike
/// `pkg/terminal`'s 0-based grid and `td_cup` helpers).
pub fn write_split_clear_row(out: &mut Bytes, row: u32) {
let clamped_row: u32 = row.max(1).min(SPLIT_FOOTER_BOTTOM_ROW);
td_csi(out);
td_decimal(out, clamped_row as u64);
rt::push_bytes(out, ";1H".as_bytes());
write_split_clear_line(out);
}

/// Appends the escape sequence for a split footer viewport-scroll transition. `source_top_line`
/// and `target_top_line` are the footer's top screen row: moving the footer top row down
/// (`source_top_line < target_top_line`) emits `CSI n T`, while moving it up emits line feeds at
/// row `65535`. `scroll_lines` is emitted verbatim (clamped to `SPLIT_FOOTER_BOTTOM_ROW`) rather
/// than bounded by `|target_top_line - source_top_line|`. Nothing is appended when `scroll_lines`
/// is `0` or the top lines match. Assumes no active DECSTBM scroll region, DECOM off, and
/// caller-owned SGR/BCE and synchronized-output framing. The line-feed path leaves the cursor on
/// the bottom row, so callers must reposition it afterwards.
pub fn write_split_viewport_scroll(out: &mut Bytes, source_top_line: u32, target_top_line: u32, scroll_lines: u32) {
if scroll_lines == 0 || source_top_line == target_top_line {
return;
}
if source_top_line < target_top_line {
write_split_scroll_down(out, scroll_lines);
} else {
write_split_linefeeds_at_bottom(out, scroll_lines);
}
}
