//! The fast path of undecorated and decorated rows: the scratch buffer, the prebuilt panel, and
//! span emission. The write cursor `at` is passed and returned by value so it stays in a register.
use super::{NONE, Painter};
use crate::buf::Buf;
use crate::lex::lex_line;
use crate::theme::ThemeSgr;
use crate::types::*;

pub const SCRATCH_CAP: usize = 65_536;
pub const SCRATCH_FLUSH: usize = 49_152;
/// Rows are assembled here; `out` takes what does not fit.
pub type Dst = [u8; SCRATCH_CAP];

const GRID_BAR: [u8; 3] = *b"\xe2\x94\x82";

/// Copy 32 bytes. The caller keeps the room; a violation panics.
#[inline(always)]
pub fn copy32(dst: &mut Dst, at: usize, src: &[u8], from: usize) {
    let block: &[u8; 32] = src[from..].first_chunk().expect("room to read");
    *dst[at..].first_chunk_mut().expect("room to write") = *block;
}

/// Store `ESC[0m`.
#[inline(always)]
pub fn store_reset(dst: &mut Dst, at: usize) {
    *dst[at..].first_chunk_mut().expect("room to write") = *b"\x1b[0m";
}

/// `true` when `src[from..to]` is nothing but ASCII spaces and tabs: no pixels, no background,
/// so a foreground color already selected renders exactly the same across them.
#[inline(always)]
pub fn is_ascii_hspace(src: &[u8], from: usize, to: usize) -> bool {
    let mut i: usize = from;
    while i < to {
        let b: u8 = src[i];
        if b != b' ' && b != b'\t' {
            return false;
        }
        i += 1;
    }
    true
}

pub fn scratch_flush(dst: &mut Dst, at: &mut usize, out: &mut Buf) {
    if *at > 0 {
        out.push(&dst[0..*at]);
        *at = 0;
    }
}

/// Cold exact copy / spill helper for chunks `> 32` bytes or within 31 bytes of buffer/EOF end.
/// Returns the updated scratch cursor so callers keep `sat` in a register.
#[cold]
pub fn scratch_push_slow(
    dst: &mut Dst,
    at: usize,
    out: &mut Buf,
    src: &[u8],
    from: usize,
    count: usize,
) -> usize {
    let cap: usize = dst.len();
    let mut sat: usize = at;
    if count > cap - sat {
        if sat > 0 {
            out.push(&dst[0..sat]);
            sat = 0;
        }
        if count > cap {
            out.push(&src[from..from + count]);
            return 0;
        }
    }
    if count > 0 {
        dst[sat..sat + count].copy_from_slice(&src[from..from + count]);
    }
    sat + count
}

/// Branchless 32-byte wild copy from a padded 32-byte slot; caller ensures `off + 32 <= src.len()`.
#[inline(always)]
pub fn scratch_put_slot32(
    dst: &mut Dst,
    at: usize,
    out: &mut Buf,
    src: &[u8],
    off: usize,
    count: usize,
) -> usize {
    let dlen: usize = dst.len();
    if at <= dlen && 32 <= dlen - at && off <= src.len() && 32 <= src.len() - off {
        copy32(dst, at, src, off);
        return at + count;
    }
    scratch_push_slow(dst, at, out, src, off, count)
}

/// Copy `count <= 64` bytes from a padded 64-byte buffer into `dst[at..]`.
#[inline(always)]
pub fn scratch_put_slot64(
    dst: &mut Dst,
    at: usize,
    out: &mut Buf,
    src: &[u8],
    count: usize,
) -> usize {
    let dlen: usize = dst.len();
    if count <= 32 && at <= dlen && 32 <= dlen - at && 32 <= src.len() {
        copy32(dst, at, src, 0);
        return at + count;
    }
    if at <= dlen && 64 <= dlen - at && 64 <= src.len() {
        copy32(dst, at, src, 0);
        copy32(dst, at + 32, src, 32);
        return at + count;
    }
    scratch_push_slow(dst, at, out, src, 0, count)
}

/// Copy `src[from..from + count]` via one 32-byte wild store whenever `count <= 32` and both
/// slices have at least 32 bytes remaining (the common case when `src` is the file-tail window).
#[inline(always)]
pub fn scratch_push(
    dst: &mut Dst,
    at: usize,
    out: &mut Buf,
    src: &[u8],
    from: usize,
    count: usize,
) -> usize {
    let dlen: usize = dst.len();
    let slen: usize = src.len();
    if count <= 32 && at <= dlen && 32 <= dlen - at && from <= slen && 32 <= slen - from {
        copy32(dst, at, src, from);
        return at + count;
    }
    scratch_push_slow(dst, at, out, src, from, count)
}

#[inline(always)]
pub fn scratch_push_reset(dst: &mut Dst, at: usize, out: &mut Buf) -> usize {
    let dlen: usize = dst.len();
    if at <= dlen && 4 <= dlen - at {
        store_reset(dst, at);
        return at + 4;
    }
    scratch_push_slow(dst, at, out, b"\x1b[0m", 0, 4)
}

#[inline(always)]
pub fn scratch_push_nl(dst: &mut Dst, at: usize, out: &mut Buf) -> usize {
    if at < dst.len() {
        dst[at] = b'\n';
        return at + 1;
    }
    scratch_push_slow(dst, at, out, b"\n", 0, 1)
}

/// Pre-baked gutter escapes, per-file wrap flags, and incremental ASCII line-number buffer.
pub struct PanelCache {
    pub open: [u8; 32],
    pub open_len: usize,
    pub mid: [u8; 64],
    pub mid_len: usize,
    pub cont: [u8; 64],
    pub cont_len: usize,
    pub num: [u8; 32],
    pub num_width: usize,
    pub num_cur: usize,
    pub lang: Lang,
    pub can_wrap: bool,
    pub file_has_tab: bool,
    pub force_nl: bool,
    pub end_reset: bool,
    pub is_plain: bool,
}

pub fn panel_cache_build(p: &Painter, file_has_tab: bool) -> PanelCache {
    let (opts, geom, sgr) = (p.o, p.geom, p.o.sgr);
    let colored = opts.color_enabled;
    let mut pc = PanelCache {
        open: [0; 32],
        open_len: 0,
        mid: [0; 64],
        mid_len: 0,
        cont: [0; 64],
        cont_len: 0,
        num: [0; 32],
        num_width: 0,
        num_cur: 0,
        lang: opts.lang,
        can_wrap: p.can_wrap,
        file_has_tab,
        force_nl: opts.style.decorates(),
        end_reset: colored && geom.width > 0,
        is_plain: !colored || opts.lang == Lang::Plaintext,
    };
    if geom.width == 0 {
        return pc;
    }
    let mut mid = Vec::new();
    let mut cont = vec![b' '; geom.width];
    if colored {
        pc.open_len = sgr.line_number.len();
        pc.open[..pc.open_len].copy_from_slice(&sgr.line_number);
        mid.extend_from_slice(b"\x1b[0m");
    }
    if geom.grid {
        let mut bar = Vec::new();
        if colored {
            bar.extend_from_slice(&sgr.gutter);
        }
        bar.extend_from_slice(&GRID_BAR);
        if colored {
            bar.extend_from_slice(b"\x1b[0m");
        }
        bar.push(b' ');
        mid.extend_from_slice(&bar);
        cont.extend_from_slice(&bar);
    }
    // At most 21 columns, a 20-byte color, the bar, a reset and a space.
    pc.mid_len = mid.len();
    pc.mid[..mid.len()].copy_from_slice(&mid);
    pc.cont_len = cont.len();
    pc.cont[..cont.len()].copy_from_slice(&cont);
    pc.num_width = geom.number_width;
    pc
}

#[cold]
pub fn panel_fmt_line_no_full(pc: &mut PanelCache, width: usize, line_no: usize) {
    let mut v: usize = line_no;
    let mut i: usize = width;
    while i > 0 {
        i -= 1;
        pc.num[i] = ((v % 10) as u8) + b'0';
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while i > 0 {
        i -= 1;
        pc.num[i] = b' ';
    }
    pc.num[width] = b' ';
}

#[inline(always)]
pub fn panel_push_prefix(
    pc: &mut PanelCache,
    line_no: usize,
    dst: &mut Dst,
    at: usize,
    out: &mut Buf,
) -> usize {
    let mut sat: usize = at;
    if pc.open_len > 0 {
        sat = scratch_put_slot32(dst, sat, out, &pc.open, 0, pc.open_len);
    }
    let w: usize = pc.num_width;
    if w > 0 {
        if pc.num_cur > 0 && line_no == pc.num_cur + 1 {
            pc.num_cur = line_no;
            let mut d: usize = w - 1;
            let b: u8 = pc.num[d];
            if b < b'9' {
                pc.num[d] = b + 1;
            } else {
                pc.num[d] = b'0';
                let mut done: bool = false;
                while d > 0 {
                    d -= 1;
                    let c: u8 = pc.num[d];
                    if c == b' ' {
                        pc.num[d] = b'1';
                        done = true;
                        break;
                    }
                    if c < b'9' {
                        pc.num[d] = c + 1;
                        done = true;
                        break;
                    }
                    pc.num[d] = b'0';
                }
                if !done {
                    panel_fmt_line_no_full(pc, w, line_no)
                }
            }
        } else {
            pc.num_cur = line_no;
            panel_fmt_line_no_full(pc, w, line_no);
        }
        sat = scratch_put_slot32(dst, sat, out, &pc.num, 0, w + 1);
    }
    if pc.mid_len > 0 {
        sat = scratch_put_slot64(dst, sat, out, &pc.mid, pc.mid_len);
    }
    sat
}

/// Emit `src[from..to]` (escape-free, tab-free, unhighlighted) straight into `dst[at..]`,
/// returning the live `TokenKind` index (`255` when none is open). `src` may extend past `to`
/// (e.g. to EOF) so short spans copy with a single 32-byte wild store.
#[inline(never)]
pub fn render_emit_spans_fast(
    out: &mut Buf,
    dst: &mut Dst,
    at: &mut usize,
    src: &[u8],
    from: usize,
    to: usize,
    sgr: &ThemeSgr,
    spans: &[TokenSpan],
    span_idx: &mut usize,
    cur_init: usize,
) -> usize {
    let mut sat: usize = *at;
    let nspans: usize = spans.len();
    let sgr_bytes: &[u8] = &sgr.bytes;
    let ul_mask: u32 = sgr.underline_mask;
    let mut prev: usize = from;
    let mut cur_idx: usize = cur_init;
    let mut i: usize = *span_idx;
    while i < nspans {
        let sp: TokenSpan = spans[i];
        let send: usize = sp.end as usize;
        if send <= from {
            i += 1;
            continue;
        }
        let end: usize = if send < to { send } else { to };
        if end > prev {
            let kidx: usize = sp.kind as usize;
            if cur_idx != 255 {
                if kidx == 0
                    && (ul_mask & (1u32 << (cur_idx as u32))) == 0u32
                    && is_ascii_hspace(src, prev, end)
                {
                    sat = scratch_push(dst, sat, out, src, prev, end - prev);
                    prev = end;
                    if send <= to {
                        i += 1
                    }
                    if send >= to {
                        break;
                    }
                    continue;
                }
                if sgr.color_id[kidx] == sgr.color_id[cur_idx] {
                    if kidx == 0 {
                        cur_idx = 0
                    }
                } else if kidx == 0 {
                    sat = scratch_push_reset(dst, sat, out);
                    cur_idx = 255;
                } else {
                    sat = scratch_put_slot32(
                        dst,
                        sat,
                        out,
                        sgr_bytes,
                        kidx << 5,
                        sgr.len[kidx] as usize,
                    );
                    cur_idx = kidx;
                }
            } else if kidx != 0 {
                sat =
                    scratch_put_slot32(dst, sat, out, sgr_bytes, kidx << 5, sgr.len[kidx] as usize);
                cur_idx = kidx;
            }
            sat = scratch_push(dst, sat, out, src, prev, end - prev);
            prev = end;
        }
        if send <= to {
            i += 1
        }
        if send >= to {
            break;
        }
    }
    if prev < to {
        if cur_idx != 255
            && !((ul_mask & (1u32 << (cur_idx as u32))) == 0u32 && is_ascii_hspace(src, prev, to))
        {
            if sgr.color_id[0] == sgr.color_id[cur_idx] {
                cur_idx = 0;
            } else {
                sat = scratch_push_reset(dst, sat, out);
                cur_idx = 255;
            }
        }
        sat = scratch_push(dst, sat, out, src, prev, to - prev);
    }
    *at = sat;
    *span_idx = i;
    cur_idx
}

/// Render one colored, undecorated, unwrapped row: lex, one pass of baked escapes over the
/// spans, a reset only when a color is still open, and the row's own newline. No panel, highlight,
/// width, wrap or tab work happens here at all, which is the whole cost of `--color=always
/// --plain` and of a colored pipe run.
#[inline(never)]
pub fn render_line_fast_plain(
    src: &[u8],
    src_win: &[u8],
    lex_src: &[u8],
    had_nl: bool,
    p: &Painter,
    out: &mut Buf,
    dst: &mut Dst,
    sat: &mut usize,
    spans: &mut Vec<TokenSpan>,
    lex: &mut LexState,
) {
    let sgr = p.o.sgr;
    let n: usize = src.len();
    if p.o.lang == Lang::Plaintext {
        *sat = scratch_push(dst, *sat, out, src_win, 0, n);
        if had_nl {
            *sat = scratch_push_nl(dst, *sat, out)
        }
        return;
    }
    spans.clear();
    lex_line(p.o.lang, lex_src, lex, spans);
    if !p.keeps_escapes {
        let mut si: usize = 0;
        let mut at: usize = *sat;
        let cur: usize =
            render_emit_spans_fast(out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255);
        if cur != 255 {
            at = scratch_push_reset(dst, at, out)
        }
        if had_nl {
            at = scratch_push_nl(dst, at, out)
        }
        *sat = at;
        return;
    }
    scratch_flush(dst, sat, out);
    let mut span_idx: usize = 0;
    let cur = p.spans_slow(out, src, 0, n, spans, &mut span_idx, false, NONE);
    if cur != NONE {
        out.reset()
    }
    if had_nl {
        out.byte(b'\n')
    }
}

/// Render one colored, decorated, highlight-free, tab-free, escape-free, diff-marker-free row
/// straight into `dst[sat..]` using pre-baked panel escapes and incremental ASCII line numbers.
#[inline(never)]
pub fn render_line_fast_deco(
    src: &[u8],
    src_win: &[u8],
    lex_src: &[u8],
    line_no: usize,
    had_nl: bool,
    p: &Painter,
    pc: &mut PanelCache,
    out: &mut Buf,
    dst: &mut Dst,
    sat: &mut usize,
    spans: &mut Vec<TokenSpan>,
    lex: &mut LexState,
) {
    let sgr = p.o.sgr;
    let n: usize = src.len();
    let is_plain: bool = pc.is_plain;
    if !is_plain {
        spans.clear();
        lex_line(pc.lang, lex_src, lex, spans);
    }
    let first_end: usize = if !pc.can_wrap || (!pc.file_has_tab && n <= p.geom.content) {
        n
    } else {
        p.wrap_end(src, 0)
    };
    let mut at: usize = panel_push_prefix(pc, line_no, dst, *sat, out);
    let mut si: usize = 0;
    if first_end >= n {
        let cur: usize = if is_plain {
            at = scratch_push(dst, at, out, src_win, 0, n);
            255
        } else {
            render_emit_spans_fast(out, dst, &mut at, src_win, 0, n, sgr, spans, &mut si, 255)
        };
        if cur != 255 || pc.end_reset {
            at = scratch_push_reset(dst, at, out)
        }
        if had_nl || pc.force_nl {
            at = scratch_push_nl(dst, at, out)
        }
        *sat = at;
        return;
    }
    *sat = render_emit_wrapped_spans(
        src,
        src_win,
        n,
        first_end,
        is_plain,
        false,
        had_nl || pc.force_nl,
        p,
        spans,
        pc,
        out,
        dst,
        at,
    );
}

/// Emit wrapped segments of `src[0..n]` starting at `at_init` (panel prefix already emitted).
#[inline(never)]
pub fn render_emit_wrapped_spans(
    src: &[u8],
    src_win: &[u8],
    n: usize,
    first_end: usize,
    is_plain: bool,
    ascii: bool,
    add_nl: bool,
    p: &Painter,
    spans: &[TokenSpan],
    pc: &PanelCache,
    out: &mut Buf,
    dst: &mut Dst,
    at_init: usize,
) -> usize {
    let sgr = p.o.sgr;
    let content = p.geom.content;
    let mut at: usize = at_init;
    let mut start: usize = 0;
    let mut end: usize = first_end;
    let mut carry: usize = 255;
    let mut si: usize = 0;
    while start < n {
        if start > 0 {
            if pc.cont_len > 0 {
                at = scratch_put_slot64(dst, at, out, &pc.cont, pc.cont_len)
            }
            if carry != 255 {
                at = scratch_put_slot32(
                    dst,
                    at,
                    out,
                    &sgr.bytes,
                    carry << 5,
                    sgr.len[carry] as usize,
                )
            }
        }
        let cur: usize = if is_plain {
            at = scratch_push(dst, at, out, src_win, start, end - start);
            255
        } else {
            render_emit_spans_fast(
                out, dst, &mut at, src_win, start, end, sgr, spans, &mut si, carry,
            )
        };
        if end < n {
            if cur != 255 {
                at = scratch_push_reset(dst, at, out)
            }
            at = scratch_push_nl(dst, at, out);
            carry = cur;
            start = end;
            end = if ascii {
                (start + content).min(n)
            } else {
                p.wrap_end(src, start)
            };
        } else {
            if cur != 255 || pc.end_reset {
                at = scratch_push_reset(dst, at, out)
            }
            if add_nl {
                at = scratch_push_nl(dst, at, out)
            }
            break;
        }
    }
    at
}

/// Sentinel returned by fused line emitters when a line needs the general span-based fallback.
pub const EMIT_BAIL: usize = usize::MAX;

/// Bitmask of single-byte C-family/JS ASCII operators below 64: `! $ % & * + - < = > ?`.
pub const CFAM_OP_LO: u64 = 0xF000_2C72_0000_0000;

/// Unchecked 32-byte wild copy loop. Caller guarantees `at + len + 32 <= dst.len()` and
/// `from + len + 32 <= src.len()`.
#[inline(always)]
pub fn wild_copy(dst: &mut Dst, at: usize, src: &[u8], from: usize, len: usize) -> usize {
    if len <= 32 {
        copy32(dst, at, src, from);
        return at + len;
    }
    let mut k: usize = 0;
    while k < len {
        copy32(dst, at + k, src, from + k);
        k += 32;
    }
    at + len
}

/// Transition active SGR state `cur` (`255` = none, else `0..20`) to non-plain `kidx` (`1..20`).
#[inline(always)]
pub fn emit_sgr_nonplain(
    dst: &mut Dst,
    at: usize,
    kidx: usize,
    sgr: &ThemeSgr,
    cur: &mut usize,
) -> usize {
    if *cur == 255 || sgr.color_id[kidx & 31] != sgr.color_id[*cur & 31] {
        copy32(dst, at, &sgr.bytes, (kidx & 31) << 5);
        *cur = kidx;
        return at + (sgr.len[kidx & 31] as usize);
    }
    at
}

/// Transition active SGR state `cur` to `Plain` (0) for a non-hspace run.
#[inline(always)]
pub fn emit_sgr_plain(dst: &mut Dst, at: usize, sgr: &ThemeSgr, cur: &mut usize) -> usize {
    if *cur != 255 {
        if sgr.color_id[0] == sgr.color_id[*cur & 31] {
            *cur = 0;
        } else {
            store_reset(dst, at);
            *cur = 255;
            return at + 4;
        }
    }
    at
}
