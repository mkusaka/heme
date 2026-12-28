//! `pkg/deflate/deflate/inflate/prefix.blood`.
use super::*;

/// Decodes into `buf` starting at `base` without a reusable scratch workspace.
pub(crate) fn inflate_body_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    size: Size,
    check_adler: bool,
    buf: &mut Vec<u8>,
    base: u64,
) -> Result<(u64, u64, u32), Error> {
    let mut fix_ready = false;
    let mut fix_window = 0u64;
    let mut fix_totals: Vec<u8> = Vec::new();
    let mut fix_steps: Vec<Step> = Vec::new();
    inflate_body_with(
        input,
        options,
        max_window,
        size,
        check_adler,
        buf,
        base,
        |blk, bits, dst, out| match 'try_1: {
            let res: Option<u64> = match blk {
                TableBlock::Fixed12 => {
                    match decode_fixed_12(
                        input,
                        bits,
                        max_window,
                        &mut fix_totals,
                        &mut fix_steps,
                        &mut fix_ready,
                        &mut fix_window,
                        dst,
                        out,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    None
                }
                TableBlock::Dynamic {
                    tiny,
                    is_final,
                    blocks_done,
                    most,
                } => {
                    if tiny {
                        match decode_dynamic_compact_stack(input, bits, max_window, dst, out) {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        };
                        None
                    } else if most <= 10 {
                        Some(
                            match inflate_dynamic_small(
                                input,
                                bits,
                                options,
                                max_window,
                                is_final,
                                blocks_done,
                                dst,
                                out,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            },
                        )
                    } else if most == 11 {
                        Some(
                            match inflate_dynamic_mid(
                                input,
                                bits,
                                options,
                                max_window,
                                is_final,
                                blocks_done,
                                dst,
                                out,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            },
                        )
                    } else {
                        Some(
                            match inflate_dynamic_large(
                                input,
                                bits,
                                options,
                                max_window,
                                is_final,
                                blocks_done,
                                most,
                                dst,
                                out,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_1 Err(e),
                            },
                        )
                    }
                }
            };
            Ok(Ok(res))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Byte counts returned by [[inflate_consumed_into]], [[inflate_consumed_with_scratch_into]],
/// [[inflate_zlib_consumed_into]], and [[inflate_zlib_consumed_with_scratch_into]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InflatedInto {
    pub written: u64,
    pub consumed: u64,
}
rt::shown_piece!(InflatedInto);
impl std::fmt::Display for InflatedInto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "InflatedInto {{ written: {}, consumed: {} }}",
            self.written, self.consumed
        )
    }
}

/// Outcome of [[inflate_prefix_with_scratch_into]], [[inflate_prefix_into]],
/// [[inflate_zlib_prefix_with_scratch_into]], and [[inflate_zlib_prefix_into]].
///
/// - `Complete`: the stream finished cleanly within `options.max_out` bytes (and, for zlib, the
///   4-byte Adler-32 trailer was present and matched). `consumed` is the offset just past the end
///   of the final DEFLATE block (raw) or the 4-byte Adler-32 trailer (zlib).
/// - `PrefixReached`: `options.max_out` decoded bytes were appended (`written == options.max_out`)
///   and the stream had not finished (more uncompressed output remains, or for `options.max_out > 0`
///   the input ended before the final end-of-block symbol was reached). For zlib streams, the
///   Adler-32 trailer is not verified when returning `PrefixReached` because the full stream was
///   not decoded.
/// - `NeedInput`: the input ended before `options.max_out` decoded bytes were produced and before
///   the stream finished (including a truncated zlib header, a missing or partial 4-byte Adler-32
///   trailer after final end-of-block, or truncated input before the first symbol/EOB when
///   `options.max_out == 0`).
///
/// On `PrefixReached` and `NeedInput`, `written` is the number of bytes appended after `out`'s
/// prior contents and `consumed` is the byte-aligned offset (rounded up past any partially read
/// byte, `<= input.len()`) where decoding stopped. Because prefix inflation
/// is stateless and does not retain mid-symbol bit state, callers retrying with more input should
/// re-pass the slice starting from offset `0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InflatePrefix {
    Complete { written: u64, consumed: u64 },
    PrefixReached { written: u64, consumed: u64 },
    NeedInput { written: u64, consumed: u64 },
}
rt::shown_piece!(InflatePrefix);
impl std::fmt::Display for InflatePrefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InflatePrefix::Complete {
                written: v0,
                consumed: v1,
            } => write!(
                f,
                "InflatePrefix.Complete {{ written: {}, consumed: {} }}",
                v0, v1
            ),
            InflatePrefix::PrefixReached {
                written: v0,
                consumed: v1,
            } => write!(
                f,
                "InflatePrefix.PrefixReached {{ written: {}, consumed: {} }}",
                v0, v1
            ),
            InflatePrefix::NeedInput {
                written: v0,
                consumed: v1,
            } => write!(
                f,
                "InflatePrefix.NeedInput {{ written: {}, consumed: {} }}",
                v0, v1
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlockStep {
    Done,
    PrefixReached,
    NeedInput,
}

#[inline]
pub(crate) fn truncated_step(used: u64, limit: u64) -> BlockStep {
    if used == limit && limit > 0 {
        BlockStep::PrefixReached
    } else {
        BlockStep::NeedInput
    }
}

#[inline]
pub(crate) fn prefix_written(status: InflatePrefix) -> u64 {
    match status {
        InflatePrefix::Complete { written, .. }
        | InflatePrefix::PrefixReached { written, .. }
        | InflatePrefix::NeedInput { written, .. } => written,
    }
}

pub(crate) fn stored_block_prefix(
    input: &[u8],
    bits: &mut Bits,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<BlockStep, Error> {
    let at = byte_position(*bits);
    if input.len() as u64 - at < 4 {
        return Ok(truncated_step(out.used, out.limit));
    }
    let header = load_u32_le(input, at) as u64;
    let len = header & 0xffff;
    if len ^ 0xffff != header >> 16 {
        return Err(Error::Malformed);
    }
    let rem_out = out.limit - out.used;
    let start = at + 4;
    let avail = input.len() as u64 - start;
    let need = len.min(rem_out);
    let take = need.min(avail);
    if take > 0 {
        if take > buf.len() as u64 - (out.base + out.used) {
            grow_output(buf, out.base, out.used, take, out.limit)?;
        }
        rt::bytes::buf_copy(buf, out.base + out.used, input, start, take);
        out.used += take;
        if out.check_adler && out.used - out.adler_pos >= ADLER_SLICE {
            flush_adler(buf, out);
        }
    }
    *bits = Bits {
        at: start + take,
        buffer: 0,
        count: 0,
    };
    if avail < need {
        Ok(BlockStep::NeedInput)
    } else if len > rem_out {
        Ok(BlockStep::PrefixReached)
    } else {
        Ok(BlockStep::Done)
    }
}

/// Decodes one compressed block up to `out.limit`, clamping a match that crosses `out.limit` and
/// distinguishing block completion, reached prefix, and truncated input without touching the
/// whole-stream decode loops.
pub(crate) fn decode_prefix_block(
    input: &[u8],
    bits: &mut Bits,
    lit_tbl: &[u16],
    lit_mask: u64,
    lit_bits: u64,
    dist_tbl: &[u16],
    dist_mask: u64,
    dist_bits: u64,
    lit_lens: &[u8],
    dist_lens: &[u8],
    lit_meta: &mut CompactMeta,
    lit_sorted: &mut [u16],
    dist_meta: &mut CompactMeta,
    dist_sorted: &mut [u16],
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<BlockStep, Error> {
    if out.base > buf.len() as u64
        || out.used > out.limit
        || out.used > (buf.len() as u64).wrapping_sub(out.base)
        || lit_bits > 9
        || dist_bits > 6
        || (lit_tbl.len() as u64) <= lit_mask
        || (dist_tbl.len() as u64) <= dist_mask
    {
        return Err(Error::Malformed);
    }
    let in_len = input.len() as u64;
    let has_in = in_len >= 8;
    let in_safe = if has_in { in_len.wrapping_sub(8) } else { 0 };
    let mut pos = out.used;
    let mut reader = *bits;
    while true {
        let span = (buf.len() as u64).wrapping_sub(out.base).min(out.limit);
        if has_in && reader.at <= in_safe && pos < span {
            let dst = &mut buf[out.base as usize..out.base.wrapping_add(span) as usize];
            let mut at = reader.at;
            let mut buffer = reader.buffer;
            let mut count = reader.count;
            while at <= in_safe && pos < span {
                if count < 15 {
                    buffer |= load_u64_le(input, at) << (count & 63);
                    at = at.wrapping_add((63 ^ (count & 63)) >> 3);
                    count |= 56;
                }
                let e = lit_tbl[(buffer & lit_mask) as usize] as u64;
                if e < 0x1000 {
                    let w = e & 15;
                    dst[pos as usize] = (e >> 4) as u8;
                    pos = pos.wrapping_add(1);
                    buffer = buffer.wrapping_shr(w as u32);
                    count = count.wrapping_sub(w);
                    continue;
                }
                if e == 0xffff {
                    break;
                }
                let sym = e >> 4;
                let w = e & 15;
                if sym == 256 {
                    *bits = Bits {
                        at,
                        buffer: buffer.wrapping_shr(w as u32),
                        count: count.wrapping_sub(w),
                    };
                    out.used = pos;
                    return Ok(BlockStep::Done);
                }
                if sym > 285 {
                    return Err(Error::Malformed);
                }
                let save_at = at;
                let save_buf = buffer;
                let save_cnt = count;
                buffer = buffer.wrapping_shr(w as u32);
                count = count.wrapping_sub(w);
                if count < 24 {
                    if at > in_safe {
                        at = save_at;
                        buffer = save_buf;
                        count = save_cnt;
                        break;
                    }
                    buffer |= load_u64_le(input, at) << (count & 63);
                    at = at.wrapping_add((63 ^ (count & 63)) >> 3);
                    count |= 56;
                }
                let li = sym.wrapping_sub(257);
                let lex = LENGTH_EXTRA[li as usize] as u64 & 15;
                let length = (LENGTH_BASE[li as usize] as u64)
                    .wrapping_add((buffer & 1u64.wrapping_shl(lex as u32).wrapping_sub(1)));
                buffer = buffer.wrapping_shr(lex as u32);
                count = count.wrapping_sub(lex);
                let de = dist_tbl[(buffer & dist_mask) as usize] as u64;
                if de == 0xffff {
                    at = save_at;
                    buffer = save_buf;
                    count = save_cnt;
                    break;
                }
                let dsym = de >> 4;
                let dw = de & 15;
                if dsym > 29 {
                    return Err(Error::Malformed);
                }
                buffer = buffer.wrapping_shr(dw as u32);
                count = count.wrapping_sub(dw);
                let dex = DIST_EXTRA[dsym as usize] as u64 & 15;
                let dist = (DIST_BASE[dsym as usize] as u64)
                    .wrapping_add((buffer & 1u64.wrapping_shl(dex as u32).wrapping_sub(1)));
                if dist == 0 || dist > pos || dist > max_window {
                    return Err(Error::Malformed);
                }
                if length > span.wrapping_sub(pos) {
                    at = save_at;
                    buffer = save_buf;
                    count = save_cnt;
                    break;
                }
                buffer = buffer.wrapping_shr(dex as u32);
                count = count.wrapping_sub(dex);
                if dist >= 8 && length <= 8 && span.wrapping_sub(pos) >= 8 {
                    store_u64_le(dst, pos, load_u64_le(dst, pos.wrapping_sub(dist)));
                } else {
                    copy_match(dst, pos, dist, length);
                }
                pos = pos.wrapping_add(length);
            }
            reader = Bits { at, buffer, count };
        }
        let start = reader;
        if reader.count < 15 {
            refill(input, &mut reader);
        }
        let e = lit_tbl[(reader.buffer & lit_mask) as usize] as u64;
        let mut sym: u64 = 0;
        let mut w: u64 = 0;
        if e != 0xffff {
            sym = e >> 4;
            w = e & 15;
        } else {
            if !lit_meta.tail_ready {
                compact_fill_tail(lit_lens, lit_bits, lit_meta, lit_sorted);
            }
            let r = compact_find(lit_meta, lit_sorted, reader.buffer);
            if r == 0 {
                if compact_is_lone(lit_meta) && reader.count == 0 {
                    *bits = start;
                    out.used = pos;
                    return Ok(truncated_step(pos, out.limit));
                }
                return Err(Error::Malformed);
            }
            w = r & 0xff;
            sym = r >> 8;
        }
        if w > reader.count {
            *bits = start;
            out.used = pos;
            return Ok(truncated_step(pos, out.limit));
        }
        if sym < 256 {
            if pos == out.limit {
                *bits = start;
                out.used = pos;
                return Ok(BlockStep::PrefixReached);
            }
            if pos == span {
                grow_output(buf, out.base, pos, 1, out.limit)?;
            }
            let dst =
                &mut buf[out.base as usize..out.base.wrapping_add(pos).wrapping_add(1) as usize];
            dst[pos as usize] = sym as u8;
            pos = pos.wrapping_add(1);
            reader.buffer = reader.buffer.wrapping_shr(w as u32);
            reader.count = reader.count.wrapping_sub(w);
        } else if sym == 256 {
            *bits = Bits {
                at: reader.at,
                buffer: reader.buffer.wrapping_shr(w as u32),
                count: reader.count.wrapping_sub(w),
            };
            out.used = pos;
            return Ok(BlockStep::Done);
        } else if sym > 285 {
            return Err(Error::Malformed);
        } else {
            reader.buffer = reader.buffer.wrapping_shr(w as u32);
            reader.count = reader.count.wrapping_sub(w);
            let li = sym.wrapping_sub(257);
            let lex = LENGTH_EXTRA[li as usize] as u64;
            if reader.count < lex {
                refill(input, &mut reader);
                if reader.count < lex {
                    *bits = start;
                    out.used = pos;
                    return Ok(truncated_step(pos, out.limit));
                }
            }
            let length = (LENGTH_BASE[li as usize] as u64)
                .wrapping_add((reader.buffer & 1u64.wrapping_shl(lex as u32).wrapping_sub(1)));
            reader.buffer = reader.buffer.wrapping_shr(lex as u32);
            reader.count = reader.count.wrapping_sub(lex);
            if reader.count < 15 {
                refill(input, &mut reader);
            }
            let de = dist_tbl[(reader.buffer & dist_mask) as usize] as u64;
            let mut dsym: u64 = 0;
            let mut dw: u64 = 0;
            if de != 0xffff {
                dsym = de >> 4;
                dw = de & 15;
            } else {
                if !dist_meta.tail_ready {
                    compact_fill_tail(dist_lens, dist_bits, dist_meta, dist_sorted);
                }
                let dr = compact_find(dist_meta, dist_sorted, reader.buffer);
                if dr == 0 {
                    if compact_is_lone(dist_meta) && reader.count == 0 {
                        *bits = start;
                        out.used = pos;
                        return Ok(truncated_step(pos, out.limit));
                    }
                    return Err(Error::Malformed);
                }
                dw = dr & 0xff;
                dsym = dr >> 8;
            }
            if dw > reader.count {
                *bits = start;
                out.used = pos;
                return Ok(truncated_step(pos, out.limit));
            }
            if dsym > 29 {
                return Err(Error::Malformed);
            }
            reader.buffer = reader.buffer.wrapping_shr(dw as u32);
            reader.count = reader.count.wrapping_sub(dw);
            let dex = DIST_EXTRA[dsym as usize] as u64;
            if reader.count < dex {
                refill(input, &mut reader);
                if reader.count < dex {
                    *bits = start;
                    out.used = pos;
                    return Ok(truncated_step(pos, out.limit));
                }
            }
            let dist = (DIST_BASE[dsym as usize] as u64)
                .wrapping_add((reader.buffer & 1u64.wrapping_shl(dex as u32).wrapping_sub(1)));
            if dist == 0 || dist > pos || dist > max_window {
                return Err(Error::Malformed);
            }
            let rem_out = out.limit.wrapping_sub(pos);
            if length > rem_out {
                if rem_out > 0 {
                    if rem_out > span.wrapping_sub(pos) {
                        grow_output(buf, out.base, pos, rem_out, out.limit)?;
                    }
                    let dst = &mut buf[out.base as usize
                        ..out.base.wrapping_add(pos).wrapping_add(rem_out) as usize];
                    copy_match(dst, pos, dist, rem_out);
                    pos = pos.wrapping_add(rem_out);
                }
                *bits = start;
                out.used = pos;
                return Ok(BlockStep::PrefixReached);
            }
            reader.buffer = reader.buffer.wrapping_shr(dex as u32);
            reader.count = reader.count.wrapping_sub(dex);
            if length > span.wrapping_sub(pos) {
                grow_output(buf, out.base, pos, length, out.limit)?;
            }
            let cur_span = (buf.len() as u64).wrapping_sub(out.base).min(out.limit);
            let dst = &mut buf[out.base as usize..out.base.wrapping_add(cur_span) as usize];
            copy_match(dst, pos, dist, length);
            pos = pos.wrapping_add(length);
        }
        if out.check_adler && pos.wrapping_sub(out.adler_pos) >= ADLER_SLICE {
            out.used = pos;
            flush_adler(buf, out);
        }
    }
    Ok(BlockStep::Done)
}

pub(crate) fn decode_prefix_fixed(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<BlockStep, Error> {
    let mut lit_meta = compact_meta_empty();
    let mut dist_meta = compact_meta_empty();
    let mut lit_sorted = [0u16; 1];
    let mut dist_sorted = [0u16; 1];
    let empty_lens = [0u8; 1];
    let step = decode_prefix_block(
        input,
        bits,
        &FIXED_LIT_9,
        511,
        9,
        &FIXED_DIST_5,
        31,
        5,
        &empty_lens,
        &empty_lens,
        &mut lit_meta,
        &mut lit_sorted,
        &mut dist_meta,
        &mut dist_sorted,
        max_window,
        buf,
        out,
    )?;
    if matches!(step, BlockStep::Done) && out.check_adler && out.used - out.adler_pos >= ADLER_SLICE
    {
        flush_adler(buf, out);
    }
    Ok(step)
}

pub(crate) fn decode_prefix_dynamic(
    input: &[u8],
    bits: &mut Bits,
    block_start: Bits,
    max_window: u64,
    lit_sorted: &mut [u16],
    dist_sorted: &mut [u16],
    lengths: &mut [u8],
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<BlockStep, Error> {
    let (hlit, total) = match read_dynamic_lengths(input, bits, lengths) {
        Ok(v) => v,
        Err(Error::Truncated) => {
            *bits = block_start;
            return Ok(truncated_step(out.used, out.limit));
        }
        Err(e) => return Err(e),
    };
    if hlit > total || total > 316 || lengths.len() < 328 {
        return Err(Error::Malformed);
    }
    let mut lit_tbl = [COMPACT_NONE; 256];
    let mut dist_tbl = [COMPACT_NONE; 64];
    let mut lit_meta = compact_meta_empty();
    let mut dist_meta = compact_meta_empty();
    let lit_bits = compact_build_table(
        &lengths[..hlit as usize],
        COMPACT_LIT_BITS,
        false,
        &mut lit_meta,
        &mut lit_tbl,
    );
    if lit_bits == 0 {
        return Err(Error::Malformed);
    }
    let dist_bits = compact_build_table(
        &lengths[hlit as usize..total as usize],
        COMPACT_DIST_BITS,
        true,
        &mut dist_meta,
        &mut dist_tbl,
    );
    if dist_bits == 0 {
        return Err(Error::Malformed);
    }
    let step = decode_prefix_block(
        input,
        bits,
        &lit_tbl,
        (1u64 << lit_bits) - 1,
        lit_bits,
        &dist_tbl,
        (1u64 << dist_bits) - 1,
        dist_bits,
        &lengths[..hlit as usize],
        &lengths[hlit as usize..total as usize],
        &mut lit_meta,
        lit_sorted,
        &mut dist_meta,
        dist_sorted,
        max_window,
        buf,
        out,
    )?;
    if matches!(step, BlockStep::Done) && out.check_adler && out.used - out.adler_pos >= ADLER_SLICE
    {
        flush_adler(buf, out);
    }
    Ok(step)
}

pub(crate) fn inflate_prefix_body_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    check_adler: bool,
    lit_sorted: &mut [u16],
    dist_sorted: &mut [u16],
    lengths: &mut [u8],
    buf: &mut Vec<u8>,
    base: u64,
) -> Result<(InflatePrefix, u32), Error> {
    let initial = bounded_initial(input.len() as u64, options);
    if initial > 0 {
        if initial > u64::MAX - base {
            return Err(Error::OutputTooLarge);
        }
        deflate_grow_u8(buf, base, base + initial);
    }
    let mut out = Output {
        base,
        used: 0,
        limit: options.max_out,
        adler: 1,
        adler_pos: 0,
        check_adler,
    };
    let mut bits = Bits {
        at: 0,
        buffer: 0,
        count: 0,
    };
    for _ in 0..options.max_blocks {
        let block_start = bits;
        let header: u64 = match read_bits(input, &mut bits, 3) {
            Ok(v) => v,
            Err(Error::Truncated) => {
                let consumed = byte_position(block_start);
                let status: InflatePrefix = match truncated_step(out.used, out.limit) {
                    BlockStep::PrefixReached => InflatePrefix::PrefixReached {
                        written: out.used,
                        consumed,
                    },
                    BlockStep::NeedInput | BlockStep::Done => InflatePrefix::NeedInput {
                        written: out.used,
                        consumed,
                    },
                };
                return Ok((status, out.adler));
            }
            Err(e) => return Err(e),
        };
        let is_final = header & 1 != 0;
        let kind = header >> 1;
        let step: BlockStep = if kind == 0 {
            stored_block_prefix(input, &mut bits, buf, &mut out)?
        } else if kind == 1 {
            decode_prefix_fixed(input, &mut bits, max_window, buf, &mut out)?
        } else if kind == 2 {
            decode_prefix_dynamic(
                input,
                &mut bits,
                block_start,
                max_window,
                lit_sorted,
                dist_sorted,
                lengths,
                buf,
                &mut out,
            )?
        } else {
            return Err(Error::Malformed);
        };
        match step {
            BlockStep::Done => {
                if is_final {
                    flush_adler(buf, &mut out);
                    return Ok((
                        InflatePrefix::Complete {
                            written: out.used,
                            consumed: byte_position(bits),
                        },
                        out.adler,
                    ));
                }
            }
            BlockStep::PrefixReached => {
                return Ok((
                    InflatePrefix::PrefixReached {
                        written: out.used,
                        consumed: byte_position(bits),
                    },
                    out.adler,
                ));
            }
            BlockStep::NeedInput => {
                return Ok((
                    InflatePrefix::NeedInput {
                        written: out.used,
                        consumed: byte_position(bits),
                    },
                    out.adler,
                ));
            }
        }
    }
    Err(Error::BlockLimit)
}
