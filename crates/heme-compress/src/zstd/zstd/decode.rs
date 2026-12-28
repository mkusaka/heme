//! `pkg/zstd/zstd/decode.blood`.
use super::*;

#[inline]
pub(crate) fn frame_wire_cap(frame_wire: u64) -> u64 {
    max_u64(
        SAFE_PREALLOC_CAP,
        min_u64(min_u64(frame_wire, 2_097_152) * 32, DEFAULT_MAX_OUT),
    )
}

/// Upper bound on eager output pre-allocation by walking up to 512 3-byte RFC 8878 block headers
/// inside the current frame (stopping at `last == 1`), so corrupt/truncated multi-block frames,
/// trailing skippable frames, and tiny empty compressed blocks allocate 0 B before rejection.
pub(crate) fn frame_prealloc_cap(
    input: &[u8],
    at: u64,
    content_size: u64,
    block_limit: u64,
    has_ck: bool,
) -> u64 {
    let rem: u64 = input.len() as u64 - at;
    let ck: u64 = if has_ck { 4 } else { 0 };
    if block_limit == 0 || rem < 3 + ck {
        return 0;
    }
    let body_end: u64 = input.len() as u64 - ck;
    let mut p: u64 = at;
    let mut reach: u64 = 0;
    let mut has_comp: bool = false;
    for _step in 0u64..512 {
        let bh: BlockHeader =
            match parse_block_header(&input[p as usize..body_end as usize], block_limit).ok() {
                Some(v) => v,
                None => return 0,
            };
        let last: bool = bh.last;
        let kind: u64 = block_kind_code(bh.kind);
        let size: u64 = bh.size;
        let wire: u64 = 3 + bh.wire_len();
        if wire > body_end - p {
            return 0;
        }
        let bmax: u64 = if kind == 2 {
            if size < 2 {
                return 0;
            }
            let empty_lit_seq: bool = input[(p + 3) as usize] == 0 && input[(p + 4) as usize] == 0;
            if empty_lit_seq && size > 2 {
                return 0;
            }
            has_comp = true;
            if size == 2 || empty_lit_seq {
                0
            } else if size == 3 {
                min_u64(31, block_limit)
            } else if size == 4 && input[(p + 4) as usize] == 0 {
                min_u64(4095, block_limit)
            } else {
                block_limit
            }
        } else {
            size
        };
        reach = reach + bmax;
        p = p + wire;
        if last {
            if (!has_comp && reach != content_size) || content_size > reach {
                return 0;
            }
            return min_u64(content_size, frame_wire_cap(p - at));
        }
    }
    let rest: u64 = body_end - p;
    if rest < 3 {
        return 0;
    }
    let max_more: u64 = rest / 4;
    if content_size > reach
        && (max_more == 0 || max_more - 1 < (content_size - reach - 1) / block_limit)
    {
        return 0;
    }
    min_u64(min_u64(reach, content_size), frame_wire_cap(p - at))
}

/// Frame header fields RFC 8878 makes available before any block is read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameHeader {
    pub(crate) window: u64,
    pub(crate) content_size: u64,
    pub(crate) has_ck: bool,
    pub(crate) has_size: bool,
    pub(crate) single: bool,
    pub(crate) block_limit: u64,
    pub(crate) dict_id: u32,
}

#[inline]
pub(crate) fn block_kind_code(kind: BlockKind) -> u64 {
    match kind {
        BlockKind::Raw => 0,
        BlockKind::Rle => 1,
        BlockKind::Compressed => 2,
    }
}

#[inline]
pub(crate) fn frame_dict_bytes(desc: u64) -> u64 {
    let flag: u64 = desc & 3;
    if flag == 3 { 4 } else { flag }
}

#[inline]
pub(crate) fn frame_size_bytes(desc: u64, single: bool) -> u64 {
    let flag: u64 = desc >> 6u64;
    if flag == 0 {
        if single { 1 } else { 0 }
    } else {
        1u64 << flag
    }
}

/// Total standard-frame header length implied by `descriptor` (`2..=14`, counting from the
/// descriptor byte and excluding the 4-byte magic). Fails [[Error.Corrupt]] if the reserved
/// bit (`0x08`) is set.
pub fn frame_header_len(descriptor: u8) -> Result<u64, Error> {
    let desc: u64 = descriptor as u64;
    if (desc & 8) != 0 {
        return Err(Error::Corrupt);
    }
    let single: bool = (desc & 32) != 0;
    Ok(1 + (if single { 0 } else { 1 }) + frame_dict_bytes(desc) + frame_size_bytes(desc, single))
}

/// Decodes a 3-byte RFC 8878 block header from the start of `input`, rejecting truncation,
/// reserved block type `3`, and `size > block_limit`.
#[inline]
pub fn parse_block_header(input: &[u8], block_limit: u64) -> Result<BlockHeader, Error> {
    if input.len() < 3 {
        return Err(Error::Truncated);
    }
    let bits: u64 = rt::bytes::load_u24_le(input, 0) as u64;
    let size: u64 = bits >> 3u64;
    let kind: BlockKind = match (bits >> 1u64) & 3 {
        0 => BlockKind::Raw,
        1 => BlockKind::Rle,
        2 => BlockKind::Compressed,
        _ => return Err(Error::Corrupt),
    };
    if size > block_limit {
        return Err(Error::Corrupt);
    }
    Ok(BlockHeader {
        last: (bits & 1) != 0,
        kind,
        size,
    })
}

#[inline]
pub(crate) fn frame_header_info(fh: FrameHeader, header_len: u64) -> FrameHeaderInfo {
    FrameHeaderInfo {
        window: fh.window,
        content_size: if fh.has_size {
            Some(fh.content_size)
        } else {
            None
        },
        dict_id: fh.dict_id,
        has_checksum: fh.has_ck,
        single_segment: fh.single,
        header_len,
    }
}

/// Parses a frame header starting at its descriptor byte `at` (advancing it), rejecting reserved
/// bits and `Window_Log > MAX_DECODE_WINDOW_LOG` while leaving the 2 GiB [[MAX_DECODE_WINDOW]] cap
/// and `remaining_out` check to the caller.
pub(crate) fn parse_frame_header_raw(input: &[u8], at: &mut u64) -> Result<FrameHeader, Error> {
    let descriptor: u64 = take(input, at, 1)?;
    if (descriptor & 8) != 0 {
        return Err(Error::Corrupt);
    }
    let single: bool = (descriptor & 32) != 0;
    let size_flag: u64 = descriptor >> 6u64;
    let mut window: u64 = 0;
    if !single {
        let wd: u64 = take(input, at, 1)?;
        let window_log: u64 = MIN_WINDOW_LOG + (wd >> 3u64);
        // RFC 8878 lets the five-bit exponent name a window log up to 41, but no decoder allocates
        // one: `zstd` refuses anything above `ZSTD_WINDOWLOG_MAX` (31), and `rg -z` refuses it the
        // same way. Reject it at the header, before any window state exists.
        if window_log > MAX_DECODE_WINDOW_LOG {
            return Err(Error::Corrupt);
        }
        let base: u64 = 1u64 << window_log;
        window = base + (base >> 3u64) * (wd & 7);
    }
    let dict_id: u32 = take(input, at, frame_dict_bytes(descriptor))? as u32;
    let size_bytes: u64 = frame_size_bytes(descriptor, single);
    let mut content_size: u64 = take(input, at, size_bytes)?;
    if size_flag == 1 {
        content_size = content_size + 256;
    }
    if single {
        window = content_size;
    }
    Ok(FrameHeader {
        window,
        content_size,
        has_ck: (descriptor & 4) != 0,
        has_size: size_bytes != 0,
        single,
        block_limit: min_u64(window, BLOCK_MAX),
        dict_id,
    })
}

/// Parses a frame header at `at` (advancing it), enforcing [[MAX_DECODE_WINDOW]] on windowed frames
/// and bounding a declared `Frame_Content_Size` by the output the caller can still accept.
pub(crate) fn parse_frame_header(
    input: &[u8],
    at: &mut u64,
    remaining_out: u64,
) -> Result<FrameHeader, Error> {
    let fh: FrameHeader = parse_frame_header_raw(input, at)?;
    if !fh.single && fh.window > MAX_DECODE_WINDOW {
        return Err(Error::Corrupt);
    }
    if fh.has_size && fh.content_size > remaining_out {
        return Err(Error::OutputTooLarge);
    }
    Ok(fh)
}

/// Decodes one block payload into `out` at `out_len`, rejecting a block that produces more than
/// `block_limit` bytes (the RFC 8878 per-block bound).
pub(crate) fn decode_block(
    payload: &[u8],
    kind: u64,
    size: u64,
    block_limit: u64,
    limit: u64,
    alloc_cap: u64,
    dict: &[u8],
    dict_huff: &[u16],
    dict_seq: &[u64],
    frame_before: u64,
    exact_cap: bool,
    frame: &mut FrameState,
    out: &mut Vec<u8>,
    out_len: &mut u64,
) -> Result<(), Error> {
    let before: u64 = *out_len;
    if kind == 1 {
        if payload.len() < 1 {
            return Err(Error::Truncated);
        }
        let byte: u8 = payload[0];
        if size > 0 {
            ensure_out(out, *out_len, size, limit, alloc_cap, exact_cap)?;
            fill_buf_fast(out, *out_len, size, byte);
            *out_len = *out_len + size;
        }
    } else if kind == 0 {
        if (payload.len() as u64) < size {
            return Err(Error::Truncated);
        }
        if size > 0 {
            ensure_out(out, *out_len, size, limit, alloc_cap, exact_cap)?;
            rt::bytes::buf_copy(out, *out_len, payload, 0, size);
            *out_len = *out_len + size;
        }
    } else if kind == 2 {
        if size == 0 {
            return Err(Error::Corrupt);
        }
        if (payload.len() as u64) < size {
            return Err(Error::Truncated);
        }
        compressed_block(
            &payload[..size as usize],
            block_limit,
            limit,
            alloc_cap,
            dict,
            dict_huff,
            dict_seq,
            frame_before,
            exact_cap,
            frame,
            out,
            out_len,
        )?;
    } else {
        return Err(Error::Corrupt);
    }
    if *out_len - before > block_limit {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub(crate) fn frame_decode(
    input: &[u8],
    at: &mut u64,
    limit: u64,
    dp: &DictPreload<'_>,
    frame: &mut FrameState,
    out: &mut Vec<u8>,
    out_len: &mut u64,
) -> Result<(), Error> {
    let fh: FrameHeader = parse_frame_header(input, at, limit - *out_len)?;
    if fh.dict_id != 0 {
        if !dp.active {
            return Err(Error::UnsupportedDict);
        }
        if fh.dict_id != dp.id {
            return Err(Error::DictMismatch);
        }
    }
    let block_limit: u64 = fh.block_limit;
    // Every RFC 8878 standard frame has at least one 3-byte block header; reject truncated headers
    // before pre-allocating so a crafted tiny input declaring a large content size allocates 0 B.
    if input.len() as u64 - *at < 3 {
        return Err(Error::Truncated);
    }
    let start: u64 = *out_len;
    let frame_limit: u64 = if fh.has_size {
        start + fh.content_size
    } else {
        limit
    };
    if fh.has_size && fh.content_size > 0 {
        let pre: u64 = frame_prealloc_cap(input, *at, fh.content_size, block_limit, fh.has_ck);
        if pre > 0 {
            let target: u64 = grow_target(start + pre, frame_limit);
            if target > out.len() as u64 {
                zstd_grow_u8(out, *out_len, target);
            }
        }
    }
    frame_state_reset(frame, start, fh.window);
    if dp.active {
        frame_preload_dict(dp, frame)?;
    }
    let dcontent = dp.content;
    let dhuff = dp.huff_rows;
    let dseq = dp.seq_rows;
    let mut xh: Xxh64 = rt::Xxh64::new(0);
    let mut hashed_stream: bool = false;
    loop {
        let bh: BlockHeader = parse_block_header(&input[*at as usize..input.len()], block_limit)?;
        *at = *at + 3;
        let last: bool = bh.last;
        let blk_out_start: u64 = *out_len;
        let frame_before: u64 = *out_len - start;
        let wire: u64 = bh.wire_len();
        if wire > input.len() as u64 - *at {
            return Err(Error::Truncated);
        }
        let payload = &input[*at as usize..(*at + wire) as usize];
        *at = *at + wire;
        match decode_block(
            payload,
            block_kind_code(bh.kind),
            bh.size,
            block_limit,
            frame_limit,
            frame_limit,
            dcontent,
            dhuff,
            dseq,
            frame_before,
            false,
            frame,
            out,
            out_len,
        ) {
            Ok(()) => {}
            Err(Error::OutputTooLarge) => {
                if fh.has_size {
                    return Err(Error::Corrupt);
                } else {
                    return Err(Error::OutputTooLarge);
                }
            }
            Err(other) => return Err(other),
        };
        if fh.has_ck && (!last || hashed_stream) {
            if *out_len < blk_out_start || *out_len > out.len() as u64 {
                return Err(Error::Corrupt);
            }
            xh.update(&out[blk_out_start as usize..*out_len as usize]);
            hashed_stream = true;
        }
        if last {
            break;
        }
    }
    if fh.has_size && *out_len - start != fh.content_size {
        return Err(Error::Corrupt);
    }
    if fh.has_ck {
        let expected: u64 = take(input, at, 4)?;
        let actual: u64 = (if hashed_stream {
            xh.finish()
        } else {
            rt::hash::xxh64(&out[start as usize..*out_len as usize], 0)
        }) & 0xffffffff;
        if actual != expected {
            return Err(Error::ChecksumMismatch);
        }
    };
    Ok(())
}

/// Decodes concatenated standard and skippable frames. `max_out` is a hard upper bound on the
/// total output, never a sentinel: a frame that would produce even one byte more fails
/// [[Error.OutputTooLarge]] before that byte is stored, so `max_out == 0` decodes only the
/// empty result. A caller that trusts its input outright names its own bound (`std.u64.MAX`);
/// a caller decoding attacker-shaped bytes always passes the exact length it expects, which is
/// what keeps an RLE frame from expanding a few KiB into gigabytes. deflate, gzip and brotli read
/// their `max_out` the same way.
pub(crate) fn decompress_scan(
    input: &[u8],
    max_out: u64,
    base: u64,
    dp: &DictPreload<'_>,
    frame: &mut FrameState,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let mut out_len: u64 = base;
    let mut at: u64 = 0;
    let limit: u64 = if max_out > u64::MAX - base {
        u64::MAX
    } else {
        base + max_out
    };
    if input.is_empty() {
        return Err(Error::Truncated);
    }
    while at < input.len() as u64 {
        let magic: u64 = take(input, &mut at, 4)?;
        if is_skippable_magic(magic) {
            let size: u64 = take(input, &mut at, 4)?;
            if size > input.len() as u64 - at {
                return Err(Error::Truncated);
            }
            at = at + size;
        } else if magic == FRAME_MAGIC {
            frame_decode(input, &mut at, limit, dp, frame, out, &mut out_len)?;
        } else {
            return Err(Error::BadMagic);
        }
    }
    Ok(out_len)
}

pub fn decompress(input: &[u8], max_out: u64) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let _ = decompress_into(input, max_out, &mut out)?;
    Ok(out)
}

/// Decodes standard and skippable frames using `dict` as past history and preloaded entropy
/// tables. A frame carrying a nonzero Dictionary_ID must match `dict.id()`; dictionaries with no
/// ID (raw content, or a formatted dictionary whose Dictionary_ID is 0) serve frames whose
/// Dictionary_ID is 0.
pub fn decompress_with_dict(input: &[u8], dict: &Dict, max_out: u64) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut frame: FrameState = frame_state_new();
    let raw = &dict.raw[..];
    let content = &raw[dict.content_off as usize..raw.len()];
    let dhuff = if dict.has_tables {
        &dict.huff_rows[..dict.huff_rows.len()]
    } else {
        &[]
    };
    let dseq = if dict.has_tables {
        &dict.seq_rows[..dict.seq_rows.len()]
    } else {
        &[]
    };
    let dp = DictPreload {
        active: true,
        has_tables: dict.has_tables,
        id: dict.id,
        r0: dict.r0,
        r1: dict.r1,
        r2: dict.r2,
        huff_log: dict.huff_log,
        ll: dict.ll,
        of: dict.of,
        ml: dict.ml,
        content,
        huff_rows: dhuff,
        seq_rows: dseq,
    };
    let out_len: u64 = decompress_scan(input, max_out, 0, &dp, &mut frame, &mut out)?;
    out.truncate(out_len as usize);
    Ok(out)
}

/// Decodes onto the end of `out` using `scratch` for reusable Huffman, FSE and literal buffers,
/// returning the bytes appended; `max_out` bounds only the bytes this call appends (`0` admits
/// only an empty result). On failure `out` keeps its prior contents and `scratch` is reset.
pub fn decompress_with_scratch_into(
    input: &[u8],
    max_out: u64,
    scratch: &mut DecompressScratch,
    out: &mut Vec<u8>,
) -> Result<u64, Error> {
    let base: u64 = out.len() as u64;
    let dp = DictPreload {
        active: false,
        has_tables: false,
        id: 0,
        r0: 1,
        r1: 4,
        r2: 8,
        huff_log: 0,
        ll: seq_meta_new(),
        of: seq_meta_new(),
        ml: seq_meta_new(),
        content: &[],
        huff_rows: &[],
        seq_rows: &[],
    };
    let out_len: u64 = match decompress_scan(input, max_out, base, &dp, &mut scratch.frame, out) {
        Ok(v) => v,
        Err(err) => {
            frame_state_reset(&mut scratch.frame, 0, 0);
            out.truncate(base as usize);
            return Err(err);
        }
    };
    out.truncate(out_len as usize);
    Ok(out_len - base)
}

/// Decodes onto the end of `out` and returns the bytes appended; `max_out` bounds only the
/// bytes this call appends. On failure `out` keeps its prior contents.
pub fn decompress_into(input: &[u8], max_out: u64, out: &mut Vec<u8>) -> Result<u64, Error> {
    let mut scratch: DecompressScratch = DecompressScratch::new();
    decompress_with_scratch_into(input, max_out, &mut scratch, out)
}

/// Parses a standard frame header starting at its descriptor byte (without the 4-byte magic).
/// `header_len` counts from the descriptor byte (`2..=14`). Accepts `Window_Log == 31` mantissas
/// above [[MAX_DECODE_WINDOW]] (up to `4_026_531_840` bytes) so callers such as listing or custom
/// window policies can enforce their own `WindowTooLarge` cap before [[MAX_DECODE_WINDOW]], while
/// still rejecting reserved bits and `Window_Log > MAX_DECODE_WINDOW_LOG`.
pub fn parse_frame_descriptor(input: &[u8]) -> Result<FrameHeaderInfo, Error> {
    let mut at: u64 = 0;
    let fh: FrameHeader = parse_frame_header_raw(input, &mut at)?;
    Ok(frame_header_info(fh, at))
}

/// Reads the structural fields of the first standard frame header without decoding any block.
pub fn inspect_frame_header(input: &[u8]) -> Result<FrameHeaderInfo, Error> {
    let mut at: u64 = 0;
    let magic: u64 = take(input, &mut at, 4)?;
    if magic != FRAME_MAGIC {
        return Err(Error::BadMagic);
    }
    let fh: FrameHeader = parse_frame_header(input, &mut at, u64::MAX)?;
    Ok(frame_header_info(fh, at))
}

/// Walks one complete RFC 8878 standard frame starting at byte 0 of `input` (magic, header, block
/// headers and payloads, and optional 4-byte content checksum) without decompressing blocks or
/// verifying the checksum. Returns `(header, frame_len)` with `frame_len <= input.len`. Rejects
/// skippable frames (`BadMagic`), truncation (`Truncated`), and invalid headers, windows above
/// [[MAX_DECODE_WINDOW]], or invalid block headers (`Corrupt`).
pub fn scan_frame(input: &[u8]) -> Result<(FrameHeaderInfo, u64), Error> {
    let info: FrameHeaderInfo = inspect_frame_header(input)?;
    let mut at: u64 = info.header_len;
    let block_limit: u64 = min_u64(info.window, BLOCK_MAX);
    loop {
        let bh: BlockHeader = parse_block_header(&input[at as usize..input.len()], block_limit)?;
        at = at + 3;
        let wire: u64 = bh.wire_len();
        if wire > input.len() as u64 - at {
            return Err(Error::Truncated);
        }
        at = at + wire;
        if bh.last {
            break;
        }
    }
    if info.has_checksum {
        if input.len() as u64 - at < 4 {
            return Err(Error::Truncated);
        }
        at = at + 4;
    }
    Ok((info, at))
}
