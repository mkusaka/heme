//! `pkg/deflate/deflate/inflate/compact.blood`.
use super::*;

/// Out-of-line single-symbol canonical decode using `code_find`. Returns `.Some(-1)` on EOB,
/// `.Some(NEED_LIT_TAIL)` / `.Some(NEED_DIST_TAIL)` when lazy tail sorting is required,
/// `.Some(need)` when `span - pos` is too small (all leaving `reader` unchanged), or `.None`.
#[cold]
pub(crate) fn decode_one_code(
    input: &[u8],
    reader: &mut Bits,
    lit_code: &Code,
    dist_code: &Code,
    root_bits: u64,
    ready: u8,
    max_window: u64,
    span: u64,
    pos: &mut u64,
    dst: &mut [u8],
) -> Result<Option<i64>, Error> {
    let start = *reader;
    if reader.count < 15 {
        refill(input, reader);
    }
    if (ready & 1) == 0 {
        let lc: u32 = reverse_bits(reader.buffer as u32, 15);
        if lc < lit_code.used[15] && lc >= lit_code.used[(root_bits & 15) as usize] {
            *reader = start;
            return Ok(Some(NEED_LIT_TAIL as i64));
        }
    }
    let r = code_find(lit_code, reader.buffer);
    if r == 0 {
        if code_is_lone(lit_code) && reader.count == 0 {
            return Err(Error::Truncated);
        }
        return Err(Error::Malformed);
    }
    let w = r & 0xff;
    let sym = r >> 8u64;
    if w > reader.count {
        return Err(Error::Truncated);
    }
    if sym < 256 {
        if *pos == span {
            *reader = start;
            return Ok(Some(1));
        }
        reader.buffer = reader.buffer.wrapping_shr(w as u32);
        reader.count = reader.count.wrapping_sub(w);
        dst[*pos as usize] = sym as u8;
        *pos = (*pos).wrapping_add(1);
        return Ok(None);
    }
    if sym == 256 {
        reader.buffer = reader.buffer.wrapping_shr(w as u32);
        reader.count = reader.count.wrapping_sub(w);
        return Ok(Some(-1));
    }
    if sym > 285 {
        return Err(Error::Malformed);
    }
    reader.buffer = reader.buffer.wrapping_shr(w as u32);
    reader.count = reader.count.wrapping_sub(w);
    let li = sym.wrapping_sub(257);
    let length = (LENGTH_BASE[li as usize] as u64).wrapping_add(read_bits(
        input,
        reader,
        LENGTH_EXTRA[li as usize] as u64,
    )?);
    if reader.count < 15 {
        refill(input, reader);
    }
    if (ready & 2) == 0 {
        let dc: u32 = reverse_bits(reader.buffer as u32, 15);
        if dc < dist_code.used[15] && dc >= dist_code.used[(root_bits & 15) as usize] {
            *reader = start;
            return Ok(Some(NEED_DIST_TAIL as i64));
        }
    }
    let dr = code_find(dist_code, reader.buffer);
    if dr == 0 {
        if code_is_lone(dist_code) && reader.count == 0 {
            return Err(Error::Truncated);
        }
        return Err(Error::Malformed);
    }
    let dw = dr & 0xff;
    let dsym = dr >> 8u64;
    if dw > reader.count {
        return Err(Error::Truncated);
    }
    if dsym > 29 {
        return Err(Error::Malformed);
    }
    reader.buffer = reader.buffer.wrapping_shr(dw as u32);
    reader.count = reader.count.wrapping_sub(dw);
    let dist = (DIST_BASE[dsym as usize] as u64).wrapping_add(read_bits(
        input,
        reader,
        DIST_EXTRA[dsym as usize] as u64,
    )?);
    if dist == 0 || dist > *pos || dist > max_window {
        return Err(Error::Malformed);
    }
    if length > span.wrapping_sub(*pos) {
        *reader = start;
        return Ok(Some(length as i64));
    }
    copy_match(&mut dst[..span as usize], *pos, dist, length);
    *pos = (*pos).wrapping_add(length);
    Ok(None)
}

/// Checked decoder covering the first `STEP_AWAY` bytes, the EOF slack, sentinel escapes, and
/// exact growth boundaries, delegating the steady-state interior to `decode_fast`.
pub(crate) fn decode_span_soa(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    main_bits: u64,
    mask: u64,
    back_mask: u64,
    lit_code: &Code,
    dist_code: &Code,
    ready: u8,
    max_window: u64,
    used: &mut u64,
    buf: &mut Vec<u8>,
    base: u64,
    span: u64,
) -> Result<Option<u64>, Error> {
    if mask >= 4096
        || back_mask >= 1024
        || base > buf.len() as u64
        || span > (buf.len() as u64).wrapping_sub(base)
        || span > (1u64 << 60)
    {
        return Err(Error::Malformed);
    }
    let boff = mask.wrapping_add(1);
    let need = boff.wrapping_add(back_mask).wrapping_add(1);
    if (totals.len() as u64) <= mask
        || (steps.len() as u64) <= mask
        || (totals.len() as u64) < need
        || (steps.len() as u64) < need
    {
        return Err(Error::Malformed);
    }
    let in_len = input.len() as u64;
    let has_in = in_len >= FAST_IN_SLACK;
    let in_safe = if has_in {
        in_len.wrapping_sub(FAST_IN_SLACK)
    } else {
        0
    };
    let fast_ok = has_in && span >= 104;
    // When `buf` already holds spare tail slack beyond `span` (`span == out.limit`, e.g. from prior
    // geometric growth), expose up to 1_055 B to `dispatch_fast` without allocating, then enforce `used <= span`.
    let avail = (buf.len() as u64).wrapping_sub(base);
    let fast_span = if avail > span && span <= (1u64 << 60).wrapping_sub(1_055) {
        avail.min(span.wrapping_add(1_055))
    } else {
        span
    };
    let out_safe = if fast_ok {
        if fast_span >= span.wrapping_add(36) {
            span.wrapping_sub(1)
        } else {
            span.wrapping_sub(36)
        }
    } else {
        0
    };
    let dst = &mut buf[base as usize..base.wrapping_add(fast_span) as usize];
    if dst.len() as u64 != fast_span {
        return Err(Error::Malformed);
    }
    let away = if mask == 4095 {
        STEP_AWAY_12.wrapping_add(2)
    } else {
        STEP_AWAY.wrapping_add(2)
    };
    if fast_ok && *used >= away && bits.at <= in_safe && *used <= out_safe {
        let status = dispatch_fast(
            input, bits, totals, steps, mask, back_mask, max_window, used, dst,
        );
        if *used > span {
            return Err(Error::OutputTooLarge);
        }
        if status == 2 {
            return Err(Error::Malformed);
        }
    }
    let mut pos = *used;
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    let mut in_fast = fast_ok && at <= in_safe && pos <= out_safe;
    while true {
        if count < 25 {
            if in_len >= 8 && at <= in_len.wrapping_sub(8) {
                buffer |= load_u64_le(input, at) << (count & 63);
                at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
                count |= 56;
            } else {
                let mut tmp = Bits { at, buffer, count };
                refill_tail(input, &mut tmp);
                at = tmp.at;
                buffer = tmp.buffer;
                count = tmp.count;
            }
        }
        let idx = buffer & mask;
        let tv = totals[idx as usize] as u64;
        let room = span.wrapping_sub(pos);
        let mut handled = false;
        if tv < NUMBER_TAG && tv <= count {
            let sv = steps[idx as usize];
            let cnt = sv.count as u64;
            if cnt > 0 {
                if cnt <= room {
                    let low = sv.low as u64;
                    if dst.len() >= 2 && pos <= (dst.len() as u64).wrapping_sub(2) {
                        store_u16_le(dst, pos, low as u16);
                    } else {
                        dst[pos as usize] = (low & 255) as u8;
                    }
                    pos = pos.wrapping_add(cnt);
                    buffer = buffer.wrapping_shr(tv as u32);
                    count = count.wrapping_sub(tv);
                    handled = true;
                }
            } else {
                let run = sv.run as u64;
                let dist = (sv.base as u64)
                    .wrapping_add(((buffer >> (sv.before as u64 & 63)) & sv.low as u64));
                if run <= room {
                    if dist == 0 || dist > pos || dist > max_window {
                        return Err(Error::Malformed);
                    }
                    buffer = buffer.wrapping_shr(tv as u32);
                    count = count.wrapping_sub(tv);
                    if dist >= 32
                        && run <= 32
                        && dst.len() >= 32
                        && pos <= (dst.len() as u64).wrapping_sub(32)
                    {
                        U8x32::load(dst, pos.wrapping_sub(dist) as usize).store(dst, pos as usize);
                    } else {
                        copy_match(dst, pos, dist, run);
                    }
                    pos = pos.wrapping_add(run);
                    handled = true;
                }
            }
        } else if tv > NUMBER_TAG {
            let lt = tv.wrapping_sub(NUMBER_TAG);
            if lt <= count {
                let sv = steps[idx as usize];
                let mlen = (sv.base as u64)
                    .wrapping_add(((buffer >> (sv.before as u64 & 63)) & sv.low as u64));
                let mut b2 = buffer >> (lt & 63);
                let mut c2 = count.wrapping_sub(lt);
                let mut a2 = at;
                if c2 < 28 {
                    if in_len >= 8 && a2 <= in_len.wrapping_sub(8) {
                        b2 |= load_u64_le(input, a2) << (c2 & 63);
                        a2 = a2.wrapping_add((63 ^ (c2 & 63)) >> 3u64);
                        c2 |= 56;
                    } else {
                        let mut tmp2 = Bits {
                            at: a2,
                            buffer: b2,
                            count: c2,
                        };
                        refill_tail(input, &mut tmp2);
                        a2 = tmp2.at;
                        b2 = tmp2.buffer;
                        c2 = tmp2.count;
                    }
                }
                let bi = boff.wrapping_add((b2 & back_mask));
                if bi >= totals.len() as u64 || bi >= steps.len() as u64 {
                    return Err(Error::Malformed);
                }
                let bt = totals[bi as usize] as u64;
                if bt < NUMBER_TAG && bt <= c2 {
                    let bs = steps[bi as usize];
                    let dist = (bs.base as u64)
                        .wrapping_add(((b2 >> (bs.before as u64 & 63)) & bs.low as u64));
                    if dist == 0 || dist > pos || dist > max_window {
                        return Err(Error::Malformed);
                    }
                    if mlen > room {
                        *bits = Bits { at, buffer, count };
                        *used = pos;
                        return Ok(Some(mlen));
                    }
                    buffer = b2 >> (bt & 63);
                    count = c2.wrapping_sub(bt);
                    at = a2;
                    copy_match(dst, pos, dist, mlen);
                    pos = pos.wrapping_add(mlen);
                    handled = true;
                }
            }
        }
        if !handled {
            let mut reader = Bits { at, buffer, count };
            let start_at = at;
            let start_buf = buffer;
            let start_cnt = count;
            match decode_one_code(
                input,
                &mut reader,
                lit_code,
                dist_code,
                main_bits,
                ready,
                max_window,
                span,
                &mut pos,
                dst,
            )? {
                None => {
                    at = reader.at;
                    buffer = reader.buffer;
                    count = reader.count;
                }
                Some(v) => {
                    if v < 0 {
                        at = reader.at;
                        buffer = reader.buffer;
                        count = reader.count;
                        break;
                    }
                    *bits = Bits {
                        at: start_at,
                        buffer: start_buf,
                        count: start_cnt,
                    };
                    *used = pos;
                    return Ok(Some(v as u64));
                }
            }
        }
        if in_fast {
            if at > in_safe || pos > out_safe {
                in_fast = false;
            } else if pos >= away {
                *bits = Bits { at, buffer, count };
                *used = pos;
                let status = dispatch_fast(
                    input, bits, totals, steps, mask, back_mask, max_window, used, dst,
                );
                if *used > span {
                    return Err(Error::OutputTooLarge);
                }
                if status == 2 {
                    return Err(Error::Malformed);
                }
                at = bits.at;
                buffer = bits.buffer;
                count = bits.count;
                pos = *used;
                in_fast = at <= in_safe && pos <= out_safe;
            }
        }
    }
    *bits = Bits { at, buffer, count };
    *used = pos;
    Ok(None)
}

pub(crate) fn compressed_block(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    main_bits: u64,
    back_bits: u64,
    lit_code: &Code,
    dist_code: &Code,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let mask = (1u64 << main_bits) - 1;
    let back_mask = (1u64 << back_bits) - 1;
    while true {
        let cap_span = (buf.len() as u64 - out.base).min(out.limit);
        let Some(count) = {
            let base = out.base;
            decode_span_soa(
                input,
                bits,
                totals,
                steps,
                main_bits,
                mask,
                back_mask,
                lit_code,
                dist_code,
                3,
                max_window,
                &mut out.used,
                buf,
                base,
                cap_span,
            )
        }?
        else {
            if out.check_adler && out.used - out.adler_pos >= ADLER_SLICE {
                flush_adler(buf, out);
            }
            return Ok(());
        };
        grow_output(buf, out.base, out.used, count, out.limit)?;
    }
    Ok(())
}

pub(crate) fn compressed_block_dyn(
    input: &[u8],
    bits: &mut Bits,
    totals: &[u8],
    steps: &[Step],
    main_bits: u64,
    back_bits: u64,
    lit_lens: &[u8],
    dist_lens: &[u8],
    lit_code: &mut Code,
    dist_code: &mut Code,
    init_ready: u8,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let mask = (1u64 << main_bits) - 1;
    let back_mask = (1u64 << back_bits) - 1;
    let mut ready: u8 = init_ready;
    while true {
        let cap_span = (buf.len() as u64 - out.base).min(out.limit);
        let Some(code) = {
            let base = out.base;
            decode_span_soa(
                input,
                bits,
                totals,
                steps,
                main_bits,
                mask,
                back_mask,
                lit_code,
                dist_code,
                ready,
                max_window,
                &mut out.used,
                buf,
                base,
                cap_span,
            )
        }?
        else {
            if out.check_adler && out.used - out.adler_pos >= ADLER_SLICE {
                flush_adler(buf, out);
            }
            return Ok(());
        };
        if code == NEED_LIT_TAIL {
            code_fill_tail(lit_lens, main_bits, lit_code);
            ready |= 1;
        } else if code == NEED_DIST_TAIL {
            code_fill_tail(dist_lens, main_bits, dist_code);
            ready |= 2;
        } else {
            grow_output(buf, out.base, out.used, code, out.limit)?;
        }
    }
    Ok(())
}

pub(crate) fn stored_block(
    input: &[u8],
    bits: &mut Bits,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let at = byte_position(*bits);
    if input.len() as u64 - at < 4 {
        return Err(Error::Truncated);
    }
    let header = load_u32_le(input, at) as u64;
    let len = header & 0xffff;
    if len ^ 0xffff != header >> 16 {
        return Err(Error::Malformed);
    }
    if len > out.limit - out.used {
        return Err(Error::OutputTooLarge);
    }
    let start = at + 4;
    if len > input.len() as u64 - start {
        return Err(Error::Truncated);
    }
    if len > 0 {
        if len > buf.len() as u64 - (out.base + out.used) {
            grow_output(buf, out.base, out.used, len, out.limit)?;
        }
        rt::bytes::buf_copy(buf, out.base + out.used, input, start, len);
        out.used += len;
        if out.check_adler && out.used - out.adler_pos >= ADLER_SLICE {
            flush_adler(buf, out);
        }
    }
    *bits = Bits {
        at: start + len,
        buffer: 0,
        count: 0,
    };
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Size {
    Bounded,
    Exact,
}

/// Cap eager pre-allocation for bounded decodes so a hostile or `std.u64.MAX` `size_hint`
/// cannot trigger an OOM before a single block is read.
pub(crate) fn bounded_initial(input_len: u64, options: Options) -> u64 {
    if input_len == 0 {
        return 0;
    }
    let cap = options.size_hint.min(options.max_out.min(DEFAULT_MAX_OUT));
    let reach = if input_len > 8_000_000_000_000 {
        DEFAULT_MAX_OUT
    } else {
        input_len * 1_064 + 4_096
    };
    cap.min(reach)
}

/// Reads one dynamic Huffman block's header, populates the combined `(totals, steps)` workspace
/// slices (`0..msz` main, `msz..msz+bsz` back), and decodes the block payload.
pub(crate) fn decode_dynamic_block(
    input: &[u8],
    bits: &mut Bits,
    most: u64,
    max_window: u64,
    totals: &mut [u8],
    steps: &mut [Step],
    lit_code: &mut Code,
    dist_code: &mut Code,
    lengths: &mut [u8],
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let (hlit, total) = read_dynamic_lengths(input, bits, lengths)?;
    if hlit > total || total > 316 || lengths.len() < 328 {
        return Err(Error::Malformed);
    }
    let (main_bits, back_bits) = block_bits(lengths[256] as u64, most);
    if main_bits > 12 || back_bits > 10 {
        return Err(Error::Malformed);
    }
    let lit_st = code_set_root(&lengths[..hlit as usize], main_bits, false, lit_code);
    if lit_st == 0 {
        return Err(Error::Malformed);
    }
    let dist_st = code_set_root(
        &lengths[hlit as usize..total as usize],
        main_bits,
        true,
        dist_code,
    );
    if dist_st == 0 {
        return Err(Error::Malformed);
    }
    let msz = 1u64.wrapping_shl(main_bits as u32);
    let bsz = 1u64.wrapping_shl(back_bits as u32);
    let ntot = msz.wrapping_add(bsz);
    if (totals.len() as u64) < ntot || (steps.len() as u64) < ntot {
        return Err(Error::Malformed);
    }
    fill_number_table(
        dist_code,
        back_bits,
        30,
        &DIST_BASE,
        &DIST_EXTRA,
        &mut totals[msz as usize..ntot as usize],
        &mut steps[msz as usize..ntot as usize],
    );
    fill_main_table(
        lit_code,
        dist_code,
        main_bits,
        max_window,
        &mut totals[..msz as usize],
        &mut steps[..msz as usize],
    );
    let ready: u8 = (if lit_st == 1 { 1 } else { 0 }) | (if dist_st == 1 { 2 } else { 0 });
    compressed_block_dyn(
        input,
        bits,
        &totals[..ntot as usize],
        &steps[..ntot as usize],
        main_bits,
        back_bits,
        &lengths[..hlit as usize],
        &lengths[hlit as usize..total as usize],
        lit_code,
        dist_code,
        ready,
        max_window,
        buf,
        out,
    )
}

/// Validate canonical Kraft balance and populate a compact `(sym << 4) | width` root table of
/// width `min(max_len, max_bits)`. Caller must initialize `tbl[0..(1 << max_bits)]` to
/// `COMPACT_NONE`. Returns the chosen `root_bits` (`1..=max_bits`), or `0` if malformed.
pub(crate) fn compact_build_table(
    lengths: &[u8],
    max_bits: u64,
    allow_empty: bool,
    meta: &mut CompactMeta,
    tbl: &mut [u16],
) -> u64 {
    let n = lengths.len() as u64;
    if n > 288 || max_bits == 0 || max_bits > 9 {
        return 0;
    }
    let mut counts = [0u16; 16];
    let mut max_len: u64 = 0;
    for s in 0..n {
        let w = lengths[s as usize] as u64;
        if w > 15 {
            return 0;
        }
        if w != 0 {
            counts[w as usize] = counts[w as usize].wrapping_add(1);
            if w > max_len {
                max_len = w;
            }
        }
    }
    meta.used[0] = 0;
    meta.first[0] = 0;
    meta.first[1] = 0;
    let mut next = [0u32; 16];
    let mut acc_used: u32 = 0;
    let mut acc_sym: u32 = 0;
    let mut code_acc: u32 = 0;
    for len in 1..16u64 {
        next[len as usize] = code_acc;
        let c = counts[len as usize] as u32;
        acc_used = acc_used.wrapping_add(c.wrapping_shl(15u64.wrapping_sub(len) as u32));
        if acc_used > 32_768 {
            return 0;
        }
        meta.used[len as usize] = acc_used;
        acc_sym = acc_sym.wrapping_add(c);
        meta.first[len.wrapping_add(1) as usize] = acc_sym as u16;
        code_acc = code_acc.wrapping_add(c) << 1u32;
    }
    if !kraft_is_valid(
        acc_used,
        counts[1] as u32,
        if allow_empty {
            Alphabet::Distances
        } else {
            Alphabet::Literals
        },
    ) {
        return 0;
    }
    meta.max_len = max_len as u8;
    let root_bits = if max_len == 0 {
        1u64
    } else if max_len < max_bits {
        max_len
    } else {
        max_bits
    };
    meta.tail_ready = max_len <= root_bits;
    let size = 1u64.wrapping_shl(root_bits as u32);
    if (tbl.len() as u64) < size {
        return 0;
    }
    for sym in 0..n {
        let w = lengths[sym as usize] as u64 & 15;
        if w == 0 || w > root_bits {
            continue;
        }
        let c = next[w as usize];
        next[w as usize] = c.wrapping_add(1);
        let entry = ((sym << 4u64) | w) as u16;
        let mut at = reverse_bits(c, w) as u64;
        let step = 1u64.wrapping_shl(w as u32);
        while at < size {
            tbl[at as usize] = entry;
            at = at.wrapping_add(step);
        }
    }
    root_bits
}

#[cold]
pub(crate) fn compact_fill_tail(
    lengths: &[u8],
    root_bits: u64,
    meta: &mut CompactMeta,
    sorted: &mut [u16],
) {
    meta.tail_ready = true;
    let ml = meta.max_len as u64;
    if ml <= root_bits || ml > 15 {
        return;
    }
    let mut offsets = [0u32; 16];
    for len in root_bits.wrapping_add(1)..ml.wrapping_add(1) {
        offsets[len as usize] = meta.first[len as usize] as u32;
    }
    for s in 0..lengths.len() as u64 {
        let w = lengths[s as usize] as u64 & 15;
        if w > root_bits && w <= ml {
            let idx = offsets[w as usize] as u64;
            if idx < sorted.len() as u64 {
                sorted[idx as usize] = s as u16;
                offsets[w as usize] = idx.wrapping_add(1) as u32;
            }
        }
    }
}

#[cold]
pub(crate) fn compact_find(meta: &CompactMeta, sorted: &[u16], word: u64) -> u64 {
    let c: u32 = reverse_bits(word as u32, 15);
    if c >= meta.used[15] {
        return 0;
    }
    let mut len: u64 = meta.max_len as u64;
    if len == 0 || len > 15 {
        return 0;
    }
    while len > 1 && c < meta.used[len.wrapping_sub(1) as usize] {
        len = len.wrapping_sub(1);
    }
    let rank: u64 = c
        .wrapping_sub(meta.used[len.wrapping_sub(1) as usize])
        .wrapping_shr(15u64.wrapping_sub(len) as u32) as u64;
    let idx: u64 = (meta.first[len as usize] as u64).wrapping_add(rank);
    if idx >= sorted.len() as u64 {
        return 0;
    }
    len | ((sorted[idx as usize] as u64) << 8u64)
}

/// Compact unfused Huffman span decoder for tiny streams. Unlike `decode_fast`, it requires no
/// `STEP_AWAY` prefix or `FAST_OUT_SLACK` (328 B) tail, so streams under a few hundred bytes stay
/// in the tight register-resident loop until within 8 bytes of EOF or an exact output boundary.
pub(crate) fn decode_compact_span(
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
    used: &mut u64,
    buf: &mut Vec<u8>,
    base: u64,
    span: u64,
) -> Result<Option<u64>, Error> {
    if base > buf.len() as u64
        || span > (buf.len() as u64).wrapping_sub(base)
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
    let dst = &mut buf[base as usize..base.wrapping_add(span) as usize];
    if dst.len() as u64 != span {
        return Err(Error::Malformed);
    }
    let mut pos = *used;
    let mut at = bits.at;
    let mut buffer = bits.buffer;
    let mut count = bits.count;
    while true {
        while has_in && at <= in_safe && pos < span {
            if count < 15 {
                buffer |= load_u64_le(input, at) << (count & 63);
                at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
                count |= 56;
            }
            let e = lit_tbl[(buffer & lit_mask) as usize] as u64;
            if e < 0x1000 {
                let w = e & 15;
                dst[pos as usize] = (e >> 4u64) as u8;
                pos = pos.wrapping_add(1);
                buffer = buffer.wrapping_shr(w as u32);
                count = count.wrapping_sub(w);
                continue;
            }
            if e == 0xffff {
                break;
            }
            let sym = e >> 4u64;
            let w = e & 15;
            if sym == 256 {
                *bits = Bits {
                    at,
                    buffer: buffer.wrapping_shr(w as u32),
                    count: count.wrapping_sub(w),
                };
                *used = pos;
                return Ok(None);
            }
            if sym > 285 {
                return Err(Error::Malformed);
            }
            let save_at = at;
            let save_buf = buffer;
            let save_cnt = count;
            buffer = buffer.wrapping_shr(w as u32);
            count = count.wrapping_sub(w);
            // Worst-case match suffix in the root distance table: 5 (lex) + 6 (dw) + 13 (dex) = 24 bits.
            if count < 24 {
                if at > in_safe {
                    at = save_at;
                    buffer = save_buf;
                    count = save_cnt;
                    break;
                }
                buffer |= load_u64_le(input, at) << (count & 63);
                at = at.wrapping_add((63 ^ (count & 63)) >> 3u64);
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
            let dsym = de >> 4u64;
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
                *bits = Bits {
                    at: save_at,
                    buffer: save_buf,
                    count: save_cnt,
                };
                *used = pos;
                return Ok(Some(length));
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
        let mut reader = Bits { at, buffer, count };
        let start = reader;
        if reader.count < 15 {
            refill(input, &mut reader);
        }
        let e = lit_tbl[(reader.buffer & lit_mask) as usize] as u64;
        let mut sym: u64 = 0;
        let mut w: u64 = 0;
        if e != 0xffff {
            sym = e >> 4u64;
            w = e & 15;
        } else {
            if !lit_meta.tail_ready {
                compact_fill_tail(lit_lens, lit_bits, lit_meta, lit_sorted);
            }
            let r = compact_find(lit_meta, lit_sorted, reader.buffer);
            if r == 0 {
                if compact_is_lone(lit_meta) && reader.count == 0 {
                    return Err(Error::Truncated);
                }
                return Err(Error::Malformed);
            }
            w = r & 0xff;
            sym = r >> 8u64;
        }
        if w > reader.count {
            return Err(Error::Truncated);
        }
        if sym < 256 {
            if pos == span {
                *bits = start;
                *used = pos;
                return Ok(Some(1));
            }
            reader.buffer = reader.buffer.wrapping_shr(w as u32);
            reader.count = reader.count.wrapping_sub(w);
            dst[pos as usize] = sym as u8;
            pos = pos.wrapping_add(1);
        } else if sym == 256 {
            *bits = Bits {
                at: reader.at,
                buffer: reader.buffer.wrapping_shr(w as u32),
                count: reader.count.wrapping_sub(w),
            };
            *used = pos;
            return Ok(None);
        } else if sym > 285 {
            return Err(Error::Malformed);
        } else {
            reader.buffer = reader.buffer.wrapping_shr(w as u32);
            reader.count = reader.count.wrapping_sub(w);
            let li = sym.wrapping_sub(257);
            let length = (LENGTH_BASE[li as usize] as u64).wrapping_add(read_bits(
                input,
                &mut reader,
                LENGTH_EXTRA[li as usize] as u64,
            )?);
            if reader.count < 15 {
                refill(input, &mut reader);
            }
            let de = dist_tbl[(reader.buffer & dist_mask) as usize] as u64;
            let mut dsym: u64 = 0;
            let mut dw: u64 = 0;
            if de != 0xffff {
                dsym = de >> 4u64;
                dw = de & 15;
            } else {
                if !dist_meta.tail_ready {
                    compact_fill_tail(dist_lens, dist_bits, dist_meta, dist_sorted);
                }
                let dr = compact_find(dist_meta, dist_sorted, reader.buffer);
                if dr == 0 {
                    if compact_is_lone(dist_meta) && reader.count == 0 {
                        return Err(Error::Truncated);
                    }
                    return Err(Error::Malformed);
                }
                dw = dr & 0xff;
                dsym = dr >> 8u64;
            }
            if dw > reader.count {
                return Err(Error::Truncated);
            }
            if dsym > 29 {
                return Err(Error::Malformed);
            }
            reader.buffer = reader.buffer.wrapping_shr(dw as u32);
            reader.count = reader.count.wrapping_sub(dw);
            let dist = (DIST_BASE[dsym as usize] as u64).wrapping_add(read_bits(
                input,
                &mut reader,
                DIST_EXTRA[dsym as usize] as u64,
            )?);
            if dist == 0 || dist > pos || dist > max_window {
                return Err(Error::Malformed);
            }
            if length > span.wrapping_sub(pos) {
                *bits = start;
                *used = pos;
                return Ok(Some(length));
            }
            copy_match(dst, pos, dist, length);
            pos = pos.wrapping_add(length);
        }
        at = reader.at;
        buffer = reader.buffer;
        count = reader.count;
    }
    Ok(None)
}

pub(crate) fn decode_compact_block(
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
) -> Result<(), Error> {
    while true {
        let cap_span = (buf.len() as u64 - out.base).min(out.limit);
        let Some(count) = {
            let base = out.base;
            decode_compact_span(
                input,
                bits,
                lit_tbl,
                lit_mask,
                lit_bits,
                dist_tbl,
                dist_mask,
                dist_bits,
                lit_lens,
                dist_lens,
                lit_meta,
                lit_sorted,
                dist_meta,
                dist_sorted,
                max_window,
                &mut out.used,
                buf,
                base,
                cap_span,
            )
        }?
        else {
            if out.check_adler && out.used - out.adler_pos >= ADLER_SLICE {
                flush_adler(buf, out);
            }
            return Ok(());
        };
        grow_output(buf, out.base, out.used, count, out.limit)?;
    }
    Ok(())
}

pub(crate) fn decode_dynamic_compact(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    lit_sorted: &mut [u16],
    dist_sorted: &mut [u16],
    lengths: &mut [u8],
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let (hlit, total) = read_dynamic_lengths(input, bits, lengths)?;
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
    decode_compact_block(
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
    )
}

pub(crate) fn decode_dynamic_compact_stack(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let mut lit_sorted = [0u16; 288];
    let mut dist_sorted = [0u16; 32];
    let mut lengths = [0u8; 328];
    decode_dynamic_compact(
        input,
        bits,
        max_window,
        &mut lit_sorted,
        &mut dist_sorted,
        &mut lengths,
        buf,
        out,
    )
}

pub(crate) fn decode_fixed_compact(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    let mut lit_meta = compact_meta_empty();
    let mut dist_meta = compact_meta_empty();
    let mut lit_sorted = [0u16; 1];
    let mut dist_sorted = [0u16; 1];
    let empty_lens = [0u8; 1];
    decode_compact_block(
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
    )
}

pub(crate) fn decode_fixed_static(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    compressed_block(
        input,
        bits,
        &FIXED_TOTALS_9,
        &FIXED_STEPS_9,
        9,
        5,
        &FIXED_LIT_CODE,
        &FIXED_DIST_CODE,
        max_window,
        buf,
        out,
    )
}

pub(crate) fn inflate_dynamic_with(
    input: &[u8],
    bits: &mut Bits,
    options: Options,
    max_window: u64,
    first_final: bool,
    blocks_done: u64,
    most: u64,
    totals: &mut [u8],
    steps: &mut [Step],
    lit_code: &mut Code,
    dist_code: &mut Code,
    lengths: &mut [u8],
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<u64, Error> {
    decode_dynamic_block(
        input, bits, most, max_window, totals, steps, lit_code, dist_code, lengths, buf, out,
    )?;
    if first_final {
        return Ok(byte_position(*bits));
    }
    for _ in blocks_done..options.max_blocks {
        let header = read_bits(input, bits, 3)?;
        let kind = header >> 1u64;
        if kind == 0 {
            stored_block(input, bits, buf, out)?;
        } else if kind == 1 {
            decode_fixed_static(input, bits, max_window, buf, out)?;
        } else if kind == 2 {
            decode_dynamic_block(
                input, bits, most, max_window, totals, steps, lit_code, dist_code, lengths, buf,
                out,
            )?;
        } else {
            return Err(Error::Malformed);
        }
        if header & 1 != 0 {
            return Ok(byte_position(*bits));
        }
    }
    Err(Error::BlockLimit)
}

/// Stack-backed dynamic tail for `most = 10` (~16.9 KiB of locals; 17_464 B stack frame on x86-64).
#[inline(never)]
pub(crate) fn inflate_dynamic_small(
    input: &[u8],
    bits: &mut Bits,
    options: Options,
    max_window: u64,
    first_final: bool,
    blocks_done: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<u64, Error> {
    let mut totals = [0u8; 1_280];
    let mut steps = [make_step(0, 0, 0, 0, 0); 1_280];
    let mut lit_code = code_empty();
    let mut dist_code = code_empty();
    let mut lengths = [0u8; 328];
    inflate_dynamic_with(
        input,
        bits,
        options,
        max_window,
        first_final,
        blocks_done,
        10,
        &mut totals,
        &mut steps,
        &mut lit_code,
        &mut dist_code,
        &mut lengths,
        buf,
        out,
    )
}

/// Stack-backed dynamic tail for `most = 11` (~28.1 KiB of locals; 28_984 B stack frame on x86-64), avoiding heap allocations
/// on 1.5..4 KiB one-shot streams.
#[inline(never)]
pub(crate) fn inflate_dynamic_mid(
    input: &[u8],
    bits: &mut Bits,
    options: Options,
    max_window: u64,
    first_final: bool,
    blocks_done: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<u64, Error> {
    let mut totals = [0u8; 2_560];
    let mut steps = [make_step(0, 0, 0, 0, 0); 2_560];
    let mut lit_code = code_empty();
    let mut dist_code = code_empty();
    let mut lengths = [0u8; 328];
    inflate_dynamic_with(
        input,
        bits,
        options,
        max_window,
        first_final,
        blocks_done,
        11,
        &mut totals,
        &mut steps,
        &mut lit_code,
        &mut dist_code,
        &mut lengths,
        buf,
        out,
    )
}

/// Heap-backed dynamic tail for `most = 12`, allocated once per stream (2 buffers).
pub(crate) fn inflate_dynamic_large(
    input: &[u8],
    bits: &mut Bits,
    options: Options,
    max_window: u64,
    first_final: bool,
    blocks_done: u64,
    most: u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<u64, Error> {
    let ntot: u64 = (1u64 << most) + (1u64 << (most - 2));
    let mut tv: Vec<u8> = vec![0; ntot as usize];
    let mut sv: Vec<Step> = vec![make_step(0, 0, 0, 0, 0); ntot as usize];
    let mut lit_code = code_empty();
    let mut dist_code = code_empty();
    let mut lengths = [0u8; 328];
    let totals = &mut tv[..ntot as usize];
    let steps = &mut sv[..ntot as usize];
    inflate_dynamic_with(
        input,
        bits,
        options,
        max_window,
        first_final,
        blocks_done,
        most,
        totals,
        steps,
        &mut lit_code,
        &mut dist_code,
        &mut lengths,
        buf,
        out,
    )
}

/// Reusable decode tables for [[inflate_with_scratch_into]], [[inflate_zlib_with_scratch_into]],
/// [[inflate_consumed_with_scratch_into]], [[inflate_zlib_consumed_with_scratch_into]],
/// [[inflate_prefix_with_scratch_into]], and [[inflate_zlib_prefix_with_scratch_into]].
///
/// Keeping one scratch across streams avoids reallocating the dynamic SoA tables and the cached
/// fused 12-bit fixed-Huffman table. Every dynamic block rebuilds its tables from scratch, and
/// the cached fixed table depends only on RFC 1951's constant lengths and `max_window`, so
/// reusing a scratch after any decode error never leaks stale state. For zero-allocation warm
/// reuse, warm once on a stream exercising the block kind (dynamic and/or fixed) and ensure `out`
/// has capacity for at least `out.len() + decoded_len` bytes (plus `FAST_OUT_SLACK` = 328 bytes
/// of spare room so the fast loop runs without early fallback).
#[derive(Clone, Debug)]
pub struct InflateScratch {
    pub(crate) totals: Vec<u8>,
    pub(crate) steps: Vec<Step>,
    pub(crate) fix_totals: Vec<u8>,
    pub(crate) fix_steps: Vec<Step>,
    pub(crate) lit_code: Code,
    pub(crate) dist_code: Code,
    pub(crate) lengths: [u8; 328],
    pub(crate) bounce: Vec<u8>,
    pub(crate) fix_window: u64,
    pub(crate) fix_ready: bool,
}

impl InflateScratch {
    /// Creates an empty inflate scratch workspace; its internal buffers allocate lazily on first use.
    pub fn new() -> InflateScratch {
        InflateScratch {
            totals: Vec::new(),
            steps: Vec::new(),
            fix_totals: Vec::new(),
            fix_steps: Vec::new(),
            lit_code: code_empty(),
            dist_code: code_empty(),
            lengths: [0u8; 328],
            bounce: Vec::new(),
            fix_window: 0,
            fix_ready: false,
        }
    }
}

impl InflateScratch {
    /// Invalidates cached logical table state while keeping allocated backing buffers for reuse.
    pub fn reset(&mut self) {
        self.fix_ready = false;
        self.fix_window = 0;
    }
}

pub(crate) fn ensure_dyn_scratch(s: &mut InflateScratch) {
    if (s.totals.len() as u64) < MAX_COMBINED_SIZE {
        s.totals = vec![0; MAX_COMBINED_SIZE as usize];
        s.steps = vec![make_step(0, 0, 0, 0, 0); MAX_COMBINED_SIZE as usize];
    }
}

pub(crate) fn decode_fixed_12(
    input: &[u8],
    bits: &mut Bits,
    max_window: u64,
    totals: &mut Vec<u8>,
    steps: &mut Vec<Step>,
    ready: &mut bool,
    cached_window: &mut u64,
    buf: &mut Vec<u8>,
    out: &mut Output,
) -> Result<(), Error> {
    if !*ready || *cached_window != max_window {
        if (totals.len() as u64) < MAX_COMBINED_SIZE {
            *totals = vec![0; MAX_COMBINED_SIZE as usize];
            *steps = vec![make_step(0, 0, 0, 0, 0); MAX_COMBINED_SIZE as usize];
        }
        let fbt = &mut totals[MAX_MAIN_SIZE as usize..MAX_COMBINED_SIZE as usize];
        let fbs = &mut steps[MAX_MAIN_SIZE as usize..MAX_COMBINED_SIZE as usize];
        fill_number_table(
            &FIXED_DIST_CODE,
            MAX_MOST - 2,
            30,
            &DIST_BASE,
            &DIST_EXTRA,
            fbt,
            fbs,
        );
        let ft = &mut totals[..MAX_MAIN_SIZE as usize];
        let fs = &mut steps[..MAX_MAIN_SIZE as usize];
        fill_main_table(
            &FIXED_LIT_CODE,
            &FIXED_DIST_CODE,
            MAX_MOST,
            max_window,
            ft,
            fs,
        );
        *cached_window = max_window;
        *ready = true;
    }
    let ft = &totals[..MAX_COMBINED_SIZE as usize];
    let fs = &steps[..MAX_COMBINED_SIZE as usize];
    compressed_block(
        input,
        bits,
        ft,
        fs,
        MAX_MOST,
        MAX_MOST - 2,
        &FIXED_LIT_CODE,
        &FIXED_DIST_CODE,
        max_window,
        buf,
        out,
    )
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TableBlock {
    Fixed12,
    Dynamic {
        tiny: bool,
        is_final: bool,
        blocks_done: u64,
        most: u64,
    },
}

/// Decodes into `buf` starting at `base`, leaving spare tail bytes past `base + written` for the
/// caller to truncate on return or error. Returns `(written, consumed, adler)`. `on_block` handles
/// the two scratch-dependent arms (`Fixed12` and `Dynamic`), returning `.Some(consumed)` when it
/// drains the rest of the stream itself (the one-shot dynamic tail) or `.None` to keep looping.
#[inline]
pub(crate) fn inflate_body_with(
    input: &[u8],
    options: Options,
    max_window: u64,
    size: Size,
    check_adler: bool,
    buf: &mut Vec<u8>,
    base: u64,
    mut on_block: impl FnMut(
        TableBlock,
        &mut Bits,
        &mut Vec<u8>,
        &mut Output,
    ) -> Result<Option<u64>, Error>,
) -> Result<(u64, u64, u32), Error> {
    let initial = if matches!(size, Size::Exact) {
        options.max_out
    } else {
        bounded_initial(input.len() as u64, options)
    };
    if initial > 0 {
        if initial > u64::MAX - base {
            return Err(Error::OutputTooLarge);
        }
        if base + initial > buf.len() as u64 {
            deflate_grow_u8(buf, base, base + initial);
        }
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
    // Bound table sizing by `options.max_out` so sliced containers with trailing bytes
    // (such as packfiles or concatenated streams) do not build 12-bit tables for tiny objects.
    let est_len = (input.len() as u64).min(options.max_out);
    let tiny = est_len <= TINY_INFLATE_MAX;
    let most = pick_most(est_len);
    let big_fix = est_len >= 4_000;
    let mut consumed: u64 = 0;
    let mut finished: bool = false;
    for b in 0..options.max_blocks {
        let header = read_bits(input, &mut bits, 3)?;
        let kind = header >> 1u64;
        let dispatch: Option<TableBlock> = if kind == 0 {
            stored_block(input, &mut bits, buf, &mut out)?;
            None
        } else if kind == 1 {
            if tiny {
                decode_fixed_compact(input, &mut bits, max_window, buf, &mut out)?;
                None
            } else if big_fix {
                Some(TableBlock::Fixed12)
            } else {
                decode_fixed_static(input, &mut bits, max_window, buf, &mut out)?;
                None
            }
        } else if kind == 2 {
            Some(TableBlock::Dynamic {
                tiny,
                is_final: header & 1 != 0,
                blocks_done: b + 1,
                most,
            })
        } else {
            return Err(Error::Malformed);
        };
        if let Some(blk) = dispatch {
            let done_opt = match on_block(blk, &mut bits, buf, &mut out) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            if let Some(done) = done_opt {
                consumed = done;
                finished = true;
                break;
            }
        }
        if header & 1 != 0 {
            consumed = byte_position(bits);
            finished = true;
            break;
        }
    }
    if !finished {
        return Err(Error::BlockLimit);
    }
    if matches!(size, Size::Exact) && out.used != options.max_out {
        return Err(Error::Malformed);
    }
    flush_adler(buf, &mut out);
    Ok((out.used, consumed, out.adler))
}

/// Single out-of-line specialization of `inflate_body_with` for `InflateScratch` callers.
pub(crate) fn inflate_body_scratch_core(
    input: &[u8],
    options: Options,
    max_window: u64,
    size: Size,
    check_adler: bool,
    scratch: &mut InflateScratch,
    buf: &mut Vec<u8>,
    base: u64,
) -> Result<(u64, u64, u32), Error> {
    inflate_body_with(
        input,
        options,
        max_window,
        size,
        check_adler,
        buf,
        base,
        |blk, bits, dst, out| match 'try_16: {
            match blk {
                TableBlock::Fixed12 => match decode_fixed_12(
                    input,
                    bits,
                    max_window,
                    &mut scratch.fix_totals,
                    &mut scratch.fix_steps,
                    &mut scratch.fix_ready,
                    &mut scratch.fix_window,
                    dst,
                    out,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                },
                TableBlock::Dynamic { tiny, most, .. } => {
                    if tiny {
                        match decode_dynamic_compact(
                            input,
                            bits,
                            max_window,
                            &mut scratch.lit_code.sorted,
                            &mut scratch.dist_code.sorted,
                            &mut scratch.lengths,
                            dst,
                            out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    } else {
                        ensure_dyn_scratch(scratch);
                        let totals = &mut scratch.totals[..MAX_COMBINED_SIZE as usize];
                        let steps = &mut scratch.steps[..MAX_COMBINED_SIZE as usize];
                        match decode_dynamic_block(
                            input,
                            bits,
                            most,
                            max_window,
                            totals,
                            steps,
                            &mut scratch.lit_code,
                            &mut scratch.dist_code,
                            &mut scratch.lengths,
                            dst,
                            out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    }
                }
            }
            Ok(Ok(None))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        },
    )
}

/// Decodes into `buf` starting at `base` using a caller-owned `InflateScratch`.
/// Small bounded dynamic streams (`<= 4096 B`) whose destination lacks 1,056 B of
/// existing tail slack decode into `scratch.bounce` (with 1,056 B of fast-loop slack) and copy
/// only the verified `written <= options.max_out` bytes, so `buf` never grows past `base + max_out`.
pub(crate) fn inflate_body_scratch_into(
    input: &[u8],
    options: Options,
    max_window: u64,
    size: Size,
    check_adler: bool,
    scratch: &mut InflateScratch,
    buf: &mut Vec<u8>,
    base: u64,
) -> Result<(u64, u64, u32), Error> {
    if options.max_out >= 1_056
        && options.max_out <= 4_096
        && input.len() as u64 > TINY_INFLATE_MAX
        && (input[0] & 6) == 4
        && base <= buf.len() as u64
        && buf.len() as u64 - base < options.max_out + 1_056
        && (matches!(size, Size::Exact) || options.size_hint >= 1_056)
    {
        let need: u64 = 5_152;
        if (scratch.bounce.len() as u64) < need {
            deflate_grow_u8(&mut scratch.bounce, 0, need);
        }
        let mut b_buf: Vec<u8> = Vec::new();
        std::mem::swap(&mut scratch.bounce, &mut b_buf);
        let res: Result<(u64, u64, u32), Error> = match 'try_17: {
            Ok(Ok(
                match inflate_body_scratch_core(
                    input,
                    options,
                    max_window,
                    size,
                    check_adler,
                    scratch,
                    &mut b_buf,
                    0,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        if let Ok(triple) = res {
            let (written, consumed, adler) = triple;
            if written > 0 {
                if written > u64::MAX - base {
                    scratch.bounce = b_buf;
                    return Err(Error::OutputTooLarge);
                }
                if base + written > buf.len() as u64 {
                    deflate_grow_u8(buf, base, base + written);
                }
                rt::bytes::buf_copy(buf, base, &b_buf[..written as usize], 0, written);
            }
            scratch.bounce = b_buf;
            return Ok((written, consumed, adler));
        }
        scratch.bounce = b_buf;
        match res {
            Err(e) => return Err(e),
            Ok(t) => return Ok(t),
        }
    }
    inflate_body_scratch_core(
        input,
        options,
        max_window,
        size,
        check_adler,
        scratch,
        buf,
        base,
    )
}
