//! `apps/bbat/render/lines.blood`.
use crate::*;

/// `true` when `src[from..to]` is nothing but ASCII spaces and tabs: no pixels, no background,
/// so a foreground color already selected renders exactly the same across them.
#[inline(always)]
pub(crate) fn is_ascii_hspace(src: &[u8], from: u64, to: u64) -> bool {
let mut i: u64 = from;
while i < to {
let b: u8 = src[i as usize];
if b != b' ' && b != b'\t' {
return false;
}
i = i.wrapping_add(1);
}
true
}

pub(crate) fn scratch_flush(dst: &mut [u8], at: &mut u64, out: &mut Bytes) {
if *at > 0 {
rt::push_bytes(out, &dst[..*at as usize]);
*at = 0;
}
}

/// Cold exact copy / spill helper for chunks `> 32` bytes or within 31 bytes of buffer/EOF end.
/// Returns the updated scratch cursor so callers keep `sat` in a register.
#[cold]
pub(crate) fn scratch_push_slow(dst: &mut [u8], at: u64, out: &mut Bytes, src: &[u8], from: u64, count: u64) -> u64 {
let cap: u64 = dst.len() as u64;
let mut sat: u64 = at;
if count > cap - sat {
if sat > 0 {
rt::push_bytes(out, &dst[..sat as usize]);
sat = 0;
}
if count > cap {
rt::push_bytes(out, &src[from as usize..(from + count) as usize]);
return 0;
}
}
if count > 0 {
let _ = copy_into(&mut dst[sat as usize..(sat + count) as usize], &src[from as usize..(from + count) as usize]);
}
sat + count
}

/// Branchless 32-byte wild copy from a padded 32-byte slot; caller ensures `off + 32 <= src.len()`.
#[inline(always)]
pub(crate) fn scratch_put_slot32(dst: &mut [u8], at: u64, out: &mut Bytes, src: &[u8], off: u64, count: u64) -> u64 {
let dlen: u64 = dst.len() as u64;
if at <= dlen && 32 <= dlen.wrapping_sub(at) && off <= src.len() as u64 && 32 <= (src.len() as u64).wrapping_sub(off) {
U8x32::load(src, off as usize).store(dst, at as usize);
return at.wrapping_add(count);
}
scratch_push_slow(dst, at, out, src, off, count)
}

/// Copy `count <= 64` bytes from a padded 64-byte buffer into `dst[at..]`.
#[inline(always)]
pub(crate) fn scratch_put_slot64(dst: &mut [u8], at: u64, out: &mut Bytes, src: &[u8], count: u64) -> u64 {
let dlen: u64 = dst.len() as u64;
if count <= 32 && at <= dlen && 32 <= dlen.wrapping_sub(at) && 32 <= src.len() {
U8x32::load(src, 0).store(dst, at as usize);
return at.wrapping_add(count);
}
if at <= dlen && 64 <= dlen.wrapping_sub(at) && 64 <= src.len() {
U8x32::load(src, 0).store(dst, at as usize);
U8x32::load(src, 32).store(dst, at.wrapping_add(32) as usize);
return at.wrapping_add(count);
}
scratch_push_slow(dst, at, out, src, 0, count)
}

/// Copy `src[from..from + count]` via one 32-byte wild store whenever `count <= 32` and both
/// slices have at least 32 bytes remaining (the common case when `src` is the file-tail window).
#[inline(always)]
pub(crate) fn scratch_push(dst: &mut [u8], at: u64, out: &mut Bytes, src: &[u8], from: u64, count: u64) -> u64 {
let dlen: u64 = dst.len() as u64;
let slen: u64 = src.len() as u64;
if count <= 32 && at <= dlen && 32 <= dlen.wrapping_sub(at) && from <= slen && 32 <= slen.wrapping_sub(from) {
U8x32::load(src, from as usize).store(dst, at as usize);
return at.wrapping_add(count);
}
scratch_push_slow(dst, at, out, src, from, count)
}

#[inline(always)]
pub(crate) fn scratch_push_reset(dst: &mut [u8], at: u64, out: &mut Bytes) -> u64 {
let dlen: u64 = dst.len() as u64;
if at <= dlen && 4 <= dlen.wrapping_sub(at) {
store_u32_le(dst, at, 0x6d305b1b);
return at.wrapping_add(4);
}
scratch_push_slow(dst, at, out, b"\x1b[0m", 0, 4)
}

#[inline(always)]
pub(crate) fn scratch_push_nl(dst: &mut [u8], at: u64, out: &mut Bytes) -> u64 {
if at < dst.len() as u64 {
dst[at as usize] = b'\n';
return at.wrapping_add(1);
}
scratch_push_slow(dst, at, out, b"\n", 0, 1)
}

/// Pre-baked gutter escapes, per-file wrap flags, and incremental ASCII line-number buffer.
#[derive(Debug)]
pub(crate) struct PanelCache {
pub(crate) open: [u8; 32],
pub(crate) open_len: u64,
pub(crate) mid: [u8; 64],
pub(crate) mid_len: u64,
pub(crate) cont: [u8; 64],
pub(crate) cont_len: u64,
pub(crate) num: [u8; 32],
pub(crate) num_width: u64,
pub(crate) num_cur: u64,
pub(crate) content: u64,
pub(crate) tabw: u64,
pub(crate) row_start: u64,
pub(crate) lang: Lang,
pub(crate) can_wrap: bool,
pub(crate) file_has_tab: bool,
pub(crate) force_nl: bool,
pub(crate) end_reset: bool,
pub(crate) is_plain: bool,
}

pub(crate) fn panel_cache_build(opts: RenderOpts, geom: PanelGeom, sgr: &ThemeSgr, can_wrap: bool, file_has_tab: bool) -> PanelCache {
let colored: bool = opts.color_enabled;
let mut pc = PanelCache { content: geom.content, tabw: render_tab_width(opts), row_start: render_row_start(opts, geom), lang: opts.lang, can_wrap, file_has_tab, force_nl: render_style_decorates(opts.style), end_reset: colored && geom.width > 0, is_plain: !colored || matches!(opts.lang, Lang::Plaintext), open: [0u8; 32], open_len: 0, mid: [0u8; 64], mid_len: 0, cont: [0u8; 64], cont_len: 0, num: [0u8; 32], num_width: 0, num_cur: 0 };
if geom.width == 0 {
return pc;
}
let mut mp: u64 = 0;
let rst: [u8; 4] = *b"\x1b[0m";
if colored {
let ln: u64 = sgr.ln_len as u64;
for k in 0..ln {
pc.open[k as usize] = sgr.ln_bytes[k as usize];
}
pc.open_len = ln;
for k in 0..4u64 {
pc.mid[mp as usize] = rst[k as usize];
mp += 1;
}
}
let mut cp: u64 = 0;
for _k in 0..geom.width {
pc.cont[cp as usize] = b' ';
cp += 1;
}
if geom.grid {
if colored {
let gn: u64 = sgr.gut_len as u64;
for k in 0..gn {
pc.mid[mp as usize] = sgr.gut_bytes[k as usize];
mp += 1;
pc.cont[cp as usize] = sgr.gut_bytes[k as usize];
cp += 1;
}
}
for k in 0..3u64 {
pc.mid[mp as usize] = GLYPH_V[k as usize];
mp += 1;
pc.cont[cp as usize] = GLYPH_V[k as usize];
cp += 1;
}
if colored {
for k in 0..4u64 {
pc.mid[mp as usize] = rst[k as usize];
mp += 1;
pc.cont[cp as usize] = rst[k as usize];
cp += 1;
}
}
pc.mid[mp as usize] = b' ';
mp += 1;
pc.cont[cp as usize] = b' ';
cp += 1;
}
pc.mid_len = mp;
pc.cont_len = cp;
pc.num_width = geom.number_width;
pc
}

#[cold]
pub(crate) fn panel_fmt_line_no_full(pc: &mut PanelCache, width: u64, line_no: u64) {
let mut v: u64 = line_no;
let mut i: u64 = width;
while i > 0 {
i -= 1;
pc.num[i as usize] = (v % 10) as u8 + b'0';
v = v / 10;
if v == 0 {
break;
}
}
while i > 0 {
i -= 1;
pc.num[i as usize] = b' ';
}
pc.num[width as usize] = b' ';
}

#[inline(always)]
pub(crate) fn panel_push_prefix(pc: &mut PanelCache, line_no: u64, dst: &mut [u8], at: u64, out: &mut Bytes) -> u64 {
let mut sat: u64 = at;
if pc.open_len > 0 {
sat = scratch_put_slot32(dst, sat, out, &pc.open, 0, pc.open_len);
}
let w: u64 = pc.num_width;
if w > 0 {
if pc.num_cur > 0 && line_no == pc.num_cur.wrapping_add(1) {
pc.num_cur = line_no;
let mut d: u64 = w.wrapping_sub(1);
let b: u8 = pc.num[d as usize];
if b < b'9' {
pc.num[d as usize] = b.wrapping_add(1);
} else {
pc.num[d as usize] = b'0';
let mut done: bool = false;
while d > 0 {
d = d.wrapping_sub(1);
let c: u8 = pc.num[d as usize];
if c == b' ' {
pc.num[d as usize] = b'1';
done = true;
break;
}
if c < b'9' {
pc.num[d as usize] = c.wrapping_add(1);
done = true;
break;
}
pc.num[d as usize] = b'0';
}
if !done {
panel_fmt_line_no_full(pc, w, line_no);
}
}
} else {
pc.num_cur = line_no;
panel_fmt_line_no_full(pc, w, line_no);
}
sat = scratch_put_slot32(dst, sat, out, &pc.num, 0, w.wrapping_add(1));
}
if pc.mid_len > 0 {
sat = scratch_put_slot64(dst, sat, out, &pc.mid, pc.mid_len);
}
sat
}

/// Emit `src[from..to]` (escape-free, tab-free, unhighlighted) straight into `dst[at..]`,
/// returning the live `TokenKind` index (`255` when none is open). `src` may extend past `to`
/// (e.g. to EOF) so short spans copy with a single 32-byte wild store.
pub(crate) fn render_emit_spans_fast(out: &mut Bytes, dst: &mut [u8], at: &mut u64, src: &[u8], from: u64, to: u64, sgr: &ThemeSgr, spans: &[TokenSpan], span_idx: &mut u64, cur_init: u64) -> u64 {
let mut sat: u64 = *at;
let nspans: u64 = spans.len() as u64;
let sgr_bytes: &[u8] = &sgr.bytes;
let ul_mask: u32 = sgr.underline_mask;
let mut prev: u64 = from;
let mut cur_idx: u64 = cur_init;
let mut i: u64 = *span_idx;
while i < nspans {
let sp: TokenSpan = spans[i as usize];
let send: u64 = sp.end as u64;
if send <= from {
i = i.wrapping_add(1);
continue;
}
let end: u64 = if send < to {
send
} else {
to
};
if end > prev {
let kidx: u64 = if sp.kidx < 21 {
sp.kidx as u64
} else {
0
};
if cur_idx != 255 {
if kidx == 0 && (ul_mask & 1u32.wrapping_shl(cur_idx as u32)) == 0 && is_ascii_hspace(src, prev, end) {
sat = scratch_push(dst, sat, out, src, prev, end.wrapping_sub(prev));
prev = end;
if send <= to {
i = i.wrapping_add(1);
}
if send >= to {
break;
}
continue;
}
if sgr.color_id[kidx as usize] == sgr.color_id[cur_idx as usize] {
if kidx == 0 {
cur_idx = 0;
}
} else if kidx == 0 {
sat = scratch_push_reset(dst, sat, out);
cur_idx = 255;
} else {
sat = scratch_put_slot32(dst, sat, out, sgr_bytes, kidx << 5, sgr.len[kidx as usize] as u64);
cur_idx = kidx;
}
} else if kidx != 0 {
sat = scratch_put_slot32(dst, sat, out, sgr_bytes, kidx << 5, sgr.len[kidx as usize] as u64);
cur_idx = kidx;
}
sat = scratch_push(dst, sat, out, src, prev, end.wrapping_sub(prev));
prev = end;
}
if send <= to {
i = i.wrapping_add(1);
}
if send >= to {
break;
}
}
if prev < to {
if cur_idx != 255 && !((ul_mask & 1u32.wrapping_shl(cur_idx as u32)) == 0 && is_ascii_hspace(src, prev, to)) {
if sgr.color_id[0] == sgr.color_id[cur_idx as usize] {
cur_idx = 0;
} else {
sat = scratch_push_reset(dst, sat, out);
cur_idx = 255;
}
}
sat = scratch_push(dst, sat, out, src, prev, to.wrapping_sub(prev));
}
*at = sat;
*span_idx = i;
cur_idx
}

/// Paint a token, keeping the current escape across adjacent spans of the same color.
/// `None` means the terminal's own foreground, distinct from the theme's plain color.
#[inline]
pub(crate) fn render_emit_run(out: &mut Bytes, src: &[u8], from: u64, to: u64, opts: RenderOpts, sgr: &ThemeSgr, kind: TokenKind, is_hl: bool, open: Option<TokenKind>, col: &mut u64, has_tab: bool) -> Option<TokenKind> {
let mut cur: Option<TokenKind> = open;
if is_hl {
let same: bool = matches!(open, Some(prev) if token_kind_eq(prev, kind));
if !same {
push_baked_token_hl(out, sgr, kind);
cur = Some(kind);
}
} else if let Some(prev) = open {
let idx: u64 = token_kind_idx(prev);
// Keep the foreground across invisible spacing. Underlined spaces are visible.
if matches!(kind, TokenKind::Plain) && !opts.show_all && !sgr.has_underline[idx as usize] && is_ascii_hspace(src, from, to) {
render_push_content(out, src, from, to, opts, col, has_tab);
return open;
}
if sgr.color_id[token_kind_idx(kind) as usize] == sgr.color_id[idx as usize] {
if matches!(kind, TokenKind::Plain) {
cur = Some(TokenKind::Plain);
}
} else if matches!(kind, TokenKind::Plain) {
push_sgr_reset(out);
cur = None;
} else {
push_baked_token(out, sgr, kind);
cur = Some(kind);
}
} else if !matches!(kind, TokenKind::Plain) {
push_baked_token(out, sgr, kind);
cur = Some(kind);
}
render_push_content(out, src, from, to, opts, col, has_tab);
cur
}

/// Emit `src[from..to]` span by span, clipped to that slice, with the bytes no span claims left
/// plain. `span_idx` advances monotonically across wrap segments so each span is visited O(1) times
/// across the entire line. `cur` is the kind whose escape is live (`None` when none) and is the
/// answer too.
pub(crate) fn render_emit_spans(out: &mut Bytes, src: &[u8], from: u64, to: u64, opts: RenderOpts, sgr: &ThemeSgr, spans: &[TokenSpan], span_idx: &mut u64, is_hl: bool, open: Option<TokenKind>, may_have_esc: bool, has_tab: bool) -> Option<TokenKind> {
let mut cur: Option<TokenKind> = open;
let mut prev: u64 = from;
let mut col: u64 = 0;
let nspans: u64 = spans.len() as u64;
// A lexer can split a retained control sequence across several tokens. Never
// insert a color change inside it or count its later fragments as text.
let mut esc: u64 = if !may_have_esc || opts.show_all {
to
} else {
heme_ansi::find_control(src, from, to)
};
while *span_idx < nspans {
let sp: TokenSpan = spans[*span_idx as usize];
let send: u64 = sp.end as u64;
if send <= from {
*span_idx += 1;
continue;
}
let mut end: u64 = if send < to {
send
} else {
to
};
while esc < end {
let after = heme_ansi::sequence_end(src, esc);
if after > end {
end = after;
}
esc = heme_ansi::find_control(src, after, to);
}
if end > prev {
cur = render_emit_run(out, src, prev, end, opts, sgr, sp.kind, is_hl, cur, &mut col, has_tab);
prev = end;
}
if send <= to {
*span_idx += 1;
}
if send >= to {
break;
}
}
if prev < to {
cur = render_emit_run(out, src, prev, to, opts, sgr, TokenKind::Plain, is_hl, cur, &mut col, has_tab);
}
cur
}

/// Emit one physical row: panel prefix, styled content, then optional highlight padding, reset and
/// end-of-line. `is_last` distinguishes the final wrap segment from its continuations; `carry` is
/// the token kind the previous segment left open (`None` when none), so a wrap never leaks an SGR
/// across the line break: the row ends with a reset and the next row re-opens the span after its
/// panel. Returns the kind still open at the end of this row (when `is_last`, only `.is_some()` is guaranteed).
pub(crate) fn render_segment(src: &[u8], from: u64, to: u64, line_no: u64, is_first: bool, is_last: bool, had_nl: bool, pad: u64, carry: Option<TokenKind>, opts: RenderOpts, sgr: &ThemeSgr, geom: PanelGeom, changes: &[ChangeKind], spans: &[TokenSpan], span_idx: &mut u64, is_hl: bool, may_have_esc: bool, out: &mut Bytes, dst: &mut [u8]) -> Option<TokenKind> {
if is_first {
render_panel_prefix(out, opts, geom, line_no, changes);
} else {
render_continuation(out, opts, geom);
}
let mut open_kind: Option<TokenKind> = carry;
if opts.color_enabled {
// A wrapped row re-opens the color the previous one closed, after its own panel.
if let Some(kind) = carry {
if is_hl {
push_baked_token_hl(out, sgr, kind);
} else {
push_baked_token(out, sgr, kind);
}
}
let has_tab: bool = !opts.show_all && opts.tabs > 0 && rt::bytes::find_byte(src, from, to, b'\t') < to;
if !opts.show_all && !is_hl && (!may_have_esc || matches!(opts.lang, Lang::Plaintext)) && !has_tab && is_last && from == 0 && to == src.len() as u64 && carry.is_none() {
let mut sat: u64 = 0;
let mut si: u64 = *span_idx;
if render_emit_spans_fast(out, dst, &mut sat, src, 0, src.len() as u64, sgr, spans, &mut si, 255) != 255 {
open_kind = Some(TokenKind::Plain);
}
*span_idx = si;
scratch_flush(dst, &mut sat, out);
} else {
open_kind = render_emit_spans(out, src, from, to, opts, sgr, spans, span_idx, is_hl, open_kind, may_have_esc, has_tab);
}
} else {
let mut col: u64 = 0;
let has_tab: bool = !opts.show_all && opts.tabs > 0 && rt::bytes::find_byte(src, from, to, b'\t') < to;
render_push_content(out, src, from, to, opts, &mut col, has_tab);
}
if !is_last {
if opts.color_enabled && open_kind.is_some() {
push_sgr_reset(out);
}
rt::push_byte(out, b'\n');
return open_kind;
}
if is_hl && opts.color_enabled && pad > 0 {
push_sgr_bg(out, opts.palette.highlight_bg, opts.color_depth);
render_spaces(out, pad);
}
// Whatever the panel, a color or the highlight padding left open is closed here, so every
// physical row is SGR-balanced; a decorated row also closes a panel that balanced itself.
if opts.color_enabled && (open_kind.is_some() || geom.width > 0 || (is_hl && pad > 0)) {
push_sgr_reset(out);
}
if had_nl && opts.show_all {
if matches!(opts.show_all_notation, ShowAllNotation::Caret) {
rt::push_byte(out, b'^');
rt::push_byte(out, b'J');
} else {
rt::push_bytes(out, &GLYPH_LF);
}
}
// A decorated row is always terminated; `--style=plain` with `--decorations=always` copies the
// input's own line endings, so an unterminated last line stays unterminated.
if had_nl || (opts.deco_enabled && render_style_decorates(opts.style)) {
rt::push_byte(out, b'\n');
}
open_kind
}

/// Lex, wrap and paint one normalized input row. `src` is printed whole; `lex_src` is the same
/// row without a trailing carriage return, which only a lexer would mistake for syntax.
pub(crate) fn render_line(src: &[u8], lex_src: &[u8], line_no: u64, had_nl: bool, opts: RenderOpts, sgr: &ThemeSgr, geom: PanelGeom, changes: &[ChangeKind], is_hl: bool, may_have_esc: bool, out: &mut Bytes, dst: &mut [u8], spans: &mut Vec<TokenSpan>, lex: &mut LexState) {
spans.clear();
let n: u64 = src.len() as u64;
if opts.color_enabled && !matches!(opts.lang, Lang::Plaintext) {
lex_line(opts.lang, lex_src, lex, spans);
} else if opts.color_enabled {
push_span(spans, n, TokenKind::Plain);
}
let tabw: u64 = render_tab_width(opts);
let base: u64 = render_row_start(opts, geom);
let caret: bool = matches!(opts.show_all_notation, ShowAllNotation::Caret);
let can_wrap: bool = render_wrap_enabled(opts) && geom.content >= 4;
let first_end: u64 = if can_wrap {
render_wrap_end_fast(src, 0, geom.content, tabw, opts.show_all, caret, base)
} else {
n
};
let wrap_on: bool = first_end < n;
let line_width: u64 = if is_hl && opts.color_enabled && !wrap_on {
render_width(src, tabw, opts.show_all, caret, base)
} else {
0
};
let pad: u64 = if is_hl && geom.content > line_width {
geom.content - line_width
} else {
0
};
let mut span_idx: u64 = 0;
if !wrap_on {
let _open: Option<TokenKind> = render_segment(src, 0, n, line_no, true, true, had_nl, pad, None, opts, sgr, geom, changes, spans, &mut span_idx, is_hl, may_have_esc, out, dst);
return;
}
let mut start: u64 = 0;
let mut first: bool = true;
let mut carry: Option<TokenKind> = None;
while start < n {
let end: u64 = if first {
first_end
} else {
render_wrap_end_fast(src, start, geom.content, tabw, opts.show_all, caret, base)
};
let last: bool = end >= n;
// `-H` pads the last physical row out to the content width, as `bat` does.
let last_pad: u64 = if last && is_hl && opts.color_enabled {
let shown: u64 = render_width(&src[start as usize..n as usize], tabw, opts.show_all, caret, base);
if geom.content > shown {
geom.content - shown
} else {
0
}
} else {
0
};
carry = render_segment(src, start, end, line_no, first, last, had_nl, last_pad, carry, opts, sgr, geom, changes, spans, &mut span_idx, is_hl, may_have_esc, out, dst);
first = false;
start = end;
}
}

/// Render one colored, undecorated, unwrapped row: lex, one pass of baked escapes over the
/// spans, a reset only when a color is still open, and the row's own newline. No panel, highlight,
/// width, wrap or tab work happens here at all, which is the whole cost of `--color=always
/// --plain` and of a colored pipe run.
pub(crate) fn render_line_fast_plain(src: &[u8], src_win: &[u8], lex_src: &[u8], had_nl: bool, opts: RenderOpts, sgr: &ThemeSgr, may_have_esc: bool, out: &mut Bytes, dst: &mut [u8], sat: &mut u64, spans: &mut Vec<TokenSpan>, lex: &mut LexState) {
let n: u64 = src.len() as u64;
if matches!(opts.lang, Lang::Plaintext) {
*sat = scratch_push(dst, *sat, out, src_win, 0, n);
if had_nl {
*sat = scratch_push_nl(dst, *sat, out);
}
return;
}
lex_line(opts.lang, lex_src, lex, spans);
if !may_have_esc {
let mut si: u64 = 0;
let mut at: u64 = *sat;
let cur: u64 = render_emit_spans_fast(out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255);
if cur != 255 {
at = scratch_push_reset(dst, at, out);
}
if had_nl {
at = scratch_push_nl(dst, at, out);
}
*sat = at;
return;
}
scratch_flush(dst, sat, out);
let mut span_idx: u64 = 0;
let cur: Option<TokenKind> = render_emit_spans(out, src, 0, n, opts, sgr, spans, &mut span_idx, false, None, true, false);
if cur.is_some() {
push_sgr_reset(out);
}
if had_nl {
rt::push_byte(out, b'\n');
}
}

/// Render one colored, decorated, highlight-free, tab-free, escape-free, diff-marker-free row
/// straight into `dst[sat..]` using pre-baked panel escapes and incremental ASCII line numbers.
pub(crate) fn render_line_fast_deco(src: &[u8], src_win: &[u8], lex_src: &[u8], line_no: u64, had_nl: bool, sgr: &ThemeSgr, pc: &mut PanelCache, out: &mut Bytes, dst: &mut [u8], sat: &mut u64, spans: &mut Vec<TokenSpan>, lex: &mut LexState) {
let n: u64 = src.len() as u64;
let is_plain: bool = pc.is_plain;
if !is_plain {
lex_line(pc.lang, lex_src, lex, spans);
}
let first_end: u64 = if !pc.can_wrap || (!pc.file_has_tab && n <= pc.content) {
n
} else {
render_wrap_end_fast(src, 0, pc.content, pc.tabw, false, false, pc.row_start)
};
let mut at: u64 = panel_push_prefix(pc, line_no, dst, *sat, out);
let mut si: u64 = 0;
if first_end >= n {
let cur: u64 = if is_plain {
at = scratch_push(dst, at, out, src_win, 0, n);
255
} else {
render_emit_spans_fast(out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255)
};
if cur != 255 || pc.end_reset {
at = scratch_push_reset(dst, at, out);
}
if had_nl || pc.force_nl {
at = scratch_push_nl(dst, at, out);
}
*sat = at;
return;
}
*sat = { let add_nl = had_nl || pc.force_nl; render_emit_wrapped_spans(src, src_win, n, first_end, is_plain, false, add_nl, sgr, spans, pc, out, dst, at) };
}

/// Emit wrapped segments of `src[0..n]` starting at `at_init` (panel prefix already emitted).
pub(crate) fn render_emit_wrapped_spans(src: &[u8], src_win: &[u8], n: u64, first_end: u64, is_plain: bool, ascii: bool, add_nl: bool, sgr: &ThemeSgr, spans: &[TokenSpan], pc: &PanelCache, out: &mut Bytes, dst: &mut [u8], at_init: u64) -> u64 {
let mut at: u64 = at_init;
let mut start: u64 = 0;
let mut end: u64 = first_end;
let mut carry: u64 = 255;
let mut si: u64 = 0;
while start < n {
if start > 0 {
if pc.cont_len > 0 {
at = scratch_put_slot64(dst, at, out, &pc.cont, pc.cont_len);
}
if carry != 255 {
at = scratch_put_slot32(dst, at, out, &sgr.bytes, carry << 5, sgr.len[carry as usize] as u64);
}
}
let cur: u64 = if is_plain {
at = scratch_push(dst, at, out, src_win, start, end.wrapping_sub(start));
255
} else {
render_emit_spans_fast(out, dst, &mut at, src_win, start, end, sgr, spans, &mut si, carry)
};
if end < n {
if cur != 255 {
at = scratch_push_reset(dst, at, out);
}
at = scratch_push_nl(dst, at, out);
carry = cur;
start = end;
end = if ascii {
if start.wrapping_add(pc.content) < n {
start.wrapping_add(pc.content)
} else {
n
}
} else {
render_wrap_end_fast(src, start, pc.content, pc.tabw, false, false, pc.row_start)
};
} else {
if cur != 255 || pc.end_reset {
at = scratch_push_reset(dst, at, out);
}
if add_nl {
at = scratch_push_nl(dst, at, out);
}
break;
}
}
at
}

/// Sentinel returned by fused line emitters when a line needs the general span-based fallback.
pub(crate) const EMIT_BAIL: u64 = u64::MAX;

/// Bitmask of single-byte C-family/JS ASCII operators below 64: `! $ % & * + - < = > ?`.
pub(crate) const CFAM_OP_LO: u64 = 0xF0002C7200000000;

/// Unchecked 32-byte wild copy loop. Caller guarantees `at + len + 32 <= dst.len()` and
/// `from + len + 32 <= src.len()`.
#[inline(always)]
pub(crate) fn wild_copy(dst: &mut [u8], at: u64, src: &[u8], from: u64, len: u64) -> u64 {
if len <= 32 {
U8x32::load(src, from as usize).store(dst, at as usize);
return at.wrapping_add(len);
}
let mut k: u64 = 0;
while k < len {
U8x32::load(src, from.wrapping_add(k) as usize).store(dst, at.wrapping_add(k) as usize);
k = k.wrapping_add(32);
}
at.wrapping_add(len)
}

/// Transition active SGR state `cur` (`255` = none, else `0..20`) to non-plain `kidx` (`1..20`).
#[inline(always)]
pub(crate) fn emit_sgr_nonplain(dst: &mut [u8], at: u64, kidx: u64, sgr: &ThemeSgr, cur: &mut u64) -> u64 {
if *cur == 255 || sgr.color_id[kidx as usize] != sgr.color_id[*cur as usize] {
U8x32::load(&sgr.bytes, (kidx << 5) as usize).store(dst, at as usize);
*cur = kidx;
return at.wrapping_add(sgr.len[kidx as usize] as u64);
}
at
}

/// Transition active SGR state `cur` to `Plain` (0) for a non-hspace run.
#[inline(always)]
pub(crate) fn emit_sgr_plain(dst: &mut [u8], at: u64, sgr: &ThemeSgr, cur: &mut u64) -> u64 {
if *cur != 255 {
if sgr.color_id[0] == sgr.color_id[*cur as usize] {
*cur = 0;
} else {
store_u32_le(dst, at, 0x6d305b1b);
*cur = 255;
return at.wrapping_add(4);
}
}
at
}
