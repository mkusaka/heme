//! `pkg/zstd/zstd/decode/stream.blood`.
use super::*;

/// The decoder's resumable position in the RFC 8878 wire stream.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DecodePhase {
    Magic,
    SkipSize,
    SkipBody,
    FrameHeader,
    BlockHeader,
    BlockData,
    Checksum,
}

/// Streaming RFC 8878 decoder: accepts arbitrary chunk splits (including 1-byte and empty chunks),
/// never pre-allocates from an untrusted window or content size, bounds live window memory by
/// `<= 2 * min(declared_window, max_window) + 128 KiB`, and bounds output by
/// `DecodeOptions.max_out` while bounding back-references by `min(window, DecodeOptions.max_window)`.
/// `push_bounded` stages one decoded block in the window and emits it in budget-sized pieces, so a
/// bounded step resumes at an exact byte of that block without re-decoding or losing history.
#[derive(Clone, Debug)]
pub struct Decoder {
    pub(crate) opts: DecodeOptions,
    pub(crate) phase: DecodePhase,
    pub(crate) hdr: [u8; 16],
    pub(crate) have: u64,
    pub(crate) need: u64,
    pub(crate) body: Vec<u8>,
    pub(crate) win: Vec<u8>,
    pub(crate) base: u64,
    pub(crate) hist: u64,
    pub(crate) frame: FrameState,
    pub(crate) xh: Xxh64,
    pub(crate) has_ck: bool,
    pub(crate) has_size: bool,
    pub(crate) content_size: u64,
    pub(crate) frame_out_start: u64,
    pub(crate) eff_window: u64,
    pub(crate) block_limit: u64,
    pub(crate) last_block: bool,
    pub(crate) block_kind: u64,
    pub(crate) block_size: u64,
    pub(crate) emit_from: u64,
    pub(crate) emit_to: u64,
    pub(crate) skip_rem: u64,
    pub(crate) total: u64,
    pub(crate) frames: u64,
    pub(crate) seen_any: bool,
    pub(crate) win_slides: u64,
    pub(crate) dict: Dict,
    pub(crate) has_dict: bool,
    pub(crate) dict_prefix_len: u64,
}

pub(crate) const DICT_PREFIX_MAX: u64 = 65_536;

/// Stages a persistent copy of `d`'s dictionary content (up to 64 KiB) at `d.win[0..clen]` so
/// reused non-linear frames can reference dictionary history directly via the contiguous sequence
/// fast paths without per-sequence boundary checks or copying across `Decoder.reset`.
/// Returns `clen` when staged, `0` (leaving `dict_prefix_len` unchanged) if the window is not
/// idle, or `0` (clearing `dict_prefix_len`) when absent or oversized.
pub(crate) fn decoder_ensure_dict_prefix(d: &mut Decoder, first_room: u64) -> u64 {
    if d.emit_from != d.emit_to || d.base != 0 || d.hist != 0 {
        return 0;
    }
    if !d.has_dict {
        d.dict_prefix_len = 0;
        return 0;
    }
    let raw = &d.dict.raw[..];
    if d.dict.content_off > raw.len() as u64 {
        d.dict_prefix_len = 0;
        return 0;
    }
    let content = &raw[d.dict.content_off as usize..raw.len()];
    let clen: u64 = content.len() as u64;
    if clen == 0 || clen > DICT_PREFIX_MAX {
        d.dict_prefix_len = 0;
        return 0;
    }
    let capped_room: u64 = min_u64(first_room, BLOCK_MAX);
    if d.dict_prefix_len == clen && d.win.len() as u64 >= clen {
        return clen;
    }
    let init_want: u64 = clen.wrapping_add(capped_room);
    let target: u64 = grow_target(init_want, init_want);
    if (d.win.len() as u64) < target {
        zstd_grow_u8(&mut d.win, 0, target);
    }
    if d.win.len() as u64 >= clen {
        let dst = &mut d.win[..clen as usize];
        if dst.len() as u64 >= clen {
            copy_slice_bytes(dst, 0, content, 0, clen);
            d.dict_prefix_len = clen;
            return clen;
        }
    }
    d.dict_prefix_len = 0;
    0
}

#[inline]
pub(crate) fn decoder_set_phase(d: &mut Decoder, phase: DecodePhase, need: u64) {
    d.phase = phase;
    d.have = 0;
    d.need = need;
}

/// Buffers up to `need` header bytes from `chunk`, returning the advanced cursor.
pub(crate) fn decoder_take_hdr(d: &mut Decoder, chunk: &[u8], at: u64, need: u64) -> u64 {
    let n: u64 = min_u64(need - d.have, chunk.len() as u64 - at);
    for i in 0..n {
        d.hdr[(d.have + i) as usize] = chunk[(at + i) as usize];
    }
    d.have = d.have + n;
    at + n
}

/// Buffers the remaining `d.need` block payload bytes in `d.body`, returning the advanced cursor.
pub(crate) fn decoder_take_body(d: &mut Decoder, chunk: &[u8], at: u64) -> u64 {
    let n: u64 = min_u64(d.need - d.have, chunk.len() as u64 - at);
    if n > 0 {
        if (d.body.len() as u64) < d.need {
            {
                let new_cap = d.need;
                zstd_grow_u8(&mut d.body, 0, new_cap)
            };
        }
        rt::bytes::buf_copy(&mut d.body, d.have, chunk, at, n);
        d.have = d.have + n;
    }
    at + n
}

/// Remaining aggregate output budget (never a sentinel: `opts.max_out` is a hard bound).
#[inline]
pub(crate) fn decoder_remaining_out(d: &Decoder) -> u64 {
    d.opts.max_out - d.total
}

#[inline]
pub(crate) fn decoder_slide_linear(
    win: &mut Vec<u8>,
    base: &mut u64,
    hist: u64,
    win_slides: &mut u64,
) {
    if hist > 0 {
        rt::bytes::buf_copy_within(win, 0, *base, hist);
    }
    *base = 0;
    *win_slides = (*win_slides).wrapping_add(1);
}

/// Decodes `payload` directly into the bounded window and stages its output for `decoder_emit`,
/// sliding the window only when needed so live memory stays bounded and linear compaction stays
/// amortized. A block that produces nothing advances immediately; any other waits for its staged
/// bytes to leave, then `decoder_end_block` moves on.
pub(crate) fn decoder_complete_block_slice(d: &mut Decoder, payload: &[u8]) -> Result<(), Error> {
    // Zero-copy O(1) circular ring buffer (`d.base` = write cursor, `d.hist` = wrap_end):
    // `win_cap = eff_window + 2 * block_limit` guarantees `wrap_end > eff_window + block_limit`
    // whenever `d.base` wraps back to 0, so the unread tail `[wrap_end - (eff_window - pos) .. wrap_end)`
    // is strictly disjoint from `[0 .. pos + block_limit + 64)` with zero `memmove` copies.
    // Since `block_limit = min(declared_window, 128 KiB)`, normal frames use this path.
    // When `max_window < declared_window` makes `eff_window < block_limit`, a 2x ring would cost
    // `eff_window + 2 * block_limit`; keep one window plus one block and use linear compaction
    // (copy the retained tail to 0, never wrapping back-references into an overlapping tail).
    let linear: bool = d.eff_window < d.block_limit;
    let mut pref: u64 = if !linear
        && d.has_dict
        && d.dict_prefix_len > 0
        && d.hist == 0
        && d.base >= d.dict_prefix_len
    {
        d.dict_prefix_len
    } else {
        0
    };
    if pref == 0 {
        d.dict_prefix_len = 0;
    }
    let base_win_cap: u64 = if linear {
        if d.eff_window > u64::MAX.wrapping_sub(d.block_limit) {
            u64::MAX
        } else {
            d.eff_window.wrapping_add(d.block_limit)
        }
    } else if d.eff_window == 0 {
        d.block_limit
    } else if d.eff_window > u64::MAX.wrapping_sub(2u64.wrapping_mul(d.block_limit)) {
        u64::MAX
    } else {
        d.eff_window.wrapping_add(2u64.wrapping_mul(d.block_limit))
    };
    let win_cap: u64 = if pref > 0 {
        if base_win_cap > u64::MAX.wrapping_sub(pref) {
            u64::MAX
        } else {
            base_win_cap.wrapping_add(pref)
        }
    } else {
        base_win_cap
    };
    let rem_out: u64 = if d.total <= d.opts.max_out {
        d.opts.max_out.wrapping_sub(d.total)
    } else {
        0
    };
    let max_room: u64 = min_u64(d.block_limit, rem_out);
    let room: u64 = if d.has_size {
        let frame_rem: u64 = d
            .content_size
            .wrapping_sub(d.total.wrapping_sub(d.frame_out_start));
        min_u64(max_room, frame_rem)
    } else {
        max_room
    };
    let max_more: u64 = if d.has_size {
        min_u64(
            rem_out,
            d.content_size
                .wrapping_sub(d.total.wrapping_sub(d.frame_out_start)),
        )
    } else {
        rem_out
    };
    let mut linear_comp_defer: bool = false;
    let mut linear_avail: u64 = 0;
    if linear {
        if d.base > 0 {
            let used: u64 = d.base.wrapping_add(d.hist);
            if d.block_kind != 2 {
                let need: u64 = min_u64(room, d.block_size);
                if used > win_cap || need > win_cap.wrapping_sub(used) {
                    {
                        let hist = d.hist;
                        decoder_slide_linear(&mut d.win, &mut d.base, hist, &mut d.win_slides)
                    };
                }
            } else if used > win_cap {
                {
                    let hist = d.hist;
                    decoder_slide_linear(&mut d.win, &mut d.base, hist, &mut d.win_slides)
                };
            } else {
                let avail: u64 = win_cap.wrapping_sub(used);
                if room > avail {
                    linear_comp_defer = true;
                    linear_avail = avail;
                }
            }
        }
    } else if d.base > 0 && d.block_limit <= win_cap && d.base > win_cap.wrapping_sub(d.block_limit)
    {
        d.hist = d.base;
        d.base = 0;
        d.dict_prefix_len = 0;
        pref = 0;
        d.win_slides = d.win_slides.wrapping_add(1);
    }
    let mut start: u64 = if linear {
        d.base.wrapping_add(d.hist)
    } else {
        d.base
    };
    let limit: u64 = start.wrapping_add(room);
    let stream_reach: u64 = if start > u64::MAX.wrapping_sub(max_more) {
        u64::MAX
    } else {
        start.wrapping_add(max_more)
    };
    let alloc_cap: u64 = if linear {
        min_u64(win_cap, stream_reach)
    } else {
        max_u64(d.hist, min_u64(win_cap, stream_reach))
    };
    if linear && d.base == 0 && d.hist == 0 {
        // Reserve the exact capped-window capacity once at frame start (bounded by how far this
        // stream can reach). Growing via BufGrowU8 would geometrically double past the ceiling
        // (40,128 -> 80,256 -> 160,512) on successive 40k/42k/100k raw blocks. Reuse a larger
        // window instead of shrinking and reallocating on every block (for example when
        // `eff_window == 0` resets `base` and `hist` after each block while `max_more` drops),
        // releasing it only once `rem_out == 0` exhausts the stream output budget.
        let target_cap: u64 = grow_target(alloc_cap, alloc_cap);
        if (d.win.len() as u64) < target_cap || (rem_out == 0 && !d.win.is_empty()) {
            d.win = Vec::new();
            if target_cap > 0 {
                zstd_grow_u8(&mut d.win, 0, target_cap);
            }
        }
    }
    let mut out_len: u64 = start;
    let frame_before: u64 = d.total.wrapping_sub(d.frame_out_start);
    let use_prefix_in: bool = pref > 0
        && d.eff_window <= u64::MAX.wrapping_sub(pref)
        && frame_before < d.eff_window
        && room <= d.eff_window.wrapping_sub(frame_before)
        && (room < d.eff_window.wrapping_sub(frame_before)
            || d.has_size
            || rem_out >= d.block_limit);
    let use_prefix_past: bool = pref > 0 && frame_before >= d.eff_window;
    d.frame.start = if linear {
        d.base
    } else if pref > 0 && !use_prefix_in {
        pref
    } else {
        0
    };
    d.frame.window = if use_prefix_in {
        pref.wrapping_add(d.eff_window)
    } else {
        d.eff_window
    };
    d.frame.wrap_end = if linear || pref > 0 {
        0
    } else {
        if start >= d.eff_window { 0 } else { d.hist }
    };
    let eff_frame_before: u64 = if use_prefix_in {
        pref.wrapping_add(frame_before)
    } else {
        frame_before
    };
    let raw_dict = &d.dict.raw[..];
    let dcontent = if d.has_dict
        && !use_prefix_in
        && !use_prefix_past
        && d.dict.content_off <= raw_dict.len() as u64
    {
        &raw_dict[d.dict.content_off as usize..raw_dict.len()]
    } else {
        &raw_dict[..0]
    };
    let dhuff = if d.has_dict && d.dict.has_tables {
        &d.dict.huff_rows[..d.dict.huff_rows.len()]
    } else {
        &[]
    };
    let dseq = if d.has_dict && d.dict.has_tables {
        &d.dict.seq_rows[..d.dict.seq_rows.len()]
    } else {
        &[]
    };
    match 'try_2: {
        if linear_comp_defer {
            if d.block_size == 0 {
                break 'try_2 Err(Error::Corrupt);
            }
            if (payload.len() as u64) < d.block_size {
                break 'try_2 Err(Error::Truncated);
            }
            let blk_in = &payload[..d.block_size as usize];
            let hdr: CompressedBlockHdr = match {
                let block_limit = d.block_limit;
                parse_compressed_block_hdr(blk_in, block_limit, room, dhuff, dseq, &mut d.frame)
            } {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let run_after_slide: bool =
                if hdr.lit_span.len > linear_avail || (linear_avail == 0 && hdr.count > 0) {
                    true
                } else {
                    let sr0: u64 = d.frame.r0;
                    let sr1: u64 = d.frame.r1;
                    let sr2: u64 = d.frame.r2;
                    let overflowed: bool = match 'try_3: {
                        match {
                            let block_limit = d.block_limit;
                            run_compressed_block_body(
                                blk_in,
                                hdr,
                                block_limit,
                                start.wrapping_add(linear_avail),
                                alloc_cap,
                                dcontent,
                                dseq,
                                eff_frame_before,
                                true,
                                &mut d.frame,
                                &mut d.win,
                                &mut out_len,
                            )
                        } {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Error::OutputTooLarge) => true,
                        Err(other) => break 'try_2 Err(other),
                    };
                    if overflowed {
                        d.frame.r0 = sr0;
                        d.frame.r1 = sr1;
                        d.frame.r2 = sr2;
                    }
                    overflowed
                };
            if run_after_slide {
                {
                    let hist = d.hist;
                    decoder_slide_linear(&mut d.win, &mut d.base, hist, &mut d.win_slides)
                };
                start = d.hist;
                out_len = start;
                d.frame.start = 0;
                let retry_reach: u64 = if start > u64::MAX.wrapping_sub(max_more) {
                    u64::MAX
                } else {
                    start.wrapping_add(max_more)
                };
                let retry_cap: u64 = min_u64(win_cap, retry_reach);
                match {
                    let block_limit = d.block_limit;
                    run_compressed_block_body(
                        blk_in,
                        hdr,
                        block_limit,
                        start.wrapping_add(room),
                        retry_cap,
                        dcontent,
                        dseq,
                        eff_frame_before,
                        true,
                        &mut d.frame,
                        &mut d.win,
                        &mut out_len,
                    )
                } {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            if out_len.wrapping_sub(start) > d.block_limit {
                break 'try_2 Err(Error::Corrupt);
            }
        } else {
            match {
                let kind = d.block_kind;
                let size = d.block_size;
                let block_limit = d.block_limit;
                decode_block(
                    payload,
                    kind,
                    size,
                    block_limit,
                    limit,
                    alloc_cap,
                    dcontent,
                    dhuff,
                    dseq,
                    eff_frame_before,
                    true,
                    &mut d.frame,
                    &mut d.win,
                    &mut out_len,
                )
            } {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(Error::OutputTooLarge) => {
            if d.has_size || rem_out >= d.block_limit {
                return Err(Error::Corrupt);
            } else {
                return Err(Error::OutputTooLarge);
            }
        }
        Err(other) => return Err(other),
    };
    let produced: u64 = out_len.wrapping_sub(start);
    if d.has_size
        && produced
            > d.content_size
                .wrapping_sub(d.total.wrapping_sub(d.frame_out_start))
    {
        return Err(Error::Corrupt);
    }
    d.emit_from = start;
    d.emit_to = start.wrapping_add(produced);
    if linear {
        let keep: u64 = min_u64(d.eff_window, d.hist.wrapping_add(produced));
        d.base = start.wrapping_add(produced).wrapping_sub(keep);
        d.hist = keep;
    } else {
        d.base = start.wrapping_add(produced);
    }
    if d.eff_window == 0 {
        d.base = 0;
        d.hist = 0;
        d.dict_prefix_len = 0;
    }
    if produced == 0 {
        decoder_end_block(d)?;
    };
    Ok(())
}

/// Commits `n` staged output bytes: updates the frame checksum and total, advances `emit_from`,
/// and transitions past the block once all staged bytes have been consumed.
#[inline]
pub(crate) fn advance_output(d: &mut Decoder, n: u64) -> Result<(), Error> {
    let from: u64 = d.emit_from;
    let to: u64 = from + n;
    if d.has_ck {
        d.xh.update(&d.win[from as usize..to as usize]);
    }
    d.emit_from = to;
    d.total = d.total + n;
    if to == d.emit_to {
        decoder_end_block(d)?;
    };
    Ok(())
}

/// Lends up to `budget` staged block bytes directly from `d.win` to `sink`, checksumming and
/// counting them as they leave without materializing an intermediate `Vec<u8>`.
pub(crate) fn decoder_emit_with(
    d: &mut Decoder,
    budget: u64,
    sink: impl FnOnce(&[u8]),
) -> Result<u64, Error> {
    let n: u64 = min_u64(d.emit_to - d.emit_from, budget);
    if n == 0 {
        return Ok(0);
    }
    let from: u64 = d.emit_from;
    sink(&d.win[from as usize..(from + n) as usize]);
    advance_output(d, n)?;
    Ok(n)
}

pub(crate) fn decoder_finish_frame(d: &mut Decoder) {
    d.frames = d.frames + 1;
    d.seen_any = true;
    d.base = 0;
    d.hist = 0;
    frame_state_reset(&mut d.frame, 0, 0);
    decoder_set_phase(d, DecodePhase::Magic, 4);
}

/// Finishes a fully emitted block: checks the declared frame size, then moves to the checksum,
/// the next block header, or the next frame.
pub(crate) fn decoder_end_block(d: &mut Decoder) -> Result<(), Error> {
    if d.last_block {
        if d.has_size && (d.total - d.frame_out_start) != d.content_size {
            return Err(Error::Corrupt);
        }
        d.last_block = false;
        if d.has_ck {
            decoder_set_phase(d, DecodePhase::Checksum, 4);
            Ok(())
        } else {
            decoder_finish_frame(d);
            Ok(())
        }
    } else {
        decoder_set_phase(d, DecodePhase::BlockHeader, 3);
        Ok(())
    }
}

impl Decoder {
    /// A streaming decoder with `DecodeOptions.standard()`.
    pub fn new() -> Decoder {
        Decoder::with_options(DecodeOptions {
            max_out: DEFAULT_MAX_OUT,
            max_window: 8_388_608,
            reject_large_window: false,
        })
    }
}

impl Decoder {
    /// A streaming decoder that preloads `dict` history, entropy tables and repeat offsets at the
    /// start of every matching frame, rejecting a nonzero Dictionary_ID that differs from `dict.id()`.
    pub fn with_dict(opts: DecodeOptions, dict: &Dict) -> Decoder {
        let mut d: Decoder = Decoder::with_options(opts);
        d.dict = dict_copy(dict);
        d.has_dict = true;
        d
    }
}

impl Decoder {
    /// A streaming decoder with explicit options; no window or output buffer is allocated eagerly.
    pub fn with_options(opts: DecodeOptions) -> Decoder {
        let empty: &[u8] = &[];
        Decoder {
            opts,
            phase: DecodePhase::Magic,
            hdr: [0u8; 16],
            have: 0,
            need: 4,
            body: Vec::new(),
            win: Vec::new(),
            base: 0,
            hist: 0,
            frame: frame_state_new(),
            xh: rt::Xxh64::new(0),
            has_ck: false,
            has_size: false,
            content_size: 0,
            frame_out_start: 0,
            eff_window: 0,
            block_limit: 0,
            last_block: false,
            block_kind: 0,
            block_size: 0,
            emit_from: 0,
            emit_to: 0,
            skip_rem: 0,
            total: 0,
            frames: 0,
            seen_any: false,
            win_slides: 0,
            dict: Dict::raw_content(empty),
            has_dict: false,
            dict_prefix_len: 0,
        }
    }
}

/// Decodes zero or more complete single-compressed-block dictionary frames starting at `chunk[0]`
/// directly against the persistent dictionary prefix in `d.win`, returning the number of consumed
/// bytes. Stops before any non-matching frame (partial, multi-block, raw/RLE, skippable, linear
/// window, reserved header bit, or oversized dictionary) so the caller resumes via `push_bounded`.
pub(crate) fn decoder_try_push_whole(
    d: &mut Decoder,
    chunk: &[u8],
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    if !matches!(d.phase, DecodePhase::Magic)
        || d.have != 0
        || d.emit_from != d.emit_to
        || !d.has_dict
    {
        return Ok(0);
    }
    let mut at: u64 = 0;
    if let Err(err) = 'try_4: {
        let raw = &d.dict.raw[..];
        if d.dict.content_off > raw.len() as u64 {
            break 'try_4 Err(Error::Corrupt);
        }
        let dlen: u64 = (raw.len() as u64).wrapping_sub(d.dict.content_off);
        if dlen > 0 && dlen <= DICT_PREFIX_MAX {
            let empty_u8: &[u8] = &[];

            let clen: u64 = chunk.len() as u64;
            while at <= clen && clen.wrapping_sub(at) >= 10 {
                if load_u32_le(chunk, at) as u64 != FRAME_MAGIC {
                    break;
                }
                if d.total > d.opts.max_out {
                    break;
                }
                let rem_out: u64 = d.opts.max_out.wrapping_sub(d.total);
                let mut h_at: u64 = at.wrapping_add(4);
                let desc: u8 = chunk[h_at as usize];
                if (desc & 8) != 0 {
                    break;
                }
                let hlen: u64 = match frame_header_len(desc) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                if hlen > clen.wrapping_sub(h_at) {
                    break;
                }
                let fh: FrameHeader = match parse_frame_header(chunk, &mut h_at, rem_out) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                if h_at > clen || clen.wrapping_sub(h_at) < 3 {
                    break;
                }
                let bh_bits: u64 = rt::bytes::load_u24_le(chunk, h_at) as u64;
                let last: bool = (bh_bits & 1) != 0;
                let bkind: u64 = (bh_bits >> 1u64) & 3;
                let bsize: u64 = bh_bits >> 3u64;
                if !last || bkind != 2 || bsize == 0 || bsize > fh.block_limit {
                    break;
                }
                let ck_len: u64 = if fh.has_ck { 4 } else { 0 };
                let body_at: u64 = h_at.wrapping_add(3);
                if body_at > clen || clen.wrapping_sub(body_at) < bsize.wrapping_add(ck_len) {
                    break;
                }
                if fh.dict_id != 0 && fh.dict_id != d.dict.id {
                    break 'try_4 Err(Error::DictMismatch);
                }
                if d.opts.reject_large_window && fh.window > d.opts.max_window {
                    break 'try_4 Err(Error::WindowTooLarge);
                }
                let eff_win: u64 = min_u64(fh.window, d.opts.max_window);
                if eff_win == 0 || eff_win < fh.block_limit || eff_win > u64::MAX.wrapping_sub(dlen)
                {
                    break;
                }
                let room0: u64 = min_u64(fh.block_limit, rem_out);
                let room: u64 = if fh.has_size {
                    min_u64(room0, fh.content_size)
                } else {
                    room0
                };
                if room > eff_win {
                    break;
                }
                let pref: u64 =
                    if d.dict_prefix_len == dlen && d.win.len() as u64 >= dlen.wrapping_add(room) {
                        dlen
                    } else {
                        decoder_ensure_dict_prefix(d, 0)
                    };
                if pref != dlen {
                    break;
                }
                frame_state_reset(&mut d.frame, 0, pref.wrapping_add(eff_win));
                d.frame.r0 = d.dict.r0;
                d.frame.r1 = d.dict.r1;
                d.frame.r2 = d.dict.r2;
                if d.dict.has_tables {
                    if d.dict.huff_log == 0
                        || d.dict.huff_log > 11
                        || d.dict.huff_rows.len() < 2048
                        || (d.dict.seq_rows.len() as u64) < SEQ_TABLES_LEN
                    {
                        break 'try_4 Err(Error::Corrupt);
                    }
                    d.frame.huff.log = d.dict.huff_log;
                    d.frame.huff.has_rows2 = false;
                    d.frame.ll = d.dict.ll;
                    d.frame.of = d.dict.of;
                    d.frame.ml = d.dict.ml;
                    d.frame.dict_mask = 15;
                }
                let body_end: u64 = body_at.wrapping_add(bsize);
                let payload = &chunk[body_at as usize..body_end as usize];
                let mut out_len: u64 = pref;
                let dhuff = if d.dict.has_tables {
                    &d.dict.huff_rows[..d.dict.huff_rows.len()]
                } else {
                    &[]
                };
                let dseq = if d.dict.has_tables {
                    &d.dict.seq_rows[..d.dict.seq_rows.len()]
                } else {
                    &[]
                };
                let limit: u64 = pref.wrapping_add(room);
                match compressed_block(
                    payload,
                    fh.block_limit,
                    limit,
                    limit,
                    empty_u8,
                    dhuff,
                    dseq,
                    pref,
                    true,
                    &mut d.frame,
                    &mut d.win,
                    &mut out_len,
                ) {
                    Ok(()) => {}
                    Err(Error::OutputTooLarge) => {
                        if fh.has_size || rem_out >= fh.block_limit {
                            break 'try_4 Err(Error::Corrupt);
                        } else {
                            break 'try_4 Err(Error::OutputTooLarge);
                        }
                    }
                    Err(other) => break 'try_4 Err(other),
                };
                if out_len < pref || out_len > d.win.len() as u64 {
                    break 'try_4 Err(Error::Corrupt);
                }
                let produced: u64 = out_len.wrapping_sub(pref);
                if produced > fh.block_limit || (fh.has_size && produced != fh.content_size) {
                    break 'try_4 Err(Error::Corrupt);
                }
                let dec_bytes = &d.win[pref as usize..out_len as usize];
                if fh.has_ck {
                    if body_end > clen || clen.wrapping_sub(body_end) < 4 {
                        break 'try_4 Err(Error::Truncated);
                    }
                    let want: u64 = load_u32_le(chunk, body_end) as u64;
                    if (rt::hash::xxh64(dec_bytes, 0) & 0xffff_ffff) != want {
                        break 'try_4 Err(Error::ChecksumMismatch);
                    }
                }
                if produced > 0 {
                    out.extend_from_slice(dec_bytes);
                }
                d.total = d.total.wrapping_add(produced);
                d.frames = d.frames.wrapping_add(1);
                d.seen_any = true;
                at = body_end.wrapping_add(ck_len);
            }
        }
        Ok(())
    } {
        d.base = 0;
        d.hist = 0;
        d.phase = DecodePhase::FrameHeader;
        d.have = 1;
        d.need = 1;
        d.hdr[0] = 8;
        frame_state_reset(&mut d.frame, 0, 0);
        return Err(err);
    }
    if at > 0 {
        d.base = 0;
        d.hist = 0;
        d.need = 4;
        frame_state_reset(&mut d.frame, 0, 0);
    }
    Ok(at)
}

impl Decoder {
    /// Feeds the next chunk (any size, including empty), appending every byte that becomes decodable.
    pub fn push(&mut self, chunk: &[u8], out: &mut Vec<u8>) -> Result<(), Error> {
        if self.has_dict
            && matches!(self.phase, DecodePhase::Magic)
            && self.have == 0
            && self.emit_from == self.emit_to
            && chunk.len() >= 10
        {
            let done: u64 = decoder_try_push_whole(self, chunk, out)?;
            if done >= chunk.len() as u64 {
                return Ok(());
            }
            let _ = self.push_bounded(&chunk[done as usize..chunk.len()], 0, out)?;
            return Ok(());
        }
        let _ = self.push_bounded(chunk, 0, out)?;
        Ok(())
    }
}

impl Decoder {
    /// Feeds `chunk` while appending at most `max_step_out` decoded bytes to `out` (`0` means no step
    /// cap, unlike `max_out`) and returns `(consumed, produced)`. A step that reaches the cap stops at
    /// the exact byte of the block being emitted: drain `out`, resume with `chunk[consumed..]`, and
    /// once the chunk is spent keep calling with an empty chunk until `produced == 0`. A dense chunk
    /// therefore never expands past `max_step_out` in one call, however many blocks it holds.
    pub fn push_bounded(
        &mut self,
        chunk: &[u8],
        max_step_out: u64,
        out: &mut Vec<u8>,
    ) -> Result<(u64, u64), Error> {
        self.drain_with(chunk, max_step_out, |bytes| out.extend_from_slice(bytes))
    }
}

impl Decoder {
    /// Feeds `chunk` while lending at most `max_step_out` decoded bytes (`0` means no step cap) in
    /// place from the bounded window to `sink`, avoiding an intermediate `Vec<u8>` copy.
    pub fn drain_with(
        &mut self,
        chunk: &[u8],
        max_step_out: u64,
        mut sink: impl FnMut(&[u8]),
    ) -> Result<(u64, u64), Error> {
        let budget: u64 = if max_step_out == 0 {
            u64::MAX
        } else {
            max_step_out
        };
        let mut at: u64 = 0;
        let mut produced: u64 = 0;
        while true {
            if self.emit_from < self.emit_to {
                produced = produced + decoder_emit_with(self, budget - produced, &mut sink)?;
                if produced >= budget {
                    break;
                }
            }
            if at >= chunk.len() as u64 {
                break;
            }
            at = at + self.step(&chunk[at as usize..chunk.len()])?;
        }
        Ok((at, produced))
    }
}

impl Decoder {
    /// Drains up to `max_len` staged output bytes (`0` means all staged bytes) in place, updating
    /// the frame checksum and output total, advancing block/frame end state, and returning a zero-copy
    /// view directly into the decoder's sliding window (valid until the next [[Decoder.step]] call).
    pub fn take_pending(&mut self, max_len: u64) -> Result<&[u8], Error> {
        let from: u64 = self.emit_from;
        let avail: u64 = self.emit_to - from;
        let n: u64 = if max_len == 0 {
            avail
        } else {
            min_u64(avail, max_len)
        };
        if n == 0 {
            return Ok(&self.win[..0]);
        }
        advance_output(self, n)?;
        Ok(&self.win[from as usize..(from + n) as usize])
    }
}

impl Decoder {
    /// Returns up to `max_len` staged output bytes (`0` means all staged bytes) directly from the
    /// decoder's internal sliding window without copying. Call [[Decoder.consume_pending]] after the
    /// caller finishes writing or inspecting the slice.
    pub fn pending(&self, max_len: u64) -> &[u8] {
        let avail: u64 = self.emit_to - self.emit_from;
        let n: u64 = if max_len == 0 {
            avail
        } else {
            min_u64(avail, max_len)
        };
        if n == 0 {
            return &self.win[..0];
        }
        &self.win[self.emit_from as usize..(self.emit_from + n) as usize]
    }
}

impl Decoder {
    /// Marks `n` staged output bytes from [[Decoder.pending]] as consumed, updating the frame checksum
    /// and total output counter and advancing frame/block state once the staged block drains.
    pub fn consume_pending(&mut self, n: u64) -> Result<u64, Error> {
        let take: u64 = min_u64(self.emit_to - self.emit_from, n);
        if take == 0 {
            return Ok(0);
        }
        advance_output(self, take)?;
        Ok(take)
    }
}

pub(crate) fn decoder_start_frame(d: &mut Decoder) -> Result<(), Error> {
    let mut hdr_at: u64 = 0;
    let fh: FrameHeader = parse_frame_header(&d.hdr, &mut hdr_at, decoder_remaining_out(d))?;
    if fh.dict_id != 0 {
        if !d.has_dict {
            return Err(Error::UnsupportedDict);
        }
        if fh.dict_id != d.dict.id {
            return Err(Error::DictMismatch);
        }
    }
    if d.opts.reject_large_window && fh.window > d.opts.max_window {
        return Err(Error::WindowTooLarge);
    }
    let declared_window: u64 = fh.window;
    d.eff_window = min_u64(declared_window, d.opts.max_window);
    d.block_limit = fh.block_limit;
    d.content_size = fh.content_size;
    d.has_ck = fh.has_ck;
    d.has_size = fh.has_size;
    d.frame_out_start = d.total;
    d.base = 0;
    d.hist = 0;
    {
        let window = d.eff_window;
        frame_state_reset(&mut d.frame, 0, window)
    };
    if d.has_dict {
        let raw = &d.dict.raw[..];
        if d.dict.content_off > raw.len() as u64 {
            return Err(Error::Corrupt);
        }
        let content = &raw[d.dict.content_off as usize..raw.len()];
        let dhuff = if d.dict.has_tables {
            &d.dict.huff_rows[..d.dict.huff_rows.len()]
        } else {
            &[]
        };
        let dseq = if d.dict.has_tables {
            &d.dict.seq_rows[..d.dict.seq_rows.len()]
        } else {
            &[]
        };
        let dp = DictPreload {
            active: true,
            has_tables: d.dict.has_tables,
            id: d.dict.id,
            r0: d.dict.r0,
            r1: d.dict.r1,
            r2: d.dict.r2,
            huff_log: d.dict.huff_log,
            ll: d.dict.ll,
            of: d.dict.of,
            ml: d.dict.ml,
            content,
            huff_rows: dhuff,
            seq_rows: dseq,
        };
        frame_preload_dict(&dp, &mut d.frame)?;
        let clen: u64 = content.len() as u64;
        if d.eff_window >= d.block_limit
            && d.eff_window > 0
            && clen > 0
            && clen <= DICT_PREFIX_MAX
            && d.eff_window <= u64::MAX - clen
        {
            let p: u64 = decoder_ensure_dict_prefix(d, 0);
            if p > 0 {
                d.base = p;
                d.hist = 0;
            }
        } else {
            d.dict_prefix_len = 0;
        }
    } else {
        d.dict_prefix_len = 0;
    }
    if fh.has_ck {
        d.xh = rt::Xxh64::new(0);
    }
    decoder_set_phase(d, DecodePhase::BlockHeader, 3);
    Ok(())
}

pub(crate) fn decoder_start_block(d: &mut Decoder) -> Result<(), Error> {
    let bh: BlockHeader = parse_block_header(&d.hdr[..3], d.block_limit)?;
    d.last_block = bh.last;
    d.block_kind = block_kind_code(bh.kind);
    d.block_size = bh.size;
    if d.block_kind != 2 {
        if d.has_size && d.block_size > d.content_size - (d.total - d.frame_out_start) {
            return Err(Error::Corrupt);
        }
        if d.block_size > decoder_remaining_out(d) {
            return Err(Error::OutputTooLarge);
        }
        {
            let need = if d.block_kind == 1 { 1 } else { d.block_size };
            decoder_set_phase(d, DecodePhase::BlockData, need)
        };
        Ok(())
    } else {
        // Compressed block: the payload size is not an output claim, so buffer it whole.
        {
            let need = d.block_size;
            decoder_set_phase(d, DecodePhase::BlockData, need)
        };
        Ok(())
    }
}

#[inline]
pub(crate) fn decoder_step_block_data(
    d: &mut Decoder,
    chunk: &[u8],
    at: u64,
) -> Result<u64, Error> {
    if d.have == 0 && chunk.len() as u64 - at >= d.need {
        let end: u64 = at + d.need;
        decoder_complete_block_slice(d, &chunk[at as usize..end as usize])?;
        return Ok(end);
    }
    let next: u64 = decoder_take_body(d, chunk, at);
    if d.have == d.need {
        let body = std::mem::take(&mut d.body);
        let r = decoder_complete_block_slice(d, &body[..d.need as usize]);
        d.body = body;
        r?;
    }
    Ok(next)
}

impl Decoder {
    /// Advances the decoder over `chunk` until either staged output bytes are ready in
    /// [[Decoder.pending]] (`d.emit_from < d.emit_to`) or all of `chunk` has been consumed, returning
    /// the number of input bytes consumed from `chunk`.
    pub fn step(&mut self, chunk: &[u8]) -> Result<u64, Error> {
        let mut at: u64 = 0;
        while self.emit_from == self.emit_to && at < chunk.len() as u64 {
            match self.phase {
                DecodePhase::Magic => {
                    at = decoder_take_hdr(self, chunk, at, 4);
                    if self.have == 4 {
                        let magic: u64 = load_u32_le(&self.hdr, 0) as u64;
                        if magic == FRAME_MAGIC {
                            decoder_set_phase(self, DecodePhase::FrameHeader, 1);
                        } else if is_skippable_magic(magic) {
                            decoder_set_phase(self, DecodePhase::SkipSize, 4);
                        } else {
                            return Err(Error::BadMagic);
                        }
                    }
                }
                DecodePhase::SkipSize => {
                    at = decoder_take_hdr(self, chunk, at, 4);
                    if self.have == 4 {
                        self.skip_rem = load_u32_le(&self.hdr, 0) as u64;
                        if self.skip_rem == 0 {
                            self.seen_any = true;
                            decoder_set_phase(self, DecodePhase::Magic, 4);
                        } else {
                            {
                                let need = self.need;
                                decoder_set_phase(self, DecodePhase::SkipBody, need)
                            };
                        }
                    }
                }
                DecodePhase::SkipBody => {
                    let n: u64 = min_u64(self.skip_rem, chunk.len() as u64 - at);
                    self.skip_rem = self.skip_rem - n;
                    at = at + n;
                    if self.skip_rem == 0 {
                        self.seen_any = true;
                        decoder_set_phase(self, DecodePhase::Magic, 4);
                    }
                }
                DecodePhase::FrameHeader => {
                    if self.have == 0 {
                        self.hdr[0] = chunk[at as usize];
                        self.have = 1;
                        at = at + 1;
                        self.need = frame_header_len(self.hdr[0])?;
                    } else {
                        at = {
                            let need = self.need;
                            decoder_take_hdr(self, chunk, at, need)
                        };
                    }
                    if self.have == self.need {
                        decoder_start_frame(self)?;
                    }
                }
                DecodePhase::BlockHeader => {
                    at = decoder_take_hdr(self, chunk, at, 3);
                    if self.have == 3 {
                        decoder_start_block(self)?;
                        at = decoder_step_block_data(self, chunk, at)?;
                    }
                }
                DecodePhase::BlockData => {
                    at = decoder_step_block_data(self, chunk, at)?;
                }
                DecodePhase::Checksum => {
                    at = decoder_take_hdr(self, chunk, at, 4);
                    if self.have == 4 {
                        if (self.xh.finish() & 0xffff_ffff) != load_u32_le(&self.hdr, 0) as u64 {
                            return Err(Error::ChecksumMismatch);
                        }
                        decoder_finish_frame(self);
                    }
                }
            }
        }
        Ok(at)
    }
}

impl Decoder {
    /// Completes the stream without consuming `d` so the caller can invoke [[Decoder.reset]] and
    /// reuse its window and entropy buffers. Emits any staged output to `out` and returns the total
    /// decoded byte count.
    pub fn finish_reuse(&mut self, out: &mut Vec<u8>) -> Result<u64, Error> {
        if self.emit_from == self.emit_to
            && matches!(self.phase, DecodePhase::Magic)
            && self.have == 0
            && self.seen_any
        {
            return Ok(self.total);
        }
        Decoder::finish_with_reuse(self, |bytes| out.extend_from_slice(bytes))
    }
}

impl Decoder {
    /// Completes the stream without consuming `d` or materializing an intermediate `Vec<u8>`, lending
    /// any remaining staged output directly from `d.win` to `sink`. Call [[Decoder.reset]] before
    /// feeding another stream. Returns the total decoded byte count.
    pub fn finish_with_reuse(&mut self, mut sink: impl FnMut(&[u8])) -> Result<u64, Error> {
        if self.emit_from < self.emit_to {
            let _ = decoder_emit_with(self, u64::MAX, &mut sink)?;
        }
        match self.phase {
            DecodePhase::Magic => {}
            DecodePhase::SkipSize => return Err(Error::Truncated),
            DecodePhase::SkipBody => return Err(Error::Truncated),
            DecodePhase::FrameHeader => return Err(Error::Truncated),
            DecodePhase::BlockHeader => return Err(Error::Truncated),
            DecodePhase::BlockData => return Err(Error::Truncated),
            DecodePhase::Checksum => return Err(Error::Truncated),
        }
        if self.have != 0 || !self.seen_any {
            return Err(Error::Truncated);
        }
        Ok(self.total)
    }
}

impl Decoder {
    /// Completes the stream: emits any staged step output to `out`, then fails `Truncated` unless the
    /// decoder stops between frames having seen at least one. Returns the total decoded byte count.
    pub fn finish(mut self, out: &mut Vec<u8>) -> Result<u64, Error> {
        Decoder::finish_reuse(&mut self, out)
    }
}

impl Decoder {
    /// Completes the stream without materializing an intermediate `Vec<u8>`, lending any remaining
    /// staged output directly from `d.win` to `sink`. Returns the total decoded byte count.
    pub fn finish_with(mut self, mut sink: impl FnMut(&[u8])) -> Result<u64, Error> {
        Decoder::finish_with_reuse(&mut self, &mut sink)
    }
}

impl Decoder {
    /// Total bytes decoded so far.
    pub fn bytes_out(&self) -> u64 {
        self.total
    }
}

impl Decoder {
    /// Complete standard frames decoded so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }
}

impl Decoder {
    /// Number of window-compaction slides performed so far (amortized <= 1 per `eff_window` bytes).
    pub fn window_slides(&self) -> u64 {
        self.win_slides
    }
}

impl Decoder {
    /// Clears stream state for a fresh stream while reusing the allocated window, header, body and
    /// frame-table buffers, keeping options and any dictionary configuration with zero reallocation.
    pub fn reset(&mut self) {
        self.phase = DecodePhase::Magic;
        self.hdr = [0u8; 16];
        self.have = 0;
        self.need = 4;
        self.base = 0;
        self.hist = 0;
        frame_state_reset(&mut self.frame, 0, 0);
        self.has_ck = false;
        self.has_size = false;
        self.content_size = 0;
        self.frame_out_start = 0;
        self.eff_window = 0;
        self.block_limit = 0;
        self.last_block = false;
        self.block_kind = 0;
        self.block_size = 0;
        self.emit_from = 0;
        self.emit_to = 0;
        self.skip_rem = 0;
        self.total = 0;
        self.frames = 0;
        self.seen_any = false;
        self.win_slides = 0;
    }
}
