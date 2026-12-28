//! `pkg/zstd/zstd/decode/seq_fast.blood`.
use super::*;

#[inline(always)]
pub(crate) fn run_seqs_nowrap_core(
    stream: &[u8],
    lits: &[u8],
    tbl: &[u64],
    fast_limit: u64,
    dlim_in: u64,
    window: u64,
    check_window: bool,
    st: &mut FastRunState,
    dst: &mut [u8],
) -> bool {
    let dlen: u64 = dst.len() as u64;
    if dlen < 128
        || (dlen as i64) < 128
        || dlen > (1u64 << 60u64)
        || stream.len() < 16
        || stream.len() as u64 > (1u64 << 60u64)
        || lits.len() < 47
        || lits.len() as u64 > (1u64 << 60u64)
        || (tbl.len() as u64) < SEQ_TABLES_LEN
        || dlim_in > dlen.wrapping_sub(128)
    {
        return true;
    }
    let dlim64: u64 = if dlim_in < dlen.wrapping_sub(128) {
        dlim_in
    } else {
        dlen.wrapping_sub(128)
    };
    let slim: u64 = (stream.len() as u64).wrapping_sub(8);
    let llim: u64 = (lits.len() as u64).wrapping_sub(47);
    let dcap64: u64 = dlen.wrapping_sub(64);
    let mut ptr: u64 = st.ptr;
    let mut bc: u64 = st.bc;
    let mut rem: u64 = fast_limit.wrapping_sub(st.i);
    let mut cursor: u64 = st.cursor;
    let mut pos: u64 = st.pos;
    let mut ls: u64 = st.ls;
    let mut os: u64 = st.os;
    let mut ms: u64 = st.ms;
    if st.i >= fast_limit || ptr < 9 || ptr > slim || cursor > llim || pos > dlim64 {
        return true;
    }
    let mut r0: u64 = st.r0;
    let mut r1: u64 = st.r1;
    let mut r2: u64 = st.r2;
    loop {
        // Dominating guard proves stream/lits/dst headroom (match_pos <= dlen - 113, s0 <= dlen - 114) without a batch counter.
        if ptr < 9 || ptr > slim || cursor > llim || pos > dlim64 {
            break;
        }
        let le: u64 = tbl[(ls & 511) as usize];
        let me: u64 = tbl[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
        if (le | me) as i64 >= 0 {
            let oe: u64 = tbl[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
            let bits: u64 = load_u64_le(stream, ptr);
            U8x16::load(lits, cursor as usize).store(dst, pos as usize);
            let ll: u64 = le & 15;
            let ml: u64 = me & 63;
            let match_pos: u64 = pos.wrapping_add(ll);
            cursor = cursor.wrapping_add(ll);
            let o_eb: u64 = (oe >> 32u64) & 31;
            let rb1: u64 = 0u64.wrapping_sub(bc.wrapping_add(o_eb));
            let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
                ((bits >> (rb1 & 63)) & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
            );
            let distance: u64 = if oe as i64 >= 0 {
                r2 = r1;
                r1 = r0;
                r0 = off_v;
                off_v
            } else {
                // fse.blood caps OF symbols at <= 31, so oe < 0 holds off_v in 1..=3.
                resolve_rep_cmov(off_v, ll, &mut r0, &mut r1, &mut r2)
            };
            if distance == 0 || (check_window && distance > window) || distance > match_pos {
                return false;
            }
            let s0: u64 = match_pos.wrapping_sub(distance);
            if distance >= 32 {
                U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
            } else if distance >= 16 {
                U8x16::load(dst, s0 as usize).store(dst, match_pos as usize);
                U8x16::load(dst, s0.wrapping_add(16) as usize)
                    .store(dst, match_pos.wrapping_add(16) as usize);
            } else {
                let row: u64 = (distance & 15) << 4u64;
                let v0: U8x16 =
                    U8x16::load(dst, s0 as usize).swizzle(U8x16::load(&OVERLAP_IDX0, row as usize));
                v0.store(dst, match_pos as usize);
                v0.swizzle(U8x16::load(&OVERLAP_STEP16, row as usize))
                    .store(dst, match_pos.wrapping_add(16) as usize);
            }
            let l_nb: u64 = (le >> 40u64) & 15;
            let m_nb: u64 = (me >> 40u64) & 15;
            let o_nb: u64 = (oe >> 40u64) & 15;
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
            let bc6: u64 = 0u64.wrapping_sub(rb6);
            ptr = ptr.wrapping_sub((bc6 >> 3u64));
            bc = bc6 & 7;
            pos = match_pos.wrapping_add(ml);
            rem = rem.wrapping_sub(1);
            if rem == 0 {
                break;
            }
            continue;
        }
        let bits: u64 = load_u64_le(stream, ptr);
        let oe: u64 = tbl[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
        let o_eb: u64 = (oe >> 32u64) & 31;
        let m_eb: u64 = (me >> 32u64) & 31;
        let l_eb: u64 = (le >> 32u64) & 31;
        let bc1: u64 = bc.wrapping_add(o_eb);
        let bc2: u64 = bc1.wrapping_add(m_eb);
        let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
            ((bits >> (64u64.wrapping_sub(bc1) & 63))
                & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
        );
        let ml: u64 = (me & 0xffff_ffff).wrapping_add(
            ((bits >> (64u64.wrapping_sub(bc2) & 63))
                & 1u64.wrapping_shl(m_eb as u32).wrapping_sub(1)),
        );
        let mut p_cur: u64 = ptr;
        let mut bits_cur: u64 = bits;
        let mut bc_m: u64 = bc2;
        if bc2.wrapping_add(l_eb) > 37 {
            p_cur = ptr.wrapping_sub((bc2 >> 3u64));
            bc_m = bc2 & 7;
            if p_cur < 8 || p_cur > slim {
                break;
            }
            bits_cur = load_u64_le(stream, p_cur);
        }
        let bc3: u64 = bc_m.wrapping_add(l_eb);
        let ll: u64 = (le & 0xffff_ffff).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc3) & 63))
                & 1u64.wrapping_shl(l_eb as u32).wrapping_sub(1)),
        );
        let room_out: u64 = dlim64.wrapping_sub(pos);
        if ll > llim.wrapping_sub(cursor) || ll > room_out || ml > room_out.wrapping_sub(ll) {
            break;
        }
        let match_pos: u64 = pos.wrapping_add(ll);
        if match_pos > dcap64 {
            break;
        }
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
        if distance.wrapping_sub(1) >= (if check_window { window } else { match_pos }) {
            return false;
        }
        let s0: u64 = match_pos.wrapping_sub(distance);
        if match_pos > dcap64 || s0 > dcap64 {
            break;
        }
        let l_nb: u64 = (le >> 40u64) & 15;
        let m_nb: u64 = (me >> 40u64) & 15;
        let o_nb: u64 = (oe >> 40u64) & 15;
        let bc4: u64 = bc3.wrapping_add(l_nb);
        let bc5: u64 = bc4.wrapping_add(m_nb);
        let bc6: u64 = bc5.wrapping_add(o_nb);
        ls = ((le >> 48u64) & 511).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc4) & 63))
                & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
        );
        ms = ((me >> 48u64) & 511).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc5) & 63))
                & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
        );
        os = ((oe >> 48u64) & 255).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc6) & 63))
                & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
        );
        ptr = p_cur.wrapping_sub((bc6 >> 3u64));
        bc = bc6 & 7;
        if ll <= 64 && pos <= dcap64 && cursor <= llim {
            U8x32::load(lits, cursor as usize).store(dst, pos as usize);
            if ll > 32 && cursor.wrapping_add(32) <= (lits.len() as u64).wrapping_sub(32) {
                U8x32::load(lits, cursor.wrapping_add(32) as usize)
                    .store(dst, pos.wrapping_add(32) as usize);
            }
        } else {
            copy_lits_cold(lits, cursor, ll, &mut dst[..dlen as usize], pos);
        }
        if ml <= 128
            && distance >= 32
            && match_pos <= dlen.wrapping_sub(128)
            && s0 <= dlen.wrapping_sub(128)
        {
            U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
            if ml > 32 {
                U8x32::load(dst, s0.wrapping_add(32) as usize)
                    .store(dst, match_pos.wrapping_add(32) as usize);
                if ml > 64 {
                    U8x32::load(dst, s0.wrapping_add(64) as usize)
                        .store(dst, match_pos.wrapping_add(64) as usize);
                    if ml > 96 {
                        U8x32::load(dst, s0.wrapping_add(96) as usize)
                            .store(dst, match_pos.wrapping_add(96) as usize);
                    }
                }
            }
        } else if ml <= 64 && distance >= 16 {
            U8x16::load(dst, s0 as usize).store(dst, match_pos as usize);
            U8x16::load(dst, s0.wrapping_add(16) as usize)
                .store(dst, match_pos.wrapping_add(16) as usize);
            if ml > 32 {
                U8x16::load(dst, s0.wrapping_add(32) as usize)
                    .store(dst, match_pos.wrapping_add(32) as usize);
                U8x16::load(dst, s0.wrapping_add(48) as usize)
                    .store(dst, match_pos.wrapping_add(48) as usize);
            }
        } else {
            copy_match_cold(&mut dst[..dlen as usize], match_pos, s0, distance, ml);
        }
        cursor = cursor.wrapping_add(ll);
        pos = match_pos.wrapping_add(ml);
        rem = rem.wrapping_sub(1);
        if rem == 0 {
            break;
        }
    }
    st.i = fast_limit.wrapping_sub(rem);
    st.ls = ls;
    st.os = os & 255;
    st.ms = ms;
    st.ptr = ptr;
    st.bc = bc;
    st.cursor = cursor;
    st.pos = pos;
    st.r0 = r0;
    st.r1 = r1;
    st.r2 = r2;
    true
}

/// Returns `true` on clean exit or `false` on `Error.Corrupt`.
pub(crate) fn run_seqs_nowrap_in(
    stream: &[u8],
    lits: &[u8],
    tbl: &[u64],
    fast_limit: u64,
    dlim_in: u64,
    st: &mut FastRunState,
    dst: &mut [u8],
) -> bool {
    run_seqs_nowrap_core(stream, lits, tbl, fast_limit, dlim_in, 0, false, st, dst)
}

/// Signals `Error.Corrupt` by storing `SEQ_CORRUPT_BC` into `st.bc`.
pub(crate) fn run_seqs_nowrap_past(
    stream: &[u8],
    lits: &[u8],
    tbl: &[u64],
    fast_limit: u64,
    dlim_in: u64,
    window: u64,
    st: &mut FastRunState,
    dst: &mut [u8],
) {
    if st.pos < window {
        return;
    }
    if !run_seqs_nowrap_core(
        stream, lits, tbl, fast_limit, dlim_in, window, true, st, dst,
    ) {
        st.bc = SEQ_CORRUPT_BC;
    }
}

/// Non-wrapping in-window sequence loop with inline dictionary-match copies (returns true when
/// pausing before consuming sequence bits or committing sequence updates on a dictionary-boundary
/// straddle or last-31-byte dictionary match, after normalizing `st.ptr`/`st.bc`, so the caller
/// can execute one checked sequence and resume without falling back to the wrapping loop).
pub(crate) fn run_seqs_nowrap_dict(
    stream: &[u8],
    lits: &[u8],
    tbl: &[u64],
    dict: &[u8],
    fast_limit: u64,
    dlim_in: u64,
    st: &mut FastRunState,
    dst: &mut [u8],
) -> Result<bool, Error> {
    let dlen: u64 = dst.len() as u64;
    let dict_len: u64 = dict.len() as u64;
    if dlen < 128
        || (dlen as i64) < 128
        || dict_len < 32
        || (dict_len as i64) < 32
        || stream.len() < 16
        || stream.len() as u64 > (1u64 << 60u64)
        || lits.len() < 47
        || lits.len() as u64 > (1u64 << 60u64)
        || (tbl.len() as u64) < SEQ_TABLES_LEN
        || dlim_in > dlen.wrapping_sub(128)
        || st.bc > 64
    {
        return Ok(false);
    }
    let slim: u64 = (stream.len() as u64).wrapping_sub(8);
    let llim: u64 = (lits.len() as u64).wrapping_sub(47);
    let dlim64: u64 = dlim_in;
    let dcap64: u64 = dlen.wrapping_sub(64);
    let dcap32: u64 = dlen.wrapping_sub(32);
    let kcap32: u64 = dict_len.wrapping_sub(32);
    let mut ptr: u64 = st.ptr.wrapping_sub((st.bc >> 3u64));
    let mut bc: u64 = st.bc & 7;
    let mut rem: u64 = fast_limit.wrapping_sub(st.i);
    let mut cursor: u64 = st.cursor;
    let mut pos: u64 = st.pos;
    // Since st.bc <= 64 and slim < 2^60, st.ptr < (st.bc >> 3) wraps ptr >= u64::MAX - 7 > slim.
    if st.i >= fast_limit || ptr > slim || cursor > llim || pos > dlim64 {
        return Ok(false);
    }
    let mut ls: u64 = st.ls;
    let mut os: u64 = st.os;
    let mut ms: u64 = st.ms;
    let mut r0: u64 = st.r0;
    let mut r1: u64 = st.r1;
    let mut r2: u64 = st.r2;
    let mut straddled: bool = false;
    loop {
        let mut hit_long: bool = false;
        let r_p: u64 = if ptr >= 9 {
            ptr.wrapping_sub(1) >> 3u64
        } else {
            0
        };
        let r_l: u64 = (llim.wrapping_sub(cursor) >> 4u64).wrapping_add(1);
        let r_d: u64 = (dlim64.wrapping_sub(pos) >> 6u64).wrapping_add(1);
        let b_orig: u64 = min_u64(min_u64(rem, r_p), min_u64(r_l, r_d));
        let mut b: u64 = b_orig;
        while b > 0 {
            let le: u64 = tbl[(ls & 511) as usize];
            let me: u64 = tbl[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
            let oe: u64 = tbl[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
            if ptr > slim {
                break;
            }
            let bits: u64 = load_u64_le(stream, ptr);
            if ((le | me) as i64) < 0 {
                hit_long = true;
                break;
            }
            let o_eb: u64 = (oe >> 32u64) & 31;
            let ll: u64 = le & 15;
            let ml: u64 = me & 63;
            let bc1: u64 = bc.wrapping_add(o_eb);
            let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc1) & 63))
                    & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
            );
            let match_pos: u64 = pos.wrapping_add(ll);
            if cursor > llim || pos > dlim64 || match_pos > dcap32 {
                return Err(Error::Corrupt);
            }
            let mut nr0: u64 = r0;
            let mut nr1: u64 = r1;
            let mut nr2: u64 = r2;
            let distance: u64 = if oe as i64 >= 0 {
                nr2 = r1;
                nr1 = r0;
                nr0 = off_v;
                off_v
            } else if o_eb == 0 {
                if ll == 0 {
                    nr1 = r0;
                    nr0 = r1;
                    r1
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
                    nr2 = r1;
                }
                nr1 = r0;
                nr0 = d;
                d
            };
            if distance == 0 {
                return Err(Error::Corrupt);
            }
            if distance <= match_pos {
                let s0: u64 = match_pos.wrapping_sub(distance);
                if s0 > dcap32 {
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
            } else {
                let dict_cross: u64 = distance.wrapping_sub(match_pos);
                if dict_cross > dict_len {
                    return Err(Error::Corrupt);
                }
                let src_off: u64 = dict_len.wrapping_sub(dict_cross);
                if ml > dict_cross || src_off > kcap32 {
                    straddled = true;
                    break;
                }
                U8x16::load(lits, cursor as usize).store(dst, pos as usize);
                U8x32::load(dict, src_off as usize).store(dst, match_pos as usize);
            }
            r0 = nr0;
            r1 = nr1;
            r2 = nr2;
            let l_nb: u64 = (le >> 40u64) & 15;
            let m_nb: u64 = (me >> 40u64) & 15;
            let o_nb: u64 = (oe >> 40u64) & 15;
            let bc4: u64 = bc1.wrapping_add(l_nb);
            let bc5: u64 = bc4.wrapping_add(m_nb);
            let bc6: u64 = bc5.wrapping_add(o_nb);
            ls = (le >> 48u64).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc4) & 63))
                    & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
            );
            ms = (me >> 48u64).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc5) & 63))
                    & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
            );
            os = ((oe >> 48u64) & 255).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc6) & 63))
                    & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
            );
            ptr = ptr.wrapping_sub((bc6 >> 3u64));
            bc = bc6 & 7;
            cursor = cursor.wrapping_add(ll);
            pos = match_pos.wrapping_add(ml);
            b = b.wrapping_sub(1);
        }
        rem = rem.wrapping_sub(b_orig.wrapping_sub(b));
        if !hit_long {
            if !straddled
                && b == 0
                && rem > 0
                && ptr >= 9
                && ptr <= slim
                && cursor <= llim
                && pos <= dlim64
            {
                continue;
            }
            break;
        }
        if ptr > slim || cursor > llim || pos > dlim64 {
            break;
        }
        let bits: u64 = load_u64_le(stream, ptr);
        let le: u64 = tbl[(ls & 511) as usize];
        let me: u64 = tbl[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
        let oe: u64 = tbl[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
        let o_eb: u64 = (oe >> 32u64) & 31;
        let m_eb: u64 = (me >> 32u64) & 31;
        let l_eb: u64 = (le >> 32u64) & 31;
        let bc1: u64 = bc.wrapping_add(o_eb);
        let bc2: u64 = bc1.wrapping_add(m_eb);
        let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
            ((bits >> (64u64.wrapping_sub(bc1) & 63))
                & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
        );
        let ml: u64 = (me & 0xffff_ffff).wrapping_add(
            ((bits >> (64u64.wrapping_sub(bc2) & 63))
                & 1u64.wrapping_shl(m_eb as u32).wrapping_sub(1)),
        );
        let mut p_cur: u64 = ptr;
        let mut bits_cur: u64 = bits;
        let mut bc_m: u64 = bc2;
        if bc2.wrapping_add(l_eb) > 37 {
            p_cur = ptr.wrapping_sub((bc2 >> 3u64));
            bc_m = bc2 & 7;
            if p_cur < 8 || p_cur > slim {
                break;
            }
            bits_cur = load_u64_le(stream, p_cur);
        }
        let bc3: u64 = bc_m.wrapping_add(l_eb);
        let ll: u64 = (le & 0xffff_ffff).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc3) & 63))
                & 1u64.wrapping_shl(l_eb as u32).wrapping_sub(1)),
        );
        let room_out: u64 = dlim64.wrapping_sub(pos);
        if ll > llim.wrapping_sub(cursor) || ll > room_out || ml > room_out.wrapping_sub(ll) {
            break;
        }
        let match_pos: u64 = pos.wrapping_add(ll);
        if match_pos > dcap64 {
            break;
        }
        let mut nr0: u64 = r0;
        let mut nr1: u64 = r1;
        let mut nr2: u64 = r2;
        let distance: u64 = if oe as i64 >= 0 {
            nr2 = r1;
            nr1 = r0;
            nr0 = off_v;
            off_v
        } else if o_eb == 0 {
            if ll == 0 {
                nr1 = r0;
                nr0 = r1;
                r1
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
                nr2 = r1;
            }
            nr1 = r0;
            nr0 = d;
            d
        };
        if distance == 0 {
            return Err(Error::Corrupt);
        }
        if distance <= match_pos {
            let s0: u64 = match_pos.wrapping_sub(distance);
            if s0 > dcap64 {
                break;
            }
            if ll <= 64 && pos <= dcap64 && cursor <= llim {
                U8x32::load(lits, cursor as usize).store(dst, pos as usize);
                if ll > 32 && cursor.wrapping_add(32) <= (lits.len() as u64).wrapping_sub(32) {
                    U8x32::load(lits, cursor.wrapping_add(32) as usize)
                        .store(dst, pos.wrapping_add(32) as usize);
                }
            } else {
                copy_lits_cold(lits, cursor, ll, &mut dst[..dlen as usize], pos);
            }
            if ml <= 128
                && distance >= 32
                && match_pos <= dlen.wrapping_sub(128)
                && s0 <= dlen.wrapping_sub(128)
            {
                U8x32::load(dst, s0 as usize).store(dst, match_pos as usize);
                if ml > 32 {
                    U8x32::load(dst, s0.wrapping_add(32) as usize)
                        .store(dst, match_pos.wrapping_add(32) as usize);
                    if ml > 64 {
                        U8x32::load(dst, s0.wrapping_add(64) as usize)
                            .store(dst, match_pos.wrapping_add(64) as usize);
                        if ml > 96 {
                            U8x32::load(dst, s0.wrapping_add(96) as usize)
                                .store(dst, match_pos.wrapping_add(96) as usize);
                        }
                    }
                }
            } else {
                copy_match_cold(&mut dst[..dlen as usize], match_pos, s0, distance, ml);
            }
        } else {
            let dict_cross: u64 = distance.wrapping_sub(match_pos);
            if dict_cross > dict_len {
                return Err(Error::Corrupt);
            }
            let src_off: u64 = dict_len.wrapping_sub(dict_cross);
            if ml > dict_cross
                || ml > 128
                || src_off > dict_len.wrapping_sub(32)
                || (ml > 32
                    && (match_pos > dlen.wrapping_sub(128)
                        || dict_len < 128
                        || src_off > dict_len.wrapping_sub(128)))
            {
                straddled = true;
                break;
            }
            if ll <= 64 && pos <= dcap64 && cursor <= llim {
                U8x32::load(lits, cursor as usize).store(dst, pos as usize);
                if ll > 32 && cursor.wrapping_add(32) <= (lits.len() as u64).wrapping_sub(32) {
                    U8x32::load(lits, cursor.wrapping_add(32) as usize)
                        .store(dst, pos.wrapping_add(32) as usize);
                }
            } else {
                copy_lits_cold(lits, cursor, ll, &mut dst[..dlen as usize], pos);
            }
            U8x32::load(dict, src_off as usize).store(dst, match_pos as usize);
            if ml > 32
                && match_pos <= dlen.wrapping_sub(128)
                && dict_len >= 128
                && src_off <= dict_len.wrapping_sub(128)
            {
                U8x32::load(dict, src_off.wrapping_add(32) as usize)
                    .store(dst, match_pos.wrapping_add(32) as usize);
                if ml > 64 {
                    U8x32::load(dict, src_off.wrapping_add(64) as usize)
                        .store(dst, match_pos.wrapping_add(64) as usize);
                    if ml > 96 {
                        U8x32::load(dict, src_off.wrapping_add(96) as usize)
                            .store(dst, match_pos.wrapping_add(96) as usize);
                    }
                }
            }
        }
        r0 = nr0;
        r1 = nr1;
        r2 = nr2;
        let l_nb: u64 = (le >> 40u64) & 15;
        let m_nb: u64 = (me >> 40u64) & 15;
        let o_nb: u64 = (oe >> 40u64) & 15;
        let bc4: u64 = bc3.wrapping_add(l_nb);
        let bc5: u64 = bc4.wrapping_add(m_nb);
        let bc6: u64 = bc5.wrapping_add(o_nb);
        ls = ((le >> 48u64) & 511).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc4) & 63))
                & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
        );
        ms = ((me >> 48u64) & 511).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc5) & 63))
                & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
        );
        os = ((oe >> 48u64) & 255).wrapping_add(
            ((bits_cur >> (64u64.wrapping_sub(bc6) & 63))
                & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
        );
        ptr = p_cur.wrapping_sub((bc6 >> 3u64));
        bc = bc6 & 7;
        cursor = cursor.wrapping_add(ll);
        pos = match_pos.wrapping_add(ml);
        rem = rem.wrapping_sub(1);
        if rem == 0 || ptr < 9 || ptr > slim || cursor > llim || pos > dlim64 {
            break;
        }
    }
    st.i = fast_limit.wrapping_sub(rem);
    st.ls = ls;
    st.os = os;
    st.ms = ms;
    st.ptr = ptr;
    st.bc = bc;
    st.cursor = cursor;
    st.pos = pos;
    st.r0 = r0;
    st.r1 = r1;
    st.r2 = r2;
    Ok(straddled)
}

/// Runs `run_seqs_nowrap_dict` repeatedly across an in-window non-wrapping block, stepping
/// across any dictionary-boundary straddle with `run_seq_straddle_one` and resuming in place.
pub(crate) fn run_seqs_nowrap_dict_loop(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    count: u64,
    blk_cap: u64,
    phys_end: u64,
    ctx: SeqCtx<'_>,
    exact_cap: bool,
    st: &mut FastRunState,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    if count <= 1 || stream.len() < 16 || lits.len() < 47 || (tables.len() as u64) < SEQ_TABLES_LEN
    {
        return Ok(());
    }
    let frame_start: u64 = ctx.frame_start;
    if ctx.wrap_end != 0
        || ctx.block_start < frame_start
        || ctx.frame_before != ctx.block_start.wrapping_sub(frame_start)
        || st.pos < ctx.block_start
        || st.pos.wrapping_sub(ctx.block_start) > ctx.block_limit
        || blk_cap < ctx.block_start
        || blk_cap.wrapping_sub(ctx.block_start) > ctx.block_limit
        || blk_cap < frame_start
        || blk_cap.wrapping_sub(frame_start) < 48
        || blk_cap > ctx.limit
        || blk_cap.wrapping_sub(frame_start) > ctx.window
        || (lits.len() as u64) < ctx.lit_len
        || st.cursor > ctx.lit_len
        || phys_end < frame_start
        || phys_end.wrapping_sub(frame_start) < 128
        || phys_end > (1u64 << 60u64)
        || ctx.dict_len < 32
        || (ctx.dict.len() as u64) < ctx.dict_len
    {
        return Ok(());
    }
    let fast_limit: u64 = count.wrapping_sub(1);
    let slim: u64 = (stream.len() as u64).wrapping_sub(8);
    let llim: u64 = (lits.len() as u64).wrapping_sub(47);
    let tbl = &tables[..SEQ_TABLES_LEN as usize];
    let rel_cap: u64 = blk_cap.wrapping_sub(frame_start);
    let rel_dlen: u64 = phys_end.wrapping_sub(frame_start);
    let rel_dlim: u64 = if rel_cap.wrapping_sub(48) < rel_dlen.wrapping_sub(128) {
        rel_cap.wrapping_sub(48)
    } else {
        rel_dlen.wrapping_sub(128)
    };
    loop {
        if st.i >= fast_limit
            || st.ptr < 9
            || st.ptr > slim
            || st.cursor > llim
            || st.pos < frame_start
            || st.pos.wrapping_sub(frame_start) > rel_dlim
            || phys_end > out.len() as u64
        {
            break;
        }
        let hit_s: bool = {
            let dst = &mut out[frame_start as usize..phys_end as usize];
            st.pos = st.pos.wrapping_sub(frame_start);
            let s: bool = match run_seqs_nowrap_dict(
                stream,
                lits,
                tbl,
                &ctx.dict[..ctx.dict_len as usize],
                fast_limit,
                rel_dlim,
                st,
                dst,
            ) {
                Ok(v) => v,
                Err(err) => {
                    st.pos = st.pos.wrapping_add(frame_start);
                    return Err(err);
                }
            };
            st.pos = st.pos.wrapping_add(frame_start);
            s
        };
        if !hit_s {
            break;
        }
        if !run_seq_straddle_one(stream, lits, tables, count, ctx, exact_cap, st, out)? {
            break;
        }
    }
    Ok(())
}

/// Non-wrapping fast sequence dispatcher (caller rebases `dst` and `st.pos` by `frame_start`).
/// When `past_window` is false, `blk_cap <= window` so `distance <= match_pos` suffices; when
/// true, `st.pos >= window` so `distance <= window` guarantees `distance <= match_pos`.
/// Each specialized worker batches short sequences (`l_eb == 0`, `m_eb == 0`, `ml <= 32`,
/// including repeat offsets and distances `< 32`) and handles long sequences inline up to 64 B literals and 128 B matches.
pub(crate) fn run_seqs_nowrap(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    fast_limit: u64,
    blk_cap: u64,
    window: u64,
    past_window: bool,
    st: &mut FastRunState,
    dst: &mut [u8],
) -> Result<(), Error> {
    let dlen: u64 = dst.len() as u64;
    if dlen < 128
        || (dlen as i64) < 128
        || blk_cap < 96
        || (!past_window && blk_cap > window)
        || (past_window && st.pos < window)
        || stream.len() < 16
        || stream.len() as u64 > (1u64 << 60u64)
        || lits.len() < 47
        || lits.len() as u64 > (1u64 << 60u64)
        || (tables.len() as u64) < SEQ_TABLES_LEN
        || st.bc > 64
    {
        return Ok(());
    }
    let slim: u64 = (stream.len() as u64).wrapping_sub(8);
    let llim: u64 = (lits.len() as u64).wrapping_sub(47);
    let dlim64: u64 = if blk_cap.wrapping_sub(48) < dlen.wrapping_sub(128) {
        blk_cap.wrapping_sub(48)
    } else {
        dlen.wrapping_sub(128)
    };
    if st.i >= fast_limit || st.ptr < 9 || st.ptr > slim || st.cursor > llim || st.pos > dlim64 {
        return Ok(());
    }
    let ptr: u64 = st.ptr.wrapping_sub((st.bc >> 3u64));
    let bc: u64 = st.bc & 7;
    if ptr < 9 || ptr > slim {
        return Ok(());
    }
    st.ptr = ptr;
    st.bc = bc;
    let tbl = &tables[..SEQ_TABLES_LEN as usize];
    if past_window {
        run_seqs_nowrap_past(stream, lits, tbl, fast_limit, dlim64, window, st, dst);
        if st.bc == SEQ_CORRUPT_BC {
            return Err(Error::Corrupt);
        };
        Ok(())
    } else {
        if !run_seqs_nowrap_in(stream, lits, tbl, fast_limit, dlim64, st, dst) {
            return Err(Error::Corrupt);
        };
        Ok(())
    }
}

pub(crate) fn run_seqs_fast(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    count: u64,
    ctx: SeqCtx<'_>,
    exact_cap: bool,
    st: &mut FastRunState,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let raw_blk_end: u64 = ctx.block_start.wrapping_add(ctx.block_limit);
    let blk_cap: u64 = if ctx.limit < raw_blk_end {
        ctx.limit
    } else {
        raw_blk_end
    };
    let wrap_end: u64 = ctx.wrap_end;
    let hi_end: u64 = if blk_cap >= wrap_end {
        blk_cap
    } else {
        wrap_end
    };
    if count <= 1
        || blk_cap < 96
        || hi_end > (1u64 << 60u64)
        || st.pos < ctx.frame_start
        || stream.len() < 16
        || stream.len() as u64 > (1u64 << 60u64)
        || lits.len() < 47
        || lits.len() as u64 > (1u64 << 60u64)
        || (tables.len() as u64) < SEQ_TABLES_LEN
        || st.bc > 64
    {
        return Ok(());
    }
    let phys_end: u64 = hi_end.wrapping_add(128);
    if (out.len() as u64) < phys_end {
        return Ok(());
    }
    let slim: u64 = (stream.len() as u64).wrapping_sub(8);
    let fast_limit: u64 = count.wrapping_sub(1);
    let llim: u64 = (lits.len() as u64).wrapping_sub(47);
    let dlim64: u64 = blk_cap.wrapping_sub(64);
    let frame_start: u64 = ctx.frame_start;
    let window: u64 = ctx.window;
    let tbl = &tables[..SEQ_TABLES_LEN as usize];
    let dict_active: bool = ctx.dict_len > 0 && ctx.frame_before < window;
    if wrap_end <= window && !dict_active && blk_cap >= frame_start {
        let rel_cap: u64 = blk_cap.wrapping_sub(frame_start);
        let rel_pos: u64 = st.pos.wrapping_sub(frame_start);
        if rel_cap <= window || rel_pos >= window {
            if st.i < fast_limit
                && st.ptr >= 9
                && st.ptr <= slim
                && st.cursor <= llim
                && st.pos <= blk_cap.wrapping_sub(48)
            {
                let dst = &mut out[frame_start as usize..phys_end as usize];
                st.pos = rel_pos;
                run_seqs_nowrap(
                    stream,
                    lits,
                    tbl,
                    fast_limit,
                    rel_cap,
                    window,
                    rel_pos >= window,
                    st,
                    dst,
                )?;
                st.pos = st.pos.wrapping_add(frame_start);
            }
            return Ok(());
        }
    }
    if wrap_end == 0
        && dict_active
        && blk_cap >= frame_start
        && ctx.block_start >= frame_start
        && ctx.frame_before == ctx.block_start.wrapping_sub(frame_start)
        && blk_cap.wrapping_sub(frame_start) <= window
        && ctx.dict_len >= 32
    {
        run_seqs_nowrap_dict_loop(
            stream, lits, tables, count, blk_cap, phys_end, ctx, exact_cap, st, out,
        )?;
        return Ok(());
    }
    loop {
        if st.i >= fast_limit || st.ptr < 24 || st.ptr > slim || st.cursor > llim || st.pos > dlim64
        {
            break;
        }
        let hit_straddle: bool = {
            let dst = &mut out[..phys_end as usize];
            let dlen: u64 = dst.len() as u64;
            let mut straddled: bool = false;
            let mut ptr: u64 = st.ptr.wrapping_sub((st.bc >> 3u64));
            let mut bc: u64 = st.bc & 7;
            if dlen < 128 || (dlen as i64) < 128 || ptr < 24 || ptr > slim {
                break;
            }
            let wlim64: u64 = if dlim64 < dlen.wrapping_sub(128) {
                dlim64
            } else {
                dlen.wrapping_sub(128)
            };
            let dcap64: u64 = dlen.wrapping_sub(64);
            let dcap48: u64 = dlen.wrapping_sub(48);
            let dcap32: u64 = dlen.wrapping_sub(32);
            let mut i: u64 = st.i;
            let mut ls: u64 = st.ls;
            let mut os: u64 = st.os;
            let mut ms: u64 = st.ms;
            let mut cursor: u64 = st.cursor;
            let mut pos: u64 = st.pos;
            let mut rp: u64 = (st.r0 & 0xffff_ffff) | ((st.r1 & 0xffff_ffff) << 32u64);
            let mut rr2: u64 = st.r2 & 0xffff_ffff;
            while i < fast_limit
                && ptr >= 24
                && let Some(word) = stream
                    .get(ptr as usize..)
                    .and_then(|b| b.first_chunk::<8>())
                && let Some(lit) = lits
                    .get(cursor as usize..)
                    .and_then(|b| b.first_chunk::<47>())
                && pos <= wlim64
            {
                let bits: u64 = u64::from_le_bytes(*word);
                let le: u64 = tbl[(ls & 511) as usize];
                let me: u64 = tbl[SEQ_ML_OFF.wrapping_add((ms & 511)) as usize];
                let oe: u64 = tbl[SEQ_OF_OFF.wrapping_add((os & 255)) as usize];
                let o_eb_chk: u64 = (oe >> 32u64) & 31;
                if (((le | me) >> 32u64) & 31) == 0 && o_eb_chk != 1 {
                    let ll: u64 = le & 15;
                    let ml: u64 = me & 63;
                    let o_eb: u64 = o_eb_chk;
                    let rem0: u64 = 64u64.wrapping_sub(bc);
                    let off_value: u64 = (oe & 0xffff_ffff).wrapping_add(
                        ((bits >> (rem0.wrapping_sub(o_eb) & 63))
                            & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
                    );
                    let r0v: u64 = rp & 0xffff_ffff;
                    let r1v: u64 = rp >> 32u64;
                    let is_rep: bool = o_eb == 0;
                    let is_ll0: bool = ll == 0;
                    let d_rep: u64 = if is_ll0 { r1v } else { r0v };
                    let d_exp: u64 = off_value;
                    let distance: u64 = if is_rep { d_rep } else { d_exp };
                    let nr1: u64 = if is_rep {
                        if is_ll0 { r0v } else { r1v }
                    } else {
                        r0v
                    };
                    let nrp: u64 = distance | (nr1 << 32u64);
                    let nrr2: u64 = if is_rep { rr2 } else { r1v };
                    let match_pos = pos.wrapping_add(ll);
                    let Some(s0) = match_source(ctx, dict_active, match_pos, distance, ml)? else {
                        straddled = true;
                        break;
                    };
                    if match_pos > dcap48 || s0 > dcap48 {
                        break;
                    }
                    rp = nrp;
                    rr2 = nrr2;
                    let bc6 = advance_seq_states(
                        le,
                        me,
                        oe,
                        bits,
                        bc.wrapping_add(o_eb),
                        &mut ls,
                        &mut ms,
                        &mut os,
                    );
                    ptr = ptr.wrapping_sub((bc6 >> 3u64));
                    bc = bc6 & 7;
                    U8x16::load(lit, 0).store(dst, pos as usize);
                    copy_short_match(&mut dst[..dlen as usize], match_pos, s0, distance, ml);
                    cursor = cursor.wrapping_add(ll);
                    pos = match_pos.wrapping_add(ml);
                    i = i.wrapping_add(1);
                } else {
                    let o_eb: u64 = (oe >> 32u64) & 31;
                    let m_eb: u64 = (me >> 32u64) & 31;
                    let l_eb: u64 = (le >> 32u64) & 31;
                    let bc1: u64 = bc.wrapping_add(o_eb);
                    let bc2: u64 = bc1.wrapping_add(m_eb);
                    let off_value: u64 = (oe & 0xffff_ffff).wrapping_add(
                        ((bits >> (64u64.wrapping_sub(bc1) & 63))
                            & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
                    );
                    let ml: u64 = (me & 0xffff_ffff).wrapping_add(
                        ((bits >> (64u64.wrapping_sub(bc2) & 63))
                            & 1u64.wrapping_shl(m_eb as u32).wrapping_sub(1)),
                    );
                    let mut p_cur: u64 = ptr;
                    let mut bits_cur: u64 = bits;
                    let mut bc_m: u64 = bc2;
                    if bc2.wrapping_add(l_eb) > 37 {
                        p_cur = ptr.wrapping_sub((bc2 >> 3u64));
                        bc_m = bc2 & 7;
                        if p_cur < 8 || p_cur > slim {
                            break;
                        }
                        bits_cur = load_u64_le(stream, p_cur);
                    }
                    let bc3: u64 = bc_m.wrapping_add(l_eb);
                    let ll: u64 = (le & 0xffff_ffff).wrapping_add(
                        ((bits_cur >> (64u64.wrapping_sub(bc3) & 63))
                            & 1u64.wrapping_shl(l_eb as u32).wrapping_sub(1)),
                    );
                    let room_out: u64 = wlim64.wrapping_sub(pos);
                    if ll > llim.wrapping_sub(cursor)
                        || ll > room_out
                        || ml > room_out.wrapping_sub(ll)
                    {
                        break;
                    }
                    let r0v: u64 = rp & 0xffff_ffff;
                    let r1v: u64 = rp >> 32u64;
                    let mut nr0: u64 = r0v;
                    let mut nr1: u64 = r1v;
                    let mut nr2: u64 = rr2;
                    let distance: u64 = if o_eb > 1 {
                        let d: u64 = off_value;
                        nr2 = r1v;
                        nr1 = r0v;
                        nr0 = d;
                        d
                    } else if o_eb == 0 {
                        let is_ll0: bool = (le & 0xffff_ffff) == 0;
                        let d: u64 = if is_ll0 { r1v } else { r0v };
                        nr1 = if is_ll0 { r0v } else { r1v };
                        nr0 = d;
                        d
                    } else {
                        resolve_rep_cmov(off_value, ll, &mut nr0, &mut nr1, &mut nr2)
                    };
                    let match_pos = pos.wrapping_add(ll);
                    let Some(s0) = match_source(ctx, dict_active, match_pos, distance, ml)? else {
                        straddled = true;
                        break;
                    };
                    if match_pos > dcap64
                        || s0 > dcap64
                        || (ml > 64 && ml.wrapping_sub(1) > dcap32.wrapping_sub(s0))
                    {
                        break;
                    }
                    rp = nr0 | (nr1 << 32u64);
                    rr2 = nr2;
                    let bc6 =
                        advance_seq_states(le, me, oe, bits_cur, bc3, &mut ls, &mut ms, &mut os);
                    ptr = p_cur.wrapping_sub((bc6 >> 3u64));
                    bc = bc6 & 7;
                    copy_fast_literals(lits, cursor, ll, &mut dst[..dlen as usize], pos);
                    copy_variable_match(&mut dst[..dlen as usize], match_pos, s0, distance, ml);
                    cursor = cursor.wrapping_add(ll);
                    pos = match_pos.wrapping_add(ml);
                    i = i.wrapping_add(1);
                }
            }
            st.i = i;
            st.ls = ls;
            st.os = os;
            st.ms = ms;
            st.ptr = ptr;
            st.bc = bc;
            st.cursor = cursor;
            st.pos = pos;
            st.r0 = rp & 0xffff_ffff;
            st.r1 = rp >> 32u64;
            st.r2 = rr2;
            straddled
        };
        if !hit_straddle {
            break;
        }
        if !run_seq_straddle_one(stream, lits, tables, count, ctx, exact_cap, st, out)? {
            break;
        }
    }
    Ok(())
}

/// Fast short-sequence tail loop for non-wrapping dictionary blocks (handles `ptr == 0..8`
/// and the final 48 B without calling `exec_seq_checked` on every sequence, returning before
/// consuming sequence bits or committing sequence updates — after normalizing `st.ptr`/`st.bc`
/// into an equivalent cursor — when a sequence needs long extra bits or straddles the dictionary).
pub(crate) fn run_seqs_tail_dict_fast(
    stream: &[u8],
    lits: &[u8],
    tables: &[u64],
    count: u64,
    ctx: SeqCtx<'_>,
    st: &mut FastRunState,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let slen: u64 = stream.len() as u64;
    let llen: u64 = lits.len() as u64;
    let out_len_cur: u64 = out.len() as u64;
    let dict_len: u64 = ctx.dict_len;
    if (tables.len() as u64) < SEQ_TABLES_LEN
        || slen < 8
        || slen > (1u64 << 60u64)
        || llen < 16
        || llen > (1u64 << 60u64)
        || llen < ctx.lit_len
        || llen.wrapping_sub(ctx.lit_len) < 16
        || out_len_cur < 48
        || out_len_cur > (1u64 << 60u64)
        || dict_len < 32
        || dict_len > (1u64 << 60u64)
        || (ctx.dict.len() as u64) < dict_len
        || ctx.wrap_end != 0
        || st.bc > 64
        || st.i >= count
        || st.pos > ctx.limit
        || st.pos < ctx.block_start
        || st.pos < ctx.frame_start
        || ctx.frame_start > ctx.block_start
        || ctx.frame_before != ctx.block_start.wrapping_sub(ctx.frame_start)
        || st.pos.wrapping_sub(ctx.block_start) > ctx.block_limit
    {
        return Ok(());
    }
    let room_b: u64 = ctx
        .block_limit
        .wrapping_sub(st.pos.wrapping_sub(ctx.block_start));
    let room_l: u64 = ctx.limit.wrapping_sub(st.pos);
    let max_room: u64 = if room_b < room_l { room_b } else { room_l };
    if st.pos > out_len_cur.wrapping_sub(48)
        || max_room > out_len_cur.wrapping_sub(48).wrapping_sub(st.pos)
    {
        return Ok(());
    }
    let slim: u64 = slen.wrapping_sub(8);
    let lcap16: u64 = llen.wrapping_sub(16);
    let kcap32: u64 = dict_len.wrapping_sub(32);
    let max_pos: u64 = st.pos.wrapping_add(max_room);
    let fstart: u64 = ctx.frame_start;
    let win: u64 = ctx.window;
    let lit_lim: u64 = ctx.lit_len;
    let dict_s = ctx.dict;
    let dst = &mut out[..out_len_cur as usize];
    let dlen: u64 = dst.len() as u64;
    let dcap32: u64 = dlen.wrapping_sub(32);
    let dcap16: u64 = dlen.wrapping_sub(16);
    let mut ptr: u64 = st.ptr;
    if ptr > slim {
        return Ok(());
    }
    let mut bits: u64 = load_u64_le(stream, ptr);
    let mut bc: u64 = st.bc;
    let mut i: u64 = st.i;
    let mut ls: u64 = st.ls;
    let mut os: u64 = st.os;
    let mut ms: u64 = st.ms;
    let mut cursor: u64 = st.cursor;
    let mut pos: u64 = st.pos;
    let mut r0: u64 = st.r0;
    let mut r1: u64 = st.r1;
    let mut r2: u64 = st.r2;
    while i < count {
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
        if o_eb > 64u64.wrapping_sub(bc) {
            break;
        }
        let ll: u64 = le & 15;
        let ml: u64 = me & 63;
        let bc1: u64 = bc.wrapping_add(o_eb);
        let off_v: u64 = (oe & 0xffff_ffff).wrapping_add(
            ((bits >> (64u64.wrapping_sub(bc1) & 63))
                & 1u64.wrapping_shl(o_eb as u32).wrapping_sub(1)),
        );
        let is_last: bool = i.wrapping_add(1) == count;
        let l_nb: u64 = if is_last { 0 } else { (le >> 40u64) & 15 };
        let m_nb: u64 = if is_last { 0 } else { (me >> 40u64) & 15 };
        let o_nb: u64 = if is_last { 0 } else { (oe >> 40u64) & 15 };
        let bc6: u64 = bc1.wrapping_add(l_nb).wrapping_add(m_nb).wrapping_add(o_nb);
        if bc6 > 64
            || cursor > lit_lim
            || ll > lit_lim.wrapping_sub(cursor)
            || ll.wrapping_add(ml) > max_pos.wrapping_sub(pos)
        {
            break;
        }
        let match_pos: u64 = pos.wrapping_add(ll);
        let mut nr0: u64 = r0;
        let mut nr1: u64 = r1;
        let mut nr2: u64 = r2;
        let distance: u64 = if oe as i64 >= 0 {
            nr2 = r1;
            nr1 = r0;
            nr0 = off_v;
            off_v
        } else if o_eb == 0 {
            if ll == 0 {
                nr1 = r0;
                nr0 = r1;
                r1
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
                nr2 = r1;
            }
            nr1 = r0;
            nr0 = d;
            d
        };
        if distance == 0 {
            return Err(Error::Corrupt);
        }
        let avail: u64 = match_pos.wrapping_sub(fstart);
        if cursor > lcap16 || pos > dcap16 || match_pos > dcap32 {
            return Err(Error::Corrupt);
        }
        if distance <= avail {
            if distance > win {
                return Err(Error::Corrupt);
            }
            let s0: u64 = match_pos.wrapping_sub(distance);
            if s0 > dcap32 {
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
                let v0: U8x16 =
                    U8x16::load(dst, s0 as usize).swizzle(U8x16::load(&OVERLAP_IDX0, row as usize));
                v0.store(dst, match_pos as usize);
                if ml > 16 {
                    v0.swizzle(U8x16::load(&OVERLAP_STEP16, row as usize))
                        .store(dst, match_pos.wrapping_add(16) as usize);
                }
            }
        } else {
            if avail >= win {
                return Err(Error::Corrupt);
            }
            let dict_cross: u64 = distance.wrapping_sub(avail);
            if dict_cross > dict_len {
                return Err(Error::Corrupt);
            }
            let src_off: u64 = dict_len.wrapping_sub(dict_cross);
            if ml > dict_cross || src_off > kcap32 {
                break;
            }
            U8x16::load(lits, cursor as usize).store(dst, pos as usize);
            U8x32::load(dict_s, src_off as usize).store(dst, match_pos as usize);
        }
        r0 = nr0;
        r1 = nr1;
        r2 = nr2;
        cursor = cursor.wrapping_add(ll);
        pos = match_pos.wrapping_add(ml);
        bc = bc6;
        i = i.wrapping_add(1);
        if !is_last {
            let bc4: u64 = bc1.wrapping_add(l_nb);
            let bc5: u64 = bc4.wrapping_add(m_nb);
            ls = (le >> 48u64).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc4) & 63))
                    & 1u64.wrapping_shl(l_nb as u32).wrapping_sub(1)),
            );
            ms = (me >> 48u64).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc5) & 63))
                    & 1u64.wrapping_shl(m_nb as u32).wrapping_sub(1)),
            );
            os = ((oe >> 48u64) & 255).wrapping_add(
                ((bits >> (64u64.wrapping_sub(bc6) & 63))
                    & 1u64.wrapping_shl(o_nb as u32).wrapping_sub(1)),
            );
        }
    }
    st.i = i;
    st.ls = ls;
    st.os = os;
    st.ms = ms;
    st.ptr = ptr;
    st.bc = bc;
    st.cursor = cursor;
    st.pos = pos;
    st.r0 = r0;
    st.r1 = r1;
    st.r2 = r2;
    Ok(())
}
