//! `pkg/gzip/gzip/stream.blood`.
use super::*;

/// Why a run of literals and matches stopped.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step {
    /// The block's end-of-block symbol: the caller resumes at the next block header.
    BlockEnd,
    /// The staged feed no longer holds a whole unit; more input is needed.
    NeedInput,
    /// EMIT_HIGH bytes are pending, so the window must be handed to the caller first.
    WindowFull,
}

/// Out-of-line SIMD doubling wild copy for `1 <= dist <= 31` when `dst` holds at least
/// `FAST_SLACK` bytes past `pos`. All bounds are discharged once at entry via `.len()`.
#[cold]
pub(crate) fn copy_repeat_wild(dst: &mut [u8], pos: u64, dist: u64, length: u64) {
    let dlen = dst.len() as u64;
    if dlen < 328
        || dlen > (1u64 << 60)
        || dist == 0
        || dist > pos
        || length > 258
        || pos > dlen.wrapping_sub(328)
    {
        return;
    }
    let end = pos.wrapping_add(length);
    let src = pos.wrapping_sub(dist);
    let mut at = pos;
    if dist == 1 {
        let lane = U8x32::splat(dst[src as usize]);
        while at < end {
            lane.store(dst, at as usize);
            lane.store(dst, at.wrapping_add(32) as usize);
            at = at.wrapping_add(64);
        }
        return;
    }
    let mut step = dist;
    while step <= 16 && at < end {
        U8x32::load(dst, src as usize).store(dst, at as usize);
        at = at.wrapping_add(step);
        step = step.wrapping_add(step);
    }
    if at < end {
        let lane = U8x32::load(dst, src as usize);
        while at < end {
            lane.store(dst, at as usize);
            at = at.wrapping_add(step);
        }
    }
}

/// Steady-state slack-guarded inflate loop operating on `dst` sliced to `out_safe + FAST_SLACK`
/// and packed `u32` Huffman tables (10-bit root). Uses `.len()` and inline `640u64` so
/// `dst_safe = dlen - 640u64` so `prove` discharges every hot load/store bounds check.
/// Unrolls up to 4 root literals or `lit -> root match` per refill. Returns `0` at `in_safe`/
/// `dst_safe`, `1` on EOB, or `2` on corrupt input.
#[inline(never)]
pub(crate) fn step_compressed_fast(
    input: &[u8],
    bits: &mut Bits,
    lit_table: &[u32],
    lit_root: u64,
    dist_table: &[u32],
    dist_root: u64,
    hist_slack: u64,
    pos: &mut u64,
    dst: &mut [u8],
) -> u8 {
    let in_len = input.len() as u64;
    let dlen = dst.len() as u64;
    if in_len < 8 || in_len > (1u64 << 60) || dlen < 640 || dlen > (1u64 << 60) {
        return 0;
    }
    if lit_root == 0 || lit_root > ROOT_BITS || dist_root == 0 || dist_root > ROOT_BITS {
        return 0;
    }
    let lit_mask = 1u64.wrapping_shl(lit_root as u32).wrapping_sub(1);
    let dist_mask = 1u64.wrapping_shl(dist_root as u32).wrapping_sub(1);
    let lit_len = lit_table.len() as u64;
    let dist_len = dist_table.len() as u64;
    if lit_mask >= lit_len || dist_mask >= dist_len {
        return 0;
    }
    let in_safe = in_len.wrapping_sub(8);
    let dst_safe = dlen.wrapping_sub(640);
    let mut at = bits.at;
    let mut buf = bits.buffer;
    let mut cnt = bits.count & 63;
    let mut p = *pos;
    if p > dst_safe || at > in_safe || p < hist_slack {
        return 0;
    }
    let lit_main = &lit_table[..=lit_mask as usize];
    let dist_main = &dist_table[..=dist_mask as usize];
    let lit_at = |buf: u64| lit_main[buf as usize & (lit_main.len() - 1)] as u64;
    let mut status: u8 = 0;
    while p >= hist_slack
        && let Some(out) = dst
            .get_mut(p as usize..)
            .and_then(|d| d.first_chunk_mut::<640>())
        && let Some(word) = input.get(at as usize..).and_then(|b| b.first_chunk::<8>())
    {
        buf |= u64::from_le_bytes(*word) << (cnt & 63);
        at = at.wrapping_add((63 ^ (cnt & 63)) >> 3u64);
        cnt |= 56;
        let mut e = lit_at(buf);
        if e >= 0x8000_0000 {
            out[0] = (e >> 16u64) as u8;
            let n1 = e & 15;
            buf = buf.wrapping_shr(n1 as u32);
            cnt = cnt.wrapping_sub(n1);
            let e2 = lit_at(buf);
            if e2 >= 0x8000_0000 {
                out[1] = (e2 >> 16u64) as u8;
                let n2 = e2 & 15;
                buf = buf.wrapping_shr(n2 as u32);
                cnt = cnt.wrapping_sub(n2);
                let e3 = lit_at(buf);
                if e3 >= 0x8000_0000 {
                    out[2] = (e3 >> 16u64) as u8;
                    let n3 = e3 & 15;
                    buf = buf.wrapping_shr(n3 as u32);
                    cnt = cnt.wrapping_sub(n3);
                    let e4 = lit_at(buf);
                    if e4 >= 0x8000_0000 {
                        out[3] = (e4 >> 16u64) as u8;
                        let n4 = e4 & 15;
                        buf = buf.wrapping_shr(n4 as u32);
                        cnt = cnt.wrapping_sub(n4);
                        p = p.wrapping_add(4);
                    } else {
                        p = p.wrapping_add(3);
                    }
                } else {
                    p = p.wrapping_add(2);
                }
                continue;
            }
            p = p.wrapping_add(1);
            if e2 >= 0x4000_0000 {
                continue;
            }
            e = e2; // cnt >= 56 - 10 = 46 >= 10 + 5 + 15 + 13 = 43
        } else if e >= 0x4000_0000 {
            if e >= 0x6000_0000 {
                let sub_idx = ((e >> 8u64) & 0xffff).wrapping_add(
                    (buf.wrapping_shr(lit_root as u32) & (1u64 << (e & 15)).wrapping_sub(1)),
                );
                if sub_idx >= lit_len {
                    status = 2;
                    break;
                }
                e = lit_table[sub_idx as usize] as u64;
                if e >= 0x8000_0000 {
                    out[0] = (e >> 16u64) as u8;
                    p = p.wrapping_add(1);
                    let n = e & 15;
                    buf = buf.wrapping_shr(n as u32);
                    cnt = cnt.wrapping_sub(n);
                    continue;
                }
            }
            if e >= 0x4000_0000 {
                let n = e & 15;
                if e >= 0x5000_0000 || n == 0 {
                    status = 2;
                    break;
                }
                buf = buf.wrapping_shr(n as u32);
                cnt = cnt.wrapping_sub(n);
                status = 1;
                break;
            }
        }
        let ltot = (e >> 8u64) & 31;
        let length = (e >> 16u64)
            .wrapping_add(((buf >> (e & 15)) & (1u64 << ((e >> 4u64) & 15)).wrapping_sub(1)))
            & 511;
        buf = buf.wrapping_shr(ltot as u32);
        let mut de = dist_main[buf as usize & (dist_main.len() - 1)] as u64;
        if de >= 0x8000_0000 {
            let sub_ex = de & 15;
            if sub_ex == 0 {
                status = 2;
                break;
            }
            let sub_idx = ((de >> 8u64) & 0xffff).wrapping_add(
                (buf.wrapping_shr(dist_root as u32)
                    & 1u64.wrapping_shl(sub_ex as u32).wrapping_sub(1)),
            );
            if sub_idx >= dist_len {
                status = 2;
                break;
            }
            de = dist_table[sub_idx as usize] as u64;
            if de >= 0x8000_0000 {
                status = 2;
                break;
            }
        }
        let dtot = (de >> 8u64) & 31;
        let dist = (de >> 16u64)
            .wrapping_add(((buf >> (de & 15)) & (1u64 << ((de >> 4u64) & 15)).wrapping_sub(1)));
        buf = buf.wrapping_shr(dtot as u32);
        cnt = cnt.wrapping_sub(ltot.wrapping_add(dtot));
        if dist == 0 || dist > p || dist > p.wrapping_sub(hist_slack) {
            status = 2;
            break;
        }
        if dist >= 32 {
            let src_at = p.wrapping_sub(dist);
            let (done, next) = dst.split_at_mut(p as usize);
            U8x32::load(&done[done.len() - dist as usize..], 0).store(next, 0);
            if length > 32 {
                let mut dst_at = p.wrapping_add(32);
                let mut sa = src_at.wrapping_add(32);
                let mend = p.wrapping_add(length);
                while dst_at < mend && sa < mend {
                    U8x32::load(dst, sa as usize).store(dst, dst_at as usize);
                    U8x32::load(dst, sa.wrapping_add(32) as usize)
                        .store(dst, dst_at.wrapping_add(32) as usize);
                    sa = sa.wrapping_add(64);
                    dst_at = dst_at.wrapping_add(64);
                }
            }
        } else {
            copy_repeat_wild(&mut dst[..dlen as usize], p, dist, length);
        }
        p = p.wrapping_add(length);
    }
    if cnt < 64 {
        buf &= 1u64.wrapping_shl(cnt as u32).wrapping_sub(1);
    }
    *bits = Bits {
        at,
        buffer: buf,
        count: cnt,
    };
    *pos = p;
    status
}

/// Decodes literals and matches until the block ends, the window needs handing over, or the
/// input runs out. Runs `step_compressed_fast` while `>= 8` unread bytes and `> 262` bytes of
/// `max_out` headroom remain, then falls through to the exact canonical tail walker.
pub(crate) fn step_compressed(
    d: &mut Decoder,
    ext: &[u8],
    use_ext: bool,
    fixed: bool,
    eof: bool,
) -> Result<Step, Error> {
    let feed = std::mem::take(&mut d.feed);
    let lit = std::mem::replace(&mut d.lit, huffman_empty());
    let dist = std::mem::replace(&mut d.dist, huffman_empty());
    let r = step_compressed_with(
        d,
        if use_ext { ext } else { &feed },
        &lit,
        &dist,
        fixed,
        eof,
    );
    d.feed = feed;
    d.lit = lit;
    d.dist = dist;
    r
}

fn step_compressed_with(
    d: &mut Decoder,
    input: &[u8],
    lit: &Huffman,
    dist: &Huffman,
    fixed: bool,
    eof: bool,
) -> Result<Step, Error> {
    if d.win_ring {
        linearize_win(d);
    }
    if d.emitted > WINDOW && d.win.len() as u64 >= EMIT_HIGH {
        compact_keep(d);
    }

    let in_len: u64 = input.len() as u64;
    let mut bits: Bits = d.bits;
    let lit_table: &[u32] = if fixed {
        &FIXED_LIT_TABLE[..]
    } else {
        &lit.table[..lit.table.len()]
    };
    let lit_root: u64 = if fixed { 9 } else { lit.root_bits };
    let dist_table: &[u32] = if fixed {
        &FIXED_DIST_TABLE[..]
    } else {
        &dist.table[..dist.table.len()]
    };
    let dist_root: u64 = if fixed { 5 } else { dist.root_bits };
    while in_len >= 8 && bits.at <= in_len - 8 {
        let pos0: u64 = d.win.len() as u64;
        let emit_cap: u64 = d.emitted + EMIT_HIGH;
        if pos0 + 6 >= emit_cap {
            break;
        }
        let rem_max: u64 = if d.opts.max_out >= d.total {
            d.opts.max_out - d.total
        } else {
            0
        };
        if rem_max <= 266 {
            break;
        }
        let avail_out: u64 = (emit_cap - 6 - pos0).min(rem_max - 266);
        let rem_in: u64 = in_len - bits.at;
        let est_span: u64 = avail_out.min(if rem_in > 4_096 {
            EMIT_HIGH
        } else {
            rem_in * 16 + 1_024
        });
        let full_cap: u64 = pos0 + avail_out + FAST_SLACK;
        let want_cap: u64 = pos0 + est_span + FAST_SLACK;
        if d.win_cap < want_cap {
            d.win_cap = want_cap;
        }
        {
            let new_cap = full_cap.min(d.win_cap);
            gzip_grow_u8(&mut d.win, pos0, new_cap)
        };
        let cur_cap: u64 = d.win.len() as u64;
        let out_safe: u64 = (pos0 + avail_out).min(cur_cap - FAST_SLACK);
        let hist_slack: u64 = if pos0 > d.member_out {
            pos0 - d.member_out
        } else {
            0
        };
        let mut pos: u64 = pos0;
        let dst = &mut d.win[..(out_safe + FAST_SLACK) as usize];
        let st: u8 = step_compressed_fast(
            input, &mut bits, lit_table, lit_root, dist_table, dist_root, hist_slack, &mut pos, dst,
        );
        d.win.truncate(pos as usize);
        let wrote: u64 = pos - pos0;
        d.total += wrote;
        d.member_out += wrote;
        if st == 1 {
            d.bits = bits;
            finish_block(d);
            return Ok(Step::BlockEnd);
        }
        if st == 2 {
            d.bits = bits;
            return Err(Error::Corrupt);
        }
        if bits.at > in_len - 8 || pos >= pos0 + avail_out || d.win_cap >= full_cap {
            break;
        }
        d.win_cap = full_cap.min(d.win_cap * 2);
    }
    while true {
        if pending(d) >= EMIT_HIGH {
            d.bits = bits;
            return Ok(Step::WindowFull);
        }
        if !eof && bits.count + ((in_len - bits.at) << 3) < 48 {
            d.bits = bits;
            return Ok(Step::NeedInput);
        }
        let tail_sym: Option<u16> = if fixed {
            fixed_lit_slow(input, &mut bits)
        } else {
            hdecode_slow(input, &mut bits, &lit)?
        };
        let symbol: u64 = match tail_sym {
            Some(s) => s as u64,
            None => {
                d.bits = bits;
                return Ok(Step::NeedInput);
            }
        };
        if symbol < 256 {
            if !room(d, 1) {
                d.bits = bits;
                return Err(Error::OutputTooLarge);
            }
            d.win.push(symbol as u8);
            d.total += 1;
            d.member_out += 1;
            continue;
        }
        if symbol == 256 {
            d.bits = bits;
            finish_block(d);
            return Ok(Step::BlockEnd);
        }
        if symbol > 285 {
            d.bits = bits;
            return Err(Error::Corrupt);
        }
        let li: u64 = symbol - 257;
        let length_extra: u64 = match take_bits(
            input,
            &mut bits,
            crate::deflate::LENGTH_EXTRA[li as usize] as u64,
        ) {
            Some(v) => v,
            None => {
                d.bits = bits;
                return Ok(Step::NeedInput);
            }
        };
        let length: u64 = crate::deflate::LENGTH_BASE[li as usize] as u64 + length_extra;
        let tail_dist: Option<u16> = if fixed {
            fixed_dist_slow(input, &mut bits)
        } else {
            hdecode_slow(input, &mut bits, &dist)?
        };
        let dsym: u64 = match tail_dist {
            Some(s) => s as u64,
            None => {
                d.bits = bits;
                return Ok(Step::NeedInput);
            }
        };
        if dsym > 29 {
            d.bits = bits;
            return Err(Error::Corrupt);
        }
        let dist_extra: u64 = match take_bits(
            input,
            &mut bits,
            crate::deflate::DIST_EXTRA[dsym as usize] as u64,
        ) {
            Some(v) => v,
            None => {
                d.bits = bits;
                return Ok(Step::NeedInput);
            }
        };
        let distance: u64 = crate::deflate::DIST_BASE[dsym as usize] as u64 + dist_extra;
        if distance > d.member_out || distance > d.win.len() as u64 || distance > WINDOW {
            d.bits = bits;
            return Err(Error::Corrupt);
        }
        if !room(d, length) {
            d.bits = bits;
            return Err(Error::OutputTooLarge);
        }
        append_match(d, distance, length);
    }
    d.bits = bits;
    Ok(Step::BlockEnd)
}

#[inline]
pub(crate) fn avail_bits_in(bits: Bits, in_len: u64) -> u64 {
    let left: u64 = if bits.at < in_len {
        in_len - bits.at
    } else {
        0
    };
    bits.count + (left << 3u64)
}

#[inline]
pub(crate) fn run(d: &mut Decoder, eof: bool) -> Result<bool, Error> {
    run_src(d, b"", false, eof)
}

/// The resumable stream machine, reading either from `ext` directly (when `use_ext` is true and
/// `d.feed` is empty) or from `d.feed`. Returns true when it needs more input (or EOF is done),
/// false when the window must be drained first.
pub(crate) fn run_src(
    d: &mut Decoder,
    ext: &[u8],
    use_ext: bool,
    eof: bool,
) -> Result<bool, Error> {
    let in_len: u64 = if use_ext {
        ext.len() as u64
    } else {
        d.feed.len() as u64
    };
    while true {
        if matches!(d.phase, Phase::Magic) {
            if d.have == 0 && d.bits.count == 0 {
                let input = if use_ext { ext } else { &d.feed[..] };
                let mut at0: u64 = d.bits.at;
                if d.seen_any {
                    while at0 < in_len && input[at0 as usize] == 0 {
                        at0 += 1;
                    }
                    d.bits.at = at0;
                    d.hcrc = 0;
                }
                if in_len - at0 >= 10 {
                    let pfx: u32 = load_u32_le(input, at0);
                    if pfx == HEADER_MAGIC_PLAIN {
                        d.bits.at = at0 + 10;
                        begin_member(d);
                        continue;
                    }
                    if (pfx & 0xe0ff_ffff) == HEADER_MAGIC_PLAIN {
                        let hdr_res: Result<u64, Error> = match 'try_10: {
                            Ok(Ok(match member_body_at(input, at0) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            }))
                        } {
                            Ok(v) => v,
                            Err(e) => Err(e),
                        };
                        match hdr_res {
                            Ok(body) => {
                                d.bits.at = body;
                                begin_member(d);
                                continue;
                            }
                            Err(Error::Truncated) => {}
                            Err(e) => return Err(e),
                        }
                    }
                }
            }
            let input = if use_ext { ext } else { &d.feed[..] };
            if d.have == 0 {
                let b: u64 = match take_bits(input, &mut d.bits, 8) {
                    Some(v) => v,
                    None => return Ok(true),
                };
                if b == 0 && d.seen_any {
                    d.hcrc = 0;
                } else {
                    if b != 0x1f {
                        return Err(Error::BadMagic);
                    }
                    d.have = 1;
                    d.hcrc = header_crc(0, b as u8);
                }
            } else {
                let b: u64 = match take_bits(input, &mut d.bits, 8) {
                    Some(v) => v,
                    None => return Ok(true),
                };
                if b != 0x8b {
                    return Err(Error::BadMagic);
                }
                d.hcrc = header_crc(d.hcrc, b as u8);
                d.have = 0;
                d.phase = Phase::Method;
            }
        } else if matches!(d.phase, Phase::Method) {
            let b: u64 = match take_bits(if use_ext { ext } else { &d.feed[..] }, &mut d.bits, 8) {
                Some(v) => v,
                None => return Ok(true),
            };
            d.hcrc = header_crc(d.hcrc, b as u8);
            if b != 8 {
                return Err(Error::Corrupt);
            }
            d.phase = Phase::Flags;
        } else if matches!(d.phase, Phase::Flags) {
            let b: u64 = match take_bits(if use_ext { ext } else { &d.feed[..] }, &mut d.bits, 8) {
                Some(v) => v,
                None => return Ok(true),
            };
            if (b & 0xe0) != 0 {
                return Err(Error::Corrupt);
            }
            if (b & 0x02) != 0 {
                d.hcrc = header_crc(d.hcrc, b as u8);
            }
            d.flags = b;
            d.have = 0;
            d.phase = Phase::Mtime;
        } else if matches!(d.phase, Phase::Mtime) {
            let need_crc: bool = (d.flags & 0x02) != 0;
            while d.have < 4 {
                let b: u64 =
                    match take_bits(if use_ext { ext } else { &d.feed[..] }, &mut d.bits, 8) {
                        Some(v) => v,
                        None => return Ok(true),
                    };
                if need_crc {
                    d.hcrc = header_crc(d.hcrc, b as u8);
                }
                d.have += 1;
            }
            d.have = 0;
            d.phase = Phase::Xfl;
        } else if matches!(d.phase, Phase::Xfl) {
            let b: u64 = match take_bits(if use_ext { ext } else { &d.feed[..] }, &mut d.bits, 8) {
                Some(v) => v,
                None => return Ok(true),
            };
            if (d.flags & 0x02) != 0 {
                d.hcrc = header_crc(d.hcrc, b as u8);
            }
            d.phase = Phase::Os;
        } else if matches!(d.phase, Phase::Os) {
            let b: u64 = match take_bits(if use_ext { ext } else { &d.feed[..] }, &mut d.bits, 8) {
                Some(v) => v,
                None => return Ok(true),
            };
            if (d.flags & 0x02) != 0 {
                d.hcrc = header_crc(d.hcrc, b as u8);
            }
            header_dispatch(d);
        } else if matches!(d.phase, Phase::ExtraLen) {
            let input = if use_ext { ext } else { &d.feed[..] };
            let need_crc: bool = (d.flags & 0x02) != 0;
            if d.have == 0 && d.bits.count == 0 && in_len - d.bits.at >= 2 {
                let at0: u64 = d.bits.at;
                let xlen: u64 = load_u16_le(input, at0) as u64;
                if need_crc {
                    d.hcrc = rt::hash::crc32_from(d.hcrc, &input[at0 as usize..(at0 + 2) as usize]);
                }
                d.bits.at = at0 + 2;
                d.extra_rem = xlen;
                if xlen == 0 {
                    header_after_extra(d);
                } else {
                    d.phase = Phase::Extra;
                }
                continue;
            }
            while d.have < 2 {
                let b: u64 = match take_bits(input, &mut d.bits, 8) {
                    Some(v) => v,
                    None => return Ok(true),
                };
                if need_crc {
                    d.hcrc = header_crc(d.hcrc, b as u8);
                }
                d.part |= b << (d.have * 8);
                d.have += 1;
            }
            d.extra_rem = d.part;
            d.part = 0;
            d.have = 0;
            if d.extra_rem == 0 {
                header_after_extra(d);
            } else {
                d.phase = Phase::Extra;
            }
        } else if matches!(d.phase, Phase::Extra) {
            let need_crc: bool = (d.flags & 0x02) != 0;
            while d.bits.count >= 8 && d.extra_rem > 0 {
                let b: u8 = (d.bits.buffer & 0xff) as u8;
                drop_bits(&mut d.bits, 8);
                if need_crc {
                    d.hcrc = header_crc(d.hcrc, b);
                }
                d.extra_rem -= 1;
            }
            if d.extra_rem > 0 {
                if d.bits.at >= in_len {
                    return Ok(true);
                }
                let n: u64 = d.extra_rem.min(in_len - d.bits.at);
                if need_crc {
                    let input = if use_ext { ext } else { &d.feed[..] };
                    d.hcrc = rt::hash::crc32_from(
                        d.hcrc,
                        &input[d.bits.at as usize..(d.bits.at + n) as usize],
                    );
                }
                d.bits.at += n;
                d.extra_rem -= n;
                if d.extra_rem > 0 {
                    return Ok(true);
                }
            }
            header_after_extra(d);
        } else if matches!(d.phase, Phase::Name) || matches!(d.phase, Phase::Comment) {
            let need_crc: bool = (d.flags & 0x02) != 0;
            let is_name: bool = matches!(d.phase, Phase::Name);
            let mut done: bool = false;
            while d.bits.count >= 8 {
                let b: u8 = (d.bits.buffer & 0xff) as u8;
                drop_bits(&mut d.bits, 8);
                if need_crc {
                    d.hcrc = header_crc(d.hcrc, b);
                }
                if b == 0 {
                    done = true;
                    break;
                }
            }
            if !done {
                if d.bits.at >= in_len {
                    return Ok(true);
                }
                let input = if use_ext { ext } else { &d.feed[..] };
                let at0: u64 = d.bits.at;
                let end: u64 = rt::bytes::find_byte(input, at0, in_len, 0);
                let stop: u64 = if end == in_len { in_len } else { end + 1 };
                if need_crc {
                    d.hcrc = rt::hash::crc32_from(d.hcrc, &input[at0 as usize..stop as usize]);
                }
                d.bits.at = stop;
                if end == in_len {
                    return Ok(true);
                }
            }
            if is_name {
                header_after_name(d);
            } else {
                header_after_comment(d);
            }
        } else if matches!(d.phase, Phase::HeaderCrc) {
            let input = if use_ext { ext } else { &d.feed[..] };
            if d.have == 0 && d.bits.count == 0 && in_len - d.bits.at >= 2 {
                let want: u64 = load_u16_le(input, d.bits.at) as u64;
                d.bits.at += 2;
                if want != (d.hcrc & 0xffff) as u64 {
                    return Err(Error::ChecksumMismatch);
                }
                begin_member(d);
                continue;
            }
            while d.have < 2 {
                let b: u64 = match take_bits(input, &mut d.bits, 8) {
                    Some(v) => v,
                    None => return Ok(true),
                };
                d.part |= b << (d.have * 8);
                d.have += 1;
            }
            if d.part != (d.hcrc & 0xffff) as u64 {
                return Err(Error::ChecksumMismatch);
            }
            begin_member(d);
        } else if matches!(d.phase, Phase::BlockHeader) {
            if !eof && avail_bits_in(d.bits, in_len) < 4_096 {
                return Ok(true);
            }
            let input = if use_ext { ext } else { &d.feed[..] };
            let last: u64 = match take_bits(input, &mut d.bits, 1) {
                Some(v) => v,
                None => return Ok(true),
            };
            let kind: u64 = match take_bits(input, &mut d.bits, 2) {
                Some(v) => v,
                None => return Ok(true),
            };
            d.last_block = last != 0;
            if kind == 0 {
                d.have = 0;
                d.part = 0;
                d.phase = Phase::StoredLen;
            } else if kind == 1 {
                d.fixed_block = true;
                d.phase = Phase::Compressed;
            } else if kind == 2 {
                match dynamic_tables(input, &mut d.bits, &mut d.lit, &mut d.dist)? {
                    Some(()) => {
                        d.fixed_block = false;
                        d.phase = Phase::Compressed;
                    }
                    None => {
                        if eof {
                            return Err(Error::Truncated);
                        }
                        return Ok(true);
                    }
                }
            } else {
                return Err(Error::Corrupt);
            }
        } else if matches!(d.phase, Phase::StoredLen) {
            align_byte(&mut d.bits);
            let input = if use_ext { ext } else { &d.feed[..] };
            while d.bits.count >= 8 && d.have < 4 {
                d.part |= (d.bits.buffer & 0xff) << (d.have * 8);
                drop_bits(&mut d.bits, 8);
                d.have += 1;
            }
            while d.have < 4 {
                if d.bits.at >= in_len {
                    return Ok(true);
                }
                d.part |= (input[d.bits.at as usize] as u64) << (d.have * 8);
                d.bits.at += 1;
                d.have += 1;
            }
            let len: u64 = d.part & 0xffff;
            if (len ^ 0xffff) != ((d.part >> 16) & 0xffff) {
                return Err(Error::Corrupt);
            }
            d.stored_rem = len;
            d.part = 0;
            d.have = 0;
            if d.stored_rem == 0 {
                finish_block(d);
            } else {
                d.phase = Phase::StoredData;
            }
        } else if matches!(d.phase, Phase::StoredData) {
            if d.win_ring {
                linearize_win(d);
            }
            if pending(d) >= EMIT_HIGH {
                return Ok(false);
            }
            while d.bits.count >= 8 && d.stored_rem > 0 {
                if pending(d) >= EMIT_HIGH {
                    return Ok(false);
                }
                let b: u8 = (d.bits.buffer & 0xff) as u8;
                drop_bits(&mut d.bits, 8);
                if !room(d, 1) {
                    return Err(Error::OutputTooLarge);
                }
                if d.emitted > WINDOW && d.win.len() as u64 >= WINDOW + EMIT_HIGH {
                    compact_keep(d);
                }
                d.win.push(b);
                d.total += 1;
                d.member_out += 1;
                d.stored_rem -= 1;
            }
            if d.stored_rem > 0 && d.bits.count == 0 {
                if pending(d) >= EMIT_HIGH {
                    return Ok(false);
                }
                let avail: u64 = if d.bits.at < in_len {
                    in_len - d.bits.at
                } else {
                    0
                };
                let n: u64 = d.stored_rem.min(avail).min(EMIT_HIGH - pending(d));
                if n > 0 {
                    if !room(d, n) {
                        return Err(Error::OutputTooLarge);
                    }
                    if d.emitted > WINDOW && d.win.len() as u64 + n > WINDOW + EMIT_HIGH {
                        compact_keep(d);
                    }
                    let start = d.win.len() as u64;
                    buf_reserve(&mut d.win, n);
                    rt::bytes::buf_copy(
                        &mut d.win,
                        start,
                        if use_ext { ext } else { &d.feed[..] },
                        d.bits.at,
                        n,
                    );
                    d.bits.at += n;
                    d.stored_rem -= n;
                    d.total += n;
                    d.member_out += n;
                }
            }
            if d.stored_rem == 0 {
                finish_block(d);
                if pending(d) >= EMIT_HIGH {
                    return Ok(false);
                }
            } else if pending(d) >= EMIT_HIGH {
                return Ok(false);
            } else {
                return Ok(true);
            }
        } else if matches!(d.phase, Phase::Compressed) {
            if pending(d) >= EMIT_HIGH {
                return Ok(false);
            }
            if !eof && avail_bits_in(d.bits, in_len) < 48 {
                return Ok(true);
            }
            match {
                let fixed = d.fixed_block;
                step_compressed(d, ext, use_ext, fixed, eof)
            }? {
                Step::WindowFull => return Ok(false),
                Step::NeedInput => {
                    if eof {
                        return Err(Error::Truncated);
                    }
                    return Ok(true);
                }
                Step::BlockEnd => {}
            }
        } else if matches!(d.phase, Phase::Trailer) {
            // Drain prefetched bytes without over-refilling so the next member starts with
            // `bits.count == 0` and takes the direct header fast path.
            while d.bits.count >= 8 && d.have < 8 {
                d.part |= (d.bits.buffer & 0xff) << ((d.have & 3) * 8);
                drop_bits(&mut d.bits, 8);
                d.have += 1;
                if d.have == 4 {
                    flush_crc(d);
                    if (d.member_crc & 0xffff_ffff) != d.part as u32 {
                        return Err(Error::ChecksumMismatch);
                    }
                    d.part = 0;
                }
            }
            if d.have == 0 && in_len - d.bits.at >= 8 {
                let input = if use_ext { ext } else { &d.feed[..] };
                let want_crc: u32 = load_u32_le(input, d.bits.at);
                let want_size: u64 = load_u32_le(input, d.bits.at + 4) as u64;
                d.bits.at += 8;
                flush_crc(d);
                if (d.member_crc & 0xffff_ffff) != want_crc
                    || (d.member_out & 0xffff_ffff) != want_size
                {
                    return Err(Error::ChecksumMismatch);
                }
            } else {
                while d.have < 8 {
                    if d.bits.at >= in_len {
                        return Ok(true);
                    }
                    let b: u64 = (if use_ext { ext } else { &d.feed })[d.bits.at as usize] as u64;
                    d.bits.at += 1;
                    d.part |= b << ((d.have & 3) * 8);
                    d.have += 1;
                    if d.have == 4 {
                        flush_crc(d);
                        if (d.member_crc & 0xffff_ffff) != d.part as u32 {
                            return Err(Error::ChecksumMismatch);
                        }
                        d.part = 0;
                    }
                }
                if (d.member_out & 0xffff_ffff) != (d.part & 0xffff_ffff) {
                    return Err(Error::ChecksumMismatch);
                }
            }
            d.part = 0;
            d.have = 0;
            d.members += 1;
            d.seen_any = true;
            d.phase = Phase::Magic;
        } else {
            return Err(Error::Corrupt);
        }
    }
    Err(Error::Corrupt)
}
