//! `pkg/zstd/zstd/decode/seq_core.blood`.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SeqResult {
    pub(crate) cursor: u64,
    pub(crate) pos: u64,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SeqCtx<'a> {
    pub(crate) block_start: u64,
    pub(crate) block_limit: u64,
    pub(crate) frame_start: u64,
    pub(crate) window: u64,
    pub(crate) wrap_end: u64,
    pub(crate) lit_len: u64,
    pub(crate) limit: u64,
    pub(crate) alloc_cap: u64,
    pub(crate) dict: &'a [u8],
    pub(crate) dict_len: u64,
    pub(crate) frame_before: u64,
}

/// Pure `cmov` branchless RFC 8878 §3.1.1.5 repeat-offset resolver (zero `jcc` jumps).
/// Returns `0` only on the corrupt `off_value == 3 && ll == 0 && r0 == 1` edge case, which
/// the caller catches in its single `(distance - 1) >= max_d` bound check.
#[inline]
pub(crate) fn resolve_offset_branchless(
    off_value: u64,
    ll: u64,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
) -> u64 {
    let is_rep: bool = off_value <= 3;
    let ll_z: u64 = if ll == 0 { 1 } else { 0 };
    let raw_c: u64 = off_value.wrapping_add(ll_z);
    let code: u64 = if is_rep { raw_c } else { 5 };
    let r0_m1: u64 = (*r0).wrapping_sub(1);
    let exp_d: u64 = off_value.wrapping_sub(3);
    let d12: u64 = if code == 1 { *r0 } else { *r1 };
    let d34: u64 = if code == 3 { *r2 } else { r0_m1 };
    let le2: bool = code <= 2;
    let rep_d: u64 = if le2 { d12 } else { d34 };
    let distance: u64 = if is_rep { rep_d } else { exp_d };
    let nr2: u64 = if le2 { *r2 } else { *r1 };
    let nr1: u64 = if code == 1 { *r1 } else { *r0 };
    *r2 = nr2;
    *r1 = nr1;
    *r0 = distance;
    distance
}

#[inline]
pub(crate) fn resolve_rep_cmov(
    off_value: u64,
    ll: u64,
    r0: &mut u64,
    r1: &mut u64,
    r2: &mut u64,
) -> u64 {
    let ll_z: u64 = if ll == 0 { 1 } else { 0 };
    let code: u64 = off_value.wrapping_add(ll_z);
    let r0_m1: u64 = (*r0).wrapping_sub(1);
    let d12: u64 = if code == 1 {
        *r0
    } else if code == 2 {
        *r1
    } else {
        0
    };
    let d34: u64 = if code == 3 { *r2 } else { r0_m1 };
    let le2: bool = code <= 2;
    let distance: u64 = if le2 { d12 } else { d34 };
    let nr2: u64 = if le2 { *r2 } else { *r1 };
    let nr1: u64 = if code == 1 { *r1 } else { *r0 };
    *r2 = nr2;
    *r1 = nr1;
    *r0 = distance;
    distance
}

#[inline]
pub(crate) fn copy_within_bytes(dst: &mut [u8], pos: u64, from: u64, len: u64) {
    if pos > dst.len() as u64
        || len > (dst.len() as u64).wrapping_sub(pos)
        || from > dst.len() as u64
        || len > (dst.len() as u64).wrapping_sub(from)
    {
        return;
    }
    let mut k: u64 = 0;
    if pos > from && pos.wrapping_sub(from) >= 8 && len >= 8 {
        let lim = len.wrapping_sub(8);
        while k <= lim {
            let word = load_u64_le(dst, from.wrapping_add(k));
            store_u64_le(dst, pos.wrapping_add(k), word);
            k = k.wrapping_add(8);
        }
    }
    while k < len {
        dst[pos.wrapping_add(k) as usize] = dst[from.wrapping_add(k) as usize];
        k = k.wrapping_add(1);
    }
}

/// Validates and executes a single sequence on the cold path (tail of stream, ring wrap edge, or buffer growth).
pub(crate) fn exec_seq_checked(
    lits: &[u8],
    ll: u64,
    ml: u64,
    off_value: u64,
    ctx: SeqCtx<'_>,
    exact_cap: bool,
    cursor0: u64,
    pos0: u64,
    r0_in: u64,
    r1_in: u64,
    r2_in: u64,
    out: &mut Vec<u8>,
) -> Result<SeqResult, Error> {
    let mut cursor: u64 = cursor0;
    let mut pos: u64 = pos0;
    let mut r0: u64 = r0_in;
    let mut r1: u64 = r1_in;
    let mut r2: u64 = r2_in;
    let seq_out: u64 = ll.wrapping_add(ml);
    if seq_out
        > ctx
            .block_limit
            .wrapping_sub(pos.wrapping_sub(ctx.block_start))
    {
        return Err(Error::Corrupt);
    }
    if ll > ctx.lit_len.wrapping_sub(cursor) || cursor.wrapping_add(ll) > lits.len() as u64 {
        return Err(Error::Corrupt);
    }
    if ll > ctx.limit.wrapping_sub(pos) {
        return Err(Error::OutputTooLarge);
    }
    let distance: u64 = resolve_offset_branchless(off_value, ll, &mut r0, &mut r1, &mut r2);
    let match_pos: u64 = pos.wrapping_add(ll);
    if distance == 0 {
        return Err(Error::Corrupt);
    }
    let frame_pos: u64 = ctx
        .frame_before
        .wrapping_add(match_pos.wrapping_sub(ctx.block_start));
    if distance > frame_pos {
        // Zstandard format 0.4.6 clarifies RFC 8878 §5: dictionary offsets may exceed
        // Window_Size, but the dictionary expires as soon as output reaches Window_Size.
        if ctx.dict_len == 0 || frame_pos >= ctx.window {
            return Err(Error::Corrupt);
        }
        let dict_cross: u64 = distance.wrapping_sub(frame_pos);
        if dict_cross > ctx.dict_len {
            return Err(Error::Corrupt);
        }
        if ml > ctx.limit.wrapping_sub(match_pos) {
            return Err(Error::OutputTooLarge);
        }
        if seq_out > (out.len() as u64).wrapping_sub(pos) {
            ensure_out(out, pos, seq_out, ctx.limit, ctx.alloc_cap, exact_cap)?;
        }
        if ll > 0 {
            rt::bytes::buf_copy(out, pos, lits, cursor, ll);
            cursor = cursor.wrapping_add(ll);
            pos = match_pos;
        }
        let from_dict: u64 = min_u64(ml, dict_cross);
        if from_dict > 0 {
            let src_off: u64 = ctx.dict_len.wrapping_sub(dict_cross);
            rt::bytes::buf_copy(out, match_pos, ctx.dict, src_off, from_dict);
        }
        if ml > from_dict {
            copy_match_overlap(
                out,
                match_pos.wrapping_add(from_dict),
                distance,
                ml.wrapping_sub(from_dict),
            );
        }
        return Ok(SeqResult {
            cursor,
            pos: match_pos.wrapping_add(ml),
            r0,
            r1,
            r2,
        });
    }
    if distance > ctx.window {
        return Err(Error::Corrupt);
    }
    let is_wrapped: bool = distance > match_pos.wrapping_sub(ctx.frame_start);
    if is_wrapped && (ctx.wrap_end == 0 || ctx.wrap_end <= ctx.window) {
        return Err(Error::Corrupt);
    }
    if ml > ctx.limit.wrapping_sub(match_pos) {
        return Err(Error::OutputTooLarge);
    }
    if seq_out > (out.len() as u64).wrapping_sub(pos) {
        ensure_out(out, pos, seq_out, ctx.limit, ctx.alloc_cap, exact_cap)?;
    }
    if !is_wrapped {
        if ctx.wrap_end == 0
            && ll <= 16
            && ml <= 32
            && distance >= 32
            && out.len() as u64 >= match_pos
            && (out.len() as u64).wrapping_sub(match_pos) >= 32
            && lits.len() as u64 >= cursor
            && (lits.len() as u64).wrapping_sub(cursor) >= 16
        {
            let dst = &mut out[..match_pos.wrapping_add(32) as usize];
            let s0: u64 = match_pos.wrapping_sub(distance);
            if dst.len() >= 32
                && pos <= (dst.len() as u64).wrapping_sub(16)
                && match_pos <= (dst.len() as u64).wrapping_sub(32)
                && s0 <= (dst.len() as u64).wrapping_sub(32)
            {
                U8x16::load(lits, cursor as usize).store(dst, pos as usize);
                U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
            }
            cursor = cursor.wrapping_add(ll);
            pos = match_pos;
        } else if ll <= 32 && ml <= 32 && distance >= ml {
            let dst = &mut out[..pos.wrapping_add(seq_out) as usize];
            if ll > 0 {
                copy_slice_bytes(dst, pos, lits, cursor, ll);
            }
            if ml > 0 {
                copy_within_bytes(dst, match_pos, match_pos.wrapping_sub(distance), ml);
            }
            cursor = cursor.wrapping_add(ll);
            pos = match_pos;
        } else {
            if ll > 0 {
                if ll <= 32 {
                    let dst = &mut out[..match_pos as usize];
                    copy_slice_bytes(dst, pos, lits, cursor, ll);
                } else {
                    rt::bytes::buf_copy(out, pos, lits, cursor, ll);
                }
                cursor = cursor.wrapping_add(ll);
                pos = match_pos;
            }
            if distance >= ml {
                if ml <= 32 {
                    let dst = &mut out[..pos.wrapping_add(ml) as usize];
                    copy_within_bytes(dst, pos, pos.wrapping_sub(distance), ml);
                } else {
                    rt::bytes::buf_copy_within(out, pos, pos.wrapping_sub(distance), ml);
                }
            } else {
                copy_match_overlap(out, pos, distance, ml);
            }
        }
    } else {
        if ll > 0 {
            rt::bytes::buf_copy(out, pos, lits, cursor, ll);
            cursor = cursor.wrapping_add(ll);
            pos = match_pos;
        }
        let s0_wrap: u64 = ctx.wrap_end.wrapping_add(pos).wrapping_sub(distance);
        let tail_avail: u64 = ctx.wrap_end.wrapping_sub(s0_wrap);
        if ml <= tail_avail {
            rt::bytes::buf_copy_within(out, pos, s0_wrap, ml);
        } else {
            rt::bytes::buf_copy_within(out, pos, s0_wrap, tail_avail);
            let rem: u64 = ml.wrapping_sub(tail_avail);
            let dst_rem: u64 = pos.wrapping_add(tail_avail);
            if distance >= ml {
                rt::bytes::buf_copy_within(out, dst_rem, 0, rem);
            } else {
                let s = &mut out[..dst_rem.wrapping_add(rem) as usize];
                for k in 0u64..rem {
                    s[dst_rem.wrapping_add(k) as usize] = s[k as usize];
                }
            }
        }
    }
    Ok(SeqResult {
        cursor,
        pos: pos.wrapping_add(ml),
        r0,
        r1,
        r2,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastRunState {
    pub(crate) i: u64,
    pub(crate) ls: u64,
    pub(crate) os: u64,
    pub(crate) ms: u64,
    pub(crate) ptr: u64,
    pub(crate) bc: u64,
    pub(crate) cursor: u64,
    pub(crate) pos: u64,
    pub(crate) r0: u64,
    pub(crate) r1: u64,
    pub(crate) r2: u64,
}

/// Out-of-line helper for the `<= 60` per-60-MiB-file sequences whose match straddles `wrap_end`,
/// keeping the 4 vectorized/scalar straddle loops completely out of `run_seqs_fast`'s register allocator.
pub(crate) fn run_seq_straddle_one(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    count: u64,
    ctx: SeqCtx<'_>,
    exact_cap: bool,
    st: &mut FastRunState,
    out: &mut Vec<u8>,
) -> Result<bool, Error> {
    if st.i >= count.wrapping_sub(1)
        || (tables.len() as u64) < SEQ_TABLES_LEN
        || stream.len() < 8
        || st.ptr > (stream.len() as u64).wrapping_sub(8)
    {
        return Ok(false);
    }
    let mut br: RevBits = RevBits {
        bits: load_u64_le(stream, st.ptr),
        ptr: st.ptr,
        bc: st.bc,
    };
    let le: u64 = tables[(st.ls & 511) as usize];
    let oe: u64 = tables[SEQ_OF_OFF.wrapping_add((st.os & 255)) as usize];
    let me: u64 = tables[SEQ_ML_OFF.wrapping_add((st.ms & 511)) as usize];
    let o_eb: u64 = (oe >> 32u64) & 31;
    let off_value: u64 = (oe & 0xffff_ffff)
        .wrapping_add((if o_eb >= 2 { 3 } else { 0 }))
        .wrapping_add(rev_read_checked(stream, &mut br, o_eb)?);
    let ml: u64 =
        (me & 0xffff_ffff).wrapping_add(rev_read_checked(stream, &mut br, (me >> 32u64) & 31)?);
    let ll: u64 =
        (le & 0xffff_ffff).wrapping_add(rev_read_checked(stream, &mut br, (le >> 32u64) & 31)?);
    let sr: SeqResult = exec_seq_checked(
        lits, ll, ml, off_value, ctx, exact_cap, st.cursor, st.pos, st.r0, st.r1, st.r2, out,
    )?;
    st.cursor = sr.cursor;
    st.pos = sr.pos;
    st.r0 = sr.r0;
    st.r1 = sr.r1;
    st.r2 = sr.r2;
    st.ls =
        ((le >> 48u64) & 511).wrapping_add(rev_read_checked(stream, &mut br, (le >> 40u64) & 15)?);
    st.ms =
        ((me >> 48u64) & 511).wrapping_add(rev_read_checked(stream, &mut br, (me >> 40u64) & 15)?);
    st.os =
        ((oe >> 48u64) & 255).wrapping_add(rev_read_checked(stream, &mut br, (oe >> 40u64) & 15)?);
    st.ptr = br.ptr;
    st.bc = br.bc;
    st.i = st.i.wrapping_add(1);
    Ok(true)
}

/// The first vector may write past the literals into the match's slot.
/// Reborrowing `dst[0..dlen]` in the fast loops keeps the checked slice
/// length visible through the inline copies.
#[inline]
pub(crate) fn copy_fast_literals(lits: &[u8], cursor: u64, ll: u64, dst: &mut [u8], pos: u64) {
    assert!(
        lits.len() >= 47
            && cursor <= (lits.len() as u64).wrapping_sub(47)
            && dst.len() >= 16
            && pos <= (dst.len() as u64).wrapping_sub(16)
    );
    let llim = (lits.len() as u64).wrapping_sub(47);
    let dcap16 = (dst.len() as u64).wrapping_sub(16);
    U8x16::load(lits, cursor as usize).store(dst, pos as usize);
    let mut lc: u64 = 16;
    while lc < ll {
        let clc = cursor.wrapping_add(lc);
        let plc = pos.wrapping_add(lc);
        if clc > llim || plc > dcap16 {
            break;
        }
        U8x16::load(lits, clc as usize).store(dst, plc as usize);
        lc = lc.wrapping_add(16);
    }
}

/// At distances 1..15 the first vector repeats the match seed.
/// The short path unrolls at most three stores; longer matches advance in a loop.
#[inline]
pub(crate) fn repeat_match_seed(seed: U8x16, row: u64) -> U8x16 {
    seed.swizzle(U8x16::load(&OVERLAP_IDX0, row as usize))
}

/// Loads `N` bytes at `AT` and stores them. The blocks may overlap.
#[inline(always)]
fn move_block<const AT: usize, const N: usize>(
    from: &[std::cell::Cell<u8>; 48],
    to: &[std::cell::Cell<u8>; 48],
) {
    let v: [u8; N] = std::array::from_fn(|i| from[AT + i].get());
    for i in 0..N {
        to[AT + i].set(v[i]);
    }
}

/// No length extra bits: ML <= 34. Both positions have 48 bytes of slack.
#[inline]
pub(crate) fn copy_short_match(dst: &mut [u8], match_pos: u64, s0: u64, distance: u64, ml: u64) {
    let cells = std::cell::Cell::from_mut(&mut *dst).as_slice_of_cells();
    let at = |p: u64| {
        cells[p as usize..]
            .first_chunk::<48>()
            .expect("48 bytes of slack")
    };
    let (from, to) = (at(s0), at(match_pos));
    if distance >= 32 {
        move_block::<0, 32>(from, to);
        if ml > 32 {
            move_block::<32, 16>(from, to);
        }
    } else if distance >= 16 {
        move_block::<0, 16>(from, to);
        move_block::<16, 16>(from, to);
        if ml > 32 {
            move_block::<32, 16>(from, to);
        }
    } else {
        let row = (distance & 15) << 4;
        let v0 = repeat_match_seed(U8x16::load(dst, s0 as usize), row);
        v0.store(dst, match_pos as usize);
        if ml > 16 {
            let step: U8x16 = U8x16::load(&OVERLAP_STEP16, row as usize);
            let v1: U8x16 = v0.swizzle(step);
            v1.store(dst, match_pos.wrapping_add(16) as usize);
            if ml > 32 {
                let v2: U8x16 = v1.swizzle(step);
                v2.store(dst, match_pos.wrapping_add(32) as usize);
            }
        }
    }
}

/// The general path can extend a match past the first 64 bytes. A 16-byte
/// stride keeps each load behind the preceding store for distances 16..31.
#[inline]
pub(crate) fn copy_variable_match(dst: &mut [u8], match_pos: u64, s0: u64, distance: u64, ml: u64) {
    assert!(
        dst.len() >= 64
            && match_pos <= (dst.len() as u64).wrapping_sub(64)
            && s0 <= (dst.len() as u64).wrapping_sub(64)
    );
    let dcap16 = (dst.len() as u64).wrapping_sub(16);
    let dcap32 = (dst.len() as u64).wrapping_sub(32);
    if distance >= 16 {
        U8x16::load(dst, s0 as usize).store(dst, match_pos as usize);
        U8x16::load(dst, s0.wrapping_add(16) as usize)
            .store(dst, match_pos.wrapping_add(16) as usize);
        if ml > 32 {
            U8x16::load(dst, s0.wrapping_add(32) as usize)
                .store(dst, match_pos.wrapping_add(32) as usize);
            U8x16::load(dst, s0.wrapping_add(48) as usize)
                .store(dst, match_pos.wrapping_add(48) as usize);
            if ml > 64 {
                let mut mc: u64 = 64;
                while mc < ml {
                    let sm0: u64 = s0.wrapping_add(mc);
                    let dm0: u64 = match_pos.wrapping_add(mc);
                    if sm0 > dcap32 || dm0 > dcap32 {
                        break;
                    }
                    U8x16::load(dst, sm0 as usize).store(dst, dm0 as usize);
                    U8x16::load(dst, sm0.wrapping_add(16) as usize)
                        .store(dst, dm0.wrapping_add(16) as usize);
                    mc = mc.wrapping_add(32);
                }
            }
        }
    } else {
        let row = (distance & 15) << 4;
        let mut v = repeat_match_seed(U8x16::load(dst, s0 as usize), row);
        v.store(dst, match_pos as usize);
        if ml > 16 {
            let step: U8x16 = U8x16::load(&OVERLAP_STEP16, row as usize);
            let mut mc: u64 = 16;
            while mc < ml {
                let dmc: u64 = match_pos.wrapping_add(mc);
                if dmc > dcap16 {
                    break;
                }
                v = v.swizzle(step);
                v.store(dst, dmc as usize);
                mc = mc.wrapping_add(16);
            }
        }
    }
}

/// Find the contiguous match source before committing the sequence. Dictionary
/// references and matches crossing the ring boundary need the checked path.
#[inline]
pub(crate) fn match_source(
    ctx: SeqCtx<'_>,
    dict_active: bool,
    match_pos: u64,
    distance: u64,
    ml: u64,
) -> Result<Option<u64>, Error> {
    if distance == 0 {
        return Err(Error::Corrupt);
    }
    let contiguous = match_pos.wrapping_sub(ctx.frame_start);
    if distance <= ctx.window && distance <= contiguous {
        return Ok(Some(match_pos.wrapping_sub(distance)));
    }
    if dict_active {
        return Ok(None);
    }
    if distance > ctx.window || ctx.wrap_end <= ctx.window {
        return Err(Error::Corrupt);
    }
    let src = ctx.wrap_end.wrapping_add(contiguous).wrapping_sub(distance);
    if ml > ctx.wrap_end.wrapping_sub(src) {
        return Ok(None);
    }
    Ok(Some(src))
}

/// Consume FSE state transitions in LL, ML, OF order after the extra bits.
/// Mask off bit 63, which marks entries that need the slow path.
#[inline]
pub(crate) fn advance_seq_states(
    le: u64,
    me: u64,
    oe: u64,
    bits: u64,
    consumed: u64,
    ls: &mut u64,
    ms: &mut u64,
    os: &mut u64,
) -> u64 {
    let l_nb = (le >> 40) & 15;
    let m_nb = (me >> 40) & 15;
    let o_nb = (oe >> 40) & 15;
    let bc4 = consumed.wrapping_add(l_nb);
    let bc5 = bc4.wrapping_add(m_nb);
    let bc6 = bc5.wrapping_add(o_nb);
    *ls = ((le >> 48) & 511).wrapping_add(
        ((bits >> (64u64.wrapping_sub(bc4) & 63)) & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
    );
    *ms = ((me >> 48) & 511).wrapping_add(
        ((bits >> (64u64.wrapping_sub(bc5) & 63)) & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
    );
    *os = ((oe >> 48) & 255).wrapping_add(
        ((bits >> (64u64.wrapping_sub(bc6) & 63)) & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
    );
    bc6
}

/// Out-of-line literal copy for `ll > 64` inside the non-wrapping long branch.
#[cold]
pub(crate) fn copy_lits_cold(lits: &[u8], cursor: u64, ll: u64, dst: &mut [u8], pos: u64) {
    let llen: u64 = lits.len() as u64;
    let dlen: u64 = dst.len() as u64;
    if llen < 47 || cursor > llen.wrapping_sub(47) || dlen < 32 || pos > dlen.wrapping_sub(32) {
        return;
    }
    let llim32: u64 = llen.wrapping_sub(47);
    let dcap32: u64 = dlen.wrapping_sub(32);
    let dcap16: u64 = dlen.wrapping_sub(16);
    let mut lc: u64 = 0;
    while lc < ll {
        let clc: u64 = cursor.wrapping_add(lc);
        let plc: u64 = pos.wrapping_add(lc);
        if clc > llim32 || plc > dcap32 {
            break;
        }
        U8x32::load(lits, clc as usize).store(dst, plc as usize);
        lc = lc.wrapping_add(32);
    }
    while lc < ll {
        let clc: u64 = cursor.wrapping_add(lc);
        let plc: u64 = pos.wrapping_add(lc);
        if clc > llen.wrapping_sub(16) || plc > dcap16 {
            break;
        }
        U8x16::load(lits, clc as usize).store(dst, plc as usize);
        lc = lc.wrapping_add(16);
    }
}

/// Out-of-line match copy for `ml > 64` or `distance < 16` inside the non-wrapping long branch.
/// Preconditions (enforced as no-op returns for standalone callers): `dst.len >= 128`,
/// `s0 < match_pos`, `match_pos - s0 == distance`, and `end_d = match_pos + ml <= dst.len - 16`.
#[cold]
pub(crate) fn copy_match_cold(dst: &mut [u8], match_pos: u64, s0: u64, distance: u64, ml: u64) {
    let dlen: u64 = dst.len() as u64;
    if dlen < 128
        || match_pos > dlen.wrapping_sub(64)
        || s0 >= match_pos
        || distance == 0
        || match_pos.wrapping_sub(s0) != distance
        || ml == 0
    {
        return;
    }
    let dcap128: u64 = dlen.wrapping_sub(128);
    let dcap64: u64 = dlen.wrapping_sub(64);
    let dcap32: u64 = dlen.wrapping_sub(32);
    let dcap16: u64 = dlen.wrapping_sub(16);
    let mut sm: u64 = s0;
    let mut dm: u64 = match_pos;
    let end_d: u64 = match_pos.wrapping_add(ml);
    if end_d < match_pos || end_d > dlen.wrapping_sub(16) {
        return;
    }
    if distance >= 128 {
        while dm < end_d && dm <= dcap128 && sm <= dcap128 {
            let w0_: &[_; 128] = rt::window(dst, sm);
            let v0: U8x32 = U8x32::load(w0_, 0);
            let v1: U8x32 = U8x32::load(w0_, 32);
            let v2: U8x32 = U8x32::load(w0_, 64);
            let v3: U8x32 = U8x32::load(w0_, 96);
            v0.store(dst, dm as usize);
            v1.store(dst, dm.wrapping_add(32) as usize);
            v2.store(dst, dm.wrapping_add(64) as usize);
            v3.store(dst, dm.wrapping_add(96) as usize);
            sm = sm.wrapping_add(128);
            dm = dm.wrapping_add(128);
        }
        while dm < end_d && dm <= dcap32 && sm <= dcap32 {
            U8x32::load(dst, sm as usize).store(dst, dm as usize);
            sm = sm.wrapping_add(32);
            dm = dm.wrapping_add(32);
        }
        if dm < end_d && dm <= dcap16 && sm <= dcap16 {
            U8x16::load(dst, sm as usize).store(dst, dm as usize);
        }
    } else if distance >= 64 {
        while dm < end_d && dm <= dcap64 && sm <= dcap64 {
            let w1_: &[_; 64] = rt::window(dst, sm);
            let v0: U8x32 = U8x32::load(w1_, 0);
            let v1: U8x32 = U8x32::load(w1_, 32);
            v0.store(dst, dm as usize);
            v1.store(dst, dm.wrapping_add(32) as usize);
            sm = sm.wrapping_add(64);
            dm = dm.wrapping_add(64);
        }
        while dm < end_d && dm <= dcap32 && sm <= dcap32 {
            U8x32::load(dst, sm as usize).store(dst, dm as usize);
            sm = sm.wrapping_add(32);
            dm = dm.wrapping_add(32);
        }
        if dm < end_d && dm <= dcap16 && sm <= dcap16 {
            U8x16::load(dst, sm as usize).store(dst, dm as usize);
        }
    } else if distance >= 32 {
        while dm < end_d && dm <= dcap32 && sm <= dcap32 {
            U8x32::load(dst, sm as usize).store(dst, dm as usize);
            sm = sm.wrapping_add(32);
            dm = dm.wrapping_add(32);
        }
        if dm < end_d && dm <= dcap16 && sm <= dcap16 {
            U8x16::load(dst, sm as usize).store(dst, dm as usize);
        }
    } else if distance >= 16 {
        while dm < end_d && dm <= dcap16 && sm <= dcap16 {
            U8x16::load(dst, sm as usize).store(dst, dm as usize);
            sm = sm.wrapping_add(16);
            dm = dm.wrapping_add(16);
        }
    } else if distance == 1 {
        let v32: U8x32 = U8x32::splat(dst[s0 as usize]);
        while dm < end_d && dm <= dcap32 {
            v32.store(dst, dm as usize);
            dm = dm.wrapping_add(32);
        }
        if dm < end_d && dm <= dcap16 {
            U8x16::splat(dst[s0 as usize]).store(dst, dm as usize);
        }
    } else {
        let row: u64 = (distance & 15) << 4u64;
        let mut v: U8x16 =
            U8x16::load(dst, s0 as usize).swizzle(U8x16::load(&OVERLAP_IDX0, row as usize));
        v.store(dst, dm as usize);
        dm = dm.wrapping_add(16);
        if dm < end_d {
            if distance == 2 || distance == 4 || distance == 8 {
                while dm < end_d && dm <= dcap32 {
                    v.store(dst, dm as usize);
                    v.store(dst, dm.wrapping_add(16) as usize);
                    dm = dm.wrapping_add(32);
                }
                if dm < end_d && dm <= dcap16 {
                    v.store(dst, dm as usize);
                }
            } else {
                let step: U8x16 = U8x16::load(&OVERLAP_STEP16, row as usize);
                while dm < end_d && dm <= dcap16 {
                    v = v.swizzle(step);
                    v.store(dst, dm as usize);
                    dm = dm.wrapping_add(16);
                }
            }
        }
    }
}

/// Out-of-range `FastRunState.bc` sentinel (`> 64`) used by `run_seqs_nowrap_past` to report
/// `Error.Corrupt` without dedicating a return register across the hot inner loop.
pub(crate) const SEQ_CORRUPT_BC: u64 = 255;

/// Checked tail sequence loop (final sequence, short streams, and sequences within 48 B of block end).
pub(crate) fn run_seqs_tail(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    i0: u64,
    count: u64,
    ctx: SeqCtx<'_>,
    exact_cap: bool,
    ls0: u64,
    os0: u64,
    ms0: u64,
    r0_in: u64,
    r1_in: u64,
    r2_in: u64,
    br0: RevBits,
    cursor0: u64,
    pos0: u64,
    out: &mut Vec<u8>,
) -> Result<SeqResult, Error> {
    if (tables.len() as u64) < SEQ_TABLES_LEN {
        return Err(Error::Corrupt);
    }
    let mut i: u64 = i0;
    let mut ls: u64 = ls0;
    let mut os: u64 = os0;
    let mut ms: u64 = ms0;
    let mut r0: u64 = r0_in;
    let mut r1: u64 = r1_in;
    let mut r2: u64 = r2_in;
    let mut br: RevBits = br0;
    let mut cursor: u64 = cursor0;
    let mut pos: u64 = pos0;
    let slen: u64 = stream.len() as u64;
    let llen: u64 = lits.len() as u64;
    let can_fast: bool = ctx.wrap_end == 0
        && ctx.dict_len == 0
        && pos >= ctx.block_start
        && pos >= ctx.frame_start
        && ctx
            .frame_before
            .wrapping_add(pos.wrapping_sub(ctx.block_start))
            == pos.wrapping_sub(ctx.frame_start)
        && slen >= 8
        && llen >= ctx.lit_len
        && llen.wrapping_sub(ctx.lit_len) >= 16;
    while i < count {
        if can_fast && br.bc <= 64 && slen >= 8 && llen >= 16 {
            let out_len_cur: u64 = out.len() as u64;
            if out_len_cur >= 48
                && pos <= ctx.limit
                && pos >= ctx.block_start
                && pos.wrapping_sub(ctx.block_start) <= ctx.block_limit
            {
                let room_b: u64 = ctx
                    .block_limit
                    .wrapping_sub(pos.wrapping_sub(ctx.block_start));
                let room_l: u64 = ctx.limit.wrapping_sub(pos);
                let max_room: u64 = if room_b < room_l { room_b } else { room_l };
                if pos <= out_len_cur.wrapping_sub(48)
                    && max_room <= out_len_cur.wrapping_sub(48).wrapping_sub(pos)
                {
                    let slim: u64 = slen.wrapping_sub(8);
                    let lcap16: u64 = llen.wrapping_sub(16);
                    let max_pos: u64 = pos.wrapping_add(max_room);
                    let fstart: u64 = ctx.frame_start;
                    let win: u64 = ctx.window;
                    let lit_lim: u64 = ctx.lit_len;
                    let dst = &mut out[..out_len_cur as usize];
                    let dlen: u64 = dst.len() as u64;
                    let dcap32: u64 = dlen.wrapping_sub(32);
                    let dcap16: u64 = dlen.wrapping_sub(16);
                    let mut bits: u64 = br.bits;
                    let mut ptr: u64 = br.ptr;
                    let mut bc: u64 = br.bc;
                    let last_i: u64 = count.wrapping_sub(1);
                    while i < last_i {
                        if ptr > 0 {
                            let skip: u64 = bc >> 3u64;
                            if ptr >= skip {
                                let np: u64 = ptr.wrapping_sub(skip);
                                if np > slim {
                                    break;
                                }
                                ptr = np;
                                bc = bc & 7;
                                bits = load_u64_le(stream, ptr);
                            } else {
                                bc = bc.wrapping_sub((ptr << 3u64));
                                ptr = 0;
                                bits = load_u64_le(stream, 0);
                            }
                        }
                        let le: u64 = tables[(ls & 511) as usize];
                        let me: u64 = tables[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
                        let oe: u64 = tables[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
                        if ((le | me) as i64) < 0 {
                            break;
                        }
                        let o_eb: u64 = (oe >> 32u64) & 31;
                        let l_nb: u64 = (le >> 40u64) & 15;
                        let m_nb: u64 = (me >> 40u64) & 15;
                        let o_nb: u64 = (oe >> 40u64) & 15;
                        let bc1: u64 = bc.wrapping_add(o_eb);
                        let bc6: u64 = bc1.wrapping_add(l_nb).wrapping_add(m_nb).wrapping_add(o_nb);
                        let ll: u64 = le & 15;
                        let ml: u64 = me & 63;
                        if bc6 > 64
                            || cursor > lit_lim
                            || ll > lit_lim.wrapping_sub(cursor)
                            || ll.wrapping_add(ml) > max_pos.wrapping_sub(pos)
                        {
                            break;
                        }
                        let rb1: u64 = 64u64.wrapping_sub(bc1);
                        let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
                            ((bits >> (rb1 & 63)) & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
                        );
                        let match_pos: u64 = pos.wrapping_add(ll);
                        let distance: u64 = if oe as i64 >= 0 {
                            r2 = r1;
                            r1 = r0;
                            r0 = off_v;
                            off_v
                        } else if o_eb == 0 {
                            if ll == 0 {
                                let d: u64 = r1;
                                r1 = r0;
                                r0 = d;
                                d
                            } else {
                                r0
                            }
                        } else {
                            let c: u64 = off_v.wrapping_add((if ll == 0 { 1 } else { 0 }));
                            let d: u64 = if c == 2 {
                                r1
                            } else if c == 3 {
                                r2
                            } else {
                                r0.wrapping_sub(1)
                            };
                            if c >= 3 {
                                r2 = r1;
                            }
                            r1 = r0;
                            r0 = d;
                            d
                        };
                        let avail: u64 = match_pos.wrapping_sub(fstart);
                        let max_d: u64 = if avail < win { avail } else { win };
                        if distance.wrapping_sub(1) >= max_d {
                            return Err(Error::Corrupt);
                        }
                        let s0: u64 = match_pos.wrapping_sub(distance);
                        if cursor > lcap16 || pos > dcap16 || match_pos > dcap32 || s0 > dcap32 {
                            return Err(Error::Corrupt);
                        }
                        U8x16::load(lits, cursor as usize).store(dst, pos as usize);
                        if distance >= 32 {
                            U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
                        } else if distance >= 16 {
                            U8x16::load(dst, s0 as usize).store(dst, match_pos as usize);
                            U8x16::load(dst, s0.wrapping_add(16) as usize)
                                .store(dst, match_pos.wrapping_add(16) as usize);
                        } else {
                            let row: u64 = (distance & 15) << 4u64;
                            let v0: U8x16 = U8x16::load(dst, s0 as usize)
                                .swizzle(U8x16::load(&OVERLAP_IDX0, row as usize));
                            v0.store(dst, match_pos as usize);
                            if ml > 16 {
                                v0.swizzle(U8x16::load(&OVERLAP_STEP16, row as usize))
                                    .store(dst, match_pos.wrapping_add(16) as usize);
                            }
                        }
                        cursor = cursor.wrapping_add(ll);
                        pos = match_pos.wrapping_add(ml);
                        bc = bc6;
                        i = i.wrapping_add(1);
                        let rb4: u64 = rb1.wrapping_sub(l_nb);
                        let rb5: u64 = rb4.wrapping_sub(m_nb);
                        let rb6: u64 = rb5.wrapping_sub(o_nb);
                        ls = (le >> 48u64).wrapping_add(
                            ((bits >> (rb4 & 63)) & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
                        );
                        ms = (me >> 48u64).wrapping_add(
                            ((bits >> (rb5 & 63)) & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
                        );
                        os = (oe >> 48u64).wrapping_add(
                            ((bits >> (rb6 & 63)) & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
                        );
                    }
                    if i == last_i && ptr == 0 {
                        let le: u64 = tables[(ls & 511) as usize];
                        let me: u64 = tables[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
                        let oe: u64 = tables[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
                        if (le | me) as i64 >= 0 {
                            let o_eb: u64 = (oe >> 32u64) & 31;
                            let bc1: u64 = bc.wrapping_add(o_eb);
                            let ll: u64 = le & 15;
                            let ml: u64 = me & 63;
                            if bc1 == 64
                                && cursor <= lit_lim
                                && ll <= lit_lim.wrapping_sub(cursor)
                                && ll.wrapping_add(ml) <= max_pos.wrapping_sub(pos)
                            {
                                let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
                                    (bits & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
                                );
                                let match_pos: u64 = pos.wrapping_add(ll);
                                let distance: u64 = if oe as i64 >= 0 {
                                    r2 = r1;
                                    r1 = r0;
                                    r0 = off_v;
                                    off_v
                                } else if o_eb == 0 {
                                    if ll == 0 {
                                        let d: u64 = r1;
                                        r1 = r0;
                                        r0 = d;
                                        d
                                    } else {
                                        r0
                                    }
                                } else {
                                    let c: u64 = off_v.wrapping_add((if ll == 0 { 1 } else { 0 }));
                                    let d: u64 = if c == 2 {
                                        r1
                                    } else if c == 3 {
                                        r2
                                    } else {
                                        r0.wrapping_sub(1)
                                    };
                                    if c >= 3 {
                                        r2 = r1;
                                    }
                                    r1 = r0;
                                    r0 = d;
                                    d
                                };
                                let avail: u64 = match_pos.wrapping_sub(fstart);
                                let max_d: u64 = if avail < win { avail } else { win };
                                if distance.wrapping_sub(1) >= max_d {
                                    return Err(Error::Corrupt);
                                }
                                let s0: u64 = match_pos.wrapping_sub(distance);
                                if cursor > lcap16
                                    || pos > dcap16
                                    || match_pos > dcap32
                                    || s0 > dcap32
                                {
                                    return Err(Error::Corrupt);
                                }
                                U8x16::load(lits, cursor as usize).store(dst, pos as usize);
                                if distance >= 32 {
                                    U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
                                } else if distance >= 16 {
                                    U8x16::load(dst, s0 as usize).store(dst, match_pos as usize);
                                    U8x16::load(dst, s0.wrapping_add(16) as usize)
                                        .store(dst, match_pos.wrapping_add(16) as usize);
                                } else {
                                    let row: u64 = (distance & 15) << 4u64;
                                    let v0: U8x16 = U8x16::load(dst, s0 as usize)
                                        .swizzle(U8x16::load(&OVERLAP_IDX0, row as usize));
                                    v0.store(dst, match_pos as usize);
                                    if ml > 16 {
                                        v0.swizzle(U8x16::load(&OVERLAP_STEP16, row as usize))
                                            .store(dst, match_pos.wrapping_add(16) as usize);
                                    }
                                }
                                return Ok(SeqResult {
                                    cursor: cursor.wrapping_add(ll),
                                    pos: match_pos.wrapping_add(ml),
                                    r0,
                                    r1,
                                    r2,
                                });
                            }
                        }
                    }
                    os = os & 255;
                    br.bits = bits;
                    br.ptr = ptr;
                    br.bc = bc;
                    if i >= count {
                        break;
                    }
                }
            }
        } else if ctx.dict_len >= 32
            && ctx.wrap_end == 0
            && slen >= 8
            && br.ptr <= slen.wrapping_sub(8)
        {
            let mut st: FastRunState = FastRunState {
                i,
                ls,
                os,
                ms,
                ptr: br.ptr,
                bc: br.bc,
                cursor,
                pos,
                r0,
                r1,
                r2,
            };
            run_seqs_tail_dict_fast(stream, lits, tables, count, ctx, &mut st, out)?;
            if st.i != i || st.ptr != br.ptr || st.bc != br.bc {
                i = st.i;
                ls = st.ls;
                os = st.os;
                ms = st.ms;
                cursor = st.cursor;
                pos = st.pos;
                r0 = st.r0;
                r1 = st.r1;
                r2 = st.r2;
                if st.ptr <= slen.wrapping_sub(8) {
                    br = RevBits {
                        bits: load_u64_le(stream, st.ptr),
                        ptr: st.ptr,
                        bc: st.bc,
                    };
                }
                if i >= count {
                    break;
                }
            }
        }
        let le: u64 = tables[(ls & 511) as usize];
        let oe: u64 = tables[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
        let me: u64 = tables[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
        let o_eb: u64 = (oe >> 32u64) & 31;
        let off_value: u64 = (oe & 0xffff_ffff)
            .wrapping_add((if o_eb >= 2 { 3 } else { 0 }))
            .wrapping_add(rev_read_checked(stream, &mut br, o_eb)?);
        let ml: u64 =
            (me & 0xffff_ffff).wrapping_add(rev_read_checked(stream, &mut br, (me >> 32u64) & 31)?);
        let ll: u64 =
            (le & 0xffff_ffff).wrapping_add(rev_read_checked(stream, &mut br, (le >> 32u64) & 31)?);
        let sr = exec_seq_checked(
            lits, ll, ml, off_value, ctx, exact_cap, cursor, pos, r0, r1, r2, out,
        )?;
        cursor = sr.cursor;
        pos = sr.pos;
        r0 = sr.r0;
        r1 = sr.r1;
        r2 = sr.r2;
        i = i.wrapping_add(1);
        if i < count {
            ls = ((le >> 48u64) & 511).wrapping_add(rev_read_checked(
                stream,
                &mut br,
                (le >> 40u64) & 15,
            )?);
            ms = ((me >> 48u64) & 511).wrapping_add(rev_read_checked(
                stream,
                &mut br,
                (me >> 40u64) & 15,
            )?);
            os = ((oe >> 48u64) & 255).wrapping_add(rev_read_checked(
                stream,
                &mut br,
                (oe >> 40u64) & 15,
            )?);
        }
    }
    if br.ptr != 0 || br.bc != 64 {
        return Err(Error::Corrupt);
    }
    Ok(SeqResult {
        cursor,
        pos,
        r0,
        r1,
        r2,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CompressedBlockHdr {
    pub(crate) lit_span: LitSpan,
    pub(crate) at: u64,
    pub(crate) count: u64,
    pub(crate) use_dict_seq: bool,
}

/// Decodes a compressed block's literals into `frame.lits` (or returns a raw span) and updates
/// sequence tables under `lit_limit`, without touching the decoded output buffer.
#[inline]
pub(crate) fn parse_compressed_block_hdr(
    input: &[u8],
    block_limit: u64,
    lit_limit: u64,
    dict_huff: &[u16],
    dict_seq: &[u64],
    frame: &mut FrameState,
) -> Result<CompressedBlockHdr, Error> {
    let mut at: u64 = 0;
    let lit_span: LitSpan =
        if (frame.dict_mask & 1) != 0 && !input.is_empty() && (input[0] & 3) == 3 {
            literals_repeat_dict(
                input,
                &mut at,
                block_limit,
                lit_limit,
                dict_huff,
                &mut frame.huff,
                &mut frame.lits,
                &mut frame.dict_mask,
            )?
        } else {
            if (frame.dict_mask & 1) != 0 && !input.is_empty() && (input[0] & 3) == 2 {
                frame.dict_mask = frame.dict_mask & 14;
            }
            literals(
                input,
                &mut at,
                block_limit,
                lit_limit,
                &mut frame.huff,
                &mut frame.lits,
            )?
        };
    let first: u64 = take(input, &mut at, 1)?;
    let mut count: u64 = first;
    if first >= 128 && first < 255 {
        count = ((first - 128) << 8) + take(input, &mut at, 1)?;
    }
    if first == 255 {
        count = take(input, &mut at, 2)? + 0x7f00;
    }
    let mut use_dict_seq: bool = false;
    if count > 0 {
        let modes: u64 = take(input, &mut at, 1)?;
        if (modes & 3) != 0 {
            return Err(Error::Corrupt);
        }
        let dm_seq: u8 = frame.dict_mask & 14;
        if dm_seq == 14 && modes == 252 {
            if matches!(frame.ll.state, SeqTableState::Empty)
                || matches!(frame.of.state, SeqTableState::Empty)
                || matches!(frame.ml.state, SeqTableState::Empty)
            {
                return Err(Error::Corrupt);
            }
            use_dict_seq = true;
        } else {
            let ll_m: u64 = modes >> 6u64;
            let of_m: u64 = (modes >> 4u64) & 3;
            let ml_m: u64 = (modes >> 2u64) & 3;
            if dm_seq != 0 {
                {
                    let ll_log = frame.ll.log;
                    let of_log = frame.of.log;
                    let ml_log = frame.ml.log;
                    materialize_dict_seq_tables(
                        ll_m,
                        of_m,
                        ml_m,
                        ll_log,
                        of_log,
                        ml_log,
                        dict_seq,
                        &mut frame.seq_rows,
                        &mut frame.dict_mask,
                    )
                }?;
            }
            sequence_table(input, &mut at, ll_m, 0, &mut frame.ll, &mut frame.seq_rows)?;
            sequence_table(input, &mut at, of_m, 1, &mut frame.of, &mut frame.seq_rows)?;
            sequence_table(input, &mut at, ml_m, 2, &mut frame.ml, &mut frame.seq_rows)?;
        }
    }
    Ok(CompressedBlockHdr {
        lit_span,
        at,
        count,
        use_dict_seq,
    })
}

/// Executes sequences and tail literals for a parsed compressed block using only `out[out_len..]`
/// and `frame.r0`/`r1`/`r2` (plus idempotent padding in `frame.lits`).
#[inline]
pub(crate) fn run_compressed_block_body(
    input: &[u8],
    hdr: CompressedBlockHdr,
    block_limit: u64,
    limit: u64,
    alloc_cap: u64,
    dict: &[u8],
    dict_seq: &[u64],
    frame_before: u64,
    exact_cap: bool,
    frame: &mut FrameState,
    out: &mut Vec<u8>,
    out_len: &mut u64,
) -> Result<(), Error> {
    let block_start: u64 = *out_len;
    let lit_span: LitSpan = hdr.lit_span;
    let at: u64 = hdr.at;
    let count: u64 = hdr.count;
    let use_dict_seq: bool = hdr.use_dict_seq;
    let mut cursor: u64 = 0;
    if count > 0 {
        let stream = &input[at as usize..input.len()];
        let mut br: RevBits = rev_init(stream)?;
        let mut ls: u64 = rev_read_checked(stream, &mut br, frame.ll.log)?;
        let mut os: u64 = rev_read_checked(stream, &mut br, frame.of.log)?;
        let mut ms: u64 = rev_read_checked(stream, &mut br, frame.ml.log)?;
        let lits = if lit_span.is_raw {
            if lit_span.start + lit_span.len + 32 <= input.len() as u64 {
                &input[lit_span.start as usize..(lit_span.start + lit_span.len + 32) as usize]
            } else {
                ensure_lits(&mut frame.lits, lit_span.len);
                if lit_span.len > 0 {
                    rt::bytes::buf_copy(&mut frame.lits, 0, input, lit_span.start, lit_span.len);
                }
                &frame.lits[..(lit_span.len + 32) as usize]
            }
        } else {
            ensure_lits(&mut frame.lits, lit_span.len);
            &frame.lits[..(lit_span.len + 32) as usize]
        };
        let tables = if use_dict_seq {
            dict_seq
        } else {
            &frame.seq_rows[..frame.seq_rows.len()]
        };
        if (tables.len() as u64) < SEQ_TABLES_LEN {
            return Err(Error::Corrupt);
        }
        let cap_lim: u64 = max_u64(
            if alloc_cap > limit { alloc_cap } else { limit },
            frame.wrap_end,
        );
        let ctx = SeqCtx {
            block_start,
            block_limit,
            frame_start: frame.start,
            window: frame.window,
            wrap_end: frame.wrap_end,
            lit_len: lit_span.len,
            limit,
            alloc_cap: cap_lim,
            dict,
            dict_len: dict.len() as u64,
            frame_before,
        };
        let mut i: u64 = 0;
        if stream.len() >= 16 && count > 1 && br.ptr >= 9 {
            if count >= 16 && input.len() >= 64 {
                let block_room: u64 = min_u64(block_limit, limit - *out_len);
                if (out.len() as u64)
                    < max_u64(*out_len + block_room, frame.wrap_end) + min_u64(OUT_SLACK, cap_lim)
                {
                    ensure_out(out, *out_len, block_room, limit, cap_lim, exact_cap)?;
                }
            }
            let mut st: FastRunState = FastRunState {
                i: 0,
                ls,
                os,
                ms,
                ptr: br.ptr,
                bc: br.bc,
                cursor: 0,
                pos: *out_len,
                r0: frame.r0,
                r1: frame.r1,
                r2: frame.r2,
            };
            run_seqs_fast(stream, lits, tables, count, ctx, exact_cap, &mut st, out)?;
            i = st.i;
            ls = st.ls;
            os = st.os;
            ms = st.ms;
            frame.r0 = st.r0;
            frame.r1 = st.r1;
            frame.r2 = st.r2;
            cursor = st.cursor;
            *out_len = st.pos;
            if st.i > 0 {
                if st.ptr > stream.len() as u64 - 8 {
                    return Err(Error::Corrupt);
                }
                br = RevBits {
                    bits: load_u64_le(stream, st.ptr),
                    ptr: st.ptr,
                    bc: st.bc,
                };
            }
        }
        let res: SeqResult = run_seqs_tail(
            stream, lits, tables, i, count, ctx, exact_cap, ls, os, ms, frame.r0, frame.r1,
            frame.r2, br, cursor, *out_len, out,
        )?;
        frame.r0 = res.r0;
        frame.r1 = res.r1;
        frame.r2 = res.r2;
        cursor = res.cursor;
        *out_len = res.pos;
    } else if at != input.len() as u64 {
        return Err(Error::Corrupt);
    }
    let tail_lits: u64 = lit_span.len - cursor;
    if tail_lits > block_limit - (*out_len - block_start) {
        return Err(Error::Corrupt);
    }
    if tail_lits > 0 {
        ensure_out(
            out,
            *out_len,
            tail_lits,
            limit,
            max_u64(alloc_cap, frame.wrap_end),
            exact_cap,
        )?;
        let lits = if lit_span.is_raw {
            &input[lit_span.start as usize..(lit_span.start + lit_span.len) as usize]
        } else {
            &frame.lits[..lit_span.len as usize]
        };
        rt::bytes::buf_copy(out, *out_len, lits, cursor, tail_lits);
        *out_len = *out_len + tail_lits;
    };
    Ok(())
}

pub(crate) fn compressed_block(
    input: &[u8],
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
    let hdr: CompressedBlockHdr = parse_compressed_block_hdr(
        input,
        block_limit,
        limit - *out_len,
        dict_huff,
        dict_seq,
        frame,
    )?;
    run_compressed_block_body(
        input,
        hdr,
        block_limit,
        limit,
        alloc_cap,
        dict,
        dict_seq,
        frame_before,
        exact_cap,
        frame,
        out,
        out_len,
    )
}
