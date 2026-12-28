//! `pkg/zstd/zstd/decode/fse.blood`.
use super::*;

pub(crate) fn take(input: &[u8], at: &mut u64, count: u64) -> Result<u64, Error> {
    if count > 8 || *at > input.len() as u64 || count > input.len() as u64 - *at {
        return Err(Error::Truncated);
    }
    let value: u64 = if count == 8 {
        load_u64_le(input, *at)
    } else if count == 4 {
        load_u32_le(input, *at) as u64
    } else if count == 1 {
        input[*at as usize] as u64
    } else {
        let mut v: u64 = 0;
        for i in 0..count {
            v = v | ((input[(*at + i) as usize] as u64) << (i * 8));
        }
        v
    };
    *at = *at + count;
    Ok(value)
}

/// Forward bitstream reader used for FSE headers (64-bit LE fast path with short-tail fallback).
#[inline]
pub(crate) fn forward(input: &[u8], bit: &mut u64, n: u64) -> Result<u64, Error> {
    let total_bits: u64 = (input.len() as u64) << 3u64;
    if n > 32 || *bit > total_bits || n > total_bits.wrapping_sub(*bit) {
        return Err(Error::Truncated);
    }
    if n == 0 {
        return Ok(0);
    }
    let byte_at: u64 = *bit >> 3u64;
    let bit_off: u64 = *bit & 7;
    *bit = (*bit).wrapping_add(n);
    if input.len() >= 8 && byte_at <= (input.len() as u64).wrapping_sub(8) {
        let word: u64 = load_u64_le(input, byte_at);
        return Ok(word.wrapping_shr(bit_off as u32) & 1u64.wrapping_shl(n as u32).wrapping_sub(1));
    }
    let mut value: u64 = 0;
    let start_bit: u64 = (*bit).wrapping_sub(n);
    for i in 0..n {
        let pos: u64 = start_bit.wrapping_add(i);
        value = value
            | ((input[(pos >> 3u64) as usize] as u64 >> (pos & 7)) & 1).wrapping_shl(i as u32);
    }
    Ok(value)
}

/// 64-bit backward bitstream reader (RFC 8878 §4.2.1): `bits` holds `stream[ptr..ptr+8]`
/// (or zero-padded low bytes when `stream.len < 8`), and `bc` counts bits consumed from the MSB
/// (`0..=64`). Remaining bits equal `(ptr << 3) + (64 - bc)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RevBits {
    pub(crate) bits: u64,
    pub(crate) ptr: u64,
    pub(crate) bc: u64,
}

pub(crate) fn rev_init(stream: &[u8]) -> Result<RevBits, Error> {
    let n: u64 = stream.len() as u64;
    if n == 0 {
        return Err(Error::Truncated);
    }
    let last: u64 = stream[(n - 1) as usize] as u64;
    if last == 0 {
        return Err(Error::Corrupt);
    }
    let pad: u64 = last.leading_zeros() as u64 - 55;
    if n >= 8 {
        let p: u64 = n - 8;
        Ok(RevBits {
            bits: load_u64_le(stream, p),
            ptr: p,
            bc: pad,
        })
    } else {
        let mut w: u64 = 0;
        for i in 0..n {
            w = w | ((stream[i as usize] as u64) << (i * 8));
        }
        Ok(RevBits {
            bits: w,
            ptr: 0,
            bc: (8 - n) * 8 + pad,
        })
    }
}

#[inline]
pub(crate) fn rev_peek(bits: u64, bc: u64, n: u64) -> u64 {
    ((bits << (bc & 63)) >> 1u64) >> (63u64.wrapping_sub(n) & 63)
}

#[inline]
pub(crate) fn rev_reload_safe(stream: &[u8], br: &mut RevBits) {
    let skip: u64 = br.bc >> 3;
    if br.ptr >= skip {
        br.ptr = br.ptr.wrapping_sub(skip);
        br.bc = br.bc & 7;
        br.bits = load_u64_le(stream, br.ptr);
    } else if br.ptr > 0 {
        br.bc = br.bc.wrapping_sub((br.ptr << 3));
        br.ptr = 0;
        br.bits = load_u64_le(stream, 0);
    }
}

#[inline]
pub(crate) fn rev_read_checked(stream: &[u8], br: &mut RevBits, n: u64) -> Result<u64, Error> {
    if br.bc > 64 || 64u64.wrapping_sub(br.bc) < n {
        rev_reload_safe(stream, br);
        if br.bc > 64 || n > 64u64.wrapping_sub(br.bc) {
            return Err(Error::Corrupt);
        }
    }
    let val: u64 = rev_peek(br.bits, br.bc, n);
    br.bc = br.bc.wrapping_add(n);
    Ok(val)
}

/// Fills `out[at..at+count]` with `byte` using 8-byte word stores and doubling `copy_within`.
pub(crate) fn fill_buf_fast(out: &mut Vec<u8>, at: u64, count: u64, byte: u8) {
    if count >= 8 {
        let w: u64 = (byte as u64).wrapping_mul(0x0101_0101_0101_0101);
        let seed: u64 = min_u64(count, 64);
        let mut i: u64 = 0;
        let tail: u64 = seed.wrapping_sub(8);
        while i <= tail {
            store_u64_le(out, at.wrapping_add(i), w);
            i = i.wrapping_add(8);
        }
        if i < seed {
            store_u64_le(out, at.wrapping_add(tail), w);
        }
        let mut filled: u64 = seed;
        while filled < count {
            let chunk: u64 = min_u64(min_u64(filled, 16384), count.wrapping_sub(filled));
            rt::bytes::buf_copy_within(out, at.wrapping_add(filled), at, chunk);
            filled = filled.wrapping_add(chunk);
        }
    } else if count >= 4 {
        let w: u32 = (byte as u64).wrapping_mul(0x0101_0101) as u32;
        store_u32_le(out, at, w);
        store_u32_le(out, at.wrapping_add(count).wrapping_sub(4), w);
    } else {
        for k in 0..count {
            out[at.wrapping_add(k) as usize] = byte;
        }
    }
}

/// Copies an overlapping LZ77 match (`1 <= distance < ml`) by doubling non-overlapping spans via
/// `copy_within` (strictly `src + chunk <= dst` on every call).
pub(crate) fn copy_match_overlap(out: &mut Vec<u8>, pos: u64, distance: u64, ml: u64) {
    if distance == 1 {
        {
            let byte = out[pos.wrapping_sub(1) as usize];
            fill_buf_fast(out, pos, ml, byte)
        };
        return;
    }
    let end: u64 = pos.wrapping_add(ml);
    let src0: u64 = pos.wrapping_sub(distance);
    let mut d: u64 = pos;
    let mut span: u64 = distance;
    if span < 8 && end <= out.len() as u64 && distance <= pos {
        let dst = &mut out[..end as usize];
        while span < 8 && d < end {
            let chunk: u64 = min_u64(span, end.wrapping_sub(d));
            for k in 0..chunk {
                dst[d.wrapping_add(k) as usize] = dst[src0.wrapping_add(k) as usize];
            }
            d = d.wrapping_add(chunk);
            span = span.wrapping_mul(2);
        }
    }
    while d < end {
        let chunk: u64 = min_u64(span, end.wrapping_sub(d));
        rt::bytes::buf_copy_within(out, d, src0, chunk);
        d = d.wrapping_add(chunk);
        if span <= 8192 {
            span = span.wrapping_mul(2);
        }
    }
}

/// Writable margin the fast copy loop relies on. `run_seqs_fast` keeps its write cursor at least
/// 48 bytes below the logical block bound (64 bytes in the wrapping loop) and stores up to 48 bytes per sequence, so the
/// allocation carries that much room past the logical output end (and any wrap boundary) and no
/// more. The cap stays the caller cap: the margin is `min(OUT_SLACK, limit)`, so `max_out == 0`
/// still allocates nothing and an RLE bomb capped at 1 MiB stays under 1 MiB + OUT_SLACK.
/// [[decompress]] truncates the margin back off.
pub(crate) const OUT_SLACK: u64 = 128;

/// Growth target for a logical output of `want`: the wanted bytes plus at most one copy margin,
/// never past `limit + min(OUT_SLACK, limit)`. Saturates instead of wrapping at the top of `u64`.
pub(crate) fn grow_target(want: u64, limit: u64) -> u64 {
    let margin: u64 = min_u64(OUT_SLACK, limit);
    if want > i64::MAX as u64 - margin {
        want
    } else {
        want + margin
    }
}

/// Cold buffer growth helper (kept out of line from the hot sequence loop).
/// `limit` enforces the logical output bound for the current step/block, while `alloc_cap`
/// allows geometric growth up to the bounded frame/window ceiling so streaming decode
/// grows `d.win` in O(log W) steps instead of O(W / block) linear reallocations. When
/// `exact_cap` is false (one-shot output), growth goes straight through `zstd_grow_u8` so a
/// reused caller buffer with hidden capacity stays in place; when true (streaming window),
/// `doubled` starts at 256, jumps directly to `max_goal` when `cur >= 131_072` and
/// `max_goal <= 17_039_360`, stays at `target` when `cur > std.i64.MAX`, grows 4x when
/// `262_144 <= cur <= 2_305_843_009_213_693_951`, and doubles otherwise (snapping `new_cap`
/// to `max_goal` when `target < max_goal <= target * 2`, else `min(grown, max_goal)`). When
/// `cur > 0` and `cur > max_goal / 4`, it allocates a fresh exact-sized buffer of `new_cap`
/// bytes and copies `keep_bytes` so `BufGrowU8`'s >=2x growth step cannot overshoot `max_goal`.
pub(crate) fn ensure_out(
    out: &mut Vec<u8>,
    used: u64,
    add: u64,
    limit: u64,
    alloc_cap: u64,
    exact_cap: bool,
) -> Result<(), Error> {
    if add > limit - used {
        return Err(Error::OutputTooLarge);
    }
    let cap_lim: u64 = if alloc_cap > limit { alloc_cap } else { limit };
    let want: u64 = used + add;
    let target: u64 = grow_target(want, cap_lim);
    let cur: u64 = out.len() as u64;
    if target > cur {
        let max_goal: u64 = grow_target(cap_lim, cap_lim);
        if !exact_cap {
            // Let BufGrowU8 extend `len` in place when the caller's backing capacity already
            // covers `target` (for example a reused `Vec` after `truncate(0)`), and otherwise
            // grow in place via geometric `realloc` instead of discarding the caller's buffer.
            let hint: u64 = if cur == 0 {
                min_u64(max_u64(target, 256), max_goal)
            } else {
                target
            };
            zstd_grow_u8(out, used, hint);
            return Ok(());
        }
        let doubled: u64 = if cur == 0 {
            256
        } else if cur >= 131_072 && max_goal <= 17_039_360 {
            max_goal
        } else if cur > i64::MAX as u64 {
            target
        } else if cur >= 262_144 && cur <= 2_305_843_009_213_693_951 {
            cur * 4
        } else {
            cur * 2
        };
        let grown: u64 = if doubled > target { doubled } else { target };
        // A near-ceiling cap must not let BufGrowU8's >=2x growth step overshoot max_goal.
        let twice_target: u64 = if target > u64::MAX / 2 {
            u64::MAX
        } else {
            target * 2
        };
        let new_cap: u64 = if max_goal > target && max_goal <= twice_target {
            max_goal
        } else {
            min_u64(grown, max_goal)
        };
        let keep_bytes: u64 = max_u64(used, min_u64(cur, new_cap));
        if cur > 0 && cur > max_goal / 4 {
            // BufGrowU8 multiplies by 2 whenever old_cap > 0, which would pass max_goal here
            // (e.g. 240,256 -> 393,344 requested but 480,512 allocated). Start from an empty
            // buffer so BufGrowU8 allocates exactly new_cap; > BUF_CACHE_CLASS_MAX (4096) sizes
            // take buf_class_span's uncached exact path. Copy full cur keeps wrapped ring tails.
            let mut next: Vec<u8> = Vec::new();
            zstd_grow_u8(&mut next, 0, new_cap);
            if keep_bytes > 0 {
                let old = &out[..keep_bytes as usize];
                rt::bytes::buf_copy(&mut next, 0, old, 0, keep_bytes);
            }
            *out = next;
        } else {
            zstd_grow_u8(out, keep_bytes, new_cap);
        }
    };
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SeqTableState {
    Empty,
    Predef,
    Rle,
    Custom,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SeqTableMeta {
    pub(crate) state: SeqTableState,
    pub(crate) log: u64,
}

pub(crate) const SEQ_LL_OFF: u64 = 0;

pub(crate) const SEQ_OF_OFF: u64 = 512;

pub(crate) const SEQ_ML_OFF: u64 = 768;

pub(crate) const SEQ_TABLES_LEN: u64 = 1280;

#[inline]
pub(crate) fn seq_meta_new() -> SeqTableMeta {
    SeqTableMeta {
        state: SeqTableState::Empty,
        log: 0,
    }
}

pub(crate) const ZERO_U64_64: [u64; 64] = [0u64; 64];

pub(crate) const ZERO_U16_128: [u16; 128] = [0u16; 128];

pub(crate) const ZERO_U32_64: [u32; 64] = [0u32; 64];

pub(crate) fn ensure_seq_tables(rows: &mut Vec<u64>) {
    let cur: u64 = rows.len() as u64;
    if cur >= SEQ_TABLES_LEN {
        return;
    }
    buf_reserve(rows, SEQ_TABLES_LEN - cur);
    let mut pos: u64 = cur;
    while pos < SEQ_TABLES_LEN {
        let rem: u64 = SEQ_TABLES_LEN - pos;
        let chunk: u64 = if rem > 64 { 64 } else { rem };
        rt::bytes::buf_copy(rows, pos, &ZERO_U64_64, 0, chunk);
        pos += chunk;
    }
}

pub(crate) fn sequence_table(
    input: &[u8],
    at: &mut u64,
    mode: u64,
    kind: u64,
    meta: &mut SeqTableMeta,
    rows: &mut Vec<u64>,
) -> Result<(), Error> {
    let max_symbol: u64 = if kind == 0 {
        35
    } else if kind == 1 {
        31
    } else {
        52
    };
    let base_off: u64 = if kind == 0 {
        SEQ_LL_OFF
    } else if kind == 1 {
        SEQ_OF_OFF
    } else {
        SEQ_ML_OFF
    };
    if mode == 0 {
        if !matches!(meta.state, SeqTableState::Predef) {
            if (rows.len() as u64) < SEQ_TABLES_LEN {
                grow_seq_tables(rows);
            }
            let r = &mut rows[..SEQ_TABLES_LEN as usize];
            if base_off.wrapping_add(64) <= r.len() as u64 {
                if kind == 0 {
                    for i in 0u64..64 {
                        r[base_off.wrapping_add(i) as usize] = PREDEF_LL[i as usize];
                    }
                } else if kind == 1 {
                    for i in 0u64..32 {
                        r[base_off.wrapping_add(i) as usize] = PREDEF_OF[i as usize];
                    }
                } else {
                    for i in 0u64..64 {
                        r[base_off.wrapping_add(i) as usize] = PREDEF_ML[i as usize];
                    }
                }
            }
            meta.log = if kind == 1 { 5 } else { 6 };
            meta.state = SeqTableState::Predef;
        }
    } else if mode == 1 {
        let symbol: u64 = take(input, at, 1)?;
        if symbol > max_symbol {
            return Err(Error::Corrupt);
        }
        meta.log = 0;
        if (rows.len() as u64) < SEQ_TABLES_LEN {
            grow_seq_tables(rows);
        }
        rows[base_off as usize] = pack_seq_entry(kind, symbol, 0, 0);
        meta.state = SeqTableState::Rle;
    } else if mode == 2 {
        let max_log: u64 = if kind == 1 { 8 } else { 9 };
        let mut counts: [i16; 64] = [0i16; 64];
        let (acc, count_len): (u64, u64) =
            fse_read_counts_i16(input, at, max_symbol, max_log, &mut counts)?;
        seq_table_from_i16(kind, counts, count_len, acc, rows, meta)?;
    } else if matches!(meta.state, SeqTableState::Empty) {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// Compact 64-entry FSE count reader into `[i16; 64]` with a cached 64-bit forward window.
/// Caller must pass a zero-initialized `counts` array.
pub(crate) fn fse_read_counts_i16(
    input: &[u8],
    at: &mut u64,
    max_symbol: u64,
    max_log: u64,
    counts: &mut [i16; 64],
) -> Result<(u64, u64), Error> {
    if max_symbol > 63 {
        return Err(Error::Corrupt);
    }
    let mut bit: u64 = *at << 3u64;
    let ilen: u64 = input.len() as u64;
    let accuracy: u64 = if ilen >= 8 && *at <= ilen.wrapping_sub(8) {
        bit = bit.wrapping_add(4);
        (load_u64_le(input, *at) & 15).wrapping_add(5)
    } else {
        forward(input, &mut bit, 4)?.wrapping_add(5)
    };
    if accuracy > max_log {
        return Err(Error::Corrupt);
    }
    let mut remaining: u64 = 1u64.wrapping_shl(accuracy as u32).wrapping_add(1);
    let mut len: u64 = 0;
    if ilen >= 8 && max_log <= 13 {
        let fast_lim: u64 = ilen.wrapping_sub(8);
        if *at <= fast_lim {
            let mut buf_b: u64 = *at;
            let mut bc: u64 = 4;
            let mut word: u64 = load_u64_le(input, *at) >> 4u64;
            let mut synced: bool = false;
            while remaining > 1 {
                if len > max_symbol {
                    return Err(Error::Corrupt);
                }
                if bc > 48 {
                    let nb_byte: u64 = buf_b.wrapping_add((bc >> 3u64));
                    if nb_byte > fast_lim {
                        break;
                    }
                    buf_b = nb_byte;
                    bc = bc & 7;
                    word = load_u64_le(input, buf_b).wrapping_shr(bc as u32);
                }
                let n: u64 = 64u64.wrapping_sub(remaining.leading_zeros() as u64);
                let nm1: u64 = n.wrapping_sub(1);
                let thresh: u64 = 1u64.wrapping_shl(nm1 as u32);
                let cutoff: u64 = (thresh << 1u64).wrapping_sub(1).wrapping_sub(remaining);
                let v0: u64 = word & thresh.wrapping_sub(1);
                let is_small: bool = v0 < cutoff;
                let v1: u64 = word & (thresh << 1u64).wrapping_sub(1);
                let v_hi: u64 = if v1 >= thresh {
                    v1.wrapping_sub(cutoff)
                } else {
                    v1
                };
                let step_b: u64 = if is_small { nm1 } else { n };
                word = word.wrapping_shr(step_b as u32);
                bc = bc.wrapping_add(step_b);
                let value: u64 = if is_small { v0 } else { v_hi };
                let count: i64 = (value as i64).wrapping_sub(1);
                let used: u64 = if count == -1 { 1 } else { count as u64 };
                if used >= remaining {
                    return Err(Error::Corrupt);
                }
                remaining = remaining.wrapping_sub(used);
                counts[(len & 63) as usize] = count as i16;
                len = len.wrapping_add(1);
                if count == 0 {
                    let mut repeat: u64 = word & 3;
                    word = word >> 2u64;
                    bc = bc.wrapping_add(2);
                    if len.wrapping_add(repeat) > max_symbol.wrapping_add(1) {
                        return Err(Error::Corrupt);
                    }
                    len = len.wrapping_add(repeat);
                    while repeat == 3 {
                        if synced {
                            repeat = forward(input, &mut bit, 2)?;
                        } else if bc > 60 {
                            let rb: u64 = buf_b.wrapping_add((bc >> 3u64));
                            if rb > fast_lim {
                                bit = (buf_b << 3u64).wrapping_add(bc);
                                synced = true;
                                repeat = forward(input, &mut bit, 2)?;
                            } else {
                                buf_b = rb;
                                bc = bc & 7;
                                word = load_u64_le(input, buf_b).wrapping_shr(bc as u32);
                                repeat = word & 3;
                                word = word >> 2u64;
                                bc = bc.wrapping_add(2);
                            }
                        } else {
                            repeat = word & 3;
                            word = word >> 2u64;
                            bc = bc.wrapping_add(2);
                        }
                        if len.wrapping_add(repeat) > max_symbol.wrapping_add(1) {
                            return Err(Error::Corrupt);
                        }
                        len = len.wrapping_add(repeat);
                    }
                    if synced {
                        break;
                    }
                }
            }
            if !synced {
                bit = (buf_b << 3u64).wrapping_add(bc);
            }
        }
    }
    while remaining > 1 {
        if len > max_symbol {
            return Err(Error::Corrupt);
        }
        let n: u64 = 64u64.wrapping_sub(remaining.leading_zeros() as u64);
        let nm1: u64 = n.wrapping_sub(1);
        let cutoff: u64 = 1u64
            .wrapping_shl(n as u32)
            .wrapping_sub(1)
            .wrapping_sub(remaining);
        let v0: u64 = forward(input, &mut bit, nm1)?;
        let value: u64 = if v0 >= cutoff {
            let extra: u64 = forward(input, &mut bit, 1)?;
            let v1: u64 = v0.wrapping_add(extra.wrapping_shl(nm1 as u32));
            if v1 >= 1u64.wrapping_shl(nm1 as u32) {
                v1.wrapping_sub(cutoff)
            } else {
                v1
            }
        } else {
            v0
        };
        let count: i64 = (value as i64).wrapping_sub(1);
        let used: u64 = if count == -1 { 1 } else { count as u64 };
        if used >= remaining {
            return Err(Error::Corrupt);
        }
        remaining = remaining.wrapping_sub(used);
        counts[(len & 63) as usize] = count as i16;
        len = len.wrapping_add(1);
        if count == 0 {
            let mut repeat: u64 = 3;
            while repeat == 3 {
                repeat = forward(input, &mut bit, 2)?;
                if len.wrapping_add(repeat) > max_symbol.wrapping_add(1) {
                    return Err(Error::Corrupt);
                }
                len = len.wrapping_add(repeat);
            }
        }
    }
    *at = bit.wrapping_add(7) >> 3u64;
    Ok((accuracy, len))
}

#[cold]
pub(crate) fn grow_seq_tables(rows: &mut Vec<u64>) {
    ensure_seq_tables(rows);
}

/// Fused FSE spread and packed sequence table build using compact `[i16; 64]` counts and `[u16; 64]` next-state counters.
pub(crate) const FSE_PACK_LUT64: [u64; 2048] = {
    let mut lut: [u64; 2048] = [0u64; 2048];
    let mut acc: u64 = 5;
    while acc <= 9 {
        let size: u64 = 1u64 << acc;
        let lim: u64 = size << 1u64;
        let mut n_next__: u64 = 1u64;
        while n_next__ < lim {
            let n = n_next__;
            n_next__ += 1;

            let bits: u64 = if n >= size {
                0
            } else {
                acc - (63 - n.leading_zeros() as u64)
            };
            let base_v: u64 = (n << bits) - size;
            lut[(lim + n) as usize] = (bits << 40u64) | (base_v << 48u64);
        }
        acc = acc + 1;
    }
    lut
};

pub(crate) const FSE_INV_STEP: [u64; 10] = [0, 0, 0, 0, 0, 7, 3, 91, 11, 363];

#[inline]
pub(crate) fn seq_table_from_i16(
    kind: u64,
    counts: [i16; 64],
    count_len: u64,
    acc: u64,
    rows: &mut Vec<u64>,
    meta: &mut SeqTableMeta,
) -> Result<(), Error> {
    let max_log: u64 = if kind == 1 { 8 } else { 9 };
    if acc < 5 || acc > max_log || count_len > 64 {
        return Err(Error::Corrupt);
    }
    let size: u64 = 1u64 << (acc & 15);
    let size_i: i64 = size as i64;
    let mut low_syms: [u8; 64] = [0u8; 64];
    let mut next: [u16; 64] = [0u16; 64];
    let mut spread: [u8; 520] = [0u8; 520];
    let mut sum: u64 = 0;
    let mut active: u64 = 0;
    let mut low_n: u64 = 0;
    let mut sp_pos: u64 = 0;
    let mut sv: u64 = 0;
    let lim2: u64 = size << 1u64;
    for s in 0..count_len {
        let c: i64 = counts[(s & 63) as usize] as i64;
        if c < -1 || c > size_i {
            return Err(Error::Corrupt);
        }
        if c == -1 {
            low_syms[(low_n & 63) as usize] = s as u8;
            low_n = low_n.wrapping_add(1);
            next[(s & 63) as usize] = lim2.wrapping_add(1) as u16;
            active = active.wrapping_add(1);
            sum = sum.wrapping_add(1);
        } else {
            let c_u: u64 = c as u64;
            next[(s & 63) as usize] = lim2.wrapping_add(c_u) as u16;
            active = active.wrapping_add((if c_u > 0 { 1 } else { 0 }));
            sum = sum.wrapping_add(c_u);
            if sp_pos <= 512 {
                store_u64_le(&mut spread, sp_pos, sv);
                let mut k: u64 = 8;
                while k < c_u && sp_pos.wrapping_add(k) <= 512 {
                    store_u64_le(&mut spread, sp_pos.wrapping_add(k), sv);
                    k = k.wrapping_add(8);
                }
            }
            sp_pos = sp_pos.wrapping_add(c_u);
        }
        sv = sv.wrapping_add(0x0101_0101_0101_0101);
    }
    if sum != size || active < 2 || low_n > size {
        return Err(Error::Corrupt);
    }
    let mask: u64 = size.wrapping_sub(1);
    let base_off: u64 = if kind == 0 {
        SEQ_LL_OFF
    } else if kind == 1 {
        SEQ_OF_OFF
    } else {
        SEQ_ML_OFF
    };
    if (rows.len() as u64) < SEQ_TABLES_LEN {
        grow_seq_tables(rows);
    }
    if (rows.len() as u64) < SEQ_TABLES_LEN {
        return Err(Error::Corrupt);
    }
    let r = &mut rows[..SEQ_TABLES_LEN as usize];
    if base_off.wrapping_add(size) <= r.len() as u64 && size <= 512 {
        let pack: &[u64] = if kind == 0 {
            &LL_PACK[..]
        } else if kind == 1 {
            &OF_PACK[..]
        } else {
            &ML_PACK[..]
        };
        if low_n == 0 {
            let inv: u64 = FSE_INV_STEP[acc as usize];
            let mut src_pos: u64 = 0;
            for i in 0..size {
                let sym: u64 = spread[src_pos as usize] as u64 & 63;
                src_pos = src_pos.wrapping_add(inv) & mask;
                let n: u64 = next[sym as usize] as u64;
                next[sym as usize] = n.wrapping_add(1) as u16;
                r[base_off.wrapping_add(i) as usize] =
                    pack[sym as usize] | FSE_PACK_LUT64[(n & 2047) as usize];
            }
        } else {
            let mut syms: [u8; 512] = [0u8; 512];
            let high: u64 = size.wrapping_sub(low_n);
            let step: u64 = (size >> 1u64).wrapping_add((size >> 3u64)).wrapping_add(3);
            let mut pos: u64 = 0;
            for s2 in 0..high {
                syms[pos as usize] = spread[s2 as usize];
                pos = pos.wrapping_add(step) & mask;
                while pos >= high {
                    pos = pos.wrapping_add(step) & mask;
                }
            }
            if pos != 0 {
                return Err(Error::Corrupt);
            }
            let low_meta: u64 = acc << 40u64;
            for k in 0..low_n {
                let ls: u64 = low_syms[(k & 63) as usize] as u64 & 63;
                r[base_off.wrapping_add(size.wrapping_sub(1).wrapping_sub(k)) as usize] =
                    pack[ls as usize] | low_meta;
            }
            for i in 0..high {
                let sym: u64 = syms[i as usize] as u64 & 63;
                let n: u64 = next[sym as usize] as u64;
                next[sym as usize] = n.wrapping_add(1) as u16;
                r[base_off.wrapping_add(i) as usize] =
                    pack[sym as usize] | FSE_PACK_LUT64[(n & 2047) as usize];
            }
        }
    }
    meta.log = acc;
    meta.state = SeqTableState::Custom;
    Ok(())
}

pub(crate) fn ensure_u16_zeros(rows: &mut Vec<u16>, target: u64) {
    if target > 65_536 {
        return;
    }
    let cur: u64 = rows.len() as u64;
    if cur >= target {
        return;
    }
    buf_reserve(rows, target - cur);
    let mut pos: u64 = cur;
    while pos < target {
        let rem: u64 = target - pos;
        let chunk: u64 = if rem > 128 { 128 } else { rem };
        rt::bytes::buf_copy(rows, pos, &ZERO_U16_128, 0, chunk);
        pos += chunk;
    }
}

pub(crate) fn ensure_u32_zeros(rows: &mut Vec<u32>, target: u64) {
    if target > 65_536 {
        return;
    }
    let cur: u64 = rows.len() as u64;
    if cur >= target {
        return;
    }
    buf_reserve(rows, target - cur);
    let mut pos: u64 = cur;
    while pos < target {
        let rem: u64 = target - pos;
        let chunk: u64 = if rem > 64 { 64 } else { rem };
        rt::bytes::buf_copy(rows, pos, &ZERO_U32_64, 0, chunk);
        pos += chunk;
    }
}

#[cold]
pub(crate) fn huff_grow_rows(table: &mut Huff) {
    ensure_u16_zeros(&mut table.rows, 2048);
}

#[cold]
pub(crate) fn huff_grow_rows2(table: &mut Huff) {
    ensure_u32_zeros(&mut table.rows2, 4096);
}
