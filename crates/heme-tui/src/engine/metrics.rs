//! `pkg/tui/engine/metrics.blood`.
use crate::*;

pub(crate) const PROBE_INIT_CAP: u64 = 256;

pub(crate) const PROBE_MAX_CAP: u64 = 262144;

pub(crate) fn probe_key(is_wfh: bool, c: u64, alloc: u64, depth: u64) -> Option<u64> {
if c < (1u64 << 39u64) && alloc <= 65535 && depth < 128 {
let tag = if is_wfh {
1u64 << 63u64
} else {
0
};
Some(tag | (depth << 56u64) | (c << 16u64) | alloc)
} else {
None
}
}

pub(crate) fn probe_hash(k: u64) -> u64 {
let x = k ^ (k >> 30u64);
let y = x ^ (x >> 17u64) ^ (x << 13u64);
y ^ (y >> 23u64) ^ (y << 7u64)
}

pub(crate) fn probe_get(l: &Laid, key: u64) -> Option<u64> {
let cap = l.probe_keys.len() as u64;
if cap == 0 {
return None;
}
let mask = cap - 1;
let gen_ = l.probe_gen;
let mut slot = probe_hash(key) & mask;
for _step in 0..cap {
if l.probe_gens[slot as usize] != gen_ {
return None;
}
if l.probe_keys[slot as usize] == key {
return Some(l.probe_vals[slot as usize]);
}
slot = (slot + 1) & mask;
}
None
}

pub(crate) fn probe_grow(l: &mut Laid) {
let old_cap = l.probe_keys.len() as u64;
if old_cap >= PROBE_MAX_CAP {
return;
}
let new_cap = if old_cap == 0 {
PROBE_INIT_CAP
} else {
let doubled = old_cap * 2;
if doubled > PROBE_MAX_CAP {
PROBE_MAX_CAP
} else {
doubled
}
};
let mut new_keys: Vec<u64> = vec![0; new_cap as usize];
let mut new_vals: Vec<u64> = vec![0; new_cap as usize];
let mut new_gens: Vec<u32> = vec![0; new_cap as usize];
let mask = new_cap - 1;
let gen_ = l.probe_gen;
let mut kept = 0u64;
for i in 0..old_cap {
if l.probe_gens[i as usize] == gen_ {
let k = l.probe_keys[i as usize];
let v = l.probe_vals[i as usize];
let mut slot = probe_hash(k) & mask;
for _step in 0..new_cap {
if new_gens[slot as usize] != gen_ {
new_keys[slot as usize] = k;
new_vals[slot as usize] = v;
new_gens[slot as usize] = gen_;
kept += 1;
break;
}
slot = (slot + 1) & mask;
}
}
}
l.probe_keys = new_keys;
l.probe_vals = new_vals;
l.probe_gens = new_gens;
l.probe_len = kept;
}

pub(crate) fn probe_put(l: &mut Laid, key: u64, val: u64) {
let hash = probe_hash(key);
let gen_ = l.probe_gen;
let mut cap = l.probe_keys.len() as u64;
if cap > 0 {
let half = cap >> 1u64;
let mask = cap - 1;
let mut slot = hash & mask;
for _step in 0..cap {
if l.probe_gens[slot as usize] != gen_ {
if l.probe_len < half {
l.probe_keys[slot as usize] = key;
l.probe_vals[slot as usize] = val;
l.probe_gens[slot as usize] = gen_;
l.probe_len += 1;
return;
}
if cap >= PROBE_MAX_CAP {
return;
}
break;
}
if l.probe_keys[slot as usize] == key {
l.probe_vals[slot as usize] = val;
return;
}
slot = (slot + 1) & mask;
}
}
if cap >= PROBE_MAX_CAP {
return;
}
probe_grow(l);
cap = l.probe_keys.len() as u64;
if cap == 0 {
return;
}
let mask = cap - 1;
let mut slot = hash & mask;
for _step in 0..cap {
if l.probe_gens[slot as usize] != gen_ {
if cap >= PROBE_MAX_CAP && l.probe_len >= (cap >> 1u64) {
return;
}
l.probe_keys[slot as usize] = key;
l.probe_vals[slot as usize] = val;
l.probe_gens[slot as usize] = gen_;
l.probe_len += 1;
return;
}
if l.probe_keys[slot as usize] == key {
l.probe_vals[slot as usize] = val;
return;
}
slot = (slot + 1) & mask;
}
}

/// Converts a `u64` intermediate to `u16` by saturating at `65535`.
pub(crate) fn layout_to_u16(v: u64) -> u16 {
if v > 65535 {
65535
} else {
v as u16
}
}

/// Clamps `v` into `minv..=maxv`, tolerating malformed bounds where `minv > maxv`.
pub(crate) fn clamp_axis(v: u64, minv: u64, maxv: u64) -> u64 {
let lo = if minv > 65535 {
65535u64
} else {
minv
};
let hi0 = if maxv > 65535 {
65535u64
} else {
maxv
};
let hi = if hi0 < lo {
lo
} else {
hi0
};
if v < lo {
lo
} else if v > hi {
hi
} else {
v
}
}

/// Returns `(top, right, bottom, left)` total chrome (border + padding) of node `i`, in cells.
pub(crate) fn layout_insets(d: &Decl, i: u64) -> (u64, u64, u64, u64) {
let (pt, pr, pb, pl) = d.node_pad_sides(i);
if matches!(d.kind[i as usize], NodeKind::Divider | NodeKind::DividerV) {
return (pt as u64, pr as u64, pb as u64, pl as u64);
}
let st = d.style[i as usize];
let (bt, br, bb, bl) = border_insets(st.border);
(bt as u64 + pt as u64, br as u64 + pr as u64, bb as u64 + pb as u64, bl as u64 + pl as u64)
}

/// Whether `kind` is a container that stretches across an `ALIGN_STRETCH` cross axis.
pub(crate) fn is_container(kind: NodeKind) -> bool {
matches!(kind, NodeKind::Box | NodeKind::Row | NodeKind::Col | NodeKind::Scroll)
}

/// Returns `true` when `from <= to <= bytes.len` and every byte in `bytes[from..to]` is
/// printable single-cell ASCII (`0x20..=0x7e`).
pub fn tui_is_printable_ascii(bytes: &[u8], from: u64, to: u64) -> bool {
if to > bytes.len() as u64 || from > to {
return false;
}
let mut p = from;
if to.wrapping_sub(p) >= 32 {
let lo = U8x32::splat(0x20);
let hi = U8x32::splat(0x7f);
let lim32 = to.wrapping_sub(32);
while p <= lim32 {
let v = U8x32::load(bytes, p as usize);
if (v.lt(lo).bitmask() | v.ge(hi).bitmask()) != 0 {
return false;
}
p = p.wrapping_add(32);
}
}
while p < to {
let b = bytes[p as usize];
if b < 0x20 || b > 0x7e {
return false;
}
p = p.wrapping_add(1);
}
true
}

/// Clamped byte range `start..end` of node `i`'s text slice inside `d.text`.
pub(crate) fn text_bounds(d: &Decl, i: u64) -> (u64, u64) {
let total = d.text.len() as u64;
let raw_start = d.text_off[i as usize] as u64;
let start = if raw_start > total {
total
} else {
raw_start
};
let raw_end = raw_start + d.text_len[i as usize] as u64;
let end = if raw_end > total {
total
} else if raw_end < start {
start
} else {
raw_end
};
(start, end)
}

/// Returns `(contiguous, start, end)` covering all spans of `RichText` node `i` inside `d.text`.
/// Nodes built via `View.open_rich`/`View.span` are always contiguous.
pub fn tui_rich_text_span(d: &Decl, i: u64) -> (bool, u64, u64) {
let total_t = d.text.len() as u64;
let sp0 = d.span_off[i as usize] as u64;
let spn = d.span_len[i as usize] as u64;
let total_sp = d.spans.len() as u64;
let sp_end = if sp0 > total_sp {
total_sp
} else if spn > total_sp - sp0 {
total_sp
} else {
sp0 + spn
};
let mut has_any = false;
let mut first = 0u64;
let mut prev = 0u64;
for k in sp0..sp_end {
let sp = d.spans[k as usize];
let so = sp.off as u64;
let so_cl = if so > total_t {
total_t
} else {
so
};
let sl = sp.len as u64;
let se_cl = if sl > total_t - so_cl {
total_t
} else {
so_cl + sl
};
if !has_any {
has_any = true;
first = so_cl;
prev = se_cl;
} else if so_cl == prev {
prev = se_cl;
} else {
return (false, 0, 0);
}
}
(true, first, prev)
}

/// Single-line intrinsic measurement of `s[start..end]`: `(max line cols, line count)`.
pub(crate) fn range_metrics(s: &str, start: u64, end: u64, wm: heme_ui_tokens::WidthMethod) -> (u64, u64) {
let lim = if end > s.len() as u64 {
s.len() as u64
} else {
end
};
let from = if start > lim {
lim
} else {
start
};
let bytes = s.as_bytes();
if tui_is_printable_ascii(bytes, from, lim) {
return (lim - from, 1);
}
let mut maxw = 0u64;
let mut lines = 0u64;
{
let mut at: u64 = from;
loop {
let (le0, nl) = line_bounds(s, at, lim);
let w = heme_ui_tokens::str_width_range_with(s, at, le0, wm, 0);
if w > maxw {
maxw = w;
}
lines += 1;
if nl >= lim {
break;
} else {
{
at = nl + 1;
continue;
};
}
}
}
(maxw, if lines == 0 {
1
} else {
lines
})
}

/// Wrapped line count of `s[start..end]` at `width` text cells, using `ui.tokens.wrap_break_with`.
/// Returns `0` when `width == 0` because zero-width text cannot paint any cells.
pub(crate) fn range_wrapped_height(s: &str, start: u64, end: u64, width: u64, wm: heme_ui_tokens::WidthMethod) -> u64 {
if width == 0 {
return 0;
}
let lim = if end > s.len() as u64 {
s.len() as u64
} else {
end
};
let from = if start > lim {
lim
} else {
start
};
let mut lines = 0u64;
{
let mut at: u64 = from;
loop {
let (pe0, nl) = line_bounds(s, at, lim);
if at >= pe0 {
lines += 1;
} else {
let mut cur = at;
loop {
let b = heme_ui_tokens::wrap_break_with(s, cur, pe0, width, wm);
lines += 1;
if b.next >= pe0 || b.next <= cur {
break;
} else {
cur = b.next;
}
}
}
if nl >= lim {
break;
} else {
{
at = nl + 1;
continue;
};
}
}
}
if lines == 0 {
1
} else {
lines
}
}

pub(crate) fn text_metrics(d: &Decl, i: u64, wm: heme_ui_tokens::WidthMethod) -> (u64, u64) {
let (start, end) = text_bounds(d, i);
range_metrics(&d.text, start, end, wm)
}

pub(crate) fn wrapped_height(d: &Decl, i: u64, width: u64, wm: heme_ui_tokens::WidthMethod) -> u64 {
let (start, end) = text_bounds(d, i);
range_wrapped_height(&d.text, start, end, width, wm)
}

pub(crate) fn rich_wrapped_height(d: &Decl, i: u64, width: u64, wm: heme_ui_tokens::WidthMethod) -> u64 {
if width == 0 {
return 0;
}
let (contig, start, end) = tui_rich_text_span(d, i);
if contig {
range_wrapped_height(&d.text, start, end, width, wm)
} else {
1
}
}

pub(crate) fn row_has_width_dependent_child(d: &Decl, first: u32) -> bool {
let mut ch_i = first;
while ch_i != NO_NODE {
let cu = ch_i as u64;
let k = d.kind[cu as usize];
if !matches!(k, NodeKind::Overlay) && matches!(d.h[cu as usize], Sizing::Hug) {
if matches!(k, NodeKind::Text | NodeKind::RichText) && (d.style[cu as usize].flags & SFLAG_WRAP) != 0 {
return true;
}
if matches!(k, NodeKind::Box | NodeKind::Row | NodeKind::Col | NodeKind::Scroll) {
return true;
}
}
ch_i = d.next_sibling[cu as usize];
}
false
}

pub(crate) fn row_has_w_dep(d: &Decl, l: &Laid, first: u32) -> bool {
let mut ch_i = first;
while ch_i != NO_NODE {
let cu = ch_i as u64;
if !matches!(d.kind[cu as usize], NodeKind::Overlay) && matches!(d.w[cu as usize], Sizing::Hug) && has_w_dep_h(l, cu) {
return true;
}
ch_i = d.next_sibling[cu as usize];
}
false
}

/// Returns `(content_end, nl_pos)` for the line starting at `start` within `text[..limit]`.
/// Strips a single `'\\r'` only when immediately followed by `'\\n'` inside `limit`, matching
/// `ui.tokens.next_wrapped_line` so bare trailing `'\\r'` at EOF stays intact.
pub fn line_bounds(text: &str, start: u64, limit: u64) -> (u64, u64) {
let lim = if limit > text.len() as u64 {
text.len() as u64
} else {
limit
};
let p = if start > lim {
lim
} else {
start
};
let bs = text.as_bytes();
let nl = rt::bytes::find_byte(bs, p, lim, 10);
let ce = if nl < lim && nl > p && bs[(nl - 1) as usize] == b'\r' {
nl - 1
} else {
nl
};
(ce, nl)
}

/// Lowercases an ASCII scalar, leaving other scalars unchanged.
#[inline]
pub fn lower_ascii(c: u32) -> u32 {
if c >= b'A' as u32 && c <= b'Z' as u32 {
c + 32
} else {
c
}
}
