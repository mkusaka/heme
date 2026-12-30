//! `pkg/terminal/grid.blood`.
use crate::*;

pub(crate) fn tg_make_u64_buf(len: u64, init: u64) -> Vec<u64> {
vec![init; len as usize]
}

/// Capacity threshold above which `resize` replaces its four cell lanes when fewer than a quarter
/// of the tracked slots are needed, preventing a transient huge grid from pinning memory.
pub(crate) const TG_CELL_SHRINK_MIN: u64 = 8192;

/// Overwrites `b[start..end]` with `val` through one mutable slice so the store loop stays free of
/// per-element bounds checks and vectorizes.
pub(crate) fn tg_fill_u64_range(b: &mut Vec<u64>, start: u64, end: u64, val: u64) {
if start < end {
let s = &mut b[start as usize..end as usize];
let count: u64 = end - start;
if count <= s.len() as u64 {
for i in 0..count {
s[i as usize] = val;
}
}
}
}

/// Fills an empty `b` (with capacity already reserved for at least `total` items) to length `total`
/// with `init`, doubling via `copy_within` instead of checking capacity on every element.
pub(crate) fn tg_append_u64_filled(b: &mut Vec<u64>, total: u64, init: u64) {
if total > 0 {
b.push(init);
{
let mut written: u64 = 1;
loop {
if written >= total {
break;
} else {
let rem: u64 = total - written;
let step: u64 = if written < rem {
written
} else {
rem
};
rt::bytes::buf_copy_within(b, written, 0, step);
{
written = written + step;
continue;
};
}
}
}
}
}

/// Reuses `b`'s backing storage at length `total` filled with `init`, returning the updated
/// tracked capacity lower bound (never above `b`'s real capacity). Releases storage when
/// `total == 0`, allocates one fresh `filled` buffer when starting empty or when
/// `cap > TG_CELL_SHRINK_MIN && total * 4 < cap`, and otherwise resizes in place (truncating to `0`
/// before `reserve` when growing so reallocation never copies discarded cells).
pub(crate) fn tg_reuse_u64_buf(b: &mut Vec<u64>, old_cap: u64, total: u64, init: u64) -> u64 {
let old_len: u64 = b.len() as u64;
let cap: u64 = old_cap.max(old_len);
if total == 0 {
if cap > 0 {
*b = Vec::new();
}
0
} else if cap == 0 || (cap > TG_CELL_SHRINK_MIN && total <= (cap - 1) / 4) {
*b = tg_make_u64_buf(total, init);
total
} else if total <= old_len {
b.truncate(total as usize);
tg_fill_u64_range(b, 0, total, init);
cap
} else {
b.truncate(0);
buf_reserve(b, total);
tg_append_u64_filled(b, total, init);
cap.max(total)
}
}

/// `cols * rows`, saturating: a size no grid can hold is refused by the allocation that follows,
/// never by an overflow trap here.
pub(crate) fn tg_cells(cols: u64, rows: u64) -> u64 {
if cols == 0 || rows == 0 {
0
} else if cols > 0xffff_ffff_ffff_ffff / rows {
0xffff_ffff_ffff_ffff
} else {
cols * rows
}
}

pub(crate) fn damage_words(rows: u64) -> u64 {
if rows == 0 {
0
} else {
((rows - 1) / 64) + 1
}
}

pub(crate) fn tg_last_damage_mask(rows: u64) -> u64 {
let rem: u64 = rows & 63;
if rem == 0 {
0xffff_ffff_ffff_ffff
} else {
(1u64 << rem) - 1
}
}

/// Maximum grid width or height representable by `rect` (`std.u16.MAX`).
pub const GRID_MAX_DIM: u64 = 65535;

/// Creates a double-buffered `cols x rows` grid (each dimension clamped to `GRID_MAX_DIM`)
/// initialized to `BLANK` with clean damage bits and 32 pre-allocated scissor stack slots so
/// steady-state frames never allocate on `push_clip`.
pub fn new_grid(cols: u64, rows: u64) -> Grid {
let c: u64 = cols.min(GRID_MAX_DIM);
let r: u64 = rows.min(GRID_MAX_DIM);
let total: u64 = tg_cells(c, r);
let empty_hash: u64 = if r == 0 {
0
} else {
blank_hash(c)
};
Grid { cols: c, rows: r, front_a: tg_make_u64_buf(total, BLANK_A), front_b: tg_make_u64_buf(total, BLANK_B), next_a: tg_make_u64_buf(total, BLANK_A), next_b: tg_make_u64_buf(total, BLANK_B), cell_cap: total, generation: 1, painted: tg_make_u64_buf(r, 0), anchors: ts_scratch(r), front_hashes: tg_make_u64_buf(r, empty_hash), row_damage: tg_make_u64_buf(damage_words(r), 0), clip: rect(0, 0, c, r), clips: vec![rect(0, 0, 0, 0); 32], clip_depth: 0, pool: new_pool(), cursor_col: 0, cursor_row: 0, cursor_visible: false, glyphs: Glyphs::Octant, links: Vec::new(), width_method: heme_ui_tokens::WidthMethod::Unicode, link_idx: rt::Map::<Str, u64>::new(), link_idx_len: 0, link_scratch: Str::new(), link_generation: 0 }
}

pub fn is_row_damaged(g: &Grid, row: u64) -> bool {
row < g.rows && ((g.row_damage[(row >> 6) as usize] >> (row & 63)) & 1) != 0
}

#[inline]
pub fn mark_row_damaged(g: &mut Grid, row: u64) {
if row < g.rows {
if g.painted[row as usize] != g.generation {
g.painted[row as usize] = g.generation;
}
let word_idx: u64 = row >> 6;
let cur: u64 = g.row_damage[word_idx as usize];
let next_w: u64 = cur | (1u64 << (row & 63));
if cur != next_w {
g.row_damage[word_idx as usize] = next_w;
}
}
}

pub fn mark_all_damaged(g: &mut Grid) {
if g.rows > 0 {
for r in 0..g.rows {
g.painted[r as usize] = g.generation;
}
let words: u64 = damage_words(g.rows);
let last_mask: u64 = tg_last_damage_mask(g.rows);
for i in 0..(words - 1) {
g.row_damage[i as usize] = 0xffff_ffff_ffff_ffff;
}
g.row_damage[(words - 1) as usize] = last_mask;
}
}

pub fn has_damage(g: &Grid) -> bool {
let words: u64 = g.row_damage.len() as u64;
{
let mut i: u64 = 0;
loop {
if i >= words {
break false;
} else if g.row_damage[i as usize] != 0 {
break true;
} else {
{
i = i + 1;
continue;
};
}
}
}
}

pub fn damaged_row_count(g: &Grid) -> u64 {
let words: u64 = g.row_damage.len() as u64;
let mut n: u64 = 0;
for i in 0..words {
n = n + g.row_damage[i as usize].count_ones() as u64;
}
n
}

/// Invalidates `front` (`INVALID_CELL_A`) and marks every row damaged while keeping `next` intact.
pub fn invalidate(g: &mut Grid) {
let total: u64 = g.cols * g.rows;
if total > 0 {
{
let fa = &mut g.front_a[..total as usize];
if total <= fa.len() as u64 {
for i in 0..total {
fa[i as usize] = INVALID_CELL_A;
}
}
}
}
for row in 0..g.rows {
g.front_hashes[row as usize] = 0;
}
mark_all_damaged(g);
}

/// Reset the scissor and clear only rows marked since the previous clear. Raw lane
/// readers must see blanks immediately; no cell of an untouched row is visited.
///
/// Inside the plain block: one slice pair a row: the loop has no bounds checks and
/// vectorizes, where `buf.get` and `buf.set` cost a call a cell.
pub fn clear(g: &mut Grid) {
g.clip = rect(0, 0, g.cols, g.rows);
g.clip_depth = 0;
let cols: u64 = g.cols;
for r in 0..g.rows {
if g.painted[r as usize] != g.generation {
continue;
}
let start: u64 = r * cols;
let end: u64 = start + cols;
let changed: bool = {
let na = &mut g.next_a[start as usize..end as usize];
let nb = &mut g.next_b[start as usize..end as usize];
if cols <= na.len() as u64 && cols <= nb.len() as u64 {
let mut diff: u64 = 0;
for i in 0..cols {
diff = diff | (na[i as usize] ^ BLANK_A) | (nb[i as usize] ^ BLANK_B);
na[i as usize] = BLANK_A;
nb[i as usize] = BLANK_B;
}
diff != 0
} else {
false
}
};
if changed {
mark_row_damaged(g, r);
}
}
if g.generation == 0xffff_ffff_ffff_ffff {
g.painted = tg_make_u64_buf(g.rows, 0);
g.generation = 1;
} else {
g.generation += 1;
}
}

/// Resizes `g` to `cols x rows`, retaining overlapping `next` cells (blanking any wide glyph split
/// by a narrower right edge), invalidating `front`, resetting clips, clamping cursor, and compacting `pool`.
/// Reuses the discarded `front` lanes for the new `next` buffer (copying each retained row as one
/// contiguous slice) and recycles the old `next` lanes into the invalidated `front` buffer.
pub fn resize(g: &mut Grid, cols: u64, rows: u64) {
let nc: u64 = cols.min(GRID_MAX_DIM);
let nr: u64 = rows.min(GRID_MAX_DIM);
let old_cols: u64 = g.cols;
let old_rows: u64 = g.rows;
let old_cap: u64 = g.cell_cap;
let total: u64 = tg_cells(nc, nr);
let mut new_na: Vec<u64> = std::mem::replace(&mut g.front_a, Vec::new());
let mut new_nb: Vec<u64> = std::mem::replace(&mut g.front_b, Vec::new());
let cap_na: u64 = tg_reuse_u64_buf(&mut new_na, old_cap, total, BLANK_A);
let cap_nb: u64 = tg_reuse_u64_buf(&mut new_nb, old_cap, total, BLANK_B);
let copy_cols: u64 = if old_cols < nc {
old_cols
} else {
nc
};
let copy_rows: u64 = if old_rows < nr {
old_rows
} else {
nr
};
if copy_cols > 0 {
for r in 0..copy_rows {
let old_base: u64 = r * old_cols;
let new_base = r * nc;
{
let src_a = slice_u64(&g.next_a, old_base, old_base + copy_cols);
let src_b = slice_u64(&g.next_b, old_base, old_base + copy_cols);
rt::bytes::buf_copy(&mut new_na, new_base, src_a, 0, copy_cols);
rt::bytes::buf_copy(&mut new_nb, new_base, src_b, 0, copy_cols);
}
if (nc < old_cols && unpack_width(g.next_a[(old_base + nc) as usize]) == 0) || unpack_width(new_na[(new_base + nc - 1) as usize]) == 2 {
let mut k: u64 = nc;
while k > 0 {
k = k - 1;
let kw: u8 = unpack_width(new_na[(new_base + k) as usize]);
new_na[(new_base + k) as usize] = BLANK_A;
new_nb[(new_base + k) as usize] = BLANK_B;
if kw != 0 {
break;
}
}
}
}
}
let mut old_na: Vec<u64> = std::mem::replace(&mut g.next_a, new_na);
let mut old_nb: Vec<u64> = std::mem::replace(&mut g.next_b, new_nb);
let cap_fa: u64 = tg_reuse_u64_buf(&mut old_na, old_cap, total, INVALID_CELL_A);
let cap_fb: u64 = tg_reuse_u64_buf(&mut old_nb, old_cap, total, BLANK_B);
g.cols = nc;
g.rows = nr;
g.front_a = old_na;
g.front_b = old_nb;
g.cell_cap = cap_na.min(cap_nb).min(cap_fa.min(cap_fb));
g.painted = tg_make_u64_buf(nr, 0);
g.anchors = ts_scratch(nr);
g.front_hashes = tg_make_u64_buf(nr, 0);
g.row_damage = tg_make_u64_buf(damage_words(nr), 0);
mark_all_damaged(g);
g.clip = rect(0, 0, nc, nr);
g.clip_depth = 0;
if nc == 0 {
g.cursor_col = 0;
} else if g.cursor_col >= nc {
g.cursor_col = nc - 1;
}
if nr == 0 {
g.cursor_row = 0;
} else if g.cursor_row >= nr {
g.cursor_row = nr - 1;
}
compact_pool(g);
}

/// Whether row `row` of `next` differs from `front`: one hoisted slice length check, then sixteen
/// cells at a time folded into `acc = acc | (fa[i] ^ na[i]) | (fb[i] ^ nb[i])` (no bounds or
/// overflow checks, so LLVM unrolls it), stopping at the first block that differs. A changed row
/// is usually decided in its first block; an unchanged one is read once.
pub fn row_differs(g: &Grid, row: u64) -> bool {
let cols: u64 = g.cols;
if row >= g.rows || cols == 0 {
false
} else {
let start: u64 = row * cols;
let end = start + cols;
{
let fa = slice_u64(&g.front_a, start, end);
let na = slice_u64(&g.next_a, start, end);
let fb = slice_u64(&g.front_b, start, end);
let nb = slice_u64(&g.next_b, start, end);
if cols <= fa.len() as u64 && cols <= na.len() as u64 && cols <= fb.len() as u64 && cols <= nb.len() as u64 {
{
let mut c: u64 = 0;
loop {
if c >= cols {
break false;
}
let end: u64 = if cols - c > 16 {
c + 16
} else {
cols
};
let mut acc: u64 = 0;
for i in c..end {
acc = acc | (fa[i as usize] ^ na[i as usize]) | (fb[i as usize] ^ nb[i as usize]);
}
if acc != 0 {
break true;
}
{
c = end;
continue;
};
}
}
} else {
false
}
}
}
}

/// Copies row `row` of `next` over `front`. The row's hash is the caller's to record.
pub(crate) fn tg_copy_row_next_to_front(g: &mut Grid, row: u64) {
let cols: u64 = g.cols;
if cols > 0 {
let start: u64 = row * cols;
let end: u64 = start + cols;
let na = slice_u64(&g.next_a, start, end);
let nb = slice_u64(&g.next_b, start, end);
rt::bytes::buf_copy(&mut g.front_a, start, na, 0, cols);
rt::bytes::buf_copy(&mut g.front_b, start, nb, 0, cols);
}
}

/// Copies row `row` from `next` into `front` and clears `row`'s damage bit.
pub fn commit_row(g: &mut Grid, row: u64) {
if row < g.rows {
let h: u64 = row_hash(g, row);
g.front_hashes[row as usize] = h;
tg_copy_row_next_to_front(g, row);
let word_idx: u64 = row >> 6;
let cur: u64 = g.row_damage[word_idx as usize];
g.row_damage[word_idx as usize] = cur & !(1u64 << (row & 63));
}
}

/// Copies every damaged row from `next` into `front`, records its hash and clears `row_damage`.
/// When `hashed`, the scroll search has already left every row's hash in `g.anchors.hashes`
/// this frame, so no row is hashed twice. When `!keep`, no row is hashed and each copied row's
/// hash is 0, unknown, as after `invalidate`.
pub(crate) fn tg_commit(g: &mut Grid, hashed: bool, keep: bool) {
let words: u64 = g.row_damage.len() as u64;
for w_idx in 0..words {
let w: u64 = g.row_damage[w_idx as usize];
if w != 0 {
let base_row: u64 = w_idx * 64;
{
let mut rem: u64 = w;
loop {
if rem == 0 {
break;
}
let bit: u64 = rem.trailing_zeros() as u64;
let row: u64 = base_row + bit;
if row < g.rows {
let h: u64 = if hashed {
g.anchors.hashes[row as usize]
} else if keep {
row_hash(g, row)
} else {
0
};
g.front_hashes[row as usize] = h;
tg_copy_row_next_to_front(g, row);
}
{
rem = rem & (rem - 1);
continue;
};
}
}
g.row_damage[w_idx as usize] = 0;
}
}
}

/// Copies every damaged row from `next` into `front` and clears `row_damage`.
pub fn commit(g: &mut Grid) {
tg_commit(g, false, true);
}

/// `commit` for a frame whose scroll search ran (`scroll_if_cheaper` returned true).
pub(crate) fn commit_hashed(g: &mut Grid) {
tg_commit(g, true, true);
}

/// `commit` for an encoder that never searches for a scroll: the copied rows' hashes become
/// unknown instead of being computed for nobody. A scroll search finds no match for them until
/// they are copied again.
pub(crate) fn commit_unhashed(g: &mut Grid) {
tg_commit(g, false, false);
}

/// Drops the damage bit of every row whose `next` cells equal `front` (a row cleared and painted
/// again the same) and returns how many rows are left: the rows this frame changes. `diff` runs it
/// first, so a row that did not change is compared once and then neither searched for a scroll,
/// encoded, hashed nor copied.
pub fn settle_damage(g: &mut Grid) -> u64 {
let words: u64 = g.row_damage.len() as u64;
let mut changed: u64 = 0;
for w_idx in 0..words {
let w: u64 = g.row_damage[w_idx as usize];
if w != 0 {
let base_row: u64 = w_idx * 64;
let mut kept: u64 = w;
{
let mut rem: u64 = w;
loop {
if rem == 0 {
break;
}
let bit: u64 = rem.trailing_zeros() as u64;
if row_differs(g, base_row + bit) {
changed += 1;
} else {
kept &= !(1u64 << bit);
}
{
rem = rem & (rem - 1);
continue;
};
}
}
if kept != w {
g.row_damage[w_idx as usize] = kept;
}
}
}
changed
}

/// Debug check: every row whose cells differ between `front` and `next` has its damage bit set,
/// and no out-of-range trailing bits are set in `row_damage`.
pub fn verify_damage(g: &Grid) -> bool {
let rows_ok: bool = {
let mut r: u64 = 0;
loop {
if r >= g.rows {
break true;
} else if row_differs(g, r) && !is_row_damaged(g, r) {
break false;
} else {
{
r = r + 1;
continue;
};
}
}
};
let words: u64 = g.row_damage.len() as u64;
let tail_ok: bool = if words != damage_words(g.rows) {
false
} else if words == 0 {
true
} else {
(g.row_damage[(words - 1) as usize] & !tg_last_damage_mask(g.rows)) == 0
};
rows_ok && tail_ok
}

/// Verifies buffer lengths, `verify_damage`, and the wide-glyph pairing invariant across `next`:
/// `width` is `0 | 1 | 2`, and `width(c) == 2 <==> (c + 1 < cols && width(c + 1) == 0)`.
pub fn verify_invariants(g: &Grid) -> bool {
let total: u64 = g.cols * g.rows;
let sizes_ok: bool = g.front_a.len() as u64 == total && g.front_b.len() as u64 == total && g.next_a.len() as u64 == total && g.next_b.len() as u64 == total;
if !sizes_ok || !verify_damage(g) {
false
} else {
{
let mut r: u64 = 0;
loop {
if r >= g.rows {
break true;
} else {
let base: u64 = r * g.cols;
// cont_state: 0 = idle, 1 = must see continuation, 2 = may see extra continuations (cw > 2).
let row_ok: bool = {
let (mut c, mut cont_state): (u64, u8) = (0, 0);
loop {
if c >= g.cols {
break cont_state != 1;
} else {
let a: u64 = g.next_a[(base + c) as usize];
let w: u8 = unpack_width(a);
if w == 0 && unpack_glyph(a) == 0 {
if cont_state != 0 {
{
(c, cont_state) = (c + 1, 2);
continue;
};
} else {
break false;
}
} else if cont_state == 1 {
break false;
} else if w == 1 {
{
(c, cont_state) = (c + 1, 0);
continue;
};
} else if w == 2 && c + 1 < g.cols {
{
(c, cont_state) = (c + 1, 1);
continue;
};
} else {
break false;
}
}
}
};
if row_ok {
{
r = r + 1;
continue;
};
} else {
break false;
}
}
}
}
}
}

pub fn clip_rect(g: &Grid) -> heme_ui_tokens::Area {
g.clip
}

/// Pushes `r` intersected with `g.clip` onto pre-allocated `g.clips` slots (0 allocs up to depth 32).
pub fn push_clip(g: &mut Grid, r: heme_ui_tokens::Area) {
let depth: u64 = g.clip_depth;
let cur: heme_ui_tokens::Area = g.clip;
if depth < g.clips.len() as u64 {
g.clips[depth as usize] = cur;
} else {
g.clips.push(cur);
}
g.clip_depth = depth + 1;
g.clip = rect_intersect(cur, r);
}

pub fn pop_clip(g: &mut Grid) {
if g.clip_depth > 0 {
let prev: u64 = g.clip_depth - 1;
g.clip_depth = prev;
g.clip = g.clips[prev as usize];
}
}

pub fn reset_clips(g: &mut Grid) {
g.clip_depth = 0;
g.clip = rect(0, 0, g.cols.min(GRID_MAX_DIM), g.rows.min(GRID_MAX_DIM));
}

pub fn set_cursor(g: &mut Grid, col: u64, row: u64, visible: bool) {
g.cursor_col = col;
g.cursor_row = row;
g.cursor_visible = visible;
}

pub fn hide_cursor(g: &mut Grid) {
g.cursor_visible = false;
}

pub fn cell(g: &Grid, col: u64, row: u64) -> Cell {
assert!(col < g.cols && row < g.rows);
let idx: u64 = row * g.cols + col;
Cell { a: g.next_a[idx as usize], b: g.next_b[idx as usize] }
}

pub fn front_cell(g: &Grid, col: u64, row: u64) -> Cell {
assert!(col < g.cols && row < g.rows);
let idx: u64 = row * g.cols + col;
Cell { a: g.front_a[idx as usize], b: g.front_b[idx as usize] }
}

pub fn cell_width(g: &Grid, col: u64, row: u64) -> u8 {
assert!(col < g.cols && row < g.rows);
unpack_width(g.next_a[(row * g.cols + col) as usize])
}

pub fn cell_style(g: &Grid, col: u64, row: u64) -> Style {
assert!(col < g.cols && row < g.rows);
let c: Cell = cell(g, col, row);
unpack_style(c.a, c.b)
}

/// Replacement scalar (`'?'`) emitted for stale pooled glyph indices past `pool_len`.
pub(crate) const STALE_POOL_GLYPH: u32 = b'?' as u32;

/// Owned `str` for the grapheme at `(col, row)` in `next`; `""` on `width == 0` continuation cells,
/// and `"?"` for a stale pooled glyph index past `pool_len(g.pool)` (matching `write_cell_utf8`).
pub fn cell_text(g: &Grid, col: u64, row: u64) -> Str {
assert!(col < g.cols && row < g.rows);
let a: u64 = g.next_a[(row * g.cols + col) as usize];
if unpack_width(a) == 0 {
Str::new()
} else {
let gl: u32 = unpack_glyph(a);
if is_pooled_glyph(gl) {
if pooled_glyph_index(gl) as u64 >= pool_len(&g.pool) {
Str::lit("?")
} else {
pool_str(&g.pool, pooled_glyph_index(gl))
}
} else {
rt::text::from_scalar(gl)
}
}
}

/// Appends the UTF-8 encoding of cell lane `a` directly into `out` (`0` heap allocations when
/// `out` has spare capacity; writes nothing for `width == 0` continuation cells).
pub fn write_cell_utf8(g: &Grid, a: u64, out: &mut Bytes) {
if unpack_width(a) != 0 {
let gl: u32 = unpack_glyph(a);
if is_pooled_glyph(gl) {
if (pooled_glyph_index(gl) as u64) < pool_len(&g.pool) {
{
let sl = pool_slice(&g.pool, pooled_glyph_index(gl));
rt::push_bytes(out, sl);
}
} else {
let _ = rt::bytes::bytes_::push_scalar(out, STALE_POOL_GLYPH);
}
} else {
let _ = rt::bytes::bytes_::push_scalar(out, gl);
}
}
}

/// Reports whether packed cell lane `a` is a valid width-1 Kitty Unicode placeholder (`U+10EEEE`
/// optionally followed by at most 3 official Kitty row/column/MSB diacritics, with the 3rd index
/// at most 255), resolved against `pool` without allocating. Continuation cells (`width == 0`),
/// any other cell with `width != 1`, and stale pool indices return `false`.
#[inline]
pub fn is_kitty_placeholder(pool: &GraphemePool, a: u64) -> bool {
let gl = unpack_glyph(a);
// `CELL_POOLED` (bit 31) sits above `KITTY_PLACEHOLDER`, so one compare rejects ordinary scalars.
if gl < heme_ui_tokens::KITTY_PLACEHOLDER || unpack_width(a) != 1 {
return false;
}
if gl == heme_ui_tokens::KITTY_PLACEHOLDER {
return true;
}
is_pooled_glyph(gl) && is_pooled_kitty_placeholder(pool, gl)
}

#[inline(never)]
pub(crate) fn is_pooled_kitty_placeholder(pool: &GraphemePool, gl: u32) -> bool {
let idx = pooled_glyph_index(gl);
(idx as u64) < pool_len(pool) && tenc_is_kitty_placeholder(pool_slice(pool, idx))
}

/// The link of cell lane `a`: its slot in `Grid.links`, or 0.
pub fn cell_link(a: u64) -> u64 {
(a >> FLAGS_SHIFT) & LINK_MASK
}

/// Writes a well-formed UTF-8 copy of `src` into `out`, clearing `out` while keeping its capacity
/// and dropping invalid UTF-8 bytes and every `is_term_hazard` scalar so the result matches
/// `has_term_hazard`.
pub(crate) fn osc8_url_clean_into(out: &mut Str, src: &str) {
out.clear();
let b = src.as_bytes();
let mut at: u64 = 0;
let mut run: u64 = 0;
while at < b.len() as u64 {
at = tsan_skip_ascii(b, at);
if at >= b.len() as u64 {
break;
}
let (c, n, ok) = tsan_decode(b, at);
if !ok || is_term_hazard(c) {
if at > run {
if ok || (b[at as usize] & 0xC0) != 0x80 {
out.push_str(&src[run as usize..at as usize]);
} else {
// `src[run..at]` traps when `b[at]` is a stray continuation byte; slice up to
// the final valid scalar's lead byte and append that scalar directly.
let mut p: u64 = at - 1;
while p > run && (b[p as usize] & 0xC0) == 0x80 {
p -= 1;
}
if p > run {
out.push_str(&src[run as usize..p as usize]);
}
let (lc, _, _) = tsan_decode(b, p);
rt::text::push_scalar(out, lc);
}
}
run = at + n;
}
at += n;
}
if run < b.len() as u64 {
out.push_str(&src[run as usize..b.len()]);
}
}

/// A well-formed UTF-8 copy of `src` without `is_term_hazard` scalars; see `osc8_url_clean_into`.
pub(crate) fn osc8_url_clean(src: &str) -> Str {
let mut out: Str = Str::new();
osc8_url_clean_into(&mut out, src);
out
}

/// Probes `g.links` for an already-sanitized, non-empty `clean` URL, copying only on a miss.
pub(crate) fn link_slot_clean(g: &mut Grid, clean: &str) -> u64 {
let n: u64 = g.links.len() as u64;
let found: u64 = if n > 16 {
if g.link_idx_len != n {
g.link_idx.clear();
for i in 0..n {
let u = &g.links[i as usize];
if matches!(g.link_idx.lookup_str(u), None) {
g.link_idx.insert(rt::owned(&u), i + 1);
}
}
g.link_idx_len = n;
}
g.link_idx.lookup_str(clean).unwrap_or(0)
} else {
if g.link_idx_len != 0 {
g.link_idx.clear();
g.link_idx_len = 0;
}
{
let mut i: u64 = 0;
loop {
if i == n {
break 0;
}
if g.links[i as usize] == *clean {
break i + 1;
} else {
{
i = i + 1;
continue;
};
}
}
}
};
if found != 0 {
return found;
}
if n == LINK_MASK {
g.links.clear();
g.link_idx.clear();
g.link_idx_len = 0;
g.link_generation = g.link_generation.wrapping_add(1);
let keep: u64 = !(LINK_MASK << FLAGS_SHIFT);
let total: u64 = g.cols * g.rows;
if total > 0 {
{
let na = &mut g.next_a[..total as usize];
if total <= na.len() as u64 {
for i in 0..total {
na[i as usize] &= keep;
}
}
}
}
invalidate(g);
}
// Copy via `std.text.push` rather than `clean.clone()` so `clean` stays transient and callers
// can pass borrowed `str` sub-slices (SSO for <= 23 B, one allocation above).
let mut owned: Str = Str::new();
owned.push_str(clean);
let slot: u64 = g.links.len() as u64 + 1;
if g.link_idx_len == slot - 1 && slot > 16 {
g.link_idx.insert(owned.clone(), slot);
g.link_idx_len = slot;
}
g.links.push(owned);
slot
}

/// The slot of `url` in `g.links`, added when new. When every slot is taken the table starts
/// over, `link_generation` advances, and every cell is rewritten, so no cell keeps a slot that
/// now names another URL.
/// `url` is sanitized when stored by dropping invalid UTF-8 bytes and every `is_term_hazard`
/// scalar, matching `has_term_hazard`. Returns 0 when `url` is empty after sanitization.
pub fn link_slot(g: &mut Grid, url: &str) -> u64 {
if url.is_empty() {
return 0;
}
if !has_term_hazard(url) {
return link_slot_clean(g, url);
}
let mut scratch: Str = std::mem::replace(&mut g.link_scratch, Str::new());
osc8_url_clean_into(&mut scratch, url);
let slot: u64 = if scratch.is_empty() {
0
} else {
link_slot_clean(g, &scratch)
};
g.link_scratch = scratch;
slot
}

/// Rollover counter for `g.links`. Wrapping-increments each time `link_slot` fills the table
/// and clears the table; does not track direct external mutation of `Grid.links`.
#[inline]
pub fn link_generation(g: &Grid) -> u64 {
g.link_generation
}

/// Stamps hyperlink `slot` (from `link_slot`, or 0 to clear) onto `width` cells starting at
/// `(col, row)`, clipped to the active scissor rectangle and grid bounds. Out-of-range slots
/// clear the link bits; marks `row` damaged when any cell changes.
pub fn set_link(g: &mut Grid, col: u64, row: u64, width: u64, slot: u64) {
if width == 0 {
return;
}
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = (cy0 + g.clip.h as u64).min(g.rows);
if row < cy0 || row >= cy1 {
return;
}
let cx0: u64 = g.clip.x as u64;
let cx1: u64 = (cx0 + g.clip.w as u64).min(g.cols);
let end: u64 = tg_sat_add(col, width);
let lo: u64 = if col > cx0 {
col
} else {
cx0
};
let hi: u64 = end.min(cx1);
if lo >= hi {
return;
}
let keep: u64 = !(LINK_MASK << FLAGS_SHIFT);
let eff: u64 = if slot <= LINK_MASK && slot <= g.links.len() as u64 {
slot
} else {
0
};
let bits: u64 = eff << FLAGS_SHIFT;
let base: u64 = row * g.cols;
let mut dirty: bool = false;
for c in lo..hi {
let idx: u64 = base + c;
let oa: u64 = g.next_a[idx as usize];
let na: u64 = (oa & keep) | bits;
if na != oa {
g.next_a[idx as usize] = na;
dirty = true;
}
}
if dirty {
mark_row_damaged(g, row);
}
}

/// Writes `v` in decimal right-aligned in `w` cells from `(col, row)`, padding with blanks in
/// `style`; every digit lands even when `v` is wider than `w`. Returns the column after the
/// last digit. Nothing is allocated: each blank and digit is one `put_char`.
pub fn put_u64(g: &mut Grid, col: u64, row: u64, w: u64, v: u64, style: Style) -> u64 {
let len: u64 = rt::text::decimal_len(v);
let pad: u64 = if len < w {
w - len
} else {
0
};
let at: u64 = tg_sat_add(col, pad);
let end: u64 = tg_sat_add(at, len);
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = cy0 + g.clip.h as u64;
let cx0: u64 = g.clip.x as u64;
let cx1: u64 = cx0 + g.clip.w as u64;
if row >= cy0 && row < cy1 && cx0 < cx1 && col < cx1 {
let pad_hi: u64 = pad.min(cx1 - col);
let pad_lo: u64 = if cx0 > col {
(cx0 - col).min(pad_hi)
} else {
0
};
for k in pad_lo..pad_hi {
put_char(g, col + k, row, rt::text::Char(32), style);
}
if at < cx1 {
{
let (mut k, mut rest): (u64, u64) = (0, v);
loop {
if k >= len {
break;
}
put_char(g, at + len - 1 - k, row, rt::text::Char((48 + rest % 10) as u32), style);
{
(k, rest) = (k + 1, rest / 10);
continue;
};
}
}
}
}
end
}

// --- Grapheme pool ---
// Per-grid intern pool for multi-scalar grapheme clusters, and its compaction once a grid's
// cells stop referencing most of its entries.
pub fn new_pool() -> GraphemePool {
GraphemePool { bytes: Vec::new(), spans: Vec::new(), hashes: Vec::new(), slots: Vec::new(), compact_spans: 256, compact_bytes: 4096 }
}

pub fn pool_len(p: &GraphemePool) -> u64 {
p.spans.len() as u64
}

/// Byte span of pooled grapheme `idx` inside `p.bytes`, or `(0, 0)` when `idx` is out of range
/// or its packed range exceeds `p.bytes.len()`. Indices are invalidated or remapped by
/// `compact_pool`, `maybe_compact_pool`, `resize`, and amortized compaction during `diff`.
pub(crate) fn pool_span(p: &GraphemePool, idx: u32) -> Span {
let i: u64 = idx as u64;
if i >= p.spans.len() as u64 {
return Span { off: 0, len: 0 };
}
let raw: u64 = p.spans[i as usize];
let off: u64 = raw >> 32;
let len: u64 = raw & 0xffff_ffff;
let blen: u64 = p.bytes.len() as u64;
if off > blen || len > blen - off {
Span { off: 0, len: 0 }
} else {
Span { off: off as u32, len: len as u32 }
}
}

/// Zero-copy read-only `[u8]` slice of pooled grapheme `idx` inside `p.bytes` (call inside a block).
/// Returns an empty slice when `idx` is out of range or its span exceeds `p.bytes.len()`.
pub(crate) fn pool_slice(p: &GraphemePool, idx: u32) -> &[u8] {
let sp: Span = pool_span(p, idx);
let off: u64 = sp.off as u64;
&p.bytes[off as usize..(off + sp.len as u64) as usize]
}

/// Owned `str` copy of pooled grapheme `idx`, or `""` when `idx` is out of range or its span
/// exceeds `p.bytes.len()`. Pool indices are invalidated or remapped
/// by `compact_pool`, `maybe_compact_pool`, `resize`, and amortized compaction during `diff`.
/// Encoders use `pool_slice` or `write_cell_utf8`.
pub fn pool_str(p: &GraphemePool, idx: u32) -> Str {
let sp: Span = pool_span(p, idx);
if sp.len == 0 {
Str::new()
} else {
let mut out: Str = Str::new();
out.push_str(&bytes_to_str(pool_slice(p, idx)).unwrap_or_default());
out
}
}

/// Whether pooled grapheme `idx` is the bytes of `cluster`.
pub(crate) fn tg_pool_eq_str(p: &GraphemePool, idx: u64, cluster: &str) -> bool {
let raw: u64 = p.spans[idx as usize];
let off: u64 = raw >> 32;
let len: u64 = raw & 0xffff_ffff;
if len != cluster.len() as u64 {
false
} else {
let sb = cluster.as_bytes();
rt::bytes::eq(&(&p.bytes)[off as usize..(off + len) as usize], sb)
}
}

pub(crate) fn tg_pool_place_slot(slots: &mut Vec<u32>, h: u64, entry_plus_one: u32) {
let mask: u64 = slots.len() as u64 - 1;
{
let mut probe: u64 = h & mask;
loop {
if slots[probe as usize] == 0 {
slots[probe as usize] = entry_plus_one;
break;
} else {
{
probe = (probe + 1) & mask;
continue;
};
}
}
}
}

pub(crate) fn tg_pool_reindex(p: &mut GraphemePool, new_cap: u64) {
let mut fresh: Vec<u32> = vec![0; new_cap as usize];
let n: u64 = p.hashes.len() as u64;
for idx in 0..n {
tg_pool_place_slot(&mut fresh, p.hashes[idx as usize], (idx + 1) as u32);
}
p.slots = fresh;
}

pub(crate) fn tg_pool_insert_raw(p: &mut GraphemePool, h: u64, off: u64, len: u64) -> u32 {
let idx: u64 = p.spans.len() as u64;
if off > 0xffff_ffff || len > 0xffff_ffff || idx >= 0x7fff_ffff {
return 0xfffd;
}
p.spans.push((off << 32) | len);
p.hashes.push(h);
let count: u64 = idx + 1;
let scap: u64 = p.slots.len() as u64;
if count * 4 > scap * 3 {
tg_pool_reindex(p, if scap == 0 {
16
} else {
scap * 2
});
} else {
tg_pool_place_slot(&mut p.slots, h, count as u32);
}
GLYPH_POOL_BIT | idx as u32
}

/// Interns `cluster` in `p`, returning `GLYPH_POOL_BIT | idx`. Zero heap allocations on a hit.
/// Returned indices are invalidated or remapped by `compact_pool`, `maybe_compact_pool`, `resize`,
/// and amortized compaction during `diff`.
pub fn pool_intern(p: &mut GraphemePool, cluster: &str) -> u32 {
let cb = cluster.as_bytes();
let h: u64 = rt::hash::fnv1a(cb);
let scap: u64 = p.slots.len() as u64;
let found: u32 = if scap == 0 {
0xffff_ffff
} else {
let mask: u64 = scap - 1;
{
let mut probe: u64 = h & mask;
loop {
let slot: u32 = p.slots[probe as usize];
if slot == 0 {
break 0xffff_ffff;
} else {
let idx: u64 = (slot - 1) as u64;
if p.hashes[idx as usize] == h && tg_pool_eq_str(p, idx, cluster) {
break GLYPH_POOL_BIT | idx as u32;
} else {
{
probe = (probe + 1) & mask;
continue;
};
}
}
}
}
};
if found != 0xffff_ffff {
found
} else {
let off: u64 = p.bytes.len() as u64;
let clen = cluster.len() as u64;
if off > 0xffff_ffff || clen > 0xffff_ffff || off > 0xffff_ffff - clen || p.spans.len() >= 0x7fff_ffff {
return 0xfffd;
}
if clen > 0 {
buf_reserve(&mut p.bytes, clen);
rt::bytes::buf_copy(&mut p.bytes, off, cluster.as_bytes(), 0, clen);
}
tg_pool_insert_raw(p, h, off, clen)
}
}

pub(crate) fn tg_pool_copy_entry(old: &GraphemePool, old_idx: u64, fresh: &mut GraphemePool) -> u32 {
let raw: u64 = old.spans[old_idx as usize];
let old_off: u64 = raw >> 32;
let len: u64 = raw & 0xffff_ffff;
let h: u64 = old.hashes[old_idx as usize];
let new_off: u64 = fresh.bytes.len() as u64;
if len > 0 {
buf_reserve(&mut fresh.bytes, len);
let src = &old.bytes[old_off as usize..(old_off + len) as usize];
rt::bytes::buf_copy(&mut fresh.bytes, new_off, src, 0, len);
}
tg_pool_insert_raw(fresh, h, new_off, len)
}

/// Normalizes a stale pooled lane-`a` word: `width == 0` continuations clear their glyph to `0`
/// (matching `verify_invariants`), while `width >= 1` becomes 1-column `STALE_POOL_GLYPH` (`?`),
/// preserving `attr` and `flags`.
pub(crate) fn tg_sanitize_stale_word(a: u64) -> u64 {
let mask: u64 = GLYPH_MASK | (WIDTH_MASK << WIDTH_SHIFT);
if unpack_width(a) == 0 {
a & !mask
} else {
(a & !mask) | STALE_POOL_GLYPH as u64 | (1u64 << WIDTH_SHIFT)
}
}

/// Replaces a stale pooled cell: `width == 0` continuations clear their glyph to `0` keeping `bg`,
/// while `width >= 1` becomes 1-column `?`. For `width >= 2`, blanks any trailing `width == 0`
/// continuations on the same row (and any immediately preceding `width == 2` head when
/// `width == 3`) while preserving `bg`, so `verify_invariants` and cursor tracking stay exact.
pub(crate) fn tg_sanitize_stale_cell(lane_a: &mut Vec<u64>, lane_b: &mut Vec<u64>, cols: u64, i: u64, a: u64) {
let w: u8 = unpack_width(a);
lane_a[i as usize] = tg_sanitize_stale_word(a);
if w >= 2 && cols > 0 {
let row_start: u64 = (i / cols) * cols;
if w == 3 && i > row_start {
let prev: u64 = i - 1;
if unpack_width(lane_a[prev as usize]) == 2 {
lane_a[prev as usize] = BLANK_A;
if prev < lane_b.len() as u64 {
lane_b[prev as usize] = lane_b[prev as usize] & BACKGROUND_MASK;
}
}
}
let row_end: u64 = row_start + cols;
let lim: u64 = row_end.min((lane_a.len() as u64).min(lane_b.len() as u64));
let mut k: u64 = i + 1;
while k < lim && unpack_width(lane_a[k as usize]) == 0 {
lane_a[k as usize] = BLANK_A;
lane_b[k as usize] = lane_b[k as usize] & BACKGROUND_MASK;
k = k + 1;
}
}
}

pub(crate) fn tg_remap_lane(lane_a: &mut Vec<u64>, lane_b: &mut Vec<u64>, cols: u64, old: &GraphemePool, remap: &mut [u32], fresh: &mut GraphemePool) -> bool {
let total: u64 = lane_a.len() as u64;
let pool_n = remap.len() as u64;
let mut sanitized: bool = false;
for i in 0..total {
let a: u64 = lane_a[i as usize];
if a != INVALID_CELL_A {
let gl: u32 = unpack_glyph(a);
if is_pooled_glyph(gl) {
let idx: u64 = pooled_glyph_index(gl) as u64;
if idx < pool_n {
let mapped: u32 = if remap[idx as usize] != 0xffff_ffff {
remap[idx as usize]
} else {
let ng: u32 = tg_pool_copy_entry(old, idx, fresh);
remap[idx as usize] = ng;
ng
};
lane_a[i as usize] = (a & !GLYPH_MASK) | mapped as u64;
} else {
tg_sanitize_stale_cell(lane_a, lane_b, cols, i, a);
sanitized = true;
}
}
}
}
sanitized
}

pub(crate) fn tg_lane_has_pooled(lane: &Vec<u64>) -> bool {
let total: u64 = lane.len() as u64;
let pool_bit: u64 = GLYPH_POOL_BIT as u64;
for i in 0..total {
let a: u64 = lane[i as usize];
if a != INVALID_CELL_A && (a & pool_bit) != 0 {
return true;
}
}
false
}

pub(crate) fn tg_clear_stale_pool_lane(lane_a: &mut Vec<u64>, lane_b: &mut Vec<u64>, cols: u64) -> bool {
let total: u64 = lane_a.len() as u64;
let pool_bit: u64 = GLYPH_POOL_BIT as u64;
let mut sanitized: bool = false;
for i in 0..total {
let a: u64 = lane_a[i as usize];
if a != INVALID_CELL_A && (a & pool_bit) != 0 {
tg_sanitize_stale_cell(lane_a, lane_b, cols, i, a);
sanitized = true;
}
}
sanitized
}

/// Compacts `g.pool` to only the multi-scalar graphemes still referenced by `next_a` or `front_a`,
/// rewriting their pooled indices in place and replacing any stale pooled indices (`>= pool_len`)
/// with 1-column `?` (blanking trailing continuations of wide stale heads and refreshing
/// `front_hashes` when `front` changed) so later interns cannot alias them. Never called
/// automatically inside frame drawing.
pub fn compact_pool(g: &mut Grid) {
let n: u64 = pool_len(&g.pool);
let front_sanitized: bool = if n > 0 {
{
let remap = &mut rt::filled::<u32>(0xffff_ffff, n)[..];
let mut fresh: GraphemePool = new_pool();
let snap: GraphemePool = g.pool.clone();
let _ = { let cols = g.cols; tg_remap_lane(&mut g.next_a, &mut g.next_b, cols, &snap, remap, &mut fresh) };
let fs: bool = { let cols = g.cols; tg_remap_lane(&mut g.front_a, &mut g.front_b, cols, &snap, remap, &mut fresh) };
g.pool = fresh;
fs
}
} else {
let _ = { let cols = g.cols; tg_clear_stale_pool_lane(&mut g.next_a, &mut g.next_b, cols) };
{ let cols = g.cols; tg_clear_stale_pool_lane(&mut g.front_a, &mut g.front_b, cols) }
};
if front_sanitized && g.cols > 0 {
for r in 0..g.rows {
if g.front_a[(r * g.cols) as usize] != INVALID_CELL_A {
g.front_hashes[r as usize] = tg_row_hash_lanes(g, &g.front_a, &g.front_b, r);
}
}
}
}

pub(crate) fn tg_mark_live_lane(lane: &Vec<u64>, seen: &mut [bool], live: &mut u64, has_stale: &mut bool) {
let total: u64 = lane.len() as u64;
let n = seen.len() as u64;
for i in 0..total {
let a: u64 = lane[i as usize];
if a != INVALID_CELL_A {
let gl: u32 = unpack_glyph(a);
if is_pooled_glyph(gl) {
let idx: u64 = pooled_glyph_index(gl) as u64;
if idx >= n {
*has_stale = true;
} else if !seen[idx as usize] {
seen[idx as usize] = true;
*live += 1;
}
}
}
}
}

/// Compacts `g.pool` when total interned entries exceed `2 * live_entries` or any cell holds a
/// stale pooled index (`>= pool_len`).
pub(crate) fn tg_pool_should_compact(g: &Grid, check_bytes: bool) -> bool {
let n: u64 = pool_len(&g.pool);
if n == 0 {
return tg_lane_has_pooled(&g.next_a) || tg_lane_has_pooled(&g.front_a);
}
let total_b: u64 = g.pool.bytes.len() as u64;
{
let seen = &mut rt::filled::<bool>(false, n)[..];
let mut live: u64 = 0;
let mut has_stale: bool = false;
tg_mark_live_lane(&g.next_a, seen, &mut live, &mut has_stale);
tg_mark_live_lane(&g.front_a, seen, &mut live, &mut has_stale);
if has_stale || n > live * 2 {
return true;
}
if check_bytes && n > live {
let mut live_b: u64 = 0;
for idx in 0..n {
if seen[idx as usize] {
live_b = live_b + (g.pool.spans[idx as usize] & 0xffff_ffff);
}
}
return total_b > live_b * 2;
}
false
}
}

pub fn maybe_compact_pool(g: &mut Grid) {
if tg_pool_should_compact(g, false) {
compact_pool(g);
}
}

pub(crate) fn tg_maybe_amortized_compact(g: &mut Grid) {
let before_n: u64 = pool_len(&g.pool);
let before_b: u64 = g.pool.bytes.len() as u64;
if before_n <= g.pool.compact_spans && before_b <= g.pool.compact_bytes {
return;
}
if tg_pool_should_compact(g, true) {
compact_pool(g);
}
let after_n: u64 = pool_len(&g.pool);
let after_b: u64 = g.pool.bytes.len() as u64;
g.pool.compact_spans = (if after_n < before_n {
after_n * 2
} else {
before_n * 2
}).max(256);
g.pool.compact_bytes = (if after_b < before_b {
after_b * 2
} else {
before_b * 2
}).max(4096);
}

// --- Row hashes ---
// Row hashes: the identity of a rasterized row, for scroll detection.
// Four multiply chains run side by side over the row (cell `c` goes to chain `c % 4`), so the
// processor works on four cells at once instead of waiting on one chain of two multiplies a
// cell; the chains are folded together at the end.
#[inline]
pub(crate) fn row_mix(h: u64, word: u64) -> u64 {
(h ^ word).wrapping_mul(rt::hash::FNV_PRIME)
}

pub(crate) const ROW_SEED: u64 = rt::hash::FNV_BASIS;

/// One cell's lanes as one word; the color lane is multiplied so equal lanes do not cancel.
#[inline]
pub(crate) fn row_cell(a: u64, b: u64) -> u64 {
a ^ b.wrapping_mul(0x9e3779b97f4a7c15)
}

/// The four chains folded into one hash, in chain order.
pub(crate) fn row_fold(h0: u64, h1: u64, h2: u64, h3: u64) -> u64 {
row_mix(row_mix(row_mix(row_mix(ROW_SEED, h0), h1), h2), h3)
}

/// The hash of a row of `cols` blanks, as `row_hash` computes it.
pub(crate) fn blank_hash(cols: u64) -> u64 {
let w: u64 = row_cell(BLANK_A, BLANK_B);
let mut h0: u64 = ROW_SEED;
let mut h1: u64 = ROW_SEED;
let mut h2: u64 = ROW_SEED;
let mut h3: u64 = ROW_SEED;
for c in 0..cols {
if c & 3 == 0 {
h0 = row_mix(h0, w);
} else if c & 3 == 1 {
h1 = row_mix(h1, w);
} else if c & 3 == 2 {
h2 = row_mix(h2, w);
} else {
h3 = row_mix(h3, w);
}
}
row_fold(h0, h1, h2, h3)
}

/// Lane `a` as it is hashed: a pooled cluster by its text's hash, so pool numbering does not
/// show.
pub(crate) fn row_lane_a(g: &Grid, a: u64) -> u64 {
let gl: u32 = unpack_glyph(a);
if is_pooled_glyph(gl) {
// A pooled index the pool no longer holds hashes identically to `tg_sanitize_stale_word`
// (glyph `0` for `width == 0`, 1-column `?` for `width >= 1`) without reading past pool.
let idx: u64 = pooled_glyph_index(gl) as u64;
if idx >= pool_len(&g.pool) {
tg_sanitize_stale_word(a)
} else {
(a & !GLYPH_MASK) ^ row_mix(ROW_SEED, g.pool.hashes[idx as usize])
}
} else {
a
}
}

pub(crate) fn tg_row_hash_lanes(g: &Grid, lane_a: &Vec<u64>, lane_b: &Vec<u64>, row: u64) -> u64 {
let cols: u64 = g.cols;
let base = row * cols;
{
let na = slice_u64(lane_a, base, base + cols);
let nb = slice_u64(lane_b, base, base + cols);
if cols <= na.len() as u64 && cols <= nb.len() as u64 {
let whole: u64 = cols & !3;
let pool_bit: u64 = GLYPH_POOL_BIT as u64;
let h: [u64; 4] = {
let (mut c, mut h0, mut h1, mut h2, mut h3): (u64, u64, u64, u64, u64) = (0, ROW_SEED, ROW_SEED, ROW_SEED, ROW_SEED);
loop {
if c >= whole {
break [h0, h1, h2, h3];
}
let a0: u64 = na[c as usize];
let a1: u64 = na[(c + 1) as usize];
let a2: u64 = na[(c + 2) as usize];
let a3: u64 = na[(c + 3) as usize];
if ((a0 | a1 | a2 | a3) & pool_bit) == 0 {
{
(c, h0, h1, h2, h3) = (c + 4, row_mix(h0, row_cell(a0, nb[c as usize])), row_mix(h1, row_cell(a1, nb[(c + 1) as usize])), row_mix(h2, row_cell(a2, nb[(c + 2) as usize])), row_mix(h3, row_cell(a3, nb[(c + 3) as usize])));
continue;
};
} else {
{
(c, h0, h1, h2, h3) = (c + 4, row_mix(h0, row_cell(row_lane_a(g, a0), nb[c as usize])), row_mix(h1, row_cell(row_lane_a(g, a1), nb[(c + 1) as usize])), row_mix(h2, row_cell(row_lane_a(g, a2), nb[(c + 2) as usize])), row_mix(h3, row_cell(row_lane_a(g, a3), nb[(c + 3) as usize])));
continue;
};
}
}
};
let h0: u64 = if whole < cols {
row_mix(h[0], row_cell(row_lane_a(g, na[whole as usize]), nb[whole as usize]))
} else {
h[0]
};
let h1: u64 = if whole + 1 < cols {
row_mix(h[1], row_cell(row_lane_a(g, na[(whole + 1) as usize]), nb[(whole + 1) as usize]))
} else {
h[1]
};
let h2: u64 = if whole + 2 < cols {
row_mix(h[2], row_cell(row_lane_a(g, na[(whole + 2) as usize]), nb[(whole + 2) as usize]))
} else {
h[2]
};
row_fold(h0, h1, h2, h[3])
} else {
ROW_SEED
}
}
}

/// Identity of the rasterized row, independent of its position and pool numbering.
pub(crate) fn row_hash(g: &Grid, row: u64) -> u64 {
tg_row_hash_lanes(g, &g.next_a, &g.next_b, row)
}
