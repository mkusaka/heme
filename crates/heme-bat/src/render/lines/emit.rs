//! `apps/bbat/render/lines/emit.blood`.
use crate::*;

/// Emit unwrapped pending hspace `src[prev..start]` plus non-hspace token `src[start..end]`.
#[inline(always)]
pub(crate) fn emit_tok_raw(dst: &mut [u8], at: u64, src: &[u8], prev: u64, start: u64, end: u64, kidx: u64, sgr: &ThemeSgr, ul_mask: u32, cur: &mut u64) -> u64 {
if kidx == 0 {
let sat: u64 = emit_sgr_plain(dst, at, sgr, cur);
return wild_copy(dst, sat, src, prev, end.wrapping_sub(prev));
}
let mut sat: u64 = at;
if prev < start {
if *cur != 255 && (ul_mask & 1u32.wrapping_shl(*cur as u32)) != 0 {
sat = emit_sgr_plain(dst, sat, sgr, cur);
}
sat = wild_copy(dst, sat, src, prev, start.wrapping_sub(prev));
}
sat = emit_sgr_nonplain(dst, sat, kidx, sgr, cur);
wild_copy(dst, sat, src, start, end.wrapping_sub(start))
}

/// Emit trailing hspace `src[prev..n]`, optional final reset, and optional newline (unwrapped).
#[inline(always)]
pub(crate) fn emit_finish_raw(dst: &mut [u8], at: u64, src: &[u8], prev: u64, n: u64, sgr: &ThemeSgr, ul_mask: u32, cur: &mut u64, force_reset: bool, add_nl: bool) -> u64 {
let mut sat: u64 = at;
if prev < n {
if *cur != 255 && (ul_mask & 1u32.wrapping_shl(*cur as u32)) != 0 {
sat = emit_sgr_plain(dst, sat, sgr, cur);
}
sat = wild_copy(dst, sat, src, prev, n.wrapping_sub(prev));
}
if *cur != 255 || force_reset {
store_u32_le(dst, sat, 0x6d305b1b);
sat = sat.wrapping_add(4);
}
if add_nl {
dst[sat as usize] = b'\n';
sat = sat.wrapping_add(1);
}
sat
}

/// Emit one wrap break: optional reset, `'\n'`, padded 64-byte continuation gutter, and re-opened SGR.
#[inline(always)]
pub(crate) fn emit_wrap_break(dst: &mut [u8], sat_init: u64, cur: u64, sgr: &ThemeSgr, cont: &[u8], cont_len: u64, seg_end: &mut u64, content: u64) -> u64 {
let mut sat: u64 = sat_init;
if cur != 255 {
store_u32_le(dst, sat, 0x6d305b1b);
sat = sat.wrapping_add(4);
}
dst[sat as usize] = b'\n';
sat = sat.wrapping_add(1);
if cont_len > 0 {
U8x32::load(cont, 0).store(dst, sat as usize);
if cont_len > 32 {
U8x32::load(cont, 32).store(dst, sat.wrapping_add(32) as usize);
}
sat = sat.wrapping_add(cont_len);
}
if cur != 255 {
U8x32::load(&sgr.bytes, (cur << 5) as usize).store(dst, sat as usize);
sat = sat.wrapping_add(sgr.len[cur as usize] as u64);
}
*seg_end = (*seg_end).wrapping_add(content);
sat
}

/// Copy `src[from..to]`, breaking at multiples of `content` using padded 64-byte `cont`.
#[inline(always)]
pub(crate) fn wild_copy_wrap(dst: &mut [u8], sat_init: u64, src: &[u8], from: u64, to: u64, content: u64, seg_end: &mut u64, cur: u64, sgr: &ThemeSgr, cont: &[u8], cont_len: u64) -> u64 {
let mut sat: u64 = sat_init;
let mut p: u64 = from;
while p < to {
if p >= *seg_end {
sat = emit_wrap_break(dst, sat, cur, sgr, cont, cont_len, seg_end, content);
}
let ce: u64 = if to < *seg_end {
to
} else {
*seg_end
};
sat = wild_copy(dst, sat, src, p, ce.wrapping_sub(p));
p = ce;
}
sat
}

/// Cold path for a wrapped token whose `end > seg_end`. Kept out of line so [[cfam_emit_line_wrap]]
/// stays compact on the common `end <= seg_end` tokens.
pub(crate) fn emit_tok_wrap(dst: &mut [u8], sat_init: u64, src: &[u8], prev_init: u64, start: u64, end: u64, kidx: u64, sgr: &ThemeSgr, ul_mask: u32, cur: &mut u64, content: u64, seg_end: &mut u64, cont: &[u8], cont_len: u64) -> u64 {
let mut sat: u64 = sat_init;
let mut prev: u64 = prev_init;
if kidx == 0 {
while prev < start && start >= *seg_end {
let cut: u64 = *seg_end;
if prev < cut {
if *cur != 255 && (ul_mask & 1u32.wrapping_shl(*cur as u32)) != 0 {
sat = emit_sgr_plain(dst, sat, sgr, cur);
}
sat = wild_copy(dst, sat, src, prev, cut.wrapping_sub(prev));
prev = cut;
}
sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content);
}
if prev >= *seg_end {
sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content);
}
sat = emit_sgr_plain(dst, sat, sgr, cur);
return wild_copy_wrap(dst, sat, src, prev, end, content, seg_end, *cur, sgr, cont, cont_len);
}
if prev < start {
if prev >= *seg_end {
sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content);
}
if *cur != 255 && (ul_mask & 1u32.wrapping_shl(*cur as u32)) != 0 {
sat = emit_sgr_plain(dst, sat, sgr, cur);
}
sat = wild_copy_wrap(dst, sat, src, prev, start, content, seg_end, *cur, sgr, cont, cont_len);
}
if start >= *seg_end {
sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content);
}
sat = emit_sgr_nonplain(dst, sat, kidx, sgr, cur);
wild_copy_wrap(dst, sat, src, start, end, content, seg_end, *cur, sgr, cont, cont_len)
}

/// Spill-free emitter for one unwrapped line `src[0..n]` with pre-checked room.
pub(crate) fn render_emit_line_fast(dst: &mut [u8], sat_init: u64, src: &[u8], n: u64, sgr: &ThemeSgr, spans: &[TokenSpan], force_reset: bool, add_nl: bool) -> u64 {
let mut sat: u64 = sat_init;
let nspans: u64 = spans.len() as u64;
let ul_mask: u32 = sgr.underline_mask;
let mut prev: u64 = 0;
let mut cur: u64 = 255;
let mut i: u64 = 0;
while i < nspans {
let sp: TokenSpan = spans[i as usize];
let send: u64 = sp.end as u64;
let end: u64 = if send < n {
send
} else {
n
};
if end > prev {
let kidx: u64 = if sp.kidx < 21 {
sp.kidx as u64
} else {
0
};
let len: u64 = end.wrapping_sub(prev);
if kidx == 0 {
if cur != 255 && (ul_mask & 1u32.wrapping_shl(cur as u32)) == 0 && is_ascii_hspace(src, prev, end) {
if len == 1 {
dst[sat as usize] = src[prev as usize];
sat = sat.wrapping_add(1);
} else {
sat = wild_copy(dst, sat, src, prev, len);
}
prev = end;
i = i.wrapping_add(1);
continue;
}
sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
} else {
sat = emit_sgr_nonplain(dst, sat, kidx, sgr, &mut cur);
}
sat = wild_copy(dst, sat, src, prev, len);
prev = end;
}
i = i.wrapping_add(1);
}
if prev < n && cur != 255 && !((ul_mask & 1u32.wrapping_shl(cur as u32)) == 0 && is_ascii_hspace(src, prev, n)) {
sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
}
if prev < n {
sat = wild_copy(dst, sat, src, prev, n.wrapping_sub(prev));
}
emit_finish_raw(dst, sat, src, n, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Scan one normal-mode C-family token at `i`; returns `(0, 0)` when the caller must bail.
#[inline(always)]
pub(crate) fn cfam_scan_tok(kind: CFamKind, src: &[u8], line: &[u8], i: u64, n: u64) -> (u64, u64) {
let b: u8 = src[i as usize];
let mut end: u64 = i.wrapping_add(1);
let mut kidx: u64 = 10;
let cls: u8 = char_class(b);
if (cls & CC_IDENT_START) != 0 {
if i.wrapping_add(1) < n {
let nxt: u8 = src[i.wrapping_add(1) as usize];
if nxt == CFAM_DQ || nxt == b'#' || (nxt == b'r' && (b == b'b' || b == b'c')) || (nxt == b'8' && b == b'u') || (nxt == b'R' && matches!(kind, CFamKind::Cpp)) {
return (0, 0);
}
}
end = cfam_scan_word(line, i.wrapping_add(1));
kidx = token_kind_idx(cfam_classify_ident(kind, line, i, end));
} else if is_ascii_punct10(b) {
while end < n && is_ascii_punct10(src[end as usize]) {
end = end.wrapping_add(1);
}
kidx = 11;
} else if b < 64 {
if (CFAM_OP_LO.wrapping_shr(b as u64 as u32) & 1) != 0 {
kidx = 10;
} else if (cls & CC_DIGIT) != 0 {
end = scan_dec_fast(src, i, n);
kidx = 8;
} else if b == CFAM_DQ {
if matches!(kind, CFamKind::Java) && i.wrapping_add(2) < n && src[i.wrapping_add(1) as usize] == CFAM_DQ && src[i.wrapping_add(2) as usize] == CFAM_DQ {
return (0, 0);
}
end = scan_str_simple(src, i, n, CFAM_DQ);
if end == 0 {
return (0, 0);
}
kidx = 6;
} else if b == b'/' {
if i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'/' {
end = n;
kidx = 1;
} else if i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'*' && !matches!(kind, CFamKind::Zig) && !matches!(kind, CFamKind::Blood) {
return (0, 0);
}
} else {
return (0, 0);
}
} else if b == b'^' || b == b'|' || b == b'~' {
kidx = 10;
} else if b == b'@' && (matches!(kind, CFamKind::Blood) || matches!(kind, CFamKind::Zig) || matches!(kind, CFamKind::Java)) {
end = scan_ident(line, i.wrapping_add(1));
if end <= i.wrapping_add(1) {
return (0, 0);
}
kidx = 12;
} else {
return (0, 0);
}
(end, kidx)
}

/// Fused unwrapped normal-mode C-family line emitter (token scan kept inline, single emit site).
pub(crate) fn cfam_emit_line(kind: CFamKind, src: &[u8], n: u64, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let (end, kidx): (u64, u64) = cfam_scan_tok(kind, src, line, i, n);
if end == 0 {
return EMIT_BAIL;
}
sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
prev = end;
i = end;
}
emit_finish_raw(dst, sat, src, prev, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Fused wrapped normal-mode printable-ASCII C-family line emitter. Uses inline [[emit_tok_raw]]
/// while `end <= seg_end` and outlines crossing tokens to [[emit_tok_wrap]].
pub(crate) fn cfam_emit_line_wrap(kind: CFamKind, src: &[u8], n: u64, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool, content: u64, cont: &[u8], cont_len: u64) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut seg_end: u64 = content;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let (end, kidx): (u64, u64) = cfam_scan_tok(kind, src, line, i, n);
if end == 0 {
return EMIT_BAIL;
}
sat = if end <= seg_end {
emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur)
} else {
emit_tok_wrap(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur, content, &mut seg_end, cont, cont_len)
};
prev = end;
i = end;
}
if prev < n {
if prev >= seg_end {
sat = emit_wrap_break(dst, sat, cur, sgr, cont, cont_len, &mut seg_end, content);
}
if cur != 255 && (ul_mask & 1u32.wrapping_shl(cur as u32)) != 0 {
sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
}
sat = wild_copy_wrap(dst, sat, src, prev, n, content, &mut seg_end, cur, sgr, cont, cont_len);
}
emit_finish_raw(dst, sat, src, n, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Fused single-emit-site JSON line lexer + SGR emitter.
pub(crate) fn json_emit_line(src: &[u8], n: u64, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let mut end: u64 = i.wrapping_add(1);
let mut kidx: u64 = 11;
if b == b'"' {
end = scan_str_simple(src, i, n, b'"');
if end == 0 {
return EMIT_BAIL;
}
let is_key: bool = if end < n && src[end as usize] == b':' {
true
} else if end < n && src[end as usize] != b',' && src[end as usize] != b'}' && src[end as usize] != b']' {
let a: u64 = scan_hspace(line, end);
a < n && src[a as usize] == b':'
} else {
false
};
kidx = if is_key {
14
} else {
6
};
} else if b == b':' || b == b',' || b == b'{' || b == b'}' || b == b'[' || b == b']' {
kidx = 11;
} else if b == b'-' || is_digit(b) {
end = lx_scan_json_number(line, i);
kidx = 8;
} else if is_ident_start(b) {
end = scan_ident(line, i.wrapping_add(1));
kidx = if lx_json_const(line, i, end) {
9
} else {
0
};
} else {
return EMIT_BAIL;
}
sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
prev = end;
i = end;
}
emit_finish_raw(dst, sat, src, prev, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Fused normal-mode JS/TS line lexer + SGR emitter. Updates `state` only on success.
pub(crate) fn js_emit_line(dialect: JsDialect, src: &[u8], n: u64, state: &mut LexState, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut pos_st: JsPosition = state.js_position;
let mut blocks: u64 = state.js_blocks;
let mut conds: u64 = state.js_conditions;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let mut end: u64 = i.wrapping_add(1);
let mut kidx: u64 = 10;
if is_ident_start(b) {
end = scan_ident(line, i.wrapping_add(1));
kidx = token_kind_idx(webjs_ident_kind(line, i, end, dialect, &mut pos_st));
} else if is_ascii_punct10(b) {
if b == b'.' && i.wrapping_add(1) < n && is_digit(src[i.wrapping_add(1) as usize]) {
return EMIT_BAIL;
}
kidx = 11;
if b == b'(' {
conds <<= 1;
if pos_st == JsPosition::Condition {
conds |= 1;
}
pos_st = JsPosition::ExpectValue;
} else if b == b')' {
pos_st = if (conds & 1) != 0 {
JsPosition::Statement
} else {
JsPosition::AfterValue
};
conds >>= 1;
} else if b == b'{' {
let blk: bool = !matches!(pos_st, JsPosition::ExpectValue | JsPosition::AfterTag);
blocks <<= 1;
if blk {
blocks |= 1;
}
pos_st = if blk {
JsPosition::Statement
} else {
JsPosition::ExpectValue
};
} else if b == b'}' {
pos_st = if (blocks & 1) != 0 {
JsPosition::Statement
} else {
JsPosition::AfterValue
};
blocks >>= 1;
} else {
pos_st = if b == b';' {
JsPosition::Statement
} else if b == b'.' {
JsPosition::Property
} else if b == b']' {
JsPosition::AfterValue
} else {
JsPosition::ExpectValue
};
}
} else if b == b'"' || b == b'\'' {
end = scan_str_simple(src, i, n, b);
if end == 0 {
return EMIT_BAIL;
}
kidx = 6;
pos_st = JsPosition::AfterValue;
} else if b == WEB_TICK {
let mut j: u64 = i.wrapping_add(1);
while j < n && src[j as usize] != WEB_TICK && src[j as usize] != b'\\' && src[j as usize] != WEB_DOLLAR {
j = j.wrapping_add(1);
}
if j >= n || src[j as usize] != WEB_TICK {
return EMIT_BAIL;
}
end = j.wrapping_add(1);
kidx = 6;
pos_st = JsPosition::AfterValue;
} else if is_digit(b) {
end = scan_dec_fast(src, i, n);
kidx = 8;
pos_st = JsPosition::AfterValue;
} else if b == b'/' {
if i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'/' {
end = n;
kidx = 1;
} else if (i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'*') || ((pos_st == JsPosition::ExpectValue || pos_st == JsPosition::Statement) && (i == 0 || src[i.wrapping_sub(1) as usize] != b'<')) {
return EMIT_BAIL;
} else {
if i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'=' {
end = webjs_operator_end(line, i);
}
pos_st = JsPosition::ExpectValue;
}
} else if (b < 64 && (CFAM_OP_LO.wrapping_shr(b as u64 as u32) & 1) != 0) || b == b'^' || b == b'|' || b == b'~' {
if b == b'<' && webjs_jsx_at(line, i, pos_st, dialect) {
return EMIT_BAIL;
}
if (b == b'+' || b == b'-') && i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b {
end = i.wrapping_add(2);
} else {
if i.wrapping_add(1) < n {
let d: u8 = src[i.wrapping_add(1) as usize];
if d == b'=' || d == b || d == b'>' || d == b'.' {
end = webjs_operator_end(line, i);
}
}
pos_st = if b == b'?' && src[end.wrapping_sub(1) as usize] == b'.' {
JsPosition::Property
} else if b == WEB_DOLLAR || (b == b'!' && end == i.wrapping_add(1) && matches!(dialect, JsDialect::Ts) && matches!(pos_st, JsPosition::AfterValue | JsPosition::AfterTag)) {
JsPosition::AfterValue
} else {
JsPosition::ExpectValue
};
}
} else {
return EMIT_BAIL;
}
sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
prev = end;
i = end;
}
state.js_position = pos_st;
state.js_blocks = blocks;
state.js_conditions = conds;
emit_finish_raw(dst, sat, src, prev, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Fused normal-mode Python line lexer + SGR emitter.
pub(crate) fn py_emit_line(src: &[u8], n: u64, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let mut end: u64 = i.wrapping_add(1);
let mut kidx: u64 = 10;
if is_ident_start(b) {
if py_prefix_len(line, i) > 0 {
return EMIT_BAIL;
}
end = scan_ident(line, i.wrapping_add(1));
let slen: u64 = end.wrapping_sub(i);
let kw: TokenKind = if slen >= 2 && slen <= 10 {
py_ident_kind(line, i, end)
} else {
TokenKind::Plain
};
kidx = token_kind_idx(if kw == TokenKind::Plain {
classify_ident_fallback(line, i, end)
} else {
kw
});
} else if is_ascii_punct10(b) {
if b == b'.' && i.wrapping_add(1) < n && is_digit(src[i.wrapping_add(1) as usize]) {
return EMIT_BAIL;
}
if b == b':' && i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'=' {
end = i.wrapping_add(2);
} else {
kidx = 11;
}
} else if b == b'#' {
end = n;
kidx = 1;
} else if b == b'"' || b == b'\'' {
if i.wrapping_add(2) < n && src[i.wrapping_add(1) as usize] == b && src[i.wrapping_add(2) as usize] == b {
return EMIT_BAIL;
}
end = scan_str_simple(src, i, n, b);
if end == 0 {
return EMIT_BAIL;
}
kidx = 6;
} else if is_digit(b) {
end = scan_dec_fast(src, i, n);
kidx = 8;
} else if (b < 64 && (CFAM_OP_LO.wrapping_shr(b as u64 as u32) & 1) != 0) || b == b'/' || b == b'^' || b == b'|' || b == b'~' {
let ol: u64 = py_operator_len(line, i);
if ol > 1 {
end = i.wrapping_add(ol);
}
} else {
return EMIT_BAIL;
}
sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
prev = end;
i = end;
}
emit_finish_raw(dst, sat, src, prev, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Fused CSS line lexer + SGR emitter (outside block comments). Updates `state` only on success.
pub(crate) fn css_emit_line(src: &[u8], n: u64, state: &mut LexState, sgr: &ThemeSgr, dst: &mut [u8], sat_init: u64, force_reset: bool, add_nl: bool) -> u64 {
let line = &src[..n as usize];
let ul_mask: u32 = sgr.underline_mask;
let mut mode: LexMode = state.mode;
let mut depth: u16 = state.depth;
let mut css_val: bool = state.css_value;
let mut paren: u32 = 0;
let mut sat: u64 = sat_init;
let mut cur: u64 = 255;
let mut prev: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u8 = src[i as usize];
if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
continue;
}
let mut end: u64 = i.wrapping_add(1);
let mut kidx: u64 = 11;
if is_ident_start(b) {
end = webcss_ident_end(line, i.wrapping_add(1));
let after: u64 = scan_hspace(line, end);
kidx = if after < n && src[after as usize] == b'(' {
5
} else if (paren > 0 || mode == LexMode::CssBlock) && after < n && src[after as usize] == b':' {
14
} else if (paren > 0 || mode == LexMode::CssBlock) && css_val {
9
} else {
13
};
} else if is_digit(b) {
end = webcss_number_end(line, i);
kidx = 8;
} else if b == b':' {
if mode == LexMode::Normal {
return EMIT_BAIL;
}
css_val = true;
} else if b == b';' {
css_val = false;
} else if b == b'{' {
if depth < u16::MAX {
depth = depth.wrapping_add(1);
}
mode = LexMode::CssBlock;
css_val = false;
} else if b == b'}' {
if depth > 0 {
depth = depth.wrapping_sub(1);
}
if depth == 0 {
mode = LexMode::Normal;
}
css_val = false;
} else if b == b'(' {
paren = paren.wrapping_add(1);
} else if b == b')' {
if paren > 0 {
paren = paren.wrapping_sub(1);
}
} else if b == b'-' {
if i.wrapping_add(1) < n && src[i.wrapping_add(1) as usize] == b'-' {
end = webcss_ident_end(line, i.wrapping_add(2));
kidx = 15;
}
} else if b == b'.' {
if i.wrapping_add(1) < n && is_digit(src[i.wrapping_add(1) as usize]) {
return EMIT_BAIL;
}
if i.wrapping_add(1) < n && is_ident_start(src[i.wrapping_add(1) as usize]) && paren == 0 {
end = webcss_ident_end(line, i.wrapping_add(2));
kidx = 5;
}
} else if b == b'#' {
let mut j: u64 = i.wrapping_add(1);
while j < n && is_hex(src[j as usize]) {
j = j.wrapping_add(1);
}
let d: u64 = j.wrapping_sub(i).wrapping_sub(1);
if mode == LexMode::CssBlock && (j >= n || (!is_ident_cont(src[j as usize]) && src[j as usize] != b'-')) && webcss_color_len(d) {
end = j;
kidx = 9;
} else {
end = webcss_ident_end(line, i.wrapping_add(1));
kidx = 13;
}
} else if b == b'"' || b == b'\'' {
end = scan_str_simple(src, i, n, b);
if end == 0 {
return EMIT_BAIL;
}
kidx = 6;
} else if !(b == b',' || b == b'>' || b == b'+' || b == b'~' || b == b'*' || b == b'[' || b == b']' || b == b'=') {
return EMIT_BAIL;
}
sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
prev = end;
i = end;
}
state.mode = mode;
state.depth = depth;
state.css_value = css_val;
emit_finish_raw(dst, sat, src, prev, n, sgr, ul_mask, &mut cur, force_reset, add_nl)
}

/// Map a `Lang` to its `CFamKind` if it belongs to the C-family scanner.
#[inline(always)]
pub(crate) fn lang_cfam_kind(lang: Lang) -> Option<CFamKind> {
match lang {
Lang::Rust => Some(CFamKind::Rust),
Lang::Blood => Some(CFamKind::Blood),
Lang::C => Some(CFamKind::C),
Lang::Cpp => Some(CFamKind::Cpp),
Lang::Go => Some(CFamKind::Go),
Lang::Zig => Some(CFamKind::Zig),
Lang::Java => Some(CFamKind::Java),
_ => None,
}
}

/// Tight streaming loop for escape-free, unstripped, all-shown `fast_plain` and `fast_deco` files
/// (including `--color=never` decorated runs).
pub(crate) fn render_fast_loop(data: &[u8], opts: RenderOpts, sgr: &ThemeSgr, deco: bool, trim_cr: bool, pc: &mut PanelCache, out: &mut Bytes, dst: &mut [u8], spans: &mut Vec<TokenSpan>, sink: &mut OutSink) -> Result<bool, SinkErr> {
let dlen: u64 = data.len() as u64;
let dcap: u64 = dst.len() as u64;
let lang: Lang = opts.lang;
let is_plain: bool = !opts.color_enabled || matches!(lang, Lang::Plaintext);
let cfam_opt: Option<CFamKind> = if is_plain {
None
} else {
lang_cfam_kind(lang)
};
let force_reset: bool = deco && pc.end_reset;
let force_nl: bool = deco && pc.force_nl;
let can_wrap: bool = deco && pc.can_wrap;
let mut lex: LexState = lex_state_normal();
let mut sat: u64 = 0;
let mut pos: u64 = 0;
let mut line_no: u64 = 1;
let mut printed_any: bool = false;
while pos < dlen {
let line_start: u64 = pos;
let nl: u64 = find_nl_fast(data, pos, dlen);
let had_nl: bool = nl < dlen;
let line_end: u64 = if had_nl {
nl
} else {
dlen
};
pos = if had_nl {
nl.wrapping_add(1)
} else {
dlen
};
let raw_n: u64 = line_end.wrapping_sub(line_start);
let has_cr: bool = raw_n > 0 && data[line_end.wrapping_sub(1) as usize] == b'\r';
let n: u64 = if has_cr && trim_cr {
raw_n.wrapping_sub(1)
} else {
raw_n
};
let src_win = &data[line_start as usize..dlen as usize];
let win_rem: u64 = dlen.wrapping_sub(line_start);
let add_nl: bool = had_nl || force_nl;
if has_cr && !trim_cr {
let src = &data[line_start as usize..line_end as usize];
let lex_src = &data[line_start as usize..line_end.wrapping_sub(1) as usize];
if deco {
render_line_fast_deco(src, src_win, lex_src, line_no, had_nl, sgr, pc, out, dst, &mut sat, spans, &mut lex);
} else {
render_line_fast_plain(src, src_win, lex_src, had_nl, opts, sgr, false, out, dst, &mut sat, spans, &mut lex);
}
} else if can_wrap && (pc.file_has_tab || n > pc.content) {
let mut handled: bool = false;
if let Some(ck) = cfam_opt {
if matches!(lex.mode, LexMode::Normal) && !pc.file_has_tab && pc.content > 0 && n <= 480 && n.wrapping_add(32) <= win_rem && sat <= dcap && n.wrapping_mul(33).wrapping_add((n / pc.content).wrapping_mul(104)).wrapping_add(256) <= dcap.wrapping_sub(sat) && is_ascii_printable(src_win, n) {
let at: u64 = panel_push_prefix(pc, line_no, dst, sat, out);
let res: u64 = cfam_emit_line_wrap(ck, src_win, n, sgr, dst, at, force_reset, add_nl, pc.content, &pc.cont, pc.cont_len);
if res != EMIT_BAIL {
sat = res;
} else {
let line = &data[line_start as usize..line_start.wrapping_add(n) as usize];
spans.clear();
lex_cfamily_line(ck, line, &mut lex, spans, true);
sat = { let first_end = pc.content; render_emit_wrapped_spans(line, src_win, n, first_end, false, true, add_nl, sgr, spans, pc, out, dst, at) };
}
handled = true;
}
}
if !handled {
let line = &data[line_start as usize..line_start.wrapping_add(n) as usize];
render_line_fast_deco(line, src_win, line, line_no, had_nl, sgr, pc, out, dst, &mut sat, spans, &mut lex);
}
} else {
let mut at: u64 = if deco {
panel_push_prefix(pc, line_no, dst, sat, out)
} else {
sat
};
let room: u64 = if at <= dcap {
dcap.wrapping_sub(at)
} else {
0
};
if is_plain {
if n > 0 {
at = if n.wrapping_add(40) <= win_rem && n.wrapping_add(40) <= room {
wild_copy(dst, at, src_win, 0, n)
} else {
scratch_push(dst, at, out, src_win, 0, n)
};
}
if force_reset {
at = scratch_push_reset(dst, at, out);
}
if add_nl {
at = scratch_push_nl(dst, at, out);
}
sat = at;
} else if n == 0 && matches!(lex.mode, LexMode::Normal) && lex.depth == 0 && lex.fence.is_none() {
if force_reset {
at = scratch_push_reset(dst, at, out);
}
if add_nl {
at = scratch_push_nl(dst, at, out);
}
sat = at;
} else {
let mut res: u64 = EMIT_BAIL;
if n <= 500 && n.wrapping_add(32) <= win_rem && n.wrapping_mul(33).wrapping_add(96) <= room {
if let Some(ck) = cfam_opt {
if matches!(lex.mode, LexMode::Normal) {
res = cfam_emit_line(ck, src_win, n, sgr, dst, at, force_reset, add_nl);
}
} else if matches!(lang, Lang::Json) {
res = json_emit_line(src_win, n, sgr, dst, at, force_reset, add_nl);
} else if matches!(lang, Lang::JavaScript) {
if matches!(lex.mode, LexMode::Normal) {
res = js_emit_line(JsDialect::Js, src_win, n, &mut lex, sgr, dst, at, force_reset, add_nl);
}
} else if matches!(lang, Lang::TypeScript) {
if matches!(lex.mode, LexMode::Normal) {
res = js_emit_line(JsDialect::Ts, src_win, n, &mut lex, sgr, dst, at, force_reset, add_nl);
}
} else if matches!(lang, Lang::Python) {
if matches!(lex.mode, LexMode::Normal) {
res = py_emit_line(src_win, n, sgr, dst, at, force_reset, add_nl);
}
} else if matches!(lang, Lang::Css) {
if matches!(lex.mode, LexMode::Normal | LexMode::CssBlock) {
res = css_emit_line(src_win, n, &mut lex, sgr, dst, at, force_reset, add_nl);
}
}
}
if res != EMIT_BAIL {
sat = res;
} else {
let line = &data[line_start as usize..line_start.wrapping_add(n) as usize];
lex_line(lang, line, &mut lex, spans);
let nspans: u64 = spans.len() as u64;
if n <= 16_384 && nspans <= 512 && n.wrapping_add(32) <= win_rem && nspans.wrapping_mul(32).wrapping_add(n).wrapping_add(64) <= room {
sat = render_emit_line_fast(dst, at, src_win, n, sgr, spans, force_reset, add_nl);
} else {
let mut si: u64 = 0;
let cur: u64 = render_emit_spans_fast(out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255);
if cur != 255 || force_reset {
at = scratch_push_reset(dst, at, out);
}
if add_nl {
at = scratch_push_nl(dst, at, out);
}
sat = at;
}
}
}
}
if !out.is_empty() {
printed_any = true;
sink_flush_buf(sink, out)?;
}
if sat > 0 {
printed_any = true;
if sat >= SCRATCH_FLUSH {
sink_write(sink, &dst[..sat as usize])?;
sat = 0;
}
}
line_no = line_no.wrapping_add(1);
}
if sat > 0 {
printed_any = true;
sink_write(sink, &dst[..sat as usize])?;
}
Ok(printed_any)
}
