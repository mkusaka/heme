//! `pkg/zstd/zstd/encode.blood`.
use super::*;

pub(crate) fn encode_block(
    input: &[u8],
    start: u64,
    window: u64,
    dict_len: u64,
    frame_before: u64,
    origin: u64,
    save_entropy: bool,
    sc: &mut CompScratch,
) -> Result<bool, Error> {
    let size: u64 = input.len() as u64 - start;
    let mut nr0: u64 = sc.r0;
    let mut nr1: u64 = sc.r1;
    let mut nr2: u64 = sc.r2;
    let (lits_len, count): (u64, u64) = if dict_len > 0 {
        find_sequences_dict(
            input,
            &mut sc.heads,
            &mut sc.heads_phase,
            &mut sc.chain,
            &mut sc.lits,
            &mut sc.seq_buf,
            &mut nr0,
            &mut nr1,
            &mut nr2,
            start,
            window,
            dict_len,
            frame_before,
        )
    } else if sc.hash_log == 17
        && window >= 8
        && nr0 > 0
        && nr0 <= window
        && nr1 > 0
        && nr1 <= window
        && nr2 > 0
        && nr2 <= window
    {
        find_sequences_nodict_17(
            input,
            &mut sc.heads,
            &mut sc.heads_phase,
            &mut sc.lits,
            &mut sc.seq_buf,
            &mut nr0,
            &mut nr1,
            &mut nr2,
            start,
            window,
            origin,
        )
    } else {
        {
            let hash_log = sc.hash_log;
            find_sequences_nodict_fast(
                input,
                &mut sc.heads,
                hash_log,
                &mut sc.heads_phase,
                &mut sc.chain,
                &mut sc.lits,
                &mut sc.seq_buf,
                &mut nr0,
                &mut nr1,
                &mut nr2,
                start,
                window,
                origin,
            )
        }
    };
    if count == 0 || lits_len + count + 3 >= size {
        return Ok(false);
    }
    sc.blk.truncate(0);
    let lits = &sc.lits[..lits_len as usize];
    let mut new_hlens: [u8; 256] = [0u8; 256];
    let mut new_hcodes: [u32; 256] = [0u32; 256];
    let mut wrote_huff: bool = false;
    if lits_len < 64 && !sc.prev_huff_valid {
        let (rh, rn): (u64, u64) = lit_header(0, lits_len);
        let (hh, hn): (u64, u64) = lit_header(1, lits_len);
        if lits_len > 0 && is_all_same(lits) && hn + 1 < rn + lits_len {
            put(&mut sc.blk, hh, hn);
            sc.blk.push(lits[0]);
        } else {
            put(&mut sc.blk, rh, rn);
            append_bytes(&mut sc.blk, lits, 0, lits_len);
        }
    } else {
        let empty_u8: &[u8] = &[];
        let empty_u32: &[u32] = &[];
        let prev_hl = if sc.prev_huff_valid && sc.prev_huff_lens.len() >= 256 {
            &sc.prev_huff_lens[..256]
        } else {
            empty_u8
        };
        let prev_hc = if sc.prev_huff_valid && sc.prev_huff_codes.len() >= 256 {
            &sc.prev_huff_codes[..256]
        } else {
            empty_u32
        };
        wrote_huff = {
            let prev_valid = sc.prev_huff_valid;
            emit_literal_section_fast(
                &mut sc.blk,
                lits,
                lits_len,
                &mut sc.sbuf,
                &mut sc.huff_pw,
                &mut sc.huff_pkgs,
                prev_valid,
                prev_hl,
                prev_hc,
                &mut new_hlens,
                &mut new_hcodes,
            )
        };
    }
    // Without repeat tables, 1 sequence needs >= 1 B count + 1 B mode + ceil((6+5+6+1)/8) = 5 B.
    let min_seq: u64 = if count == 1 && sc.prev_fse_mask == 0 {
        5
    } else if count < 128 {
        3
    } else if count < 0x7f00 {
        4
    } else {
        5
    };
    if sc.blk.len() as u64 + min_seq >= size {
        return Ok(false);
    }
    let mut ft: FseTriple = FseTriple {
        ll: fse_table_new(),
        of: fse_table_new(),
        ml: fse_table_new(),
    };
    let empty_u64: &[u64] = &[];
    let empty_u16: &[u16] = &[];
    let pd = if sc.prev_fse_mask != 0 && sc.prev_fse_delta.len() >= 192 {
        &sc.prev_fse_delta[..192]
    } else {
        empty_u64
    };
    let po = if sc.prev_fse_mask != 0 && sc.prev_fse_occ.len() >= 1728 {
        &sc.prev_fse_occ[..1728]
    } else {
        empty_u16
    };
    let pc = if sc.prev_fse_mask != 0 && sc.prev_fse_cost.len() >= 192 {
        &sc.prev_fse_cost[..192]
    } else {
        empty_u16
    };
    let qslice = &mut sc.seq_buf[..count as usize];
    let fse_res: u64 = {
        let prev_mask = sc.prev_fse_mask;
        let prev_log = sc.prev_fse_log;
        let prev_size = sc.prev_fse_size;
        emit_sequences_quad(
            &mut sc.blk,
            qslice,
            count,
            prev_mask,
            prev_log,
            prev_size,
            pd,
            po,
            pc,
            &mut ft,
            &mut sc.tmp,
        )
    }?;
    if fse_res == 0 || sc.blk.is_empty() || sc.blk.len() as u64 >= size {
        return Ok(false);
    }
    sc.r0 = nr0;
    sc.r1 = nr1;
    sc.r2 = nr2;
    if !save_entropy {
        return Ok(true);
    }
    if wrote_huff {
        if sc.prev_huff_lens.len() < 256 {
            sc.prev_huff_lens = vec![0; 256];
        }
        if sc.prev_huff_codes.len() < 256 {
            sc.prev_huff_codes = vec![0; 256];
        }
        let dl = &mut sc.prev_huff_lens[..256];
        let dc = &mut sc.prev_huff_codes[..256];
        for s in 0u64..256 {
            dl[s as usize] = new_hlens[s as usize];
            dc[s as usize] = new_hcodes[s as usize];
        }
        sc.prev_huff_valid = true;
    }
    let m_ll: u64 = fse_res & 3;
    let m_of: u64 = (fse_res >> 4u64) & 3;
    let m_ml: u64 = (fse_res >> 8u64) & 3;
    if m_ll == 1 || m_ll == 2 {
        fse_save_prev(0, &mut ft.ll, sc);
    } else if m_ll == 0 {
        sc.prev_fse_mask = sc.prev_fse_mask & !1;
    }
    if m_of == 1 || m_of == 2 {
        fse_save_prev(1, &mut ft.of, sc);
    } else if m_of == 0 {
        sc.prev_fse_mask = sc.prev_fse_mask & !2;
    }
    if m_ml == 1 || m_ml == 2 {
        fse_save_prev(2, &mut ft.ml, sc);
    } else if m_ml == 0 {
        sc.prev_fse_mask = sc.prev_fse_mask & !4;
    }
    Ok(true)
}

/// Which block-header Last_Block bit to emit.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BlockLast {
    More,
    Last,
}

#[inline]
pub(crate) fn block_last_bit(last: BlockLast) -> u64 {
    match last {
        BlockLast::More => 0,
        BlockLast::Last => 1,
    }
}

/// Emits one non-RLE RFC 8878 block for `win[hist_len..]` — compressed if strictly smaller,
/// otherwise raw. Callers must already have ruled out RLE.
pub(crate) fn emit_non_rle_block(
    win: &[u8],
    hist_len: u64,
    last: BlockLast,
    window: u64,
    dict_len: u64,
    frame_before: u64,
    origin: u64,
    sc: &mut CompScratch,
    out: &mut Vec<u8>,
) {
    let size: u64 = win.len() as u64 - hist_len;
    let lb: u64 = block_last_bit(last);
    let ok: bool = if size >= 4 {
        encode_block(
            win,
            hist_len,
            window,
            dict_len,
            frame_before,
            origin,
            lb == 0,
            sc,
        )
        .unwrap_or(false)
    } else {
        false
    };
    if ok && !sc.blk.is_empty() && (sc.blk.len() as u64) < size {
        put(out, ((sc.blk.len() as u64) << 3) | 4 | lb, 3);
        append_bytes(out, &sc.blk, 0, sc.blk.len() as u64);
    } else {
        put(out, (size << 3) | lb, 3);
        append_bytes(out, win, hist_len, size);
    }
}

/// Emits one RFC 8878 block for `win[hist_len..]` — RLE, compressed (LZ77 + Huffman literals +
/// FSE sequences) with cross-block history, or raw — so the one-shot and streaming encoders share
/// every framing rule.
pub(crate) fn emit_block(
    win: &[u8],
    hist_len: u64,
    last: BlockLast,
    window: u64,
    dict_len: u64,
    frame_before: u64,
    origin: u64,
    sc: &mut CompScratch,
    out: &mut Vec<u8>,
) {
    let size: u64 = win.len() as u64 - hist_len;
    let block = &win[hist_len as usize..win.len()];
    if size > 1 && is_all_same(block) {
        if dict_len == 0 && matches!(sc.heads_phase, HeadsPhase::Zeroed) {
            sc.heads_phase = HeadsPhase::Warm;
        }
        put(out, (size << 3) | 2 | block_last_bit(last), 3);
        out.push(block[0]);
        return;
    }
    emit_non_rle_block(
        win,
        hist_len,
        last,
        window,
        dict_len,
        frame_before,
        origin,
        sc,
        out,
    );
}

/// Prepares `sc` for a new one-shot frame of `input_len` bytes without shrinking or needlessly
/// zeroing hash tables: monotonic `sc.origin` invalidates prior frames' 24-bit tags until
/// `ORIGIN_REBASE_LIMIT` is reached, at which point `0..dirty_len` is cleared and `origin` resets.
pub(crate) fn prepare_compress_scratch(
    sc: &mut CompScratch,
    input_len: u64,
    hlog: u64,
    max_blk: u64,
) -> u64 {
    let need_h: u64 = if hlog == 17 {
        DUAL_17_LEN
    } else {
        1u64 << hlog
    };
    // Keep 64K chain for hlog=17 on reusable CompressScratch so a subsequent hlog<=16 call allocates nothing.
    let need_c: u64 = if hlog == 17 { 65_536 } else { 1u64 << hlog };
    let span_cap: u64 = min_u64(input_len, ORIGIN_REBASE_LIMIT);
    if (sc.heads.len() as u64) < need_h || (sc.chain.len() as u64) < need_c {
        if (sc.heads.len() as u64) < need_h {
            sc.heads = vec![0; need_h as usize];
        } else {
            let hn: u64 = min_u64(max_u64(sc.dirty_len, need_h), sc.heads.len() as u64);
            let hs = &mut sc.heads[..hn as usize];
            for i in 0u64..hn {
                hs[i as usize] = 0;
            }
        }
        if (sc.chain.len() as u64) < need_c {
            sc.chain = vec![0; need_c as usize];
        } else {
            let cn: u64 = min_u64(max_u64(sc.dirty_len, need_c), sc.chain.len() as u64);
            let ch = &mut sc.chain[..cn as usize];
            for i in 0u64..cn {
                ch[i as usize] = 0;
            }
        }
        sc.origin = 0;
        sc.dirty_len = need_h;
        sc.heads_phase = HeadsPhase::Zeroed;
    } else if matches!(sc.heads_phase, HeadsPhase::Dirty)
        || sc.origin + span_cap >= ORIGIN_REBASE_LIMIT
    {
        let hn: u64 = min_u64(max_u64(sc.dirty_len, need_h), sc.heads.len() as u64);
        let hs = &mut sc.heads[..hn as usize];
        for i in 0u64..hn {
            hs[i as usize] = 0;
        }
        let cn: u64 = min_u64(max_u64(sc.dirty_len, need_c), sc.chain.len() as u64);
        let ch = &mut sc.chain[..cn as usize];
        for i in 0u64..cn {
            ch[i as usize] = 0;
        }
        sc.origin = 0;
        sc.dirty_len = need_h;
        sc.heads_phase = HeadsPhase::Zeroed;
    } else if need_h > sc.dirty_len {
        sc.dirty_len = need_h;
    }
    sc.hash_log = hlog;
    if (sc.lits.len() as u64) < max_blk {
        zstd_grow_u8(&mut sc.lits, 0, max_blk);
    }
    if hlog != 17 {
        sc.seq_buf.clear();
    }
    sc.blk.truncate(0);
    buf_reserve(&mut sc.blk, max_blk + 64);
    sc.tmp.truncate(0);
    sc.r0 = 1;
    sc.r1 = 4;
    sc.r2 = 8;
    comp_reset_entropy(sc);
    sc.origin
}

/// Default one-shot back-reference window exponent (4 MiB) used by [[compress]],
/// [[compress_into]], [[compress_with_scratch]], and [[compress_with_scratch_into]]. Frames
/// larger than `1 << ONESHOT_WINDOW_LOG` declare this window descriptor instead of single-segment
/// mode so decoders with bounded windows (such as browsers at 8 MiB or `zstd` at 128 MiB) do not
/// refuse them. [[compress_options_with_scratch_into]] clamps `window_log` to `10..=23` (up to
/// 8 MiB), staying single-segment up to `1 << window_log` when `content_size` is `.Some`.
pub const ONESHOT_WINDOW_LOG: u64 = 22;

/// Emits an RFC 8878 frame according to `options` (clamping `window_log` to
/// `MIN_WINDOW_LOG..=MAX_ENCODE_WINDOW_LOG`, compact single-segment when `content_size` is `.Some`
/// and `input.len() <= 1 << wl`, otherwise a `Window_Descriptor`) with LZ77, canonical Huffman
/// literals, per-block FSE sequences (predefined, RLE, custom or repeat), RLE, or raw blocks,
/// whichever is smallest. Any `.Some(_)` `content_size` is normalized to `.Some(input.len())`.
pub(crate) fn compress_append(
    input: &[u8],
    options: EncodeOptions,
    sc: &mut CompScratch,
    out: &mut Vec<u8>,
) {
    let wl: u64 = min_u64(
        max_u64(options.window_log, MIN_WINDOW_LOG),
        MAX_ENCODE_WINDOW_LOG,
    );
    let window: u64 = 1u64 << wl;
    let block_max: u64 = min_u64(BLOCK_MAX, window);
    let in_len: u64 = input.len() as u64;
    let content_size: Option<u64> = match options.content_size {
        Some(_) => Some(in_len),
        None => None,
    };
    write_frame_header(
        EncodeOptions {
            window_log: wl,
            checksum: options.checksum,
            content_size,
        },
        0,
        true,
        out,
    );
    if in_len <= block_max {
        let uniform: bool = in_len > 1 && is_all_same(input);
        if uniform || in_len < 8 {
            if uniform {
                put(out, (in_len << 3) | 2 | 1, 3);
                out.push(input[0]);
            } else {
                put(out, (in_len << 3) | 1, 3);
                append_bytes(out, input, 0, in_len);
            }
            if options.checksum {
                put(out, rt::hash::xxh64(input, 0) & 0xffffffff, 4);
            }
            return;
        }
    }
    let max_blk: u64 = min_u64(in_len, block_max);
    let win_cap: u64 = min_u64(in_len, window);
    let hlog: u64 = pick_hash_log(win_cap);
    let mut frame_origin: u64 = prepare_compress_scratch(sc, in_len, hlog, max_blk);
    if in_len <= block_max {
        emit_non_rle_block(
            input,
            0,
            BlockLast::Last,
            win_cap,
            0,
            0,
            frame_origin,
            sc,
            out,
        );
        sc.origin = frame_origin + in_len;
        if options.checksum {
            put(out, rt::hash::xxh64(input, 0) & 0xffffffff, 4);
        }
    } else {
        let mut xh: Xxh64 = rt::Xxh64::new(0);
        let mut slice_base: u64 = 0;
        let mut at: u64 = 0;
        loop {
            let size: u64 = min_u64(in_len - at, block_max);
            let end: u64 = at + size;
            if options.checksum {
                xh.update(&input[at as usize..end as usize]);
            }
            if frame_origin + (end - slice_base) >= ORIGIN_REBASE_LIMIT {
                slice_base = if at > win_cap { at - win_cap } else { 0 };
                frame_origin = 0;
                sc.heads_phase = HeadsPhase::Dirty;
            }
            let last: BlockLast = if end == in_len {
                BlockLast::Last
            } else {
                BlockLast::More
            };
            emit_block(
                &input[slice_base as usize..end as usize],
                at - slice_base,
                last,
                win_cap,
                0,
                0,
                frame_origin,
                sc,
                out,
            );
            at = end;
            if matches!(last, BlockLast::Last) {
                break;
            }
        }
        sc.origin = frame_origin + (in_len - slice_base);
        if options.checksum {
            put(out, xh.finish() & 0xffffffff, 4);
        }
    }
}

/// Appends the compressed RFC 8878 frame for `input` to `out` using `options` and reusable
/// `scratch` buffers, returning the bytes appended. `options.window_log` is clamped to `10..=23`
/// (bounding back-reference distance to `1 << window_log` and block size to
/// `min(BLOCK_MAX, 1 << window_log)`).
/// `options.checksum` controls the 4-byte XXH64 trailer; skip it only when an outer digest already
/// verifies the frame. `options.content_size` of `.None` omits `Frame_Content_Size` and
/// `Single_Segment_Flag`; any `.Some(_)` is normalized to `.Some(input.len())`. Note that
/// `EncodeOptions {}` defaults to `window_log: 17` and `content_size: .None`; for parity with
/// [[compress_with_scratch_into]], pass `window_log: ONESHOT_WINDOW_LOG` and
/// `content_size: .Some(input.len())`. Warm calls perform zero heap allocations once `scratch` and
/// `out` fit.
pub fn compress_options_with_scratch_into(
    input: &[u8],
    options: EncodeOptions,
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let base: u64 = out.len() as u64;
    compress_append(input, options, &mut scratch.sc, out);
    out.len() as u64 - base
}

/// Appends the checksummed compressed frame for `input` to `out` using reusable `scratch` buffers
/// and returns the bytes appended. Warm calls perform zero heap allocations once `scratch` and
/// `out` fit.
pub fn compress_with_scratch_into(
    input: &[u8],
    scratch: &mut CompressScratch,
    out: &mut Vec<u8>,
) -> u64 {
    let options = EncodeOptions {
        window_log: ONESHOT_WINDOW_LOG,
        checksum: true,
        content_size: Some(input.len() as u64),
    };
    compress_options_with_scratch_into(input, options, scratch, out)
}

/// Compresses `input` into a newly allocated `Vec<u8>` using reusable `scratch` buffers.
pub fn compress_with_scratch(input: &[u8], scratch: &mut CompressScratch) -> Vec<u8> {
    let cap: u64 = input.len() as u64 + (input.len() as u64 >> 7u64) + 64;
    let mut out: Vec<u8> = Vec::with_capacity(cap as usize);
    let _ = compress_with_scratch_into(input, scratch, &mut out);
    out
}

pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut scratch: CompressScratch = CompressScratch::new();
    compress_with_scratch(input, &mut scratch)
}

/// Appends the compressed frame for `input` to `out` and returns the bytes appended.
pub fn compress_into(input: &[u8], out: &mut Vec<u8>) -> u64 {
    let mut scratch: CompressScratch = CompressScratch::new();
    compress_with_scratch_into(input, &mut scratch, out)
}

/// Streaming RFC 8878 frame encoder with constant bounded memory (`window + max(window, 2 * block_max)` bytes
/// of history plus scratch), LZ77 matches across retained history, and an optional content checksum.
/// `push` emits each full block eagerly, `flush` closes the current block early, and `finish`
/// writes the last block and checksum.
#[derive(Clone, Debug)]
pub struct Encoder {
    pub(crate) opts: EncodeOptions,
    pub(crate) window_log: u64,
    pub(crate) win: Vec<u8>,
    pub(crate) base: u64,
    pub(crate) hist: u64,
    pub(crate) fill: u64,
    pub(crate) origin: u64,
    pub(crate) sc: CompScratch,
    pub(crate) xh: Xxh64,
    pub(crate) total: u64,
    pub(crate) started: bool,
    pub(crate) dict_id: u32,
    pub(crate) dict_len: u64,
    pub(crate) dict_r0: u64,
    pub(crate) dict_r1: u64,
    pub(crate) dict_r2: u64,
}

impl Encoder {
    /// A streaming encoder with `EncodeOptions.standard()`.
    pub fn new() -> Encoder {
        Encoder::with_options(EncodeOptions {
            window_log: 17,
            checksum: true,
            content_size: None,
        })
    }
}

impl Encoder {
    /// A streaming encoder whose window is clamped to `10..=23` so every declared window is valid.
    pub fn with_options(opts: EncodeOptions) -> Encoder {
        let empty: &[u8] = &[];
        encoder_new_core(opts, 0, empty, 1, 4, 8, u64::MAX)
    }
}

impl Encoder {
    /// A streaming encoder that seeds its LZ77 history with `dict` content, emits the dictionary's
    /// Dictionary_ID when nonzero, and starts repeat offsets at the dictionary's values.
    pub fn with_dict(opts: EncodeOptions, dict: &Dict) -> Encoder {
        encoder_new_core(
            opts,
            dict.id,
            dict_content(dict),
            dict.r0,
            dict.r1,
            dict.r2,
            u64::MAX,
        )
    }
}

pub(crate) fn encoder_new_core(
    opts: EncodeOptions,
    dict_id: u32,
    dict_content: &[u8],
    r0: u64,
    r1: u64,
    r2: u64,
    max_total: u64,
) -> Encoder {
    let wl = min_u64(
        max_u64(opts.window_log, MIN_WINDOW_LOG),
        MAX_ENCODE_WINDOW_LOG,
    );
    let window: u64 = 1u64 << wl;
    let block_max: u64 = min_u64(BLOCK_MAX, window);
    let dict_len: u64 = dict_content.len() as u64;
    let ring_span: u64 = if dict_len > 0 {
        window + 2 * block_max
    } else {
        min_u64(window + max_u64(2 * block_max, window), ORIGIN_MAX_TAG - 2)
    };
    let cap: u64 = if max_total < ring_span {
        dict_len + max_total
    } else {
        dict_len + ring_span
    };
    let blk_cap: u64 = min_u64(block_max, max_total);
    let use_lz: bool = max_total >= 4;
    let hlog: u64 = if dict_len > 0 {
        15
    } else {
        pick_hash_log(min_u64(window, max_total))
    };
    let hsize: u64 = if !use_lz {
        0
    } else if dict_len == 0 && hlog == 17 {
        DUAL_17_LEN
    } else {
        1u64 << hlog
    };
    let chain_cap: u64 = if !use_lz {
        0
    } else if dict_len > 0 {
        max_u64(cap, 1u64 << hlog)
    } else if hlog == 17 {
        0
    } else {
        1u64 << hlog
    };
    let mut win: Vec<u8> = Vec::new();
    if cap > 0 {
        zstd_grow_u8(&mut win, 0, cap);
    }
    if dict_len > 0 {
        rt::bytes::buf_copy(&mut win, 0, dict_content, 0, dict_len);
    }
    let mut lits: Vec<u8> = Vec::new();
    if use_lz && blk_cap > 0 {
        zstd_grow_u8(&mut lits, 0, blk_cap);
    }
    Encoder {
        opts,
        window_log: wl,
        win,
        base: dict_len,
        hist: 0,
        fill: 0,
        origin: 0,
        sc: CompScratch {
            heads: vec![0; hsize as usize],
            hash_log: hlog,
            heads_phase: HeadsPhase::Zeroed,
            chain: vec![0; chain_cap as usize],
            lits,
            blk: Vec::with_capacity((if use_lz { blk_cap + 64 } else { 0 }) as usize),
            sbuf: Vec::new(),
            tmp: Vec::with_capacity((if use_lz && blk_cap < 32768 { 2048 } else { 0 }) as usize),
            r0,
            r1,
            r2,
            origin: 0,
            dirty_len: 0,
            seq_buf: Vec::new(),
            huff_pw: Vec::new(),
            huff_pkgs: Vec::new(),
            prev_huff_valid: false,
            prev_huff_lens: Vec::new(),
            prev_huff_codes: Vec::new(),
            prev_fse_mask: 0,
            prev_fse_log: [0u64; 3],
            prev_fse_size: [0u64; 3],
            prev_fse_delta: Vec::new(),
            prev_fse_occ: Vec::new(),
            prev_fse_cost: Vec::new(),
        },
        xh: rt::Xxh64::new(0),
        total: 0,
        started: false,
        dict_id,
        dict_len,
        dict_r0: r0,
        dict_r1: r1,
        dict_r2: r2,
    }
}

/// Appends an RFC 8878 standard frame header (4-byte magic, descriptor, optional window
/// descriptor, shortest `Dictionary_ID`, and optional `Frame_Content_Size`) to `out`.
/// `window_log` is clamped to `MIN_WINDOW_LOG..=MAX_DECODE_WINDOW_LOG`.
/// When `compact` is true, sets `Single_Segment_Flag` whenever `content_size <= 1 << window_log`
/// (callers must then keep back-references bounded by `content_size`) and picks the shortest legal
/// `Frame_Content_Size` width (1, 2 with `+256` bias, 4, or 8 bytes). When `compact` is false,
/// always emits a `Window_Descriptor` and uses a 4- or 8-byte `Frame_Content_Size` when declared.
pub fn write_frame_header(opts: EncodeOptions, dict_id: u32, compact: bool, out: &mut Vec<u8>) {
    let wl: u64 = min_u64(
        max_u64(opts.window_log, MIN_WINDOW_LOG),
        MAX_DECODE_WINDOW_LOG,
    );
    let window: u64 = 1u64 << wl;
    put(out, FRAME_MAGIC, 4);
    let has_size: bool = matches!(opts.content_size, Some(_));
    let n: u64 = opts.content_size.unwrap_or(0);
    let single: bool = compact && has_size && n <= window;
    let size_flag: u64 = if !has_size {
        0
    } else if compact && single && n < 256 {
        0
    } else if compact && n >= 256 && n < 65_792 {
        1
    } else if n <= 0xffff_ffff {
        2
    } else {
        3
    };
    let dict_flag: u64 = if dict_id == 0 {
        0
    } else if dict_id <= 255 {
        1
    } else if dict_id <= 65_535 {
        2
    } else {
        3
    };
    let descriptor: u64 = (size_flag << 6u64)
        | (if single { 32 } else { 0 })
        | (if opts.checksum { 4 } else { 0 })
        | dict_flag;
    out.push(descriptor as u8);
    if !single {
        out.push(((wl - MIN_WINDOW_LOG) << 3u64) as u8);
    }
    if dict_flag != 0 {
        let dbytes: u64 = if dict_flag == 3 { 4 } else { dict_flag };
        put(out, dict_id as u64, dbytes);
    }
    if has_size {
        put(
            out,
            if size_flag == 1 { n - 256 } else { n },
            1u64 << size_flag,
        );
    }
}

pub(crate) fn encoder_write_header(e: &Encoder, out: &mut Vec<u8>) {
    write_frame_header(
        EncodeOptions {
            window_log: e.window_log,
            checksum: e.opts.checksum,
            content_size: e.opts.content_size,
        },
        e.dict_id,
        false,
        out,
    );
}

/// Emits `e.fill` pending bytes as one block, folds them into the checksum, then slides the window
/// (keeping at most `window` history bytes) and compacts it when the live span would pass `cap`.
pub(crate) fn encoder_emit(
    e: &mut Encoder,
    last: BlockLast,
    out: &mut Vec<u8>,
    window: u64,
    block_max: u64,
) {
    let start: u64 = e.base + e.hist;
    let live: u64 = start + e.fill;
    let frame_before: u64 = e.total - e.fill;
    if e.dict_len > 0 {
        if frame_before >= window {
            e.sc.heads_phase = HeadsPhase::Dirty;
            {
                let win = &e.win[e.dict_len as usize..live as usize];
                let hist_len = start - e.dict_len;
                emit_block(
                    win,
                    hist_len,
                    last,
                    window,
                    0,
                    frame_before,
                    0,
                    &mut e.sc,
                    out,
                )
            };
        } else {
            {
                let win = &e.win[..live as usize];
                let dict_len = e.dict_len;
                emit_block(
                    win,
                    start,
                    last,
                    window,
                    dict_len,
                    frame_before,
                    0,
                    &mut e.sc,
                    out,
                )
            };
        }
        if e.opts.checksum && e.fill > 0 {
            e.xh.update(&e.win[start as usize..(start + e.fill) as usize]);
        }
        let keep: u64 = min_u64(window, e.hist + e.fill);
        let src: u64 = start + e.fill - keep;
        if keep > 0 && src != e.dict_len {
            rt::bytes::buf_copy_within(&mut e.win, e.dict_len, src, keep);
            e.sc.heads_phase = HeadsPhase::Dirty;
        }
        e.base = e.dict_len;
        e.hist = keep;
        e.fill = 0;
        return;
    }
    {
        let win = &e.win[..live as usize];
        let origin = e.origin;
        emit_block(win, start, last, window, 0, 0, origin, &mut e.sc, out)
    };
    if e.opts.checksum && e.fill > 0 {
        e.xh.update(&e.win[start as usize..(start + e.fill) as usize]);
    }
    let keep: u64 = min_u64(window, e.hist + e.fill);
    e.base = start + e.fill - keep;
    e.hist = keep;
    e.fill = 0;
    let cap: u64 = e.win.len() as u64;
    if e.base > 0 && e.base + e.hist + block_max > cap {
        if e.hist > 0 {
            rt::bytes::buf_copy_within(&mut e.win, 0, e.base, e.hist);
        }
        e.origin = e.origin + e.base;
        e.base = 0;
        if e.origin + cap + 1 >= ORIGIN_MAX_TAG {
            e.origin = 0;
            e.sc.heads_phase = HeadsPhase::Dirty;
        }
    }
}

impl Encoder {
    /// Absorbs `chunk`, emitting a non-last block each time `block_max` pending bytes accumulate. The
    /// retained history is at most one window, capped at `ORIGIN_MAX_TAG - 2` bytes for dictionary-free encoders (and `window + 2 * block_max` with a dictionary).
    pub fn push(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        let window: u64 = 1u64 << self.window_log;
        let block_max: u64 = min_u64(BLOCK_MAX, window);
        if !self.started {
            encoder_write_header(self, out);
            self.started = true;
        }
        let mut at: u64 = 0;
        while at < chunk.len() as u64 {
            let room: u64 = block_max - self.fill;
            let n: u64 = min_u64(room, chunk.len() as u64 - at);
            if n > 0 {
                let dst: u64 = self.base + self.hist + self.fill;
                rt::bytes::buf_copy(&mut self.win, dst, chunk, at, n);
                self.fill = self.fill + n;
                self.total = self.total + n;
                at = at + n;
            }
            if self.fill == block_max {
                encoder_emit(self, BlockLast::More, out, window, block_max);
            }
        }
    }
}

impl Encoder {
    /// Closes the current block early (as `.More`, never `.Last`) so its bytes leave the encoder now.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        let window: u64 = 1u64 << self.window_log;
        let block_max: u64 = min_u64(BLOCK_MAX, window);
        if !self.started {
            encoder_write_header(self, out);
            self.started = true;
        }
        if self.fill > 0 {
            encoder_emit(self, BlockLast::More, out, window, block_max);
        }
    }
}

impl Encoder {
    /// Writes the frame header if needed, the remaining bytes as the last block (a valid empty raw
    /// block when nothing is pending), and the 4-byte content checksum when enabled, without consuming
    /// `e`. Call [[Encoder.reset]] before starting the next frame to reuse the encoder's window and
    /// scratch buffers without reallocating. A declared `content_size` must equal the bytes `push`
    /// delivered.
    pub fn finish_reuse(&mut self, out: &mut Vec<u8>) -> Result<(), EncodeError> {
        let window: u64 = 1u64 << self.window_log;
        let block_max: u64 = min_u64(BLOCK_MAX, window);
        if let Some(declared) = self.opts.content_size
            && self.total != declared
        {
            return Err(EncodeError::ContentSizeMismatch);
        }
        if !self.started {
            encoder_write_header(self, out);
            self.started = true;
        }
        encoder_emit(self, BlockLast::Last, out, window, block_max);
        if self.opts.checksum {
            put(out, self.xh.finish() & 0xffff_ffff, 4);
        };
        Ok(())
    }
}

impl Encoder {
    /// Writes the final block and optional checksum, consuming `e`. See [[Encoder.finish_reuse]].
    pub fn finish(mut self, out: &mut Vec<u8>) -> Result<(), EncodeError> {
        Encoder::finish_reuse(&mut self, out)
    }
}

impl Encoder {
    /// Total bytes accepted by `push` since construction.
    pub fn bytes_in(&self) -> u64 {
        self.total
    }
}

impl Encoder {
    /// Clears stream state for a fresh frame while reusing the allocated window, chain and scratch
    /// buffers, keeping options and any dictionary prefix in place with zero reallocation.
    pub fn reset(&mut self) {
        self.base = self.dict_len;
        self.hist = 0;
        self.fill = 0;
        self.origin = 0;
        self.total = 0;
        self.started = false;
        self.xh = rt::Xxh64::new(0);
        self.sc.r0 = self.dict_r0;
        self.sc.r1 = self.dict_r1;
        self.sc.r2 = self.dict_r2;
        self.sc.seq_buf.clear();
        self.sc.blk.truncate(0);
        self.sc.tmp.truncate(0);
        self.sc.heads_phase = HeadsPhase::Dirty;
        self.sc.origin = 0;
        comp_reset_entropy(&mut self.sc);
    }
}

/// Compresses `input` as one frame with `dict` history and explicit options. The frame carries
/// the dictionary's Dictionary_ID when nonzero and is decodable by `zstd -d -D` and
/// [[decompress_with_dict]].
pub fn compress_with_dict_options(input: &[u8], dict: &Dict, opts: EncodeOptions) -> Vec<u8> {
    let mut use_opts: EncodeOptions = opts;
    if let Some(n) = opts.content_size {
        if n != input.len() as u64 {
            use_opts = EncodeOptions {
                window_log: opts.window_log,
                checksum: opts.checksum,
                content_size: Some(input.len() as u64),
            };
        }
    }
    let mut enc: Encoder = encoder_new_core(
        use_opts,
        dict.id,
        dict_content(dict),
        dict.r0,
        dict.r1,
        dict.r2,
        input.len() as u64,
    );
    let mut out: Vec<u8> = Vec::with_capacity(input.len() + 64);
    enc.push(input, &mut out);
    let done: bool = match 'try_8: {
        let _ = match enc.finish(&mut out) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(EncodeError::ContentSizeMismatch) => false,
    };
    let _ = done;
    out
}

/// Compresses `input` as one checksummed frame using `dict` as past history and preloaded-state
/// seed, recording the input length as Frame_Content_Size.
pub fn compress_with_dict(input: &[u8], dict: &Dict) -> Vec<u8> {
    compress_with_dict_options(
        input,
        dict,
        EncodeOptions {
            content_size: Some(input.len() as u64),
            window_log: 17,
            checksum: true,
        },
    )
}
