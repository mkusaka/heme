//! `pkg/terminal/diff_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_color_caps_parity::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_ir_audit::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_scroll::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

/// A tiny terminal model that replays what `diff` wrote: CUP, the relative moves (CUF, CUB, CUU,
/// CUD, CR, LF, BS), the absolute moves (CHA, VPA), SGR, EL, ECH, REP, scrolls, `?25`/`?2026`
/// modes and printed grapheme clusters, so a test can compare the screen it ends up with against
/// `next`. A relative move
/// while a wrap is pending is refused: terminals disagree on where it lands.
#[derive(Clone, Debug)]
pub struct TdtVt {
pub cols: u64,
pub rows: u64,
pub a: Vec<u64>,
pub b: Vec<u64>,
pub col: u64,
pub row: u64,
pub wrap: bool,
pub attr: u64,
pub pen_b: u64,
pub shown: bool,
pub pool: GraphemePool,
pub top: u64,
pub bot: u64,
pub last: u32,
pub last_w: u64,
}

pub fn tdt_vt(cols: u64, rows: u64) -> TdtVt {
let mut a: Vec<u64> = Vec::new();
let mut b: Vec<u64> = Vec::new();
for _i in 0..(cols * rows) {
a.push(BLANK_A);
b.push(BLANK_B);
}
TdtVt { cols, rows, a, b, col: 0, row: 0, wrap: false, attr: 0, pen_b: 0, shown: true, pool: new_pool(), top: 0, bot: rows - 1, last: 32, last_w: 1 }
}

/// `out[from..]` equals `want`, byte for byte.
pub(crate) fn tdt_is(out: &Bytes, from: u64, want: &str) -> bool {
if out.len() as u64 - from != want.len() as u64 {
false
} else {
{
let mut i: u64 = 0;
loop {
if i >= want.len() as u64 {
break true;
} else if out[(from + i) as usize] == want.as_bytes()[i as usize] {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
}
}
}

pub(crate) fn tdt_print(m: &mut TdtVt, cluster: &str, w: u64) {
let gl: u32 = if cluster.len() as u64 == rt::text::scalar_len(cluster.as_bytes()[0]) {
rt::text::scalar_at(cluster, 0)
} else {
pool_intern(&mut m.pool, cluster)
};
tdt_glyph(m, gl, w);
}

/// Prints glyph `gl` of width `w` at the cursor in the pen, and remembers it for REP.
pub(crate) fn tdt_glyph(m: &mut TdtVt, gl: u32, w: u64) {
if m.wrap {
m.col = 0;
m.row = m.row + 1;
m.wrap = false;
}
if m.row < m.rows && m.col < m.cols && w > 0 {
let idx: u64 = m.row * m.cols + m.col;
let attr_bits: u64 = m.attr << ATTR_SHIFT;
let pb: u64 = m.pen_b;
let second: bool = w == 2 && m.col + 1 < m.cols;
m.a[idx as usize] = gl as u64 | attr_bits | (w << WIDTH_SHIFT);
m.b[idx as usize] = pb;
if second {
m.a[(idx + 1) as usize] = attr_bits;
m.b[(idx + 1) as usize] = pb;
}
let end: u64 = m.col + w;
if end >= m.cols {
m.col = m.cols - 1;
m.wrap = true;
} else {
m.col = end;
}
m.last = gl;
m.last_w = w;
}
}

pub(crate) fn tdt_attr_bit(p: u64) -> u64 {
if p >= 1 && p <= 5 {
1u64 << (p - 1)
} else if p >= 7 && p <= 9 {
1u64 << (p - 2)
} else {
0
}
}

pub(crate) fn tdt_set_color(m: &mut TdtVt, bg: bool, c: Color) {
let raw: u64 = pack_color(c) as u64;
m.pen_b = if bg {
(m.pen_b & 0xffff_ffff) | (raw << 32)
} else {
(m.pen_b & BACKGROUND_MASK) | raw
};
}

/// Applies one SGR parameter list `ps[0..n]` to the model's pen.
pub(crate) fn tdt_sgr(m: &mut TdtVt, ps: &[u64], n: u64) {
{
let mut k: u64 = 0;
loop {
if k >= n || k >= ps.len() as u64 {
break;
} else {
let p: u64 = ps[k as usize];
if p == 0 {
m.attr = 0;
m.pen_b = 0;
{
k = k + 1;
continue;
};
} else if p < 10 {
m.attr = m.attr | tdt_attr_bit(p);
{
k = k + 1;
continue;
};
} else if p == 22 {
m.attr = m.attr & !3;
{
k = k + 1;
continue;
};
} else if p >= 23 && p <= 29 {
m.attr = m.attr & !tdt_attr_bit(p - 20);
{
k = k + 1;
continue;
};
} else if (p >= 30 && p <= 37) || (p >= 40 && p <= 47) {
tdt_set_color(m, p >= 40, ansi((p % 10) as u8));
{
k = k + 1;
continue;
};
} else if (p >= 90 && p <= 97) || (p >= 100 && p <= 107) {
tdt_set_color(m, p >= 100, ansi((p % 10 + 8) as u8));
{
k = k + 1;
continue;
};
} else if p == 39 || p == 49 {
tdt_set_color(m, p == 49, Color::Default);
{
k = k + 1;
continue;
};
} else if (p == 38 || p == 48) && k + 2 < n && ps[(k + 1) as usize] == 5 {
tdt_set_color(m, p == 48, palette(ps[(k + 2) as usize] as u8));
{
k = k + 3;
continue;
};
} else if (p == 38 || p == 48) && k + 4 < n && ps[(k + 1) as usize] == 2 {
tdt_set_color(m, p == 48, rgb(ps[(k + 2) as usize] as u8, ps[(k + 3) as usize] as u8, ps[(k + 4) as usize] as u8));
{
k = k + 5;
continue;
};
} else {
m.attr = 0xffff;
break;
}
}
}
}
}

/// Blanks row `row` from column `from` to the end in the pen's background, as EL and a scroll do.
pub(crate) fn tdt_blank(m: &mut TdtVt, row: u64, from: u64) {
let cols: u64 = m.cols;
tdt_blank_to(m, row, from, cols);
}

/// Blanks columns `from..to` of row `row` in the pen's background, as ECH does.
pub(crate) fn tdt_blank_to(m: &mut TdtVt, row: u64, from: u64, to: u64) {
let at: u64 = row * m.cols;
let bg: u64 = m.pen_b & BACKGROUND_MASK;
for k in from..to.min(m.cols) {
m.a[(at + k) as usize] = BLANK_A;
m.b[(at + k) as usize] = bg;
}
}

/// Scrolls the rows between the margins one line up (SU) or down (SD).
pub(crate) fn tdt_scroll(m: &mut TdtVt, up: bool) {
let cols: u64 = m.cols;
let top: u64 = m.top;
let bot: u64 = m.bot;
for k in 0..(bot - top) {
let to: u64 = if up {
top + k
} else {
bot - k
};
let from: u64 = if up {
to + 1
} else {
to - 1
};
for i in 0..cols {
let a: u64 = m.a[(from * cols + i) as usize];
let b: u64 = m.b[(from * cols + i) as usize];
m.a[(to * cols + i) as usize] = a;
m.b[(to * cols + i) as usize] = b;
}
}
tdt_blank(m, if up {
bot
} else {
top
}, 0);
}

/// EL `K` (to the end of the row), DECSTBM `r` (margins; homes the cursor) and SU/SD `S`/`T`.
pub(crate) fn tdt_edit(m: &mut TdtVt, c: u8, ps: &[u64], count: u64) {
let n: u64 = if count > 0 {
ps[0]
} else {
0
};
if c == b'K' {
let row: u64 = m.row;
let col: u64 = m.col;
if n == 0 {
tdt_blank(m, row, col);
} else {
m.attr = 0xffff;
}
} else if c == b'r' {
m.top = if n > 0 {
n - 1
} else {
0
};
m.bot = if count > 1 && ps[1] > 0 {
ps[1] - 1
} else {
m.rows - 1
};
m.row = 0;
m.col = 0;
m.wrap = false;
} else {
for _k in 0..(if n == 0 {
1
} else {
n
}) {
tdt_scroll(m, c == b'S');
}
}
}

/// Replays one escape sequence starting at `s[i]`; returns the index after it, or 0 when the
/// model does not know it. RI (`ESC M`) moves up a row, or scrolls the whole screen down on the
/// first row when no margins are set.
pub(crate) fn tdt_escape(m: &mut TdtVt, s: &str, i: u64) -> u64 {
if i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] == 77 {
if m.wrap || (m.row == 0 && (m.top != 0 || m.bot + 1 != m.rows)) {
0
} else {
if m.row == 0 {
tdt_scroll(m, false);
} else {
m.row -= 1;
}
i + 2
}
} else if i + 2 >= s.len() as u64 || s.as_bytes()[(i + 1) as usize] != 91 {
0
} else {
{
let ps = &mut rt::filled::<u64>(0, 32)[..];
let private: bool = s.as_bytes()[(i + 2) as usize] == 63;
let start: u64 = if private {
i + 3
} else {
i + 2
};
let fin: u64 = {
let (mut j, mut n, mut cur, mut has): (u64, u64, u64, bool) = (start, 0, 0, false);
loop {
if j >= s.len() as u64 || n >= 31 {
break 0;
} else {
let c: u8 = s.as_bytes()[j as usize];
if c >= b'0' && c <= b'9' {
{
(j, cur, has) = (j + 1, cur * 10 + c as u64 - 48, true);
continue;
};
} else if c == b';' {
ps[n as usize] = cur;
{
(j, n, cur, has) = (j + 1, n + 1, 0, false);
continue;
};
} else {
let count: u64 = if has || n > 0 {
ps[n as usize] = cur;
n + 1
} else {
0
};
if private && (c == b'h' || c == b'l') {
if count == 1 && ps[0] == 25 {
m.shown = c == b'h';
}
break j + 1;
} else if !private && c == b'H' {
m.row = if count > 0 && ps[0] > 0 {
ps[0] - 1
} else {
0
};
m.col = if count > 1 && ps[1] > 0 {
ps[1] - 1
} else {
0
};
m.wrap = false;
break j + 1;
} else if !private && c == b'G' {
m.col = if count > 0 && ps[0] > 0 {
ps[0] - 1
} else {
0
};
m.wrap = false;
break j + 1;
} else if !private && c == b'd' {
m.row = if count > 0 && ps[0] > 0 {
ps[0] - 1
} else {
0
};
m.wrap = false;
break j + 1;
} else if !private && c == b'C' {
let step: u64 = if count > 0 && ps[0] > 0 {
ps[0]
} else {
1
};
m.col = if m.col + step >= m.cols {
m.cols - 1
} else {
m.col + step
};
m.wrap = false;
break j + 1;
} else if !private && (c == b'A' || c == b'B' || c == b'D') {
let step: u64 = if count > 0 && ps[0] > 0 {
ps[0]
} else {
1
};
if c == b'A' {
m.row = if step > m.row {
0
} else {
m.row - step
};
}
if c == b'B' {
m.row = if m.row + step >= m.rows {
m.rows - 1
} else {
m.row + step
};
}
if c == b'D' {
m.col = if step > m.col {
0
} else {
m.col - step
};
}
break if m.wrap {
0
} else {
j + 1
};
} else if !private && c == b'X' {
let n: u64 = if count > 0 && ps[0] > 0 {
ps[0]
} else {
1
};
let row: u64 = m.row;
let col: u64 = m.col;
tdt_blank_to(m, row, col, col + n);
break j + 1;
} else if !private && c == b'b' {
let n: u64 = if count > 0 && ps[0] > 0 {
ps[0]
} else {
1
};
let gl: u32 = m.last;
let w: u64 = m.last_w;
for _k in 0..n {
tdt_glyph(m, gl, w);
}
break j + 1;
} else if !private && (c == b'K' || c == b'r' || c == b'S' || c == b'T') {
tdt_edit(m, c, ps, count);
break j + 1;
} else if !private && c == b'm' {
if count == 0 {
m.attr = 0;
m.pen_b = 0;
} else {
tdt_sgr(m, ps, count);
}
break j + 1;
} else {
break 0;
}
}
}
}
};
fin
}
}
}

/// Replays `out[from..]` into `m` with `g`'s grapheme pool, so pooled ids agree.
pub fn tdt_apply(m: &mut TdtVt, g: &Grid, out: &Bytes, from: u64) -> bool {
m.pool = g.pool.clone();
{
let s: Str = bytes_to_str(out).unwrap_or_default();
if s.len() != out.len() {
false
} else {
{
let mut i: u64 = from;
loop {
if i >= s.len() as u64 {
break true;
} else if s.as_bytes()[i as usize] == 27 {
let next: u64 = tdt_escape(m, &s, i);
if next == 0 {
break false;
} else {
{
i = next;
continue;
};
}
} else if s.as_bytes()[i as usize] == 13 {
m.col = 0;
m.wrap = false;
{
i = i + 1;
continue;
};
} else if s.as_bytes()[i as usize] == 10 {
if m.wrap || (m.row + 1 >= m.rows && (m.top != 0 || m.bot + 1 != m.rows)) {
break false;
}
if m.row + 1 >= m.rows {
tdt_scroll(m, true);
} else {
m.row += 1;
}
{
i = i + 1;
continue;
};
} else if s.as_bytes()[i as usize] == 8 {
if m.wrap || m.col == 0 {
break false;
}
m.col = m.col - 1;
{
i = i + 1;
continue;
};
} else {
let cl: Cluster = rt::text::cluster_at(&s, i);
tdt_print(m, &s[i as usize..cl.end as usize], cl.width);
{
i = cl.end;
continue;
};
}
}
}
}
}
}

/// Cell `i` looks the same on the model's screen as in `g.front`: the same glyph, width, attributes
/// and colors, or both plain blanks on one background.
pub(crate) fn tdt_cell_matches(m: &TdtVt, g: &Grid, i: u64) -> bool {
let ga: u64 = g.front_a[i as usize];
let gb: u64 = g.front_b[i as usize];
let ma: u64 = m.a[i as usize];
let mb: u64 = m.b[i as usize];
if plain_blank(ga) {
plain_blank(ma) && unpack_bg_raw(gb) == unpack_bg_raw(mb)
} else {
((ga ^ ma) & 0x0003_ffff_ffff_ffff) == 0 && gb == mb
}
}

/// The model's screen looks like `g.front` (just committed from `next`), and its cursor matches.
pub fn tdt_matches(m: &TdtVt, g: &Grid) -> bool {
let total: u64 = g.cols * g.rows;
let cells: bool = {
let mut i: u64 = 0;
loop {
if i >= total {
break true;
} else if tdt_cell_matches(m, g, i) {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
};
let cursor: bool = if g.cursor_visible {
m.shown && m.col == g.cursor_col && m.row == g.cursor_row && !m.wrap
} else {
!m.shown
};
cells && cursor
}

/// Diffs `g` into `out` and replays the bytes into `m`; true when the screens agree, every byte
/// written is counted under one mechanism, and every row's recorded hash is its hash (whether
/// the scroll search or the commit computed it), or 0, unknown, for an encoder that never
/// scrolls.
pub(crate) fn tdt_frame(g: &mut Grid, e: &mut Encoder, m: &mut TdtVt, out: &mut Bytes) -> bool {
let from: u64 = out.len() as u64;
let counted: u64 = e.stats.bytes;
tdt_budget_diff(g, e, out);
let ok: bool = tdt_apply(m, g, out, from);
let stats: bool = e.stats.bytes - counted == out.len() as u64 - from && stats_accounted(e.stats) == e.stats.bytes;
let hashes: bool = {
let mut r: u64 = 0;
loop {
if r >= g.rows {
break true;
}
let h: u64 = g.front_hashes[r as usize];
if h != row_hash(g, r) && !(h == 0 && !e.hard_scroll) {
break false;
}
{
r = r + 1;
continue;
};
}
};
ok && stats && hashes && tdt_matches(m, g) && !has_damage(g)
}

pub(crate) fn tdt_budget_diff(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
diff(g, e, out)
}

pub(crate) fn tdt_budget_redraw(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
redraw(g, e);
diff(g, e, out)
}

/// At `let first: std.bytes.Bytes = std.bytes.Bytes.with_capacity(32768);`: One styled Unicode run,
/// then every blank row is an LF and an EL (after the first, which needs a CR too).
#[test]
fn full_redraw_and_last_cell_at_300x80_allocate_nothing() {
rt::testing::check(|| {
let mut g: Grid = new_grid(300, 80);
let st: Style = style_full(rgb(200, 80, 40), palette(17), ATTR_BOLD);
put_str(&mut g, 0, 0, "ASCII é東京 👨‍👩‍👧", st);
let mut e: Encoder = new_encoder(true);
let mut first: Bytes = Bytes::with_capacity(32768);
let mut again: Bytes = Bytes::with_capacity(32768);
let n: u64 = tdt_budget_redraw(&mut g, &mut e, &mut first);
let m: u64 = tdt_budget_redraw(&mut g, &mut e, &mut again);
let same: bool = n == m && n > 300 && n < 500 && {
let mut i: u64 = 0;
loop {
if i >= n {
break true;
} else if first[i as usize] != again[i as usize] {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
};
again.clear();
put_char(&mut g, 299, 79, rt::text::Char(88), st);
let edit: u64 = tdt_budget_diff(&mut g, &mut e, &mut again);
let committed: bool = !has_damage(&g) && front_cell(&g, 299, 79) == cell(&g, 299, 79);
again.clear();
let idle: u64 = tdt_budget_diff(&mut g, &mut e, &mut again);
assert!(same);
assert!(edit > 0);
assert!(edit <= 64);
assert!(committed);
assert_eq!(idle, 0);
Ok(())
});
}

pub(crate) fn tdt_sample_num(k: u64) -> u64 {
if k == 0 {
7
} else if k == 1 {
10
} else if k == 2 {
99
} else if k == 3 {
100
} else if k == 4 {
255
} else if k == 5 {
1000
} else if k == 6 {
65535
} else {
123456789
}
}

#[test]
fn write_num_uses_the_digit_pair_table() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(64);
rt::bytes::bytes_::push_u64(&mut out, 0);
for n in 0u64..8 {
rt::push_byte(&mut out, 44);
rt::bytes::bytes_::push_u64(&mut out, tdt_sample_num(n));
}
let ok: bool = tdt_is(&out, 0, "0,7,10,99,100,255,1000,65535,123456789") && rt::text::decimal_len(0) == 1 && rt::text::decimal_len(99) == 2 && rt::text::decimal_len(100) == 3 && rt::text::decimal_len(65535) == 5 && csi_n_cost(1) == 3 && csi_n_cost(12) == 5 && cup_cost(0, 0) == 3 && cup_cost(0, 9) == 5 && cup_cost(4, 1) == 6 && cup_cost(119, 39) == 9;
assert!(ok);
Ok(())
});
}

/// Diffs one frame and checks the bytes it appended.
pub(crate) fn tdt_diff_is(g: &mut Grid, e: &mut Encoder, out: &mut Bytes, want: &str) -> bool {
let from: u64 = out.len() as u64;
diff(g, e, out);
tdt_is(out, from, want)
}

pub(crate) fn tdt_put(g: &mut Grid, col: u64, row: u64, ch: u32, st: Style) {
put_char(g, col, row, rt::text::Char(ch), st);

}

/// Brings the pen to `(a, b)` and checks the bytes it appended.
pub(crate) fn tdt_sgr_is(e: &mut Encoder, out: &mut Bytes, a: u64, b: u64, want: &str) -> bool {
let from: u64 = out.len() as u64;
write_sgr(e, a, b, out);
tdt_is(out, from, want)
}

/// At `tdt_put(mut g, 4, 1, 121, default_style());`: A frame with damage but no changed cell
/// writes nothing, not even the 2026 bracket.
#[test]
fn first_frame_unchanged_frame_and_a_one_cell_edit() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 2);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(256);
put_str(&mut g, 0, 0, "hi", default_style());
let first_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[H\u{1b}[0mhi\u{1b}[?25l") && !has_damage(&g);
let still_ok: bool = first_ok && tdt_diff_is(&mut g, &mut e, &mut out, "");
encoder_on_mode(&mut e, 2025, 1);
let no_sync_yet: bool = !e.sync;
encoder_on_mode(&mut e, MODE_SYNC, 2);
tdt_put(&mut g, 4, 1, 120, default_style());
let edit_ok: bool = e.sync && tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[?2026h\u{a}  x\u{1b}[?2026l");
tdt_put(&mut g, 4, 1, 121, default_style());
tdt_put(&mut g, 4, 1, 120, default_style());
let empty_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "") && !has_damage(&g);
assert!(still_ok);
assert!(no_sync_yet);
assert!(edit_ok);
assert!(empty_ok);
Ok(())
});
}

#[test]
fn sync_bracket_follows_the_decrqm_reply() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(true);
encoder_on_mode(&mut e, MODE_SYNC, 0);
let off0: bool = !e.sync;
encoder_on_mode(&mut e, MODE_SYNC, 3);
let on3: bool = e.sync;
encoder_on_mode(&mut e, MODE_SYNC, 4);
let off4: bool = !e.sync;
assert!(off0);
assert!(on3);
assert!(off4);
assert!(!sync_supported(0));
assert!(sync_supported(1));
assert!(sync_supported(2));
assert!(sync_supported(3));
assert!(!sync_supported(4));
Ok(())
});
}

/// At `tdt_put(mut g, 0, 0, 65, st);`: CR (1 B) beats CUP `CSI H` (3 B) back to column 0. A gap
/// of 3 same-pen cells (3 B) beats CUF (4 B) and CUP (6 B): print "bcd".
///
/// At `tdt_put(mut g, 0, 0, 97, st);`: Gap of 8: CUF `CSI 8 C` (4 B) beats printing it (8 B) and
/// CUP `CSI 1;10 H` (7 B).
///
/// At `tdt_put(mut g, 0, 0, 122, st);`: The gap is printed in the current pen, then one SGR
/// turns bold on.
///
/// At `tdt_put(mut g, 4, 0, 101, st);`: The gap cell "d" is not in the bold pen, so CUF 1 (3 B);
/// `0` (reset) is shorter than `22`.
///
/// At `tdt_put(mut g, 3, 1, 33, st);`: Another row, two columns back: LF and two BS (3 B) beat
/// CUP `CSI 2;4 H` (6 B).
#[test]
fn cursor_moves_pick_the_cheapest_of_printing_through_relative_and_absolute() {
rt::testing::check(|| {
let mut g: Grid = new_grid(20, 2);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(512);
let st: Style = default_style();
put_str(&mut g, 0, 0, "abcdefghij", st);
diff(&mut g, &mut e, &mut out);
tdt_put(&mut g, 0, 0, 65, st);
tdt_put(&mut g, 4, 0, 69, st);
let rewrite_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{d}AbcdE");
tdt_put(&mut g, 0, 0, 97, st);
tdt_put(&mut g, 9, 0, 74, st);
let cuf_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{d}a\u{1b}[8CJ");
tdt_put(&mut g, 0, 0, 122, st);
tdt_put(&mut g, 2, 0, 81, style_full(Color::Default, Color::Default, ATTR_BOLD));
let pen_gap_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{d}zb\u{1b}[1mQ");
tdt_put(&mut g, 4, 0, 101, st);
let cuf1_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[C\u{1b}[0me");
tdt_put(&mut g, 3, 1, 33, st);
let cup_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{a}\u{8}\u{8}!");
assert!(rewrite_ok);
assert!(cuf_ok);
assert!(pen_gap_ok);
assert!(cuf1_ok);
assert!(cup_ok);
Ok(())
});
}

/// At `tdt_put(mut g, 4, 0, 69, st);`: The cursor sits on row 3 of the same column, so VPA
/// `CSI d` (3 B) beats CUU 3 (4 B) up to row 0; the column already matches, so nothing across.
///
/// At `tdt_put(mut g, 4, 1, 69, st);`: A wide glyph before the target makes printing through the
/// gap too dear and CUB 15 costs 5 B, so CHA `CSI 5 G` (4 B) is the shortest way back to a low
/// column.
#[test]
fn a_low_column_from_far_away_is_cha_and_a_low_row_from_below_is_vpa() {
rt::testing::check(|| {
let mut g: Grid = new_grid(20, 4);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(512);
let st: Style = default_style();
put_str(&mut g, 0, 3, "abcd", st);
diff(&mut g, &mut e, &mut out);
tdt_put(&mut g, 4, 0, 69, st);
let vpa_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[dE");
put_str(&mut g, 0, 1, "東京", st);
put_str(&mut g, 4, 1, "efghijklmnopqrs", st);
diff(&mut g, &mut e, &mut out);
tdt_put(&mut g, 4, 1, 69, st);
let cha_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[5GE");
assert!(vpa_ok);
assert!(cha_ok);
Ok(())
});
}

#[test]
fn sgr_deltas_merge_and_never_reset_per_frame() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(256);
let a_bu: u64 = pack_cell_a(65, attr_with(ATTR_BOLD, ATTR_UNDERLINE), 1);
let b1: u64 = pack_cell_b(rgb(1, 2, 3), palette(200));
let b2: u64 = pack_cell_b(ansi(ANSI_BRIGHT_RED), palette(200));
let b3: u64 = pack_cell_b(Color::Default, ansi(ANSI_YELLOW));
let ok1: bool = tdt_sgr_is(&mut e, &mut out, a_bu, b1, "\u{1b}[0;1;4;38;2;1;2;3;48;5;200m") && tdt_sgr_is(&mut e, &mut out, a_bu, b1, "") && tdt_sgr_is(&mut e, &mut out, a_bu, b2, "\u{1b}[91m") && tdt_sgr_is(&mut e, &mut out, pack_cell_a(65, ATTR_BOLD, 1), b2, "\u{1b}[24m");
let ok2: bool = ok1 && tdt_sgr_is(&mut e, &mut out, pack_cell_a(65, ATTR_DIM, 1), b2, "\u{1b}[22;2m") && tdt_sgr_is(&mut e, &mut out, BLANK_A, BLANK_B, "\u{1b}[0m") && tdt_sgr_is(&mut e, &mut out, pack_cell_a(65, ATTR_ITALIC, 1), b3, "\u{1b}[3;43m") && tdt_sgr_is(&mut e, &mut out, pack_cell_a(65, attr_with(ATTR_STRIKE, ATTR_REVERSE), 1), b3, "\u{1b}[23;7;9m");
assert!(ok2);
Ok(())
});
}

/// At `set_cursor(mut g, 9, 0, true);`: Moving the visible cursor alone is a frame; leaving it is
/// not.
#[test]
fn wide_and_pooled_cells_skip_continuations_and_reposition() {
rt::testing::check(|| {
let mut g: Grid = new_grid(10, 1);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(256);
let st: Style = default_style();
put_str(&mut g, 0, 0, "東a", st);
put_str(&mut g, 4, 0, "👨\u{200d}👩\u{200d}👧", st);
tdt_put(&mut g, 7, 0, 122, st);
set_cursor(&mut g, 3, 0, true);
let ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[H\u{1b}[0m東a 👨\u{200d}👩\u{200d}👧\u{1b}[1;8Hz\u{1b}[5D\u{1b}[?25h");
set_cursor(&mut g, 9, 0, true);
let moved_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[6C") && tdt_diff_is(&mut g, &mut e, &mut out, "");
hide_cursor(&mut g);
let hidden_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[?25l");
assert!(ok);
assert!(moved_ok);
assert!(hidden_ok);
Ok(())
});
}

/// At `fill_rect(mut g, rect(4, 0, 8, 1), std.text.Char(32), style_fg(ansi…`: Eight red blanks
/// to the end: no SGR (a space shows no foreground), one EL.
///
/// At `let _x: u64 = put_str(mut g, 0, 0, "x y", green);`: CR is the shortest way back to
/// column 0. A blank between two letters is printed in the pen, not erased: the tail starts at
/// column 3.
///
/// At `fill_rect(mut g, rect(6, 0, 6, 1), std.text.Char(32), style_full(Co…`: The three cells
/// before the tail are printed as they are (3 B against CUF's 4 B). A tail on another background
/// sets the pen's background first; EL fills with it.
///
/// At `fill_rect(mut g, rect(8, 0, 4, 1), std.text.Char(32), style_full(an…`: Underlined blanks
/// show their foreground, so they are printed with it, never erased.
#[test]
fn blanks_keep_the_pen_and_a_blank_tail_erases_with_el() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 1);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(512);
let green: Style = style_fg(ansi(ANSI_GREEN));
put_str(&mut g, 0, 0, "abcdefghijkl", green);
diff(&mut g, &mut e, &mut out);
fill_rect(&mut g, rect(4, 0, 8, 1), rt::text::Char(32), style_fg(ansi(ANSI_RED)));
let el_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{1b}[1;5H\u{1b}[K");
put_str(&mut g, 0, 0, "x y", green);
let mid_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "\u{d}x y");
fill_rect(&mut g, rect(6, 0, 6, 1), rt::text::Char(32), style_full(Color::Default, ansi(ANSI_BLUE), ATTR_NONE));
let bg_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "d  \u{1b}[0;44m\u{1b}[K");
fill_rect(&mut g, rect(8, 0, 4, 1), rt::text::Char(32), style_full(ansi(ANSI_RED), Color::Default, ATTR_UNDERLINE));
let under_ok: bool = tdt_diff_is(&mut g, &mut e, &mut out, "  \u{1b}[0;4;31m    ");
assert!(el_ok);
assert!(mid_ok);
assert!(bg_ok);
assert!(under_ok);
Ok(())
});
}

/// At `std.buf.set<u64>(mut g.front_a, 5, pack_cell_a(88, ATTR_NONE, 1));`: Change `front`
/// behind the grid's back: no row is damaged, so nothing is read or written.
#[test]
fn diff_reads_only_damaged_rows() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 2);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(128);
diff(&mut g, &mut e, &mut out);
let m0: u64 = out.len() as u64;
g.front_a[5] = pack_cell_a(88, ATTR_NONE, 1);
let n1: u64 = diff(&mut g, &mut e, &mut out);
let skipped: bool = n1 == 0 && out.len() as u64 == m0 && row_differs(&g, 1);
mark_row_damaged(&mut g, 1);
let n2: u64 = diff(&mut g, &mut e, &mut out);
let read_ok: bool = n2 > 0 && tdt_is(&out, m0, "\u{1b}[2;2H\u{1b}[0m ") && !row_differs(&g, 1);
assert!(skipped);
assert!(read_ok);
Ok(())
});
}

/// At `let ok: bool = tdt_is(out, m0, "\u{1b}[H\u{1b}[0;32mab \u{1b}[?25l");`: The blank keeps the
/// green pen: a space shows no foreground.
#[test]
fn redraw_rewrites_every_cell_and_sets_the_pen_again() {
rt::testing::check(|| {
let mut g: Grid = new_grid(3, 1);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(128);
put_str(&mut g, 0, 0, "ab", style_fg(ansi(ANSI_GREEN)));
diff(&mut g, &mut e, &mut out);
let m0: u64 = out.len() as u64;
redraw(&mut g, &mut e);
diff(&mut g, &mut e, &mut out);
let ok: bool = tdt_is(&out, m0, "\u{1b}[H\u{1b}[0;32mab \u{1b}[?25l");
assert!(ok);
Ok(())
});
}

pub(crate) fn tdt_steady_diffs(g: &mut Grid, e: &mut Encoder, out: &mut Bytes, frames: u64) -> u64 {
let _budget = AllocBudget::new(0);
let st: Style = style_full(rgb(200, 80, 40), palette(17), ATTR_BOLD);
{
let (mut f, mut total): (u64, u64) = (0, 0);
loop {
if f >= frames {
break total;
} else {
out.clear();
let ch: u32 = rt::text::Char(65 + (f % 26) as u32);
put_char(g, 10 + (f % 50), 3 + (f % 30), ch, st);
put_str(g, 2, 1, "Blood 東京 👨‍👩‍👧", default_style());
set_cursor(g, 11 + (f % 50), 3 + (f % 30), true);
{
(f, total) = (f + 1, total + diff(g, e, out));
continue;
};
}
}
}
}

#[test]
fn steady_diff_frames_make_zero_heap_allocations() {
rt::testing::check(|| {
let mut g: Grid = new_grid(120, 40);
pool_intern(&mut g.pool, "👨\u{200d}👩\u{200d}👧");
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
let total: u64 = tdt_steady_diffs(&mut g, &mut e, &mut out, 24);
assert!(total > 0);
assert!(!has_damage(&g));
Ok(())
});
}

#[test]
fn one_char_edit_at_120x40_is_at_most_64_bytes() {
rt::testing::check(|| {
let mut g: Grid = new_grid(120, 40);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
put_str(&mut g, 0, 20, "> type here", style_fg(rgb(220, 220, 220)));
set_cursor(&mut g, 11, 20, true);
diff(&mut g, &mut e, &mut out);
out.clear();
put_char(&mut g, 11, 20, rt::text::Char(120), style_fg(rgb(220, 220, 220)));
set_cursor(&mut g, 12, 20, true);
let n: u64 = diff(&mut g, &mut e, &mut out);
let ok: bool = n <= 64 && tdt_is(&out, 0, "\u{1b}[?2026hx\u{1b}[?2026l");
assert!(ok);
Ok(())
});
}

pub(crate) fn tdt_style(k: u64) -> Style {
if k == 0 {
default_style()
} else if k == 1 {
style_full(ansi(ANSI_RED), Color::Default, ATTR_BOLD)
} else if k == 2 {
style_full(rgb(10, 20, 30), palette(99), attr_with(ATTR_ITALIC, ATTR_UNDERLINE))
} else {
style_full(Color::Default, ansi(ANSI_BRIGHT_BLUE), attr_with(ATTR_REVERSE, ATTR_DIM))
}
}

/// Moves `next` rows `top..=bot` one line up or down, as a list that scrolls by one row repaints;
/// the row that moves out is dropped and the row left behind keeps its old content.
pub(crate) fn tdt_shift_next(g: &mut Grid, up: bool, top: u64, bot: u64) {
let cols: u64 = g.cols;
for k in 0..(bot - top) {
let to: u64 = if up {
top + k
} else {
bot - k
};
let from: u64 = if up {
to + 1
} else {
to - 1
};
for i in 0..cols {
let a: u64 = g.next_a[(from * cols + i) as usize];
let b: u64 = g.next_b[(from * cols + i) as usize];
g.next_a[(to * cols + i) as usize] = a;
g.next_b[(to * cols + i) as usize] = b;
}
mark_row_damaged(g, to);
}
}

/// Row `r` of a list: 18 letters that differ from every other row's.
pub(crate) fn tdt_list_row(g: &mut Grid, r: u64, item: u64) {
for i in 0u64..18 {
tdt_put(g, i, r, 65 + ((item * 7 + i * 3) % 26) as u32, style_fg(rgb(200, 200, 200)));
}
}

/// At `out.clear();`: Down one item: rows 1..7 show items 2..8 and the header stays.
///
/// At `out.clear();`: And back: SD, then item 1 is written on row 2.
#[test]
fn a_list_moved_one_row_scrolls_the_terminal_and_replays_the_same() {
rt::testing::check(|| {
let mut g: Grid = new_grid(24, 8);
let mut e: Encoder = new_encoder(false);
let mut m: TdtVt = tdt_vt(24, 8);
let mut out: Bytes = Bytes::with_capacity(4096);
put_str(&mut g, 0, 0, "header", default_style());
for r in 1u64..8 {
tdt_list_row(&mut g, r, r);
}
let first: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
out.clear();
for r in 1u64..8 {
tdt_list_row(&mut g, r, r + 1);
}
let up_ok: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out) && tdt_is(&out, 0, "\u{1b}[2;8r\u{1b}[S\u{1b}[r\u{1b}[8HEHKNQTWZCFILORUXAD\u{1b}[K");
let scroll_bytes = out.len() as u64;
out.clear();
for r in 1u64..8 {
tdt_list_row(&mut g, r, r);
}
let down_ok: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out) && out[8] == 84 && out.len() < 40;
assert!(first);
assert!(up_ok);
assert!(down_ok);
redraw(&mut g, &mut e);
let full_bytes = diff(&mut g, &mut e, &mut out);
assert_eq!(scroll_bytes, 37);
assert_eq!(full_bytes, 202);
assert_eq!(full_bytes - scroll_bytes, 165);
Ok(())
});
}

#[test]
fn multirow_scrolling_replays_in_both_directions_between_stationary_margins() {
rt::testing::check(|| {
let mut g = new_grid(24, 16);
let mut e = new_encoder(false);
let mut m = tdt_vt(24, 16);
let mut out = Bytes::with_capacity(4096);
for r in 0u64..16 {
tdt_list_row(&mut g, r, r);
}
assert!(tdt_frame(&mut g, &mut e, &mut m, &mut out));
for dir in 0u64..2 {
out.clear();
for r in 1u64..15 {
tdt_list_row(&mut g, r, if dir == 0 {
r + 3
} else {
r
});
}
assert!(tdt_frame(&mut g, &mut e, &mut m, &mut out));
assert!(out.len() < 150);
}
Ok(())
});
}

#[test]
fn a_two_line_scroll_away_from_the_viewport_center_uses_one_hardware_scroll() {
rt::testing::check(|| {
let mut g = new_grid(24, 24);
let mut e = new_encoder(false);
let mut m = tdt_vt(24, 24);
let mut out = Bytes::with_capacity(4096);
for r in 1u64..9 {
tdt_list_row(&mut g, r, r);
}
assert!(tdt_frame(&mut g, &mut e, &mut m, &mut out));
out.clear();
for r in 1u64..9 {
tdt_list_row(&mut g, r, r + 2);
}
assert!(tdt_frame(&mut g, &mut e, &mut m, &mut out));
let prefix = "\u{1b}[2;9r\u{1b}[2S\u{1b}[r";
assert!(out.len() >= prefix.len());
out.truncate(prefix.len());
assert!(tdt_is(&out, 0, prefix));
Ok(())
});
}

#[test]
fn random_frames_replay_to_the_same_screen() {
rt::testing::prop("terminal.random frames replay to the same screen", Some(0), 8, || {
let sync: bool = rt::testing::Gen::argument("arg0");
let rep: bool = rt::testing::Gen::argument("arg1");
let bce: bool = rt::testing::Gen::argument("arg2");
let ops: [u8; 24] = rt::testing::Gen::any::<[u8; 24]>();
let mut g: Grid = new_grid(12, 4);
let mut e: Encoder = new_encoder(sync);
e.rep = rep;
e.bce = bce;
let mut m: TdtVt = tdt_vt(12, 4);
let mut out: Bytes = Bytes::with_capacity(4096);
let ok: bool = {
let mut i: u64 = 0;
loop {
if i >= 24 {
break true;
} else {
let b: u64 = ops[i as usize] as u64;
let col: u64 = b % 12;
let row: u64 = (b >> 3) % 4;
let st: Style = tdt_style((b >> 5) & 3);
let kind: u64 = (i + b) % 12;
if kind == 0 || kind == 1 {
put_char(&mut g, col, row, rt::text::Char(65 + (b % 26) as u32), st);

} else if kind == 2 {
put_str(&mut g, col, row, "東京", st);

} else if kind == 3 {
put_str(&mut g, col, row, "👨‍👩‍👧e\u{0301}x", st);

} else if kind == 4 {
fill_rect(&mut g, rect(col % 8, row, (b % 5) + 1, 1), rt::text::Char(46), st);
} else if kind == 5 {
set_cursor(&mut g, col, row, (b & 1) == 0);
} else if kind == 6 {
put_str(&mut g, 0, row, "abcdefghijkl", st);

} else if kind == 7 {
redraw(&mut g, &mut e);
} else if kind == 8 {
fill_rect(&mut g, rect(col, row, 12 - col, 1), rt::text::Char(32), st);
} else if kind >= 10 {
tdt_shift_next(&mut g, kind == 10, 0, 3);
} else {
fill_rect(&mut g, rect(col % 8, row, (b % 4) + 2, 1), rt::text::Char(32), st);
}
out.clear();
if tdt_frame(&mut g, &mut e, &mut m, &mut out) {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
}
};
assert!(ok);
Ok(())
});
}

pub(crate) fn tdt_count(out: &Bytes, want: &str) -> u64 {
{
let (mut i, mut n): (u64, u64) = (0, 0);
loop {
if i + want.len() as u64 > out.len() as u64 {
break n;
}
let hit: bool = 'find_29: { for j in 0..want.len() as u64 {
if out[(i + j) as usize] != want.as_bytes()[j as usize] {
break 'find_29 false;
}
}
true
 };
{
(i, n) = (i + 1, if hit {
n + 1
} else {
n
});
continue;
};
}
}
}

/// Text in the pen's colours that adds undercurl (attribute bit 8) still writes the SGR for it:
/// the plain-text path compares every SGR attribute, not the low eight.
#[test]
fn a_letter_that_adds_undercurl_to_the_pen_s_style_is_written_with_it() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
let mut e: Encoder = new_encoder(false);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), style_full(hex_color(0x102030), hex_color(0x405060), ATTR_NONE));
put_char(&mut g, 1, 0, rt::text::Char(b'b' as u32), style_full(hex_color(0x102030), hex_color(0x405060), ATTR_UNDERCURL));
let mut out: Bytes = Bytes::with_capacity(128);
diff(&mut g, &mut e, &mut out);
assert_eq!(tdt_count(&out, "4:3"), 1);
Ok(())
});
}

/// Two one-cell links side by side in one style each open their own OSC 8, and the plain text
/// after them closes it: the plain-text path checks the link like the cell path.
#[test]
fn side_by_side_links_in_one_style_each_open_their_own_link() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
let mut e: Encoder = new_encoder(false);
e.osc8 = true;
let st: Style = style_fg(hex_color(0x80a0ff));
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), st);
put_char(&mut g, 1, 0, rt::text::Char(b'b' as u32), st);
put_char(&mut g, 2, 0, rt::text::Char(b'c' as u32), st);
let one: u64 = link_slot(&mut g, "https://example.com/1") << FLAGS_SHIFT;
let two: u64 = link_slot(&mut g, "https://example.com/2") << FLAGS_SHIFT;
g.next_a[0] = g.next_a[0] | one;
g.next_a[1] = g.next_a[1] | two;
let mut out: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e, &mut out);
assert!(tdt_count(&out, "\u{1b}]8;;https://example.com/1") == 1 && tdt_count(&out, "\u{1b}]8;;https://example.com/2") == 1);
assert_eq!(tdt_count(&out, "\u{1b}]8;;\u{1b}\\c"), 1);
Ok(())
});
}

#[test]
fn sgr_delta_keeps_surviving_underline_or_undercurl_across_shared_code_24_and_avoids_24_24() {
rt::testing::check(|| {
let both: Attr = attr_with(ATTR_UNDERLINE, ATTR_UNDERCURL);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(128);
// Start with both underline and undercurl.
write_sgr(&mut e, pack_cell_a(97, both, 1), BLANK_B, &mut out);
// Drop undercurl, keep underline -> must emit 24 and re-add 4.
let p1: u64 = out.len() as u64;
write_sgr(&mut e, pack_cell_a(98, ATTR_UNDERLINE, 1), BLANK_B, &mut out);
assert!((tdt_is(&out, p1, "\u{1b}[24;4m") || tdt_is(&out, p1, "\u{1b}[0;4m")));
// Re-enable both, then drop underline, keep undercurl -> must emit 24 and re-add 4:3.
write_sgr(&mut e, pack_cell_a(99, both, 1), BLANK_B, &mut out);
let p2: u64 = out.len() as u64;
write_sgr(&mut e, pack_cell_a(100, ATTR_UNDERCURL, 1), BLANK_B, &mut out);
assert!((tdt_is(&out, p2, "\u{1b}[24;4:3m") || tdt_is(&out, p2, "\u{1b}[0;4:3m")));
// Drop both together -> single 24 (never 24;24) or shorter reset 0.
write_sgr(&mut e, pack_cell_a(101, both, 1), BLANK_B, &mut out);
let p3: u64 = out.len() as u64;
write_sgr(&mut e, pack_cell_a(102, ATTR_NONE, 1), BLANK_B, &mut out);
assert_eq!(tdt_count(&out, "24;24"), 0);
assert!((tdt_is(&out, p3, "\u{1b}[0m") || tdt_is(&out, p3, "\u{1b}[24m")));
// With a color carried over, delta wins over reset and must still emit single 24.
let mut e2: Encoder = new_encoder(false);
let mut out2: Bytes = Bytes::with_capacity(128);
let col_b: u64 = pack_cell_b(rgb(12, 34, 56), rgb(78, 90, 123));
write_sgr(&mut e2, pack_cell_a(97, both, 1), col_b, &mut out2);
let q1: u64 = out2.len() as u64;
write_sgr(&mut e2, pack_cell_a(98, ATTR_UNDERLINE, 1), col_b, &mut out2);
assert!(tdt_is(&out2, q1, "\u{1b}[24;4m"));
write_sgr(&mut e2, pack_cell_a(99, both, 1), col_b, &mut out2);
let q2: u64 = out2.len() as u64;
write_sgr(&mut e2, pack_cell_a(100, ATTR_UNDERCURL, 1), col_b, &mut out2);
assert!(tdt_is(&out2, q2, "\u{1b}[24;4:3m"));
write_sgr(&mut e2, pack_cell_a(101, both, 1), col_b, &mut out2);
let q3: u64 = out2.len() as u64;
write_sgr(&mut e2, pack_cell_a(102, ATTR_NONE, 1), col_b, &mut out2);
assert!(tdt_is(&out2, q3, "\u{1b}[24m"));
assert_eq!(tdt_count(&out2, "24;24"), 0);
Ok(())
});
}

#[test]
fn inline_area_with_sync_enabled_and_zero_changed_cells_emits_balanced_mode_2026_and_accounts_stats() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 2);
let mut e: Encoder = new_encoder(true);
encoder_inline(&mut e);
let mut out: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e, &mut out);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
out.clear();
inline_area(&mut e, 2);
diff(&mut g, &mut e, &mut out);
assert_eq!(tdt_count(&out, "\u{1b}[?2026h"), 1);
assert_eq!(tdt_count(&out, "\u{1b}[?2026l"), 1);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
Ok(())
});
}

#[test]
fn sgr_truecolor_256_color_and_c16_encoding_emit_valid_parameters_and_match_stats() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), style_fg_bg(rgb(1, 200, 255), palette(196)));
put_char(&mut g, 1, 0, rt::text::Char(b'b' as u32), style_fg_bg(ansi(14), ansi(4)));
put_char(&mut g, 2, 0, rt::text::Char(b'c' as u32), style_fg(rgb(12, 34, 56)));
let mut e_tc: Encoder = new_encoder(false);
let mut out_tc: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e_tc, &mut out_tc);
assert!(tdt_count(&out_tc, "38;2;1;200;255") == 1 && tdt_count(&out_tc, "48;5;196") == 1);
assert!(tdt_count(&out_tc, "96;44") == 1 && stats_accounted(e_tc.stats) == e_tc.stats.bytes);
let mut e_256: Encoder = new_encoder(false);
e_256.depth = ColorDepth::C256;
invalidate(&mut g);
let mut out_256: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e_256, &mut out_256);
assert!(tdt_count(&out_256, "38;2;") == 0 && tdt_count(&out_256, "38;5;") >= 1 && stats_accounted(e_256.stats) == e_256.stats.bytes);
let mut e_16: Encoder = new_encoder(false);
e_16.depth = ColorDepth::C16;
invalidate(&mut g);
let mut out_16: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e_16, &mut out_16);
assert!(tdt_count(&out_16, "38;2;") == 0 && tdt_count(&out_16, "38;5;") == 0 && stats_accounted(e_16.stats) == e_16.stats.bytes);
Ok(())
});
}

#[test]
fn p0_term_4_osc_8_closes_before_el_and_ech_preserves_linked_blanks_across_rep_and_handles_wide_glyphs() {
rt::testing::check(|| {
// 1. Linked wide glyph followed by trailing unlinked spaces erased via EL (CSI K).
let mut g1: Grid = new_grid(10, 1);
let mut e1: Encoder = new_encoder(false);
e1.osc8 = true;
put_str(&mut g1, 0, 0, "zzzzzzzzzz", default_style());
let mut scratch: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g1, &mut e1, &mut scratch);
clear(&mut g1);
let u1: u64 = link_slot(&mut g1, "https://example.com/wide") << FLAGS_SHIFT;
put_char(&mut g1, 0, 0, rt::text::Char(0x6771), default_style()); // width 2 at cols 0..1
g1.next_a[0] = g1.next_a[0] | u1;
let mut out1: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g1, &mut e1, &mut out1);
assert_eq!(tdt_count(&out1, "\u{1b}]8;;https://example.com/wide\u{1b}\\東\u{1b}]8;;\u{1b}\\\u{1b}[K"), 1);
assert_eq!(stats_accounted(e1.stats), e1.stats.bytes);
// 2. Linked wide glyph followed by 6 unlinked spaces (ECH) followed by 'z'.
let mut g2: Grid = new_grid(10, 1);
let mut e2: Encoder = new_encoder(false);
e2.osc8 = true;
put_str(&mut g2, 0, 0, "0123456789", default_style());
scratch.clear();
let _ = diff(&mut g2, &mut e2, &mut scratch);
clear(&mut g2);
let u2: u64 = link_slot(&mut g2, "https://example.com/ech") << FLAGS_SHIFT;
put_char(&mut g2, 0, 0, rt::text::Char(0x6771), default_style());
g2.next_a[0] = g2.next_a[0] | u2;
put_char(&mut g2, 9, 0, rt::text::Char(b'z' as u32), default_style());
let mut out2: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g2, &mut e2, &mut out2);
assert!((tdt_count(&out2, "\u{1b}]8;;\u{1b}\\\u{1b}[7X") == 1 || tdt_count(&out2, "\u{1b}]8;;\u{1b}\\ ") == 1));
assert_eq!(tdt_count(&out2, "東\u{1b}[7X"), 0);
assert_eq!(stats_accounted(e2.stats), e2.stats.bytes);
// 3. Linked space followed by unlinked spaces with REP must NOT repeat the link across unlinked cells.
let mut g3: Grid = new_grid(8, 1);
let mut e3: Encoder = new_encoder(false);
e3.osc8 = true;
e3.rep = true;
put_str(&mut g3, 0, 0, "xxxxxxxx", default_style());
scratch.clear();
let _ = diff(&mut g3, &mut e3, &mut scratch);
clear(&mut g3);
let u3: u64 = link_slot(&mut g3, "https://example.com/sp") << FLAGS_SHIFT;
g3.next_a[0] = BLANK_A | u3;
put_char(&mut g3, 7, 0, rt::text::Char(b'!' as u32), default_style());
let mut out3: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g3, &mut e3, &mut out3);
assert_eq!(tdt_count(&out3, "\u{1b}]8;;https://example.com/sp\u{1b}\\ \u{1b}]8;;\u{1b}\\"), 1);
assert_eq!(stats_accounted(e3.stats), e3.stats.bytes);
// 4. Trailing linked spaces are NOT stripped by EL.
let mut g4: Grid = new_grid(6, 1);
let mut e4: Encoder = new_encoder(false);
e4.osc8 = true;
let u4: u64 = link_slot(&mut g4, "https://example.com/tail") << FLAGS_SHIFT;
for c in 0u64..6 {
g4.next_a[c as usize] = BLANK_A | u4;
}
mark_row_damaged(&mut g4, 0);
let mut out4: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g4, &mut e4, &mut out4);
assert_eq!(tdt_count(&out4, "\u{1b}]8;;https://example.com/tail\u{1b}\\"), 1);
assert_eq!(tdt_count(&out4, "\u{1b}[K"), 0);
assert_eq!(stats_accounted(e4.stats), e4.stats.bytes);
// 5. encoder_follow invalidates pen_known on depth change, and C16 never emits 38;5;slot.
let mut e5: Encoder = new_encoder(false);
e5.depth = ColorDepth::C16;
let pal: Vec<u32> = vec![0x123456; 1];
{
let _ = palette_define(&mut e5, &pal[..1]);
}
e5.pal_on = true;
let mut out5: Bytes = Bytes::with_capacity(128);
write_sgr(&mut e5, pack_cell_a(b'a' as u32, ATTR_NONE, 1), pack_cell_b(hex_color(0x123456), Color::Default), &mut out5);
assert_eq!(tdt_count(&out5, "38;5;"), 0);
encoder_follow(&mut e5, Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } });
assert!(!e5.pen_known);
e5.pal_on = false;
let p_tc: u64 = out5.len() as u64;
write_sgr(&mut e5, pack_cell_a(b'b' as u32, ATTR_NONE, 1), pack_cell_b(hex_color(0x123456), Color::Default), &mut out5);
assert!(out5.len() as u64 > p_tc && tdt_count(&out5, "38;2;18;52;86") == 1);
Ok(())
});
}

#[test]
fn an_osc_8_link_strips_esc_bel_del_and_c1_controls_from_its_url() {
rt::testing::check(|| {
let mut g: Grid = new_grid(1, 1);
let mut e: Encoder = new_encoder(false);
e.osc8 = true;
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), default_style());
let evil: Str = Str::lit("https://example.com/\u{1b}]0;owned\u{7}\u{9b}\u{9c}\u{7f}\u{1}ok");
let slot: u64 = link_slot(&mut g, &evil);
assert!(slot == 1 && g.links.len() == 1);
g.next_a[0] = g.next_a[0] | (slot << FLAGS_SHIFT);
let mut out: Bytes = Bytes::with_capacity(256);
diff(&mut g, &mut e, &mut out);
assert_eq!(&*g.links[0], "https://example.com/]0;ownedok");
assert_eq!(tdt_count(&out, "\u{1b}]8;;https://example.com/]0;ownedok\u{1b}\\"), 1);
assert_eq!(tdt_count(&out, "\u{7}"), 0);
assert_eq!(tdt_count(&out, "\u{1b}]0;"), 0);
assert!(tdt_count(&out, "\u{9b}") == 0 && tdt_count(&out, "\u{9c}") == 0);
Ok(())
});
}

#[test]
fn osc_8_url_cleaning_matches_has_term_hazard() {
rt::testing::check(|| {
let mut g: Grid = new_grid(1, 1);
let hazards: Str = Str::lit("\u{061c}\u{200e}\u{200f}\u{2028}\u{2029}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{0080}\u{009f}");
assert_eq!(link_slot(&mut g, &hazards), 0);
assert!(g.links.is_empty());
// Prefix exceeds 32 ASCII bytes to exercise the SIMD skip path before non-ASCII scalars.
let prefix: Str = Str::lit("https://example.com/docs/reference/caf\u{e9}/");
let suffix: Str = Str::lit("\u{754c}\u{202f}\u{2065}");
let want: Str = rt::str_concat(&prefix, &suffix);
let mixed: Str = rt::str_concat(&prefix, &rt::str_concat(&hazards, &suffix));
let slot: u64 = link_slot(&mut g, &mixed);
assert_eq!(slot, 1);
assert_eq!(&*g.links[0], &*want);
assert!(!has_term_hazard(&g.links[0]));
assert_eq!(link_slot(&mut g, &want), 1);
let mut out: Bytes = Bytes::with_capacity(128);
write_link_open(&mut out, 7, &hazards);
write_link_open(&mut out, 7, &mixed);
let want_out: Str = rt::str_concat("\u{1b}]8;;\u{1b}\\\u{1b}]8;id=7;", &rt::str_concat(&want, "\u{1b}\\"));
assert_eq!(&*rt::bytes::bytes_::into_str_lossy(out), &*want_out);
Ok(())
});
}
