//! Collapsing doubled quotes. Vector paths copy more than they need, so their
//! output buffers have spare room at the end.
use heme_simd::U8x32;

use crate::simd::{U8x16, U8x64, compress16, prefix_xor};
use crate::types::{FieldSink, FieldSpan, Options, Quoting};

/// The fixed scratch buffer: 4 KiB of text, and room for one more block.
pub(crate) const SCRATCH: usize = 4160;

/// Buffers for collapsed fields, reused across records.
#[derive(Default)]
pub(crate) struct Unescape {
    /// Empty or `SCRATCH` bytes long.
    pub scratch: Vec<u8>,
    /// For fields that do not fit `scratch`.
    overflow: Vec<u8>,
}

impl Unescape {
    pub fn reserve(&mut self) {
        if self.scratch.is_empty() {
            self.scratch.resize(SCRATCH, 0);
        }
    }
}

#[inline(always)]
fn copy32(src: &[u8], from: usize, out: &mut [u8], at: usize) {
    out[at..at + 32].copy_from_slice(&src[from..from + 32]);
}

#[inline(always)]
fn copy64(src: &[u8], from: usize, out: &mut [u8], at: usize) {
    out[at..at + 64].copy_from_slice(&src[from..from + 64]);
}

/// Of each run of quotes in `m`, the second of every pair. `None` when a run
/// has a single quote left over, unless that is the last lane.
#[inline(always)]
fn second_quotes(m: u64, last: u32) -> Option<(u64, bool)> {
    let parity = prefix_xor(m) & (u64::MAX >> (63 - last));
    (parity & !m == 0).then_some((m & !parity, parity >> last & 1 != 0))
}

/// Collapses whole 16-byte chunks, then the overlapping tail. Lone quotes and
/// short output go through `unescape_scalar`.
fn unescape_16(src: &[u8], quote: u8, out: &mut [u8], mut p: usize, mut dst: usize) -> usize {
    let n = src.len();
    if n < 16 || out.len() < 16 {
        return unescape_scalar(src, quote, out, p, dst);
    }
    let (last, out_last) = (n - 16, out.len() - 16);
    while p <= last && dst <= out_last {
        let v = U8x16::load(src, p);
        let Some((drop, odd)) = second_quotes(v.eq(quote).bitmask().into(), 15) else {
            break;
        };
        // An odd quote in the last lane waits for the next chunk.
        let odd = usize::from(odd);
        let (v, kept) = compress16(v, !drop & (0xffff >> odd));
        v.store(out, dst);
        dst += kept;
        p += 16 - odd;
    }
    let rest = n - p.min(n);
    if (1..16).contains(&rest) && dst <= out_last {
        let v = U8x16::load(src, last);
        let live = 0xffff << (16 - rest) & 0xffff;
        if let Some((drop, false)) = second_quotes(u64::from(v.eq(quote).bitmask()) & live, 15) {
            let (v, kept) = compress16(v, !drop & live);
            v.store(out, dst);
            return dst + kept;
        }
    }
    unescape_scalar(src, quote, out, p, dst)
}

/// Stops early when `out` is full.
pub(crate) fn unescape_scalar(
    src: &[u8],
    quote: u8,
    out: &mut [u8],
    mut p: usize,
    mut dst: usize,
) -> usize {
    while p < src.len() && dst < out.len() {
        out[dst] = src[p];
        dst += 1;
        let pair = src[p] == quote && src.get(p + 1) == Some(&quote);
        p += 1 + usize::from(pair);
    }
    dst
}

/// Collapses the pairs `m` of one block. Returns the new `dst` and how many
/// bytes were used: none if there is a lone quote.
fn unescape_block(block: &[u8], m: u64, out: &mut [u8], mut dst: usize) -> (usize, usize) {
    let Some((drop, odd)) = second_quotes(m, 63) else {
        return (dst, 0);
    };
    let odd = usize::from(odd);
    let keep = !drop & (u64::MAX >> odd);
    for lane in 0..4 {
        let (v, kept) = compress16(U8x16::load(block, 16 * lane), keep >> (16 * lane));
        v.store(out, dst);
        dst += kept;
    }
    (dst, 64 - odd)
}

/// One pass over a long field: whole blocks where it has no quotes, a copy and
/// a short step over an isolated pair, and shuffles for dense ones.
fn unescape_long(src: &[u8], quote: u8, out: &mut [u8]) -> usize {
    let (mut p, mut dst) = (0, 0);
    let (last, out_last) = (src.len() - 64, out.len() - 64);
    while p <= last && dst <= out_last {
        let v = U8x64::load(src, p);
        let m = v.eq(quote).bitmask();
        if m == 0 {
            v.store(out, dst);
            (p, dst) = (p + 64, dst + 64);
            continue;
        }
        let k = m.trailing_zeros() as usize;
        if k <= 62 && m >> k & 3 == 3 && (k >= 6 || m.count_ones() <= 6) {
            v.store(out, dst);
            (p, dst) = (p + k + 2, dst + k + 1);
            continue;
        }
        let (next, used) = unescape_block(&src[p..p + 64], m, out, dst);
        if used == 0 {
            return unescape_scalar(src, quote, out, p, dst);
        }
        (p, dst) = (p + used, next);
    }
    unescape_16(src, quote, out, p, dst)
}

/// Collapses `src` into `out`, which should be 64 bytes longer. Lone quotes
/// stay. Returns the new length.
pub fn unescape_to_slice(src: &[u8], quote: u8, out: &mut [u8]) -> usize {
    if src.len() >= 64 && out.len() >= 64 {
        unescape_long(src, quote, out)
    } else {
        unescape_16(src, quote, out, 0, 0)
    }
}

/// Collapses up to 63 bytes at `start`, dropping the positions in `drop`: one
/// copy of 64 bytes from behind each of them. Needs 128 bytes of input and room.
#[inline(always)]
pub(crate) fn unescape_short_drops(
    data: &[u8],
    start: usize,
    len: usize,
    drop: u64,
    out: &mut [u8],
) -> usize {
    let src = &data[start..start + 128];
    copy64(src, 0, out, 0);
    let mut m = drop & ((1 << (len & 63)) - 1);
    let mut dropped = 0;
    while m != 0 {
        let d = m.trailing_zeros() as usize;
        m &= m - 1;
        copy64(src, (d + 1) & 63, out, (d - dropped) & 63);
        dropped += 1;
    }
    len - dropped
}

/// `unescape_short_drops` for a field whose quotes all come in pairs.
#[inline(always)]
pub(crate) fn unescape_short_pairs(
    data: &[u8],
    quote: u8,
    start: usize,
    len: usize,
    out: &mut [u8],
) -> Option<usize> {
    if !(1..64).contains(&len) || start > data.len() || data.len() - start < 128 || out.len() < 128
    {
        return None;
    }
    let m = U8x64::load(data, start).eq(quote).bitmask() & ((1 << len) - 1);
    let parity = prefix_xor(m);
    if parity & !m != 0 || parity >> (len - 1) & 1 != 0 {
        return None;
    }
    Some(unescape_short_drops(data, start, len, m & !parity, out))
}

/// Collapses a field inside one block, whose quotes to drop are known.
#[inline]
pub(crate) fn unescape_drop64(
    data: &[u8],
    quote: u8,
    start: usize,
    end: usize,
    drop: u64,
    out: &mut [u8],
) -> usize {
    let len = end - start;
    let avail = data.len().saturating_sub(start);
    if out.len() < 128 || avail < 64 || len > 63 {
        return unescape_pairs(&data[start..end], quote, out);
    }
    let rest = drop & drop.wrapping_sub(1);
    if rest == 0 {
        let k = drop.trailing_zeros() as usize & 63;
        if len <= 32 && k < 32 {
            let src = &data[start..start + 64];
            copy32(src, 0, out, 0);
            copy32(src, k + 1, out, k);
            return len - 1;
        }
        if avail >= 128 {
            let src = &data[start..start + 128];
            copy64(src, 0, out, 0);
            copy64(src, k + 1, out, k);
            return len - 1;
        }
    } else if rest & (rest - 1) == 0 && len <= 32 {
        let k = drop.trailing_zeros() as usize & 31;
        let l = rest.trailing_zeros() as usize & 31;
        let src = &data[start..start + 64];
        copy32(src, 0, out, 0);
        copy32(src, k + 1, out, k);
        copy32(src, l + 1, out, l - 1);
        return len - 2;
    }
    if avail >= 128 {
        return unescape_short_drops(data, start, len, drop, out);
    }
    let src = &data[start..start + 64];
    let (mut p, mut dst) = (0, 0);
    while p < len {
        let live = 0xffff >> (16 - (len - p).min(16));
        let (v, kept) = compress16(U8x16::load(src, p), !(drop >> p) & live);
        v.store(out, dst & 63);
        dst += kept;
        p += 16;
    }
    dst
}

/// The byte-wise fallback for text whose quotes all come in pairs.
fn unescape_pairs(field: &[u8], quote: u8, out: &mut [u8]) -> usize {
    let (mut p, mut dst) = (0, 0);
    while p < field.len() {
        out[dst] = field[p];
        dst += 1;
        p += if field[p] == quote { 2 } else { 1 };
    }
    dst
}

/// Collapses a field of up to 256 bytes that crosses blocks. All quotes come in
/// pairs.
#[inline]
pub(crate) fn unescape_straddle(
    data: &[u8],
    quote: u8,
    start: usize,
    end: usize,
    out: &mut [u8],
) -> usize {
    let len = end - start;
    if len <= 32 && start <= data.len() && data.len() - start >= 64 && out.len() >= 64 {
        let src = &data[start..start + 64];
        let live = 0xffff_ffffu64 >> (32 - len.max(1));
        let m = u64::from(U8x32::load(src, 0).eq(quote).bitmask()) & live;
        let k = m.trailing_zeros() as usize & 31;
        let rest = m ^ (3 << k);
        if rest == 0 {
            copy32(src, 0, out, 0);
            copy32(src, k + 2, out, k + 1);
            return len - 1;
        }
        let l = rest.trailing_zeros() as usize & 31;
        if l > k + 1 && l <= 30 && rest == 3 << l {
            copy32(src, 0, out, 0);
            copy32(src, k + 2, out, k + 1);
            copy32(src, l + 2, out, l);
            return len - 2;
        }
        let keep = !(m & !prefix_xor(m)) & live;
        let (v, n) = compress16(U8x16::load(src, 0), keep);
        v.store(out, 0);
        if len <= 16 {
            return n;
        }
        let (v, more) = compress16(U8x16::load(src, 16), keep >> 16);
        v.store(out, n & 31);
        return n + more;
    }
    if let Some(n) = unescape_short_pairs(data, quote, start, len, out) {
        return n;
    }
    if start > end || end > data.len() || data.len() - end < 16 || out.len() < SCRATCH - 48 {
        return unescape_pairs(&data[start..end], quote, out);
    }
    let src = &data[start..end + 16];
    let (mut p, mut dst, mut open) = (0, 0, 0);
    while p < len {
        let v = U8x16::load(src, p);
        let live = 0xffff >> (16 - (len - p).min(16));
        let m = u64::from(v.eq(quote).bitmask()) & live;
        // `open` says that the previous chunk ended inside a pair.
        let parity = prefix_xor(m) & 0xffff ^ open;
        open = if parity >> 15 & 1 != 0 { 0xffff } else { 0 };
        let (v, kept) = compress16(v, !(m & !parity) & live);
        v.store(out, dst & 4095);
        dst += kept;
        p += 16;
    }
    dst
}

#[inline]
pub(crate) fn emit_raw<S: FieldSink>(
    sink: &mut S,
    data: &[u8],
    o: &Options,
    start: usize,
    end: usize,
    quoting: Quoting,
) {
    let span = FieldSpan {
        start,
        end,
        quoting,
    };
    sink.on_field(span.slice(data), o, span);
}

/// `emit_raw` that compiles to no panic and no branch.
#[inline(always)]
pub(crate) fn emit_clamped<S: FieldSink>(sink: &mut S, data: &[u8], o: &Options, span: FieldSpan) {
    let end = span.end.min(data.len());
    let start = span.start.min(end);
    sink.on_field(&data[start..end], o, span);
}

fn emit_escaped<S: FieldSink>(
    sink: &mut S,
    data: &[u8],
    o: &Options,
    span: FieldSpan,
    un: &mut Unescape,
) {
    let raw = span.slice(data);
    let need = raw.len() + 64;
    let out = if need <= un.scratch.len() {
        &mut un.scratch
    } else {
        if un.overflow.len() < need {
            let len = need.max(un.overflow.len() * 2).max(SCRATCH);
            un.overflow.resize(len, 0);
        }
        &mut un.overflow
    };
    let n = unescape_to_slice(raw, o.quote, out);
    sink.on_field(&out[..n], o, span);
}

/// Emits an escaped field inside one block.
#[inline]
pub(crate) fn emit_escaped_drop64<S: FieldSink>(
    sink: &mut S,
    data: &[u8],
    o: &Options,
    span: FieldSpan,
    drop: u64,
    un: &mut Unescape,
) {
    let out = &mut un.scratch;
    let n = unescape_drop64(data, o.quote, span.start, span.end, drop, out);
    sink.on_field(&out[..n], o, span);
}

/// Emits an escaped field that began in an earlier block.
#[inline]
pub(crate) fn emit_escaped_straddle<S: FieldSink>(
    sink: &mut S,
    data: &[u8],
    o: &Options,
    span: FieldSpan,
    un: &mut Unescape,
) {
    if span.end > span.start && span.end - span.start > 256 {
        return emit_escaped(sink, data, o, span, un);
    }
    let out = &mut un.scratch;
    let n = unescape_straddle(data, o.quote, span.start, span.end, out);
    sink.on_field(&out[..n], o, span);
}

pub(crate) fn emit_quoted<S: FieldSink>(
    sink: &mut S,
    data: &[u8],
    o: &Options,
    start: usize,
    end: usize,
    quoting: Quoting,
    un: &mut Unescape,
) {
    if quoting == Quoting::Escaped && sink.unescape() {
        emit_escaped(
            sink,
            data,
            o,
            FieldSpan {
                start,
                end,
                quoting,
            },
            un,
        );
    } else {
        emit_raw(sink, data, o, start, end, quoting);
    }
}

/// Replaces `out` with `data[start..end]` after collapsing doubled quotes. An
/// impossible range gives nothing.
pub fn unescape_into(data: &[u8], opts: &Options, start: usize, end: usize, out: &mut Vec<u8>) {
    if start >= end || end > data.len() {
        return out.clear();
    }
    let need = end - start;
    let room = if need < 64 && data.len() - start >= 128 {
        128
    } else {
        need + if need >= 64 {
            64
        } else if need >= 16 {
            16
        } else {
            0
        }
    };
    if out.len() < room {
        out.resize(room, 0);
    }
    let quick = match room {
        128 => unescape_short_pairs(data, opts.quote, start, need, &mut out[..room]),
        _ => None,
    };
    let len =
        quick.unwrap_or_else(|| unescape_to_slice(&data[start..end], opts.quote, &mut out[..room]));
    out.truncate(len);
}
