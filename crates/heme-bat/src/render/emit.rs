//! Fused emitters: one pass that scans the tokens of a common line and writes them with their
//! escapes. A line they cannot handle returns `EMIT_BAIL` and takes the token list instead.
//!
//! The emitters stay out of line: merged into the row loop, their state no longer fits in
//! registers.
use super::Painter;
use super::lines::*;
use crate::buf::Buf;
use crate::lex::*;
use crate::sink::{Output, SinkErr};
use crate::theme::ThemeSgr;

/// Emit unwrapped pending hspace `src[prev..start]` plus non-hspace token `src[start..end]`.
#[inline(always)]
pub fn emit_tok_raw(
    dst: &mut Dst,
    at: usize,
    src: &[u8],
    prev: usize,
    start: usize,
    end: usize,
    kidx: usize,
    sgr: &ThemeSgr,
    ul_mask: u32,
    cur: &mut usize,
) -> usize {
    if kidx == 0 {
        let sat: usize = emit_sgr_plain(dst, at, sgr, cur);
        return wild_copy(dst, sat, src, prev, end - prev);
    }
    let mut sat: usize = at;
    if prev < start {
        if *cur != 255 && (ul_mask & (1u32 << (*cur as u32))) != 0u32 {
            sat = emit_sgr_plain(dst, sat, sgr, cur);
        }
        sat = wild_copy(dst, sat, src, prev, start - prev);
    }
    sat = emit_sgr_nonplain(dst, sat, kidx, sgr, cur);
    wild_copy(dst, sat, src, start, end - start)
}

/// Emit trailing hspace `src[prev..n]`, optional final reset, and optional newline (unwrapped).
#[inline(always)]
pub fn emit_finish_raw(
    dst: &mut Dst,
    at: usize,
    src: &[u8],
    prev: usize,
    n: usize,
    sgr: &ThemeSgr,
    ul_mask: u32,
    cur: &mut usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let mut sat: usize = at;
    if prev < n {
        if *cur != 255 && (ul_mask & (1u32 << (*cur as u32))) != 0u32 {
            sat = emit_sgr_plain(dst, sat, sgr, cur);
        }
        sat = wild_copy(dst, sat, src, prev, n - prev);
    }
    if *cur != 255 || force_reset {
        store_reset(dst, sat);
        sat += 4;
    }
    if add_nl {
        dst[sat] = b'\n';
        sat += 1;
    }
    sat
}

/// Emit one wrap break: optional reset, `'\n'`, padded 64-byte continuation gutter, and re-opened SGR.
#[inline(always)]
pub fn emit_wrap_break(
    dst: &mut Dst,
    sat_init: usize,
    cur: usize,
    sgr: &ThemeSgr,
    cont: &[u8],
    cont_len: usize,
    seg_end: &mut usize,
    content: usize,
) -> usize {
    let mut sat: usize = sat_init;
    if cur != 255 {
        store_reset(dst, sat);
        sat += 4;
    }
    dst[sat] = b'\n';
    sat += 1;
    if cont_len > 0 {
        copy32(dst, sat, cont, 0);
        if cont_len > 32 {
            copy32(dst, sat + 32, cont, 32);
        }
        sat += cont_len;
    }
    if cur != 255 {
        copy32(dst, sat, &sgr.bytes, cur << 5);
        sat += sgr.len[cur] as usize;
    }
    *seg_end += content;
    sat
}

/// Copy `src[from..to]`, breaking at multiples of `content` using padded 64-byte `cont`.
#[inline(always)]
pub fn wild_copy_wrap(
    dst: &mut Dst,
    sat_init: usize,
    src: &[u8],
    from: usize,
    to: usize,
    content: usize,
    seg_end: &mut usize,
    cur: usize,
    sgr: &ThemeSgr,
    cont: &[u8],
    cont_len: usize,
) -> usize {
    let mut sat: usize = sat_init;
    let mut p: usize = from;
    while p < to {
        if p >= *seg_end {
            sat = emit_wrap_break(dst, sat, cur, sgr, cont, cont_len, seg_end, content)
        }
        let ce: usize = if to < *seg_end { to } else { *seg_end };
        sat = wild_copy(dst, sat, src, p, ce - p);
        p = ce;
    }
    sat
}

/// Cold path for a wrapped token whose `end > seg_end`. Kept out of line so [`cfam_emit_line_wrap`]
/// stays compact on the common `end <= seg_end` tokens.
#[inline(never)]
pub fn emit_tok_wrap(
    dst: &mut Dst,
    sat_init: usize,
    src: &[u8],
    prev_init: usize,
    start: usize,
    end: usize,
    kidx: usize,
    sgr: &ThemeSgr,
    ul_mask: u32,
    cur: &mut usize,
    content: usize,
    seg_end: &mut usize,
    cont: &[u8],
    cont_len: usize,
) -> usize {
    let mut sat: usize = sat_init;
    let mut prev: usize = prev_init;
    if kidx == 0 {
        while prev < start && start >= *seg_end {
            let cut: usize = *seg_end;
            if prev < cut {
                if *cur != 255 && (ul_mask & (1u32 << (*cur as u32))) != 0u32 {
                    sat = emit_sgr_plain(dst, sat, sgr, cur);
                }
                sat = wild_copy(dst, sat, src, prev, cut - prev);
                prev = cut;
            }
            sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content);
        }
        if prev >= *seg_end {
            sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content)
        }
        sat = emit_sgr_plain(dst, sat, sgr, cur);
        return wild_copy_wrap(
            dst, sat, src, prev, end, content, seg_end, *cur, sgr, cont, cont_len,
        );
    }
    if prev < start {
        if prev >= *seg_end {
            sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content)
        }
        if *cur != 255 && (ul_mask & (1u32 << (*cur as u32))) != 0u32 {
            sat = emit_sgr_plain(dst, sat, sgr, cur);
        }
        sat = wild_copy_wrap(
            dst, sat, src, prev, start, content, seg_end, *cur, sgr, cont, cont_len,
        );
    }
    if start >= *seg_end {
        sat = emit_wrap_break(dst, sat, *cur, sgr, cont, cont_len, seg_end, content)
    }
    sat = emit_sgr_nonplain(dst, sat, kidx, sgr, cur);
    wild_copy_wrap(
        dst, sat, src, start, end, content, seg_end, *cur, sgr, cont, cont_len,
    )
}

/// Spill-free emitter for one unwrapped line `src[0..n]` with pre-checked room.
#[inline(never)]
pub fn render_emit_line_fast(
    dst: &mut Dst,
    sat_init: usize,
    src: &[u8],
    n: usize,
    sgr: &ThemeSgr,
    spans: &[TokenSpan],
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let mut sat: usize = sat_init;
    let nspans: usize = spans.len();
    let ul_mask: u32 = sgr.underline_mask;
    let mut prev: usize = 0;
    let mut cur: usize = 255;
    let mut i: usize = 0;
    while i < nspans {
        let sp: TokenSpan = spans[i];
        let send: usize = sp.end as usize;
        let end: usize = if send < n { send } else { n };
        if end > prev {
            let kidx: usize = sp.kind as usize;
            let len: usize = end - prev;
            if kidx == 0 {
                if cur != 255
                    && (ul_mask & (1u32 << (cur as u32))) == 0u32
                    && is_ascii_hspace(src, prev, end)
                {
                    if len == 1 {
                        dst[sat] = src[prev];
                        sat += 1
                    } else {
                        sat = wild_copy(dst, sat, src, prev, len)
                    }
                    prev = end;
                    i += 1;
                    continue;
                }
                sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
            } else {
                sat = emit_sgr_nonplain(dst, sat, kidx, sgr, &mut cur);
            }
            sat = wild_copy(dst, sat, src, prev, len);
            prev = end;
        }
        i += 1;
    }
    if prev < n
        && cur != 255
        && !((ul_mask & (1u32 << (cur as u32))) == 0u32 && is_ascii_hspace(src, prev, n))
    {
        sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
    }
    if prev < n {
        sat = wild_copy(dst, sat, src, prev, n - prev)
    }
    emit_finish_raw(
        dst,
        sat,
        src,
        n,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Scan one normal-mode C-family token at `i`; returns `(0, 0)` when the caller must bail.
#[inline(always)]
pub fn cfam_scan_tok(kind: Lang, line: &[u8], i: usize, n: usize) -> (usize, usize) {
    let b: u8 = line[i];
    let mut end: usize = i + 1;
    let mut kidx: usize = 10;
    let cls: u8 = char_class(b);
    if (cls & CC_IDENT_START) != 0 {
        if i + 1 < n {
            let nxt: u8 = line[i + 1];
            if nxt == CFAM_DQ
                || nxt == b'#'
                || (nxt == b'r' && (b == b'b' || b == b'c'))
                || (nxt == b'8' && b == b'u')
                || (nxt == b'R' && kind == Lang::Cpp)
            {
                return (0, 0);
            }
        }
        end = cfam_scan_word(line, i + 1);
        kidx = (cfam_classify_ident(kind, line, i, end)) as usize;
    } else if is_ascii_punct10(b) {
        while end < n && is_ascii_punct10(line[end]) {
            end += 1
        }
        kidx = 11;
    } else if b < 64u8 {
        if lo_mask_has(CFAM_OP_LO, b) {
            kidx = 10;
        } else if (cls & CC_DIGIT) != 0 {
            end = scan_dec_fast(line, i, n);
            kidx = 8;
        } else if b == CFAM_DQ {
            if kind == Lang::Java && i + 2 < n && line[i + 1] == CFAM_DQ && line[i + 2] == CFAM_DQ {
                return (0, 0);
            }
            end = scan_str_simple(line, i, n, CFAM_DQ);
            if end == 0 {
                return (0, 0);
            }
            kidx = 6;
        } else if b == b'/' {
            if i + 1 < n && line[i + 1] == b'/' {
                end = n;
                kidx = 1
            } else if i + 1 < n && line[i + 1] == b'*' && kind != Lang::Zig && kind != Lang::Blood {
                return (0, 0);
            }
        } else {
            return (0, 0);
        }
    } else if b == b'^' || b == b'|' || b == b'~' {
        kidx = 10;
    } else if b == b'@' && (kind == Lang::Blood || kind == Lang::Zig || kind == Lang::Java) {
        end = scan_ident(line, i + 1);
        if end <= i + 1 {
            return (0, 0);
        }
        kidx = 12;
    } else {
        return (0, 0);
    }
    (end, kidx)
}
/// Fused unwrapped normal-mode C-family line emitter (token scan kept inline, single emit site).
#[inline(never)]
pub fn cfam_emit_line(
    kind: Lang,
    src: &[u8],
    n: usize,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let (end, kidx): (usize, usize) = cfam_scan_tok(kind, line, i, n);
        if end == 0 {
            return EMIT_BAIL;
        }
        sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
        prev = end;
        i = end;
    }
    emit_finish_raw(
        dst,
        sat,
        src,
        prev,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Fused wrapped normal-mode printable-ASCII C-family line emitter. Uses inline [`emit_tok_raw`]
/// while `end <= seg_end` and outlines crossing tokens to [`emit_tok_wrap`].
#[inline(never)]
pub fn cfam_emit_line_wrap(
    kind: Lang,
    src: &[u8],
    n: usize,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
    content: usize,
    cont: &[u8],
    cont_len: usize,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut seg_end: usize = content;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let (end, kidx): (usize, usize) = cfam_scan_tok(kind, line, i, n);
        if end == 0 {
            return EMIT_BAIL;
        }
        sat = if end <= seg_end {
            emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur)
        } else {
            emit_tok_wrap(
                dst,
                sat,
                src,
                prev,
                i,
                end,
                kidx,
                sgr,
                ul_mask,
                &mut cur,
                content,
                &mut seg_end,
                cont,
                cont_len,
            )
        };
        prev = end;
        i = end;
    }
    if prev < n {
        if prev >= seg_end {
            sat = emit_wrap_break(dst, sat, cur, sgr, cont, cont_len, &mut seg_end, content)
        }
        if cur != 255 && (ul_mask & (1u32 << (cur as u32))) != 0u32 {
            sat = emit_sgr_plain(dst, sat, sgr, &mut cur);
        }
        sat = wild_copy_wrap(
            dst,
            sat,
            src,
            prev,
            n,
            content,
            &mut seg_end,
            cur,
            sgr,
            cont,
            cont_len,
        );
    }
    emit_finish_raw(
        dst,
        sat,
        src,
        n,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Fused single-emit-site JSON line lexer + SGR emitter.
#[inline(never)]
pub fn json_emit_line(
    src: &[u8],
    n: usize,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let mut end: usize = i + 1;
        let kidx: usize;
        if b == b'"' {
            end = scan_str_simple(line, i, n, b'"');
            if end == 0 {
                return EMIT_BAIL;
            }
            let is_key: bool = if end < n && line[end] == b':' {
                true
            } else if end < n && line[end] != b',' && line[end] != b'}' && line[end] != b']' {
                let a: usize = scan_hspace(line, end);
                a < n && line[a] == b':'
            } else {
                false
            };
            kidx = if is_key { 14 } else { 6 };
        } else if b == b':' || b == b',' || b == b'{' || b == b'}' || b == b'[' || b == b']' {
            kidx = 11;
        } else if b == b'-' || is_digit(b) {
            end = lx_scan_json_number(line, i);
            kidx = 8;
        } else if is_ident_start(b) {
            end = scan_ident(line, i + 1);
            kidx = if lx_json_const(line, i, end) { 9 } else { 0 };
        } else {
            return EMIT_BAIL;
        }
        sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
        prev = end;
        i = end;
    }
    emit_finish_raw(
        dst,
        sat,
        src,
        prev,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Fused normal-mode JS/TS line lexer + SGR emitter. Updates `state` only on success.
#[inline(never)]
pub fn js_emit_line(
    dialect: JsDialect,
    src: &[u8],
    n: usize,
    state: &mut LexState,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut pos_st: JsPosition = state.js_position;
    let mut blocks: u64 = state.js_blocks;
    let mut conds: u64 = state.js_conditions;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let mut end: usize = i + 1;
        let mut kidx: usize = 10;
        if is_ident_start(b) {
            end = scan_ident(line, i + 1);
            kidx = (webjs_ident_kind(line, i, end, dialect, &mut pos_st)) as usize;
        } else if is_ascii_punct10(b) {
            if b == b'.' && i + 1 < n && is_digit(line[i + 1]) {
                return EMIT_BAIL;
            }
            kidx = 11;
            if b == b'(' {
                conds <<= 1;
                if pos_st == JsPosition::Condition {
                    conds |= 1
                };
                pos_st = JsPosition::ExpectValue
            } else if b == b')' {
                pos_st = if (conds & 1) != 0 {
                    JsPosition::Statement
                } else {
                    JsPosition::AfterValue
                };
                conds >>= 1
            } else if b == b'{' {
                let blk: bool = !(matches!(pos_st, JsPosition::ExpectValue | JsPosition::AfterTag));
                blocks <<= 1;
                if blk {
                    blocks |= 1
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
                blocks >>= 1
            } else {
                pos_st = if b == b';' {
                    JsPosition::Statement
                } else if b == b'.' {
                    JsPosition::Property
                } else if b == b']' {
                    JsPosition::AfterValue
                } else {
                    JsPosition::ExpectValue
                }
            }
        } else if b == b'"' || b == b'\'' {
            end = scan_str_simple(line, i, n, b);
            if end == 0 {
                return EMIT_BAIL;
            }
            kidx = 6;
            pos_st = JsPosition::AfterValue;
        } else if b == WEB_TICK {
            let mut j: usize = i + 1;
            while j < n && line[j] != WEB_TICK && line[j] != b'\\' && line[j] != WEB_DOLLAR {
                j += 1
            }
            if j >= n || line[j] != WEB_TICK {
                return EMIT_BAIL;
            }
            end = j + 1;
            kidx = 6;
            pos_st = JsPosition::AfterValue;
        } else if is_digit(b) {
            end = scan_dec_fast(line, i, n);
            kidx = 8;
            pos_st = JsPosition::AfterValue;
        } else if b == b'/' {
            if i + 1 < n && line[i + 1] == b'/' {
                end = n;
                kidx = 1
            } else if (i + 1 < n && line[i + 1] == b'*')
                || ((pos_st == JsPosition::ExpectValue || pos_st == JsPosition::Statement)
                    && (i == 0 || line[i - 1] != b'<'))
            {
                return EMIT_BAIL;
            } else {
                if i + 1 < n && line[i + 1] == b'=' {
                    end = webjs_operator_end(line, i)
                }
                pos_st = JsPosition::ExpectValue;
            }
        } else if (b < 64u8 && lo_mask_has(CFAM_OP_LO, b)) || b == b'^' || b == b'|' || b == b'~' {
            if b == b'<' && webjs_jsx_at(line, i, pos_st, dialect) {
                return EMIT_BAIL;
            }
            if (b == b'+' || b == b'-') && i + 1 < n && line[i + 1] == b {
                end = i + 2;
            } else {
                if i + 1 < n {
                    let d: u8 = line[i + 1];
                    if d == b'=' || d == b || d == b'>' || d == b'.' {
                        end = webjs_operator_end(line, i)
                    }
                }
                pos_st = if b == b'?' && line[end - 1] == b'.' {
                    JsPosition::Property
                } else if b == WEB_DOLLAR
                    || (b == b'!'
                        && end == i + 1
                        && (matches!(dialect, JsDialect::Ts))
                        && (matches!(pos_st, JsPosition::AfterValue | JsPosition::AfterTag)))
                {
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
    emit_finish_raw(
        dst,
        sat,
        src,
        prev,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Fused normal-mode Python line lexer + SGR emitter.
#[inline(never)]
pub fn py_emit_line(
    src: &[u8],
    n: usize,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let mut end: usize = i + 1;
        let mut kidx: usize = 10;
        if is_ident_start(b) {
            if py_prefix_len(line, i) > 0 {
                return EMIT_BAIL;
            }
            end = scan_ident(line, i + 1);
            let slen: usize = end - i;
            let kw: TokenKind = if (2..=10).contains(&slen) {
                py_ident_kind(line, i, end)
            } else {
                TokenKind::Plain
            };
            kidx = (if kw == TokenKind::Plain {
                classify_ident_fallback(line, i, end)
            } else {
                kw
            }) as usize;
        } else if is_ascii_punct10(b) {
            if b == b'.' && i + 1 < n && is_digit(line[i + 1]) {
                return EMIT_BAIL;
            }
            if b == b':' && i + 1 < n && line[i + 1] == b'=' {
                end = i + 2
            } else {
                kidx = 11
            }
        } else if b == b'#' {
            end = n;
            kidx = 1;
        } else if b == b'"' || b == b'\'' {
            if i + 2 < n && line[i + 1] == b && line[i + 2] == b {
                return EMIT_BAIL;
            }
            end = scan_str_simple(line, i, n, b);
            if end == 0 {
                return EMIT_BAIL;
            }
            kidx = 6;
        } else if is_digit(b) {
            end = scan_dec_fast(line, i, n);
            kidx = 8;
        } else if (b < 64u8 && lo_mask_has(CFAM_OP_LO, b))
            || b == b'/'
            || b == b'^'
            || b == b'|'
            || b == b'~'
        {
            let ol: usize = py_operator_len(line, i);
            if ol > 1 {
                end = i + ol
            }
        } else {
            return EMIT_BAIL;
        }
        sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
        prev = end;
        i = end;
    }
    emit_finish_raw(
        dst,
        sat,
        src,
        prev,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Fused CSS line lexer + SGR emitter (outside block comments). Updates `state` only on success.
#[inline(never)]
pub fn css_emit_line(
    src: &[u8],
    n: usize,
    state: &mut LexState,
    sgr: &ThemeSgr,
    dst: &mut Dst,
    sat_init: usize,
    force_reset: bool,
    add_nl: bool,
) -> usize {
    let line: &[u8] = &src[0..n];
    let ul_mask: u32 = sgr.underline_mask;
    let mut mode: LexMode = state.mode;
    let mut depth: u16 = state.depth;
    let mut css_val: bool = state.css_value;
    let mut paren: u32 = 0;
    let mut sat: usize = sat_init;
    let mut cur: usize = 255;
    let mut prev: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            i = scan_hspace(line, i + 1);
            continue;
        }
        let mut end: usize = i + 1;
        let mut kidx: usize = 11;
        if is_ident_start(b) {
            end = webcss_ident_end(line, i + 1);
            let after: usize = scan_hspace(line, end);
            kidx = if after < n && line[after] == b'(' {
                5
            } else if (paren > 0 || mode == LexMode::CssBlock) && after < n && line[after] == b':' {
                14
            } else if (paren > 0 || mode == LexMode::CssBlock) && css_val {
                9
            } else {
                13
            };
        } else if is_digit(b) {
            end = webcss_number_end(line, i);
            kidx = 8
        } else if b == b':' {
            if mode == LexMode::Normal {
                return EMIT_BAIL;
            };
            css_val = true
        } else if b == b';' {
            css_val = false
        } else if b == b'{' {
            if depth < u16::MAX {
                depth += 1
            };
            mode = LexMode::CssBlock;
            css_val = false
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                mode = LexMode::Normal
            };
            css_val = false
        } else if b == b'(' {
            paren += 1
        } else if b == b')' {
            paren = paren.saturating_sub(1);
        } else if b == b'-' {
            if i + 1 < n && line[i + 1] == b'-' {
                end = webcss_ident_end(line, i + 2);
                kidx = 15
            }
        } else if b == b'.' {
            if i + 1 < n && is_digit(line[i + 1]) {
                return EMIT_BAIL;
            }
            if i + 1 < n && is_ident_start(line[i + 1]) && paren == 0 {
                end = webcss_ident_end(line, i + 2);
                kidx = 5
            }
        } else if b == b'#' {
            let mut j: usize = i + 1;
            while j < n && is_hex(line[j]) {
                j += 1
            }
            let d: usize = j - i - 1;
            if mode == LexMode::CssBlock
                && (j >= n || (!is_ident_cont(line[j]) && line[j] != b'-'))
                && webcss_color_len(d)
            {
                end = j;
                kidx = 9;
            } else {
                end = webcss_ident_end(line, i + 1);
                kidx = 13;
            }
        } else if b == b'"' || b == b'\'' {
            end = scan_str_simple(line, i, n, b);
            if end == 0 {
                return EMIT_BAIL;
            }
            kidx = 6;
        } else if !(b == b','
            || b == b'>'
            || b == b'+'
            || b == b'~'
            || b == b'*'
            || b == b'['
            || b == b']'
            || b == b'=')
        {
            return EMIT_BAIL;
        }
        sat = emit_tok_raw(dst, sat, src, prev, i, end, kidx, sgr, ul_mask, &mut cur);
        prev = end;
        i = end;
    }
    state.mode = mode;
    state.depth = depth;
    state.css_value = css_val;
    emit_finish_raw(
        dst,
        sat,
        src,
        prev,
        n,
        sgr,
        ul_mask,
        &mut cur,
        force_reset,
        add_nl,
    )
}

/// Map a `Lang` to its `CFamKind` if it belongs to the C-family scanner.
#[inline(always)]
pub fn lang_cfam_kind(lang: Lang) -> Option<Lang> {
    match lang {
        Lang::Rust => Some(Lang::Rust),
        Lang::Blood => Some(Lang::Blood),
        Lang::C => Some(Lang::C),
        Lang::Cpp => Some(Lang::Cpp),
        Lang::Go => Some(Lang::Go),
        Lang::Zig => Some(Lang::Zig),
        Lang::Java => Some(Lang::Java),
        _ => None,
    }
}

/// Tight streaming loop for escape-free, unstripped, all-shown `fast_plain` and `fast_deco` files
/// (including `--color=never` decorated runs).
pub fn render_fast_loop(
    data: &[u8],
    p: &Painter,
    deco: bool,
    trim_cr: bool,
    pc: &mut PanelCache,
    out: &mut Buf,
    dst: &mut Dst,
    spans: &mut Vec<TokenSpan>,
    sink: &mut dyn Output,
) -> Result<bool, SinkErr> {
    let (opts, sgr) = (p.o, p.o.sgr);
    let content = p.geom.content;
    let dlen: usize = data.len();
    let dcap: usize = dst.len();
    let lang: Lang = opts.lang;
    let is_plain: bool = !opts.color_enabled || lang == Lang::Plaintext;
    let cfam_opt: Option<Lang> = if is_plain { None } else { lang_cfam_kind(lang) };
    let force_reset: bool = deco && pc.end_reset;
    let force_nl: bool = deco && pc.force_nl;
    let can_wrap: bool = deco && pc.can_wrap;
    let mut lex: LexState = lex_state_normal();
    let mut sat: usize = 0;
    let mut pos: usize = 0;
    let mut line_no: usize = 1;
    let mut printed_any: bool = false;
    while pos < dlen {
        let line_start: usize = pos;
        let nl: usize = crate::simd::find_byte_fast(data, pos, dlen, b'\n');
        let had_nl: bool = nl < dlen;
        let line_end: usize = if had_nl { nl } else { dlen };
        pos = if had_nl { nl + 1 } else { dlen };
        let raw_n: usize = line_end - line_start;
        let has_cr: bool = raw_n > 0 && data[line_end - 1] == b'\r';
        let n: usize = if has_cr && trim_cr { raw_n - 1 } else { raw_n };
        let src_win: &[u8] = &data[line_start..dlen];
        let win_rem: usize = dlen - line_start;
        let add_nl: bool = had_nl || force_nl;
        if has_cr && !trim_cr {
            let src: &[u8] = &data[line_start..line_end];
            let lex_src: &[u8] = &data[line_start..line_end - 1];
            if deco {
                render_line_fast_deco(
                    src, src_win, lex_src, line_no, had_nl, p, pc, out, dst, &mut sat, spans,
                    &mut lex,
                )
            } else {
                render_line_fast_plain(
                    src, src_win, lex_src, had_nl, p, out, dst, &mut sat, spans, &mut lex,
                )
            }
        } else if can_wrap && (pc.file_has_tab || n > content) {
            let mut handled: bool = false;
            if let Some(ck) = cfam_opt
                && (matches!(lex.mode, LexMode::Normal))
                && !pc.file_has_tab
                && content > 0
                && n <= 480
                && n + 32 <= win_rem
                && sat <= dcap
                && n * 33 + (n / content) * 104 + 256 <= dcap - sat
                && is_ascii_printable(&src_win[..n])
            {
                let at: usize = panel_push_prefix(pc, line_no, dst, sat, out);
                let res: usize = cfam_emit_line_wrap(
                    ck,
                    src_win,
                    n,
                    sgr,
                    dst,
                    at,
                    force_reset,
                    add_nl,
                    content,
                    &pc.cont,
                    pc.cont_len,
                );
                if res != EMIT_BAIL {
                    sat = res;
                } else {
                    let line: &[u8] = &data[line_start..line_start + n];
                    spans.clear();
                    lex_cfamily_line(ck, line, &mut lex, spans);
                    sat = render_emit_wrapped_spans(
                        line, src_win, n, content, false, true, add_nl, p, spans, pc, out, dst, at,
                    );
                }
                handled = true;
            }
            if !handled {
                let line: &[u8] = &data[line_start..line_start + n];
                render_line_fast_deco(
                    line, src_win, line, line_no, had_nl, p, pc, out, dst, &mut sat, spans,
                    &mut lex,
                )
            }
        } else {
            let mut at: usize = if deco {
                panel_push_prefix(pc, line_no, dst, sat, out)
            } else {
                sat
            };
            let room: usize = dcap.saturating_sub(at);
            if is_plain {
                if n > 0 {
                    at = if n + 40 <= win_rem && n + 40 <= room {
                        wild_copy(dst, at, src_win, 0, n)
                    } else {
                        scratch_push(dst, at, out, src_win, 0, n)
                    };
                }
                if force_reset {
                    at = scratch_push_reset(dst, at, out)
                }
                if add_nl {
                    at = scratch_push_nl(dst, at, out)
                }
                sat = at;
            } else if n == 0
                && (matches!(lex.mode, LexMode::Normal))
                && lex.depth == 0u16
                && lex.fence.is_none()
            {
                if force_reset {
                    at = scratch_push_reset(dst, at, out)
                }
                if add_nl {
                    at = scratch_push_nl(dst, at, out)
                }
                sat = at;
            } else {
                let mut res: usize = EMIT_BAIL;
                if n <= 500 && n + 32 <= win_rem && n * 33 + 96 <= room {
                    if let Some(ck) = cfam_opt {
                        if matches!(lex.mode, LexMode::Normal) {
                            res = cfam_emit_line(ck, src_win, n, sgr, dst, at, force_reset, add_nl)
                        }
                    } else if lang == Lang::Json {
                        res = json_emit_line(src_win, n, sgr, dst, at, force_reset, add_nl)
                    } else if lang == Lang::JavaScript {
                        if matches!(lex.mode, LexMode::Normal) {
                            res = js_emit_line(
                                JsDialect::Js,
                                src_win,
                                n,
                                &mut lex,
                                sgr,
                                dst,
                                at,
                                force_reset,
                                add_nl,
                            )
                        }
                    } else if lang == Lang::TypeScript {
                        if matches!(lex.mode, LexMode::Normal) {
                            res = js_emit_line(
                                JsDialect::Ts,
                                src_win,
                                n,
                                &mut lex,
                                sgr,
                                dst,
                                at,
                                force_reset,
                                add_nl,
                            )
                        }
                    } else if lang == Lang::Python {
                        if matches!(lex.mode, LexMode::Normal) {
                            res = py_emit_line(src_win, n, sgr, dst, at, force_reset, add_nl)
                        }
                    } else if lang == Lang::Css
                        && matches!(lex.mode, LexMode::Normal | LexMode::CssBlock)
                    {
                        res = css_emit_line(src_win, n, &mut lex, sgr, dst, at, force_reset, add_nl)
                    }
                }
                if res != EMIT_BAIL {
                    sat = res;
                } else {
                    let line: &[u8] = &data[line_start..line_start + n];
                    spans.clear();
                    lex_line(lang, line, &mut lex, spans);
                    let nspans: usize = spans.len();
                    if n <= 16_384
                        && nspans <= 512
                        && n + 32 <= win_rem
                        && nspans * 32 + n + 64 <= room
                    {
                        sat = render_emit_line_fast(
                            dst,
                            at,
                            src_win,
                            n,
                            sgr,
                            spans,
                            force_reset,
                            add_nl,
                        );
                    } else {
                        let mut si: usize = 0;
                        let cur: usize = render_emit_spans_fast(
                            out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255,
                        );
                        if cur != 255 || force_reset {
                            at = scratch_push_reset(dst, at, out)
                        }
                        if add_nl {
                            at = scratch_push_nl(dst, at, out)
                        }
                        sat = at;
                    }
                }
            }
        }
        if out.len() > 0 {
            printed_any = true;
            sink.write(out.as_slice())?;
            out.clear()
        }
        if sat > 0 {
            printed_any = true;
            if sat >= SCRATCH_FLUSH {
                sink.write(&dst[0..sat])?;
                sat = 0
            }
        }
        line_no += 1;
    }
    if sat > 0 {
        printed_any = true;
        sink.write(&dst[0..sat])?
    }
    Ok(printed_any)
}
