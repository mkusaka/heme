use crate::*;

#[cold]
pub fn seek_4_7_mismatch(w: u32, p_at: u64, u: u64, lo: u64, hi: u64, hi_ord: u64) -> u64 {
    let total = (w & 0xff) as u64;
    let hlen = ((w >> 8u32) & 0xff) as u64;
    let start = p_at.wrapping_add(1);
    if (w & 0x8080) == 0
        && total != 0
        && total <= u.wrapping_sub(start)
        && hlen >= 2
        && hlen <= total
    {
        pack_res(lo, hi, 5u64.wrapping_add(hi_ord))
    } else {
        pack_res(lo, hi, 4)
    }
}

/// Tight lower-bound search for 4..7-byte BINARY TEXT keys on pages
/// with `usable >= 620` (so every 1-byte payload length `<= 127` is wholly local).
/// `flags & 2 != 0` selects descending order; `flags & 1` is reserved for callers.
#[inline(always)]
pub fn seek_page_text_bin_4_7(
    page: &[u8],
    first: u64,
    content: u64,
    count: u64,
    tlen: u64,
    t4_64: u64,
    flags: u64,
) -> u64 {
    let u = page.len() as u64;
    if u < 620
        || u > MAX_PAGE_SIZE
        || tlen < 4
        || tlen >= 8
        || first < 8
        || content > u
        || first > content
        || count > (content.wrapping_sub(first) >> 1)
    {
        return pack_res(0, 0, 4);
    }
    let skip = first.wrapping_sub(8);
    let sh = 8u64.wrapping_sub(tlen) << 3u64;
    let t_mask = u64::MAX.wrapping_shl(sh as u32);
    let t_key = (t4_64 & 0xffff_ffff_0000_0000) | (t4_64 & 0xffff_ffff).wrapping_shl(sh as u32);
    let t_st_sh = ((tlen << 1).wrapping_add(13) as u32) << 16u32;
    let flip = if (flags & 2) != 0 { u64::MAX } else { 0 };
    let tk = t_key ^ flip;
    let (mut lo, mut hi, mut hi_ord) = (0u64, count, 2u64);
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1;
        let off = load_u16_be(page, first.wrapping_add(mid << 1)) as u64;
        let p_at = off.wrapping_add(skip);
        if off < content || p_at.wrapping_add(4) > u {
            return pack_res(lo, hi, 4);
        }
        let w = load_u32_le(page, p_at);
        if (w & 0x00ff_8080) != t_st_sh {
            return seek_4_7_mismatch(w, p_at, u, lo, hi, hi_ord);
        }
        let (total, hlen) = ((w & 0xff) as u64, ((w >> 8u32) & 0xff) as u64);
        let start = p_at.wrapping_add(1);
        if total > u.wrapping_sub(start)
            || hlen < 2
            || hlen.wrapping_add(tlen) > total
            || (hlen == 2 && total != 2u64.wrapping_add(tlen))
        {
            return pack_res(lo, hi, 4);
        }
        let voff = start.wrapping_add(hlen);
        let a = if voff.wrapping_add(8) <= u {
            load_u64_be(page, voff) & t_mask
        } else {
            ((load_u32_be(page, voff) as u64) << 32)
                | (load_u32_be(page, voff.wrapping_add(tlen).wrapping_sub(4)) as u64)
                    .wrapping_shl(sh as u32)
        };
        let av = a ^ flip;
        let lt = av < tk;
        let eq = av == tk;
        lo = if lt { mid.wrapping_add(1) } else { lo };
        hi = if lt { hi } else { mid };
        hi_ord = if lt {
            hi_ord
        } else if eq {
            0
        } else {
            1
        };
    }
    pack_res(lo, hi, hi_ord)
}

#[derive(Clone, Copy, Debug)]
pub struct SeekCell {
    pub start: u64,
    pub hlen: u64,
    pub rem: u64,
    pub st: u8,
}

/// Decode and validate one inline 1-byte-varint index cell at `mid`.
/// Callers pass `min_hlen` of 2 or 3 so `start + 1` (and `start + 2` for 3) is in bounds.
#[inline(always)]
pub fn decode_seek_cell(
    page: &[u8],
    first: u64,
    content: u64,
    skip: u64,
    max_local: u64,
    mid: u64,
    min_hlen: u8,
) -> Option<SeekCell> {
    let u = page.len() as u64;
    let off = load_u16_be(page, first.wrapping_add(mid << 1)) as u64;
    let p_at = off.wrapping_add(skip);
    if off < content || p_at.wrapping_add(min_hlen as u64).wrapping_add(1) > u {
        return None;
    }
    let b0 = page[p_at as usize];
    if b0 == 0 || b0 >= 0x80 {
        return None;
    }
    let total = b0 as u64;
    let start = p_at.wrapping_add(1);
    if total > max_local || total > u.wrapping_sub(start) {
        return None;
    }
    let hb = page[start as usize];
    if hb < min_hlen || hb >= 0x80 {
        return None;
    }
    let hlen = hb as u64;
    if hlen > total {
        return None;
    }
    Some(SeekCell {
        start,
        hlen,
        rem: total.wrapping_sub(hlen),
        st: page[start.wrapping_add(1) as usize],
    })
}

#[inline(always)]
pub fn seek_page_valid_bounds(u: u64, first: u64, content: u64, count: u64) -> bool {
    u >= MIN_USABLE_SIZE
        && u <= MAX_PAGE_SIZE
        && first >= 8
        && content <= u
        && first <= content
        && count <= ((content - first) >> 1)
}

#[inline(always)]
pub fn seek_page_text_core(
    page: &[u8],
    target: &[u8],
    meta: u64,
    t0: u64,
    t_tail: u64,
    nocase: bool,
) -> u64 {
    let u = page.len() as u64;
    let count = meta & 0xffff;
    let content = (meta >> 16) & 0xfffff;
    let first = (meta >> 36) & 0xff;
    let desc = ((meta >> 44) & 1) != 0;
    let uniq = !nocase && ((meta >> 52) & 1) != 0;
    if !seek_page_valid_bounds(u, first, content, count) {
        return pack_res(0, count, 4);
    }
    let mut lo = 0u64;
    let mut hi = count;
    let mut hi_ord = 2u64;
    let t_len = target.len() as u64;
    if !nocase && u >= 620 && t_len >= 4 && t_len < 8 {
        let t4_64 = ((load_u32_be(target, 0) as u64) << 32)
            | load_u32_be(target, t_len.wrapping_sub(4)) as u64;
        let fl4 = ((meta >> 52) & 1) | (if desc { 2 } else { 0 });
        let fast_r = seek_page_text_bin_4_7(page, first, content, count, t_len, t4_64, fl4);
        let tag = fast_r >> 32;
        if tag < 5 {
            return fast_r;
        }
        lo = fast_r & 0xffff;
        hi = (fast_r >> 16) & 0xffff;
        hi_ord = tag.wrapping_sub(5);
    }
    let skip = first.wrapping_sub(8);
    let max_local = max_local_1b(u);
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1;
        let Some(cell) = decode_seek_cell(page, first, content, skip, max_local, mid, 2) else {
            return pack_res(lo, hi, 4);
        };
        let SeekCell {
            start,
            hlen,
            rem,
            st,
        } = cell;
        if st >= 13 && (st & 1) == 1 && st < 0x80 {
            let w = (st.wrapping_sub(13) >> 1) as u64;
            if w > rem || (hlen == 2 && w != rem) {
                return pack_res(lo, hi, 4);
            }
            let voff = start.wrapping_add(hlen);
            let raw = if !nocase {
                cmp_page_bin_short(page, voff, w, target, t0, t_tail)
            } else {
                let n: u64 = if w < t_len { w } else { t_len };
                if n >= 8 {
                    let la = swar_ascii_lower(load_u64_be(page, voff));
                    if !has_zero_byte(la) {
                        if la != t0 {
                            if la < t0 {
                                Ordering::Less
                            } else {
                                Ordering::Greater
                            }
                        } else if n <= 16 {
                            let tail_off = n.wrapping_sub(8);
                            let ta =
                                swar_ascii_lower(load_u64_be(page, voff.wrapping_add(tail_off)));
                            if !has_zero_byte(ta) {
                                let tb = if n == t_len {
                                    t_tail
                                } else {
                                    swar_ascii_lower(load_u64_be(target, tail_off))
                                };
                                if ta != tb {
                                    if ta < tb {
                                        Ordering::Less
                                    } else {
                                        Ordering::Greater
                                    }
                                } else {
                                    w.cmp(&t_len)
                                }
                            } else {
                                cmp_text_nocase_slow(
                                    &page[voff as usize..voff.wrapping_add(w) as usize],
                                    target,
                                    8,
                                )
                            }
                        } else {
                            cmp_text_nocase_slow(
                                &page[voff as usize..voff.wrapping_add(w) as usize],
                                target,
                                8,
                            )
                        }
                    } else {
                        cmp_text_nocase_slow(
                            &page[voff as usize..voff.wrapping_add(w) as usize],
                            target,
                            0,
                        )
                    }
                } else {
                    cmp_text_nocase_slow(
                        &page[voff as usize..voff.wrapping_add(w) as usize],
                        target,
                        0,
                    )
                }
            };
            if matches!(raw, Ordering::Equal) {
                if uniq {
                    return pack_res(mid, mid, 0);
                }
                hi = mid;
                hi_ord = 0;
            } else if matches!(raw, Ordering::Less) != desc {
                lo = mid.wrapping_add(1);
            } else {
                hi = mid;
                hi_ord = 1;
            }
        } else if st == 0 {
            if hlen == 2 && rem != 0 {
                return pack_res(lo, hi, 4);
            }
            if !desc {
                lo = mid.wrapping_add(1);
            } else {
                hi = mid;
                hi_ord = 1;
            }
        } else {
            return pack_res(lo, hi, 4);
        }
    }
    pack_res(lo, hi, hi_ord)
}

pub fn seek_page_text_bin(page: &[u8], target: &[u8], meta: u64, t0: u64, t_tail: u64) -> u64 {
    seek_page_text_core(page, target, meta, t0, t_tail, false)
}

pub fn seek_page_text_nocase(page: &[u8], target: &[u8], meta: u64, t0: u64, t_tail: u64) -> u64 {
    seek_page_text_core(page, target, meta, t0, t_tail, true)
}

#[inline]
pub fn seek_page_int_eq(page: &[u8], meta: u64, ei: i64) -> u64 {
    let eq_flags: u64 = ((SF_HAS_LO | SF_LO_INC | SF_HAS_HI | SF_HI_INC) as u64) << 44;
    seek_page_int_range(page, (meta & (u64::MAX ^ (0xfe << 44))) | eq_flags, ei, ei)
}

#[inline]
pub fn seek_page_int_range(page: &[u8], meta: u64, lo_v: i64, hi_v: i64) -> u64 {
    let u = page.len() as u64;
    let count = meta & 0xffff;
    let content = (meta >> 16) & 0xfffff;
    let first = (meta >> 36) & 0xff;
    let fl = ((meta >> 44) & 0xff) as u8;
    let desc = (fl & SF_DESC) != 0;
    let has_lo = (fl & SF_HAS_LO) != 0;
    let lo_inc = (fl & SF_LO_INC) != 0;
    let has_hi = (fl & SF_HAS_HI) != 0;
    let hi_inc = (fl & SF_HI_INC) != 0;
    if !seek_page_valid_bounds(u, first, content, count) {
        return pack_res(0, count, 4);
    }
    let skip = first.wrapping_sub(8);
    let max_local = max_local_1b(u);
    let mut lo = 0u64;
    let mut hi = count;
    let mut hi_ord = 2u64;
    while lo < hi {
        let mid = lo.wrapping_add(hi) >> 1;
        let Some(cell) = decode_seek_cell(page, first, content, skip, max_local, mid, 2) else {
            return pack_res(lo, hi, 4);
        };
        let SeekCell {
            start,
            hlen,
            rem,
            st,
        } = cell;
        let is_lt: bool;
        let mut is_gt = false;
        if st >= 1 && st <= 9 && st != 7 {
            let w = serial_width_1b(st);
            if w > rem || (hlen == 2 && w != rem) {
                return pack_res(lo, hi, 4);
            }
            let vi = page_int_inline(page, start.wrapping_add(hlen), st, w);
            is_lt = has_lo && (vi < lo_v || (vi == lo_v && !lo_inc));
            is_gt = !is_lt && has_hi && (vi > hi_v || (vi == hi_v && !hi_inc));
        } else if st == 0 {
            if hlen == 2 && rem != 0 {
                return pack_res(lo, hi, 4);
            }
            is_lt = true;
        } else {
            return pack_res(lo, hi, 4);
        }
        let is_eq = !is_lt && !is_gt;
        let go_right = !is_eq && (is_lt != desc);
        lo = if go_right { mid.wrapping_add(1) } else { lo };
        hi = if go_right { hi } else { mid };
        hi_ord = if go_right {
            hi_ord
        } else if is_eq {
            0
        } else {
            1
        };
    }
    pack_res(lo, hi, hi_ord)
}

pub fn seek_page_comp_int2(page: &[u8], meta: u64, eq0: i64, lo_v: i64, hi_v: i64) -> u64 {
    let u = page.len() as u64;
    let count = meta & 0xffff;
    let content = (meta >> 16) & 0xfffff;
    let first = (meta >> 36) & 0xff;
    let fl = ((meta >> 44) & 0xff) as u8;
    let eq0_desc = (fl & SF_DESC) != 0;
    let has_lo = (fl & SF_HAS_LO) != 0;
    let lo_inc = (fl & SF_LO_INC) != 0;
    let has_hi = (fl & SF_HAS_HI) != 0;
    let hi_inc = (fl & SF_HI_INC) != 0;
    let has_range = (fl & SF_HAS_RANGE) != 0;
    let rng_desc = (fl & SF_RNG_DESC) != 0;
    if !seek_page_valid_bounds(u, first, content, count) {
        return pack_res(0, count, 4);
    }
    let skip = first - 8;
    let max_local = max_local_1b(u);
    let mut lo = 0u64;
    let mut hi = count;
    let mut hi_ord = 2u64;
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let Some(cell) = decode_seek_cell(page, first, content, skip, max_local, mid, 3) else {
            return pack_res(lo, hi, 4);
        };
        let SeekCell {
            start,
            hlen,
            rem,
            st,
        } = cell;
        let t0 = st;
        if t0 < 1 || t0 > 9 || t0 == 7 {
            return pack_res(lo, hi, 4);
        }
        let w0 = int_w(t0);
        if w0 > rem {
            return pack_res(lo, hi, 4);
        }
        let v0 = page_int_inline(page, start + hlen, t0, w0);
        if v0 != eq0 {
            if (v0 < eq0) != eq0_desc {
                lo = mid + 1;
            } else {
                hi = mid;
                hi_ord = 1;
            }
        } else if !has_range {
            hi = mid;
            hi_ord = 0;
        } else {
            let t1 = page[(start + 2) as usize];
            if t1 < 1 || t1 > 9 || t1 == 7 {
                return pack_res(lo, hi, 4);
            }
            let w1 = int_w(t1);
            if w1 > rem - w0 || (hlen == 3 && w0 + w1 != rem) {
                return pack_res(lo, hi, 4);
            }
            let v1 = page_int_inline(page, start + hlen + w0, t1, w1);
            let r1 = if has_lo && (v1 < lo_v || (v1 == lo_v && !lo_inc)) {
                Ordering::Less
            } else if has_hi && (v1 > hi_v || (v1 == hi_v && !hi_inc)) {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
            if matches!(r1, Ordering::Equal) {
                hi = mid;
                hi_ord = 0;
            } else if matches!(r1, Ordering::Less) != rng_desc {
                lo = mid + 1;
            } else {
                hi = mid;
                hi_ord = 1;
            }
        }
    }
    pack_res(lo, hi, hi_ord)
}

#[inline(always)]
pub fn valid_rowid_arity1_cell(page: &[u8], h: PageLayout, at: u64) -> bool {
    let u = page.len() as u64;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE || at >= h.count {
        return false;
    }
    let max_local = max_local_1b(u);
    if h.content > u || h.first > h.content || at >= ((h.content - h.first) >> 1) {
        return false;
    }
    let off = load_u16_be(page, h.first + (at << 1)) as u64;
    if off < h.content || off + 4 > u {
        return false;
    }
    let b0 = page[off as usize];
    if b0 < 3 || b0 >= 0x80 {
        return false;
    }
    let total = b0 as u64;
    let start = off + 1;
    if total > max_local || total > u - start || page[start as usize] != 3 {
        return false;
    }
    let t0 = page[(start + 1) as usize];
    let t1 = page[(start + 2) as usize];
    if t1 < 1 || t1 > 9 || t1 == 7 {
        return false;
    }
    let w1 = int_w(t1);
    if t0 >= 1 && t0 <= 9 && t0 != 7 {
        return 3 + int_w(t0) + w1 == total;
    }
    if t0 >= 13 && (t0 & 1) == 1 && t0 < 0x80 {
        return 3 + ((t0 - 13) >> 1) as u64 + w1 == total;
    }
    if t0 == 0 {
        return 3 + w1 == total;
    }
    false
}

#[inline(always)]
pub fn peek_leaf_cell_1b(page: &[u8], h: PageLayout, at: u64) -> Option<(u64, u64)> {
    let u = page.len() as u64;
    if u < MIN_USABLE_SIZE || u > MAX_PAGE_SIZE || at >= h.count {
        return None;
    }
    let max_local = max_local_1b(u);
    if h.content > u || h.first > h.content || at >= ((h.content - h.first) >> 1) {
        return None;
    }
    let off = load_u16_be(page, h.first + (at << 1)) as u64;
    if off < h.content || off + 4 > u {
        return None;
    }
    let b0 = page[off as usize];
    if b0 < 2 || b0 >= 0x80 {
        return None;
    }
    let total = b0 as u64;
    let start = off + 1;
    if total > max_local || total > u - start {
        return None;
    }
    Some((start, total))
}

#[inline(always)]
pub fn peek_next_int_gt(page: &[u8], h: PageLayout, at: u64, ei: i64, pflags: u8) -> bool {
    let Some((start, total)) = peek_leaf_cell_1b(page, h, at) else {
        return false;
    };
    let hb = page[start as usize];
    let desc = (pflags & PF_DESC) != 0;
    if (pflags & PF_ROWID1) != 0 {
        if hb != 3 {
            return false;
        }
        let t0 = page[(start + 1) as usize];
        let t1 = page[(start + 2) as usize];
        if t0 < 1 || t0 > 9 || t0 == 7 || t1 < 1 || t1 > 9 || t1 == 7 {
            return false;
        }
        let w0 = int_w(t0);
        if 3 + w0 + int_w(t1) != total {
            return false;
        }
        let v0 = page_int_inline(page, start + 3, t0, w0);
        return v0 != ei && ((v0 > ei) != desc);
    }
    if hb < 2 || hb >= 0x80 {
        return false;
    }
    let hlen = hb as u64;
    if hlen > total {
        return false;
    }
    let t0 = page[(start + 1) as usize];
    if t0 < 1 || t0 > 9 || t0 == 7 {
        return false;
    }
    let w0 = int_w(t0);
    if w0 > total - hlen || (hlen == 2 && w0 != total - 2) {
        return false;
    }
    let v0 = page_int_inline(page, start + hlen, t0, w0);
    v0 != ei && ((v0 > ei) != desc)
}

#[inline]
pub fn peek_next_text_bin_gt(
    page: &[u8],
    h: PageLayout,
    at: u64,
    target: &[u8],
    t0: u64,
    t_tail: u64,
    pflags: u8,
) -> bool {
    let Some((start, total)) = peek_leaf_cell_1b(page, h, at) else {
        return false;
    };
    let hb = page[start as usize];
    let desc = (pflags & PF_DESC) != 0;
    if (pflags & PF_ROWID1) != 0 {
        if hb != 3 {
            return false;
        }
        let st = page[(start + 1) as usize];
        let t1 = page[(start + 2) as usize];
        if t1 < 1 || t1 > 9 || t1 == 7 {
            return false;
        }
        if st >= 13 && (st & 1) == 1 && st < 0x80 {
            let w0 = ((st - 13) >> 1) as u64;
            if 3 + w0 + int_w(t1) != total {
                return false;
            }
            let raw = cmp_page_bin_short(page, start + 3, w0, target, t0, t_tail);
            return if desc {
                matches!(raw, Ordering::Less)
            } else {
                matches!(raw, Ordering::Greater)
            };
        }
        return false;
    }
    if hb < 2 || hb >= 0x80 {
        return false;
    }
    let hlen = hb as u64;
    if hlen > total {
        return false;
    }
    let st = page[(start + 1) as usize];
    if st >= 13 && (st & 1) == 1 && st < 0x80 {
        let w0 = ((st - 13) >> 1) as u64;
        let rem = total - hlen;
        if w0 > rem || (hlen == 2 && w0 != rem) {
            return false;
        }
        let raw = cmp_page_bin_short(page, start + hlen, w0, target, t0, t_tail);
        return if desc {
            matches!(raw, Ordering::Less)
        } else {
            matches!(raw, Ordering::Greater)
        };
    }
    false
}

#[cold]
pub fn seek_page_slow_from_cursor(
    c: &IndexCursor,
    h: PageLayout,
    page: &[u8],
    from: u64,
    to: u64,
    lits: &[u8],
) -> Result<u64, Error> {
    let plan = rebuild_seek_plan(c);
    let mut lo = from;
    let mut hi = to;
    let mut hi_ord: u64 = if hi == h.count { 2 } else { 5 };
    while lo < hi {
        let mid: u64 = (lo + hi) >> 1;
        let Some(ord) = index_cmp_local(h, page, mid, &plan.access, lits)? else {
            return Ok(pack_res(lo, hi, 3));
        };
        match ord {
            Ordering::Less => {
                lo = mid + 1;
            }
            Ordering::Equal => {
                hi = mid;
                hi_ord = 0;
            }
            Ordering::Greater => {
                hi = mid;
                hi_ord = 1;
            }
        }
    }
    Ok(pack_res(lo, hi, hi_ord))
}

#[cold]
pub fn descend_spill_and_push(
    c: &mut IndexCursor,
    p: &mut Pager,
    pgno: u32,
    t: Ticket,
    h: PageLayout,
    u: u64,
    from: u64,
    hi: u64,
    branch: bool,
    lits: &[u8],
) -> Result<(), Error> {
    let mut at = from;
    let bytes = descend_spill(c, p, t, h, u, &mut at, hi, lits)?;
    c.frames.push(IndexFrame {
        pgno,
        ticket: Some(t),
        bytes,
        layout: h,
        at,
        child_next: branch,
    });
    c.next_page = None;
    if branch {
        let plan = rebuild_seek_plan(c);
        store_seek_plan_general(c, &plan);
        Ok(())
    } else {
        c.seek_mode = 0;
        Ok(())
    }
}

#[cold]
pub fn finish_leaf_owned(
    c: &mut IndexCursor,
    p: &Pager,
    pgno: u32,
    t: Ticket,
    h: PageLayout,
    at: u64,
    exhaust: bool,
) -> Result<(bool, Option<u64>), Error> {
    let bytes = take_page(p, t, &mut c.spare)?;
    c.frames.push(IndexFrame {
        pgno,
        ticket: Some(t),
        bytes,
        layout: h,
        at: at + 1,
        child_next: false,
    });
    c.has_seek = false;
    c.seek_mode = 0;
    c.next_page = None;
    c.exhausted = exhaust;
    if exhaust {
        c.exhaust_depth = c.frames.len() as u64;
        c.exhaust_pgno = pgno;
        c.exhaust_at = at + 1;
    }
    Ok((true, Some(at)))
}

/// Single-loop bounded descent across all five unpacked fast modes (`1..=5`),
/// sharing one `seek_memo_gen_fast` + `seek_fetch_ticket` + `index_page_layout`
/// + frame-push body so `IndexCursor.next` stays compact in L1i.
pub fn seek_descend(
    c: &mut IndexCursor,
    p: &mut Pager,
    start_pgno: u32,
    lits: &[u8],
) -> Result<(bool, Option<u64>), Error> {
    let m = c.seek_mode;
    let fl = c.seek_flags;
    let mut t_off = 0u64;
    let mut t_len = 0u64;
    let mut t0 = 0u64;
    let mut t_tail = 0u64;
    if m == 1 || m == 2 {
        let so = c.seek_t_off as u64;
        let sl = c.seek_t_len as u64;
        if so > lits.len() as u64 || sl > lits.len() as u64 - so {
            descend(c, p, start_pgno, lits)?;
            c.seek_mode = 0;
            return Ok((false, None));
        }
        t_off = so;
        t_len = sl;
        if sl >= 8 {
            let w0 = load_u64_be(lits, so);
            let wt = load_u64_be(lits, so + sl - 8);
            if m == 1 {
                t0 = w0;
                t_tail = wt;
            } else {
                t0 = swar_ascii_lower(w0);
                t_tail = swar_ascii_lower(wt);
            }
        }
    }
    let target = &lits[t_off as usize..(t_off + t_len) as usize];
    let eq0 = c.seek_eq;
    let lo_v = c.seek_lo;
    let hi_v = c.seek_hi;
    let gen_ = seek_memo_gen_fast(p);
    let u = usable(p);
    let max_pg = page_count(p);
    let mut cur = start_pgno;
    loop {
        if c.frames.len() as u64 >= MAX_BTREE_DEPTH || c.remaining == 0 || cur < 2 {
            return Err(Error::Corrupt);
        }
        if cur as u64 > max_pg {
            return Err(Error::Truncated);
        }
        c.remaining -= 1;
        let t = seek_fetch_ticket(p, cur, gen_)?;
        if gen_ == 0 && (matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned)) {
            return Err(Error::Corrupt);
        }
        let h: PageLayout;
        let branch: bool;
        let mut at: u64;
        let mut hi: u64;
        let mut tag: u64;
        let mut next_child = 0u32;
        let mut early_miss = false;
        let mut exhaust = false;
        {
            let page = &slot_bytes(&p.pool, t.slot)[..u as usize];
            h = index_page_layout(page)?;
            branch = h.kind == PAGE_INTERIOR_INDEX;
            let meta = pack_meta(h, fl);
            let packed = if m == 1 {
                seek_page_text_bin(page, target, meta, t0, t_tail)
            } else if m == 3 {
                seek_page_int_eq(page, meta, eq0)
            } else if m == 5 {
                seek_page_comp_int2(page, meta, eq0, lo_v, hi_v)
            } else if m == 4 {
                seek_page_int_range(page, meta, lo_v, hi_v)
            } else {
                seek_page_text_nocase(page, target, meta, t0, t_tail)
            };
            at = packed & 0xffff;
            hi = (packed >> 16) & 0xffff;
            tag = packed >> 32;
            let mut used_slow = false;
            if tag == 4 {
                used_slow = true;
                let sp = seek_page_slow_from_cursor(c, h, page, at, hi, lits)?;
                at = sp & 0xffff;
                hi = (sp >> 16) & 0xffff;
                tag = sp >> 32;
            }
            if branch {
                if tag != 3 {
                    next_child = if at == h.count {
                        page_right_child(page, 0)?
                    } else {
                        be32(page, h.cell(page, at)?)?
                    };
                }
            } else if !used_slow && !c.no_shortcut && c.phase == 0 && tag == 1 && m <= 3 {
                let is_c1 = matches!(c.seek_tail, IndexTail::Clustered(_)) && c.seek_arity == 1;
                let is_r1 = matches!(c.seek_tail, IndexTail::Rowid) && c.seek_arity == 1;
                if (is_c1 && at < h.count) || (is_r1 && valid_rowid_arity1_cell(page, h, at)) {
                    early_miss = true;
                }
            } else if !used_slow && !c.no_shortcut && c.phase == 0 && tag == 0 && c.seek_unique {
                let is_r1 = matches!(c.seek_tail, IndexTail::Rowid) && c.seek_arity == 1;
                let is_c1 = matches!(c.seek_tail, IndexTail::Clustered(_)) && c.seek_arity == 1;
                if (is_r1 || is_c1) && at + 1 < h.count {
                    let pf: u8 = (if (fl & SF_DESC) != 0 { PF_DESC } else { 0 })
                        | (if is_r1 { PF_ROWID1 } else { 0 });
                    if m == 1 {
                        if (!matches!(c.seek_aff, Affinity::Text) || !text_could_be_num(target))
                            && peek_next_text_bin_gt(page, h, at + 1, target, t0, t_tail, pf)
                        {
                            exhaust = true;
                        }
                    } else if m == 3 && peek_next_int_gt(page, h, at + 1, eq0, pf) {
                        exhaust = true;
                    }
                }
            }
        }
        if tag == 3 {
            descend_spill_and_push(c, p, cur, t, h, u, at, hi, branch, lits)?;
            return Ok((false, None));
        }
        if branch {
            c.frames.push(IndexFrame {
                pgno: cur,
                ticket: Some(t),
                bytes: Bytes::new(),
                layout: h,
                at,
                child_next: false,
            });
            cur = next_child;
            continue;
        }
        if early_miss {
            if !c.frames.is_empty() {
                release_frames(c);
            }
            c.has_seek = false;
            c.seek_mode = 0;
            c.next_page = None;
            return Ok((true, None));
        }
        if at < h.count {
            if !c.borrowed {
                return finish_leaf_owned(c, p, cur, t, h, at, exhaust);
            }
            c.frames.push(IndexFrame {
                pgno: cur,
                ticket: Some(t),
                bytes: Bytes::new(),
                layout: h,
                at: at + 1,
                child_next: false,
            });
            c.has_seek = false;
            c.seek_mode = 0;
            c.next_page = None;
            c.exhausted = exhaust;
            if exhaust {
                c.exhaust_depth = c.frames.len() as u64;
                c.exhaust_pgno = cur;
                c.exhaust_at = at + 1;
            }
            return Ok((true, Some(at)));
        }
        c.seek_mode = 0;
        c.next_page = None;
        return Ok((false, None));
    }
}

#[cold]
pub fn ensure_owned_top(c: &mut IndexCursor, p: &mut Pager, top: u64) -> Result<(), Error> {
    let hint = if c.has_seek {
        ReadHint::Seek
    } else {
        ReadHint::Scan
    };
    let t = ensure_ticket(p, &mut c.frames[top as usize], hint)?;
    c.frames[top as usize].bytes = take_page(p, t, &mut c.spare)?;
    Ok(())
}

pub fn step_interior_child(c: &mut IndexCursor, p: &mut Pager, top: u64) -> Result<(), Error> {
    let h = c.frames[top as usize].layout;
    let at = c.frames[top as usize].at;
    let u = usable(p);
    let pgno: u32 = if !c.frames[top as usize].bytes.is_empty() {
        let page = &c.frames[top as usize].bytes[..u as usize];
        if at == h.count {
            page_right_child(page, 0)?
        } else {
            be32(page, h.cell(page, at)?)?
        }
    } else {
        let t = ensure_ticket(p, &mut c.frames[top as usize], ReadHint::Branch)?;
        if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
            return Err(Error::Corrupt);
        }
        let page = &slot_bytes(&p.pool, t.slot)[..u as usize];
        if at == h.count {
            page_right_child(page, 0)?
        } else {
            be32(page, h.cell(page, at)?)?
        }
    };
    c.frames[top as usize].child_next = false;
    c.next_page = Some(pgno);
    Ok(())
}

#[inline]
pub fn next_release_exhausted(c: &mut IndexCursor) {
    if !c.frames.is_empty() {
        release_frames(c);
    }
    c.exhausted = false;
}

impl IndexCursor {
    pub fn next(&mut self, p: &mut Pager, lits: &[u8]) -> Result<Option<u64>, Error> {
        if self.exhausted {
            let d = self.exhaust_depth;
            if d > 0
                && self.frames.len() as u64 == d
                && self.frames[(d - 1) as usize].pgno == self.exhaust_pgno
                && self.frames[(d - 1) as usize].at == self.exhaust_at
                && !self.frames[(d - 1) as usize].child_next
            {
                next_release_exhausted(self);
                return Ok(None);
            }
            self.exhausted = false;
        }
        loop {
            if let Some(pgno) = self.next_page {
                if self.seek_mode != 0 {
                    let (done, out) = seek_descend(self, p, pgno, lits)?;
                    if done {
                        return Ok(out);
                    }
                } else {
                    descend(self, p, pgno, lits)?;
                }
            }
            let n = self.frames.len() as u64;
            if n == 0 {
                return Ok(None);
            }
            let top: u64 = n - 1;
            if !self.frames[top as usize].child_next {
                let at = self.frames[top as usize].at;
                if at < self.frames[top as usize].layout.count {
                    if !self.borrowed && self.frames[top as usize].bytes.is_empty() {
                        ensure_owned_top(self, p, top)?;
                    }
                    if self.has_seek {
                        self.has_seek = false;
                    }
                    self.frames[top as usize].at = at + 1;
                    if self.frames[top as usize].layout.kind == PAGE_INTERIOR_INDEX {
                        self.frames[top as usize].child_next = true;
                    }
                    return Ok(Some(at));
                }
                self.pop_top(top)?;
                continue;
            }
            step_interior_child(self, p, top)?;
        }
    }
}

impl IndexCursor {
    pub fn pop_top(&mut self, top: u64) -> Result<(), Error> {
        if self.frames[top as usize].bytes.capacity() == 0 {
            self.frames.truncate(top as usize);
            Ok(())
        } else {
            pop_frame_owned(self)
        }
    }
}

impl IndexCursor {
    /// Steps a fresh reverse cursor to the next smaller entry index, mirroring
    /// `IndexCursor.next`. On the initial descent from the root (`frames.len() == 0`),
    /// enables `c.has_seek` so `descend_upper` positions at the plan's upper bound;
    /// callers must pass a fresh cursor opened with `seek = .None` (ignores
    /// `c.exhausted` and `c.seek_mode`).
    pub fn prev(
        &mut self,
        p: &mut Pager,
        plan: &IndexPlan,
        lits: &[u8],
    ) -> Result<Option<u64>, Error> {
        loop {
            if let Some(pgno) = self.next_page {
                if self.frames.is_empty() {
                    self.has_seek = true;
                }
                {
                    let seek = self.has_seek;
                    descend_upper(self, p, pgno, plan, lits, seek)
                }?;
            }
            let n = self.frames.len() as u64;
            if n == 0 {
                return Ok(None);
            }
            let top: u64 = n - 1;
            if self.frames[top as usize].child_next {
                step_interior_child(self, p, top)?;
                continue;
            }
            let at = self.frames[top as usize].at;
            if at == 0 {
                self.pop_top(top)?;
                continue;
            }
            let idx: u64 = at - 1;
            if !self.borrowed && self.frames[top as usize].bytes.is_empty() {
                ensure_owned_top(self, p, top)?;
            }
            if self.has_seek {
                self.has_seek = false;
            }
            self.frames[top as usize].at = idx;
            if self.frames[top as usize].layout.kind == PAGE_INTERIOR_INDEX {
                self.frames[top as usize].child_next = true;
            }
            return Ok(Some(idx));
        }
    }
}

impl IndexCursor {
    /// Decodes the top frame's entry `i`: on the borrowed frame when its record is
    /// local, otherwise on a copy with the overflow assembled. An in-range entry's
    /// primary locator is read into `target` when `slots` names one.
    pub fn entry(
        &mut self,
        p: &mut Pager,
        i: u64,
        plan: &IndexPlan,
        lits: &[u8],
        slots: &[u64],
        target: &mut Vec<OwnedVal>,
    ) -> Result<(Ordering, Option<i64>), Error> {
        let top: u64 = self.frames.len() as u64 - 1;
        let h = self.frames[top as usize].layout;
        let u = usable(p);
        if self.frames[top as usize].bytes.is_empty() {
            let hint = if !matches!(plan.access, IndexAccess::All) {
                ReadHint::Seek
            } else {
                ReadHint::Scan
            };
            let t = ensure_ticket(p, &mut self.frames[top as usize], hint)?;
            if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
                return Err(Error::Corrupt);
            }
            let page = &slot_bytes(&p.pool, t.slot)[..u as usize];
            let cell = index_cell(page, h, i)?;
            if cell.local == cell.total {
                let payload =
                    &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
                let (ord, rowid) = index_entry(payload, plan, lits, &mut self.rec)?;
                if matches!(ord, Ordering::Equal) && !slots.is_empty() {
                    index_locator(slots, payload, &self.rec, target)?;
                }
                return Ok((ord, rowid));
            }
            self.frames[top as usize].bytes = take_page(p, t, &mut self.spare)?;
        }
        let page = &self.frames[top as usize].bytes[..u as usize];
        let (ord, rowid) = index_at(p, h, page, i, plan, lits, &mut self.scratch, &mut self.rec)?;
        if matches!(ord, Ordering::Equal) && !slots.is_empty() {
            index_locator(slots, &self.scratch, &self.rec, target)?;
        }
        Ok((ord, rowid))
    }
}

pub fn descend_upper(
    c: &mut IndexCursor,
    p: &mut Pager,
    pgno: u32,
    plan: &IndexPlan,
    lits: &[u8],
    seek: bool,
) -> Result<(), Error> {
    if c.frames.len() as u64 >= MAX_BTREE_DEPTH || c.remaining == 0 || pgno < 2 {
        return Err(Error::Corrupt);
    }
    if pgno as u64 > page_count(p) {
        return Err(Error::Truncated);
    }
    c.remaining -= 1;
    let hint = if seek { ReadHint::Seek } else { ReadHint::Scan };
    let t = fetch(p, PageId { raw: pgno }, VisibilityAt::Current, hint)?;
    let u = usable(p);
    let h = index_page_layout(&page_view(p, t)?[..u as usize])?;
    let branch = h.kind == PAGE_INTERIOR_INDEX;
    let mut bytes = Bytes::new();
    let mut at = h.count;
    if seek && !matches!(plan.access, IndexAccess::All) {
        let mut lo: u64 = 0;
        let mut spill = false;
        {
            let page = &slot_bytes(&p.pool, t.slot)[..u as usize];
            while lo < at {
                let mid: u64 = (lo + at) / 2;
                let Some(ord) = index_cmp_local(h, page, mid, &plan.access, lits)? else {
                    spill = true;
                    break;
                };
                if matches!(ord, Ordering::Greater) {
                    at = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
        if spill {
            bytes = take_page(p, t, &mut c.spare)?;
            while lo < at {
                let mid: u64 = (lo + at) / 2;
                let (ord, _) = index_at(
                    p,
                    h,
                    &bytes[..u as usize],
                    mid,
                    plan,
                    lits,
                    &mut c.scratch,
                    &mut c.rec,
                )?;
                if matches!(ord, Ordering::Greater) {
                    at = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
    }
    c.frames.push(IndexFrame {
        pgno,
        ticket: Some(t),
        bytes,
        layout: h,
        at,
        child_next: branch,
    });
    c.next_page = None;
    Ok(())
}

/// Collects up to `cap` matching rowids in reverse physical index order using
/// the shared borrowed `IndexCursor` machinery and page/depth budgets.
pub fn index_rowids_rev(
    p: &mut Pager,
    plan: &IndexPlan,
    lits: &[u8],
    cap: u64,
    rowids: &mut Vec<i64>,
) -> Result<(), Error> {
    if has_second_phase(plan) {
        return Err(Error::Unsupported);
    }
    let mut c = IndexCursor::open_borrowed(p, plan.root, None);
    let slots: Vec<u64> = Vec::new();
    let mut target: Vec<OwnedVal> = Vec::new();
    while (rowids.len() as u64) < cap {
        let Some(idx) = c.prev(p, plan, lits)? else {
            break;
        };
        let (ord, rowid) = c.entry(p, idx, plan, lits, &slots, &mut target)?;
        if matches!(ord, Ordering::Less) {
            break;
        }
        if matches!(ord, Ordering::Greater) {
            return Err(Error::Corrupt);
        }
        let Some(id) = rowid else {
            return Err(Error::Corrupt);
        };
        rowids.push(id);
    }
    Ok(())
}

pub fn index_rowids(
    p: &mut Pager,
    plan: &IndexPlan,
    lits: &[u8],
    cap: u64,
    rowids: &mut Vec<i64>,
) -> Result<(), Error> {
    let mut eff = plan_for_phase(plan, 0);
    let mut c = IndexCursor::open_borrowed(p, plan.root, Some(eff));
    let slots: Vec<u64> = Vec::new();
    let mut target: Vec<OwnedVal> = Vec::new();
    while (rowids.len() as u64) < cap {
        let Some(i) = c.next(p, lits)? else {
            break;
        };
        let (ord, rowid) = c.entry(p, i, &eff, lits, &slots, &mut target)?;
        if matches!(ord, Ordering::Greater) {
            if c.advance_phase(p, plan) {
                eff = plan_for_phase_like(plan, 1);
                continue;
            }
            break;
        }
        if matches!(ord, Ordering::Less) {
            return Err(Error::Corrupt);
        }
        let Some(id) = rowid else {
            return Err(Error::Corrupt);
        };
        rowids.push(id);
    }
    Ok(())
}

/// A WITHOUT ROWID table is an index b-tree whose payload is the record
/// itself. No appended rowid, no fictitious key column, no second row lookup.
pub fn scan_primary(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let mut c = IndexCursor::open(p, t.root, None);
    while !acc.stopped {
        let Some(i) = c.next(p, b"")? else {
            break;
        };
        let frame = &c.frames[c.frames.len() - 1];
        let page = &frame.bytes[..usable(p) as usize];
        let cell = index_cell(page, frame.layout, i)?;
        let record = TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        };
        emit_record(p, q, t, page, record, &mut c.rec, &mut c.scratch, acc, out)?;
    }
    Ok(())
}

pub fn clustered_cell_order(
    p: &mut Pager,
    page: &[u8],
    cell: IndexCell,
    plan: &IndexPlan,
    lits: &[u8],
    scratch: &mut Bytes,
) -> Result<Ordering, Error> {
    let head = &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
    if cell.local == cell.total {
        return clustered_order(head, plan, lits);
    }
    if cell.total > reachable_pages(p) * usable(p) {
        return Err(Error::Corrupt);
    }
    let cmp_cols = access_cols(&plan.access);
    if let Some(need) = local_key_prefix_len(head, cell.total, cmp_cols)? {
        return clustered_order_prefix(&head[..need as usize], cell.total, plan, lits);
    }
    assemble_key_prefix(
        p,
        page,
        cell.payload_off,
        cell.total,
        cell.local,
        cmp_cols,
        scratch,
    )?;
    clustered_order_prefix(scratch, cell.total, plan, lits)
}

pub fn scan_clustered_rev(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &IndexPlan,
    cap: u64,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    if has_second_phase(plan) {
        return Err(Error::Unsupported);
    }
    let lits = &q.lits;
    let mut c = IndexCursor::open(p, plan.root, None);
    let mut b = scan_buffers(p);
    while acc.seen < cap && !acc.stopped {
        let Some(idx) = c.prev(p, plan, lits)? else {
            break;
        };
        let frame = &c.frames[c.frames.len() - 1];
        let page = &frame.bytes[..usable(p) as usize];
        let cell = index_cell(page, frame.layout, idx)?;
        let ord = clustered_cell_order(p, page, cell, plan, lits, &mut c.scratch)?;
        if matches!(ord, Ordering::Less) {
            break;
        }
        if matches!(ord, Ordering::Greater) {
            return Err(Error::Corrupt);
        }
        let record = TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        };
        emit_record(p, q, t, page, record, &mut b.rec, &mut b.bytes, acc, out)?;
    }
    Ok(index_plan(plan))
}

pub fn scan_clustered(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    s: &Schema,
    plan: &IndexPlan,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    let mut cap = u64::MAX;
    if let Some((limit, reverse)) = trim_index_order(s, q, t, plan, u64::MAX) {
        if reverse {
            return scan_clustered_rev(p, q, t, plan, limit, acc, out);
        }
        cap = limit;
    }
    let lits = &q.lits;
    let mut eff = plan_for_phase(plan, 0);
    let mut c = IndexCursor::open(p, plan.root, Some(eff));
    let mut b = scan_buffers(p);
    let unique_eq = is_full_clustered_eq(plan);
    while acc.seen < cap && !acc.stopped {
        let Some(j) = c.next(p, lits)? else {
            break;
        };
        let frame = &c.frames[c.frames.len() - 1];
        let page = &frame.bytes[..usable(p) as usize];
        let cell = index_cell(page, frame.layout, j)?;
        let ord = clustered_cell_order(p, page, cell, &eff, lits, &mut c.scratch)?;
        if matches!(ord, Ordering::Greater) {
            if c.advance_phase(p, plan) {
                eff = plan_for_phase_like(plan, 1);
                continue;
            }
            break;
        }
        if matches!(ord, Ordering::Less) {
            return Err(Error::Corrupt);
        }
        let record = TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        };
        emit_record(p, q, t, page, record, &mut b.rec, &mut b.bytes, acc, out)?;
        if unique_eq {
            break;
        }
    }
    Ok(index_plan(plan))
}

/// A WITHOUT ROWID index entry identifies a row by its entire primary
/// key. The key can straddle the declared terms and the appended suffix.
/// An overlapping term with a different collation does not suppress a
/// suffix; map the exact comparison keys, not just their column numbers.
pub fn locator_slots(keys: &Vec<IndexKey>, primary: &Vec<IndexKey>) -> Result<Vec<u64>, Error> {
    let mut slots: Vec<u64> = Vec::new();
    for &pk in primary.iter() {
        let Some(slot) = key_slot(keys, pk) else {
            return Err(Error::Corrupt);
        };
        slots.push(slot);
    }
    if slots.is_empty() || slots.len() != primary.len() {
        return Err(Error::Corrupt);
    }
    Ok(slots)
}

pub fn primary_cmp(
    payload: &[u8],
    primary: &Vec<IndexKey>,
    target: &Vec<OwnedVal>,
    rec: &mut Rec,
) -> Result<Ordering, Error> {
    rec_fill(payload, primary.len() as u64, rec)?;
    let buf = Buf {
        row: payload,
        lits: b"",
        agg: b"",
    };
    for j in 0..primary.len() as u64 {
        let v = rec_val(payload, rec, j)?;
        if matches!(v, Val::Null) {
            return Err(Error::Corrupt);
        }
        let ord = compare_val_owned(v, buf, &target[j as usize], primary[j as usize].coll);
        if !matches!(ord, Ordering::Equal) {
            return Ok(if primary[j as usize].desc {
                flip_ord(ord)
            } else {
                ord
            });
        }
    }
    Ok(Ordering::Equal)
}

/// `Assemble` names the search window whose middle record overflows.
#[derive(Clone, Copy, Debug)]
pub enum PrimaryStep {
    Found(TableCell),
    Next(u32),
    Assemble(u64, u64),
}

/// Binary-searches `lo..hi` of one primary page over records on the page.
pub fn primary_step(
    page: &[u8],
    h: PageLayout,
    from: u64,
    to: u64,
    primary: &Vec<IndexKey>,
    target: &Vec<OwnedVal>,
    rec: &mut Rec,
) -> Result<PrimaryStep, Error> {
    let mut lo = from;
    let mut hi = to;
    while lo < hi {
        let mid: u64 = (lo + hi) / 2;
        let cell = index_cell(page, h, mid)?;
        if cell.local < cell.total {
            return Ok(PrimaryStep::Assemble(lo, hi));
        }
        let ord = primary_cmp(
            &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize],
            primary,
            target,
            rec,
        )?;
        if matches!(ord, Ordering::Less) {
            lo = mid + 1;
        } else if matches!(ord, Ordering::Greater) {
            hi = mid;
        } else {
            return Ok(PrimaryStep::Found(TableCell {
                rowid: 0,
                payload_off: cell.payload_off,
                total: cell.total,
                local: cell.local,
            }));
        }
    }
    if h.kind != PAGE_INTERIOR_INDEX {
        return Err(Error::Corrupt);
    }
    Ok(PrimaryStep::Next(if lo == h.count {
        page_right_child(page, 0)?
    } else {
        be32(page, h.cell(page, lo)?)?
    }))
}

#[derive(Clone, Copy, Debug)]
pub struct PrimaryHit {
    pub page: u32,
    pub cell: TableCell,
}

impl PrimaryHit {
    /// Packs `(page, payload_off)` into one `u64` (`payload_off < usable(p) <= 65536`),
    /// identifying a resolved primary-tree cell independent of key size or collation.
    pub fn locator(self) -> u64 {
        ((self.page as u64) << 32) | self.cell.payload_off
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimPhase {
    Combined,
    VerifyOnly,
    EmitOnly,
    Off,
}

/// Tracks resolved primary-tree locators for a trimmed `WITHOUT ROWID` secondary-index
/// scan inside `acc.results.retained` / `MAX_RETAINED` (expects an empty `acc.results`).
/// Uses a flat `Vec<u64>` charged from live `Vec.cap()` (8 bytes per slot, floored at
/// `charged / 8` because the BIR VM returns `len()` from `Vec.cap()`) via
/// `charge_tracked`, and checks uniqueness with zero-allocation in-place
/// `std.slice.sort_unstable()` (pinned by `check_trim_unique_zero_alloc`). When holding both buffered
/// rows and `locators` would exceed `MAX_RETAINED`, drops the buffered rows, finishes
/// collecting and verifying the entire original `limit` prefix in `.VerifyOnly`, frees
/// `locators`, and re-walks the prefix in `.EmitOnly` with full row headroom.
#[derive(Debug)]
pub struct TrimSeen {
    pub locators: Vec<u64>,
    pub limit: u64,
    pub charged: u64,
    pub base_retained: u64,
    pub phase: TrimPhase,
}

pub fn trim_seen_new(trim: Option<u64>, base_retained: u64) -> TrimSeen {
    if let Some(lim) = trim {
        if lim > 1 {
            return TrimSeen {
                limit: lim,
                base_retained,
                phase: TrimPhase::Combined,
                locators: Vec::new(),
                charged: 0,
            };
        }
        return TrimSeen {
            limit: lim,
            base_retained,
            phase: TrimPhase::Off,
            locators: Vec::new(),
            charged: 0,
        };
    }
    TrimSeen {
        base_retained,
        phase: TrimPhase::Off,
        locators: Vec::new(),
        limit: 0,
        charged: 0,
    }
}

pub fn trim_seen_release(ts: &mut TrimSeen, retained: &mut u64) {
    ts.locators = Vec::new();
    *retained -= ts.charged;
    ts.charged = 0;
}

pub fn trim_seen_drop_rows(ts: &mut TrimSeen, acc: &mut Acc) {
    acc.results.rows = Vec::new();
    acc.results.peak = 0;
    acc.results.retained = ts.base_retained + ts.charged;
    acc.seen = 0;
    ts.phase = TrimPhase::VerifyOnly;
}

pub fn trim_seen_check_unique(ts: &mut TrimSeen, extra: Option<u64>) -> Result<(), Error> {
    let n = ts.locators.len() as u64;
    if n > 1 {
        let sorted = &mut ts.locators[..n as usize];
        sort_unstable_u64(sorted);
        for i in 1..n {
            if sorted[i as usize] == sorted[(i - 1) as usize] {
                return Err(Error::Corrupt);
            }
        }
    }
    if let Some(loc) = extra {
        for &prev in ts.locators.iter() {
            if prev == loc {
                return Err(Error::Corrupt);
            }
        }
    };
    Ok(())
}

pub fn trim_seen_record(ts: &mut TrimSeen, hit: PrimaryHit, acc: &mut Acc) -> Result<(), Error> {
    if matches!(ts.phase, TrimPhase::Off | TrimPhase::EmitOnly) {
        return Ok(());
    }
    let loc = hit.locator();
    let n = ts.locators.len() as u64;
    let cur_cap = (ts.locators.capacity() as u64).max(ts.charged / 8);
    if n == cur_cap {
        // `Vec.reserve` requests exact `target` from `cap == 0` and `max(target, cap * 2)`
        // once allocated (`push_buf_grow_u8`), so charging `cur_cap * 2` matches the real
        // allocation instead of under-checking non-power-of-two `ts.limit` (no `reserve_exact`).
        let grow_cap = if cur_cap == 0 {
            ts.limit.min(8)
        } else {
            cur_cap * 2
        };
        let peak = (cur_cap + grow_cap) * 8;
        let rows_ret = acc.results.retained - ts.charged;
        if peak > MAX_RETAINED - rows_ret {
            if matches!(ts.phase, TrimPhase::Combined)
                && rows_ret > ts.base_retained
                && peak <= MAX_RETAINED - ts.base_retained
            {
                trim_seen_drop_rows(ts, acc);
            } else {
                trim_seen_check_unique(ts, Some(loc))?;
                return Err(Error::ResourceLimit);
            }
        }
        ts.locators.reserve((grow_cap - n) as usize);
        let actual_bytes = (ts.locators.capacity() as u64).max(grow_cap) * 8;
        let delta = actual_bytes - ts.charged;
        if let Err(e) = charge_tracked(&mut acc.results.retained, &mut ts.charged, delta) {
            if matches!(ts.phase, TrimPhase::Combined)
                && acc.results.retained - ts.charged > ts.base_retained
            {
                trim_seen_drop_rows(ts, acc);
                if charge_tracked(&mut acc.results.retained, &mut ts.charged, delta).is_ok() {
                    ts.locators.push(loc);
                    return Ok(());
                }
            }
            trim_seen_check_unique(ts, Some(loc))?;
            return Err(e);
        }
    }
    ts.locators.push(loc);
    Ok(())
}

pub fn trim_seen_emit(
    ts: &mut TrimSeen,
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    page: &[u8],
    cell: TableCell,
    rec: &mut Rec,
    bytes: &mut Bytes,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    if matches!(ts.phase, TrimPhase::VerifyOnly) {
        return Ok(());
    }
    if let Err(e) = emit_record(p, q, t, page, cell, rec, bytes, acc, out) {
        if matches!(e, Error::ResourceLimit) && matches!(ts.phase, TrimPhase::Combined) {
            trim_seen_drop_rows(ts, acc);
            return Ok(());
        }
        return Err(e);
    };
    Ok(())
}

pub fn trim_seen_finish_pass(
    ts: &mut TrimSeen,
    hits: u64,
    emitted: u64,
    retained: &mut u64,
) -> Result<bool, Error> {
    if matches!(ts.phase, TrimPhase::VerifyOnly) {
        trim_seen_check_unique(ts, None)?;
        trim_seen_release(ts, retained);
        ts.phase = TrimPhase::EmitOnly;
        return Ok(true);
    }
    if matches!(ts.phase, TrimPhase::Combined) {
        trim_seen_check_unique(ts, None)?;
    }
    if hits == ts.limit && emitted < hits {
        return Err(Error::Corrupt);
    }
    Ok(false)
}

// A primary b-tree has data on interior pages too. On equality use that
// cell directly; otherwise follow the first greater divider's left child.
// Interior descents stay on borrowed frames; the landing page, or a page
// with an overflowing record, is copied into `b.page`.
pub fn primary_hit_at(
    p: &mut Pager,
    t: TableRef<'_>,
    primary: &Vec<IndexKey>,
    target: &Vec<OwnedVal>,
    b: &mut ScanBuffers,
) -> Result<PrimaryHit, Error> {
    let mut pg = t.root;
    let u = usable(p);
    for _ in 0..MAX_BTREE_DEPTH {
        if pg < 2 {
            return Err(Error::Corrupt);
        }
        if pg as u64 > page_count(p) {
            return Err(Error::Truncated);
        }
        let ticket = fetch(p, PageId { raw: pg }, VisibilityAt::Current, ReadHint::Seek)?;
        let h = page_layout(&page_view(p, ticket)?[..u as usize], 0)?;
        if h.kind != PAGE_INTERIOR_INDEX && h.kind != PAGE_LEAF_INDEX {
            return Err(Error::Corrupt);
        }
        let mut step = primary_step(
            &page_view(p, ticket)?[..u as usize],
            h,
            0,
            h.count,
            primary,
            target,
            &mut b.rec,
        )?;
        if let PrimaryStep::Next(next) = step {
            pg = next;
            continue;
        }
        b.page.clear();
        b.page.push_bytes(page_view(p, ticket)?);
        let page = &b.page[..u as usize];
        loop {
            match step {
                PrimaryStep::Found(cell) => return Ok(PrimaryHit { page: pg, cell }),
                PrimaryStep::Next(next) => {
                    pg = next;
                    break;
                }
                PrimaryStep::Assemble(lo, hi) => {
                    let mid: u64 = (lo + hi) / 2;
                    let cell = index_cell(page, h, mid)?;
                    assemble_key_prefix(
                        p,
                        page,
                        cell.payload_off,
                        cell.total,
                        cell.local,
                        primary.len() as u64,
                        &mut b.bytes,
                    )?;
                    let ord = primary_cmp(&b.bytes, primary, target, &mut b.rec)?;
                    if matches!(ord, Ordering::Equal) {
                        return Ok(PrimaryHit {
                            page: pg,
                            cell: TableCell {
                                rowid: 0,
                                payload_off: cell.payload_off,
                                total: cell.total,
                                local: cell.local,
                            },
                        });
                    }
                    step = if matches!(ord, Ordering::Less) {
                        primary_step(page, h, mid + 1, hi, primary, target, &mut b.rec)?
                    } else {
                        primary_step(page, h, lo, mid, primary, target, &mut b.rec)?
                    };
                }
            }
        }
    }
    Err(Error::Corrupt)
}

pub fn primary_hit(
    p: &mut Pager,
    t: TableRef<'_>,
    primary: &Vec<IndexKey>,
    target: &Vec<OwnedVal>,
    b: &mut ScanBuffers,
) -> Result<TableCell, Error> {
    Ok(primary_hit_at(p, t, primary, target, b)?.cell)
}

pub fn index_locator(
    slots: &[u64],
    payload: &[u8],
    rec: &Rec,
    target: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    target.clear();
    let buf = Buf {
        row: payload,
        lits: b"",
        agg: b"",
    };
    for &slot in slots.iter() {
        let v = rec_val(payload, rec, slot)?;
        if matches!(v, Val::Null) {
            return Err(Error::Corrupt);
        }
        target.push(owned_of(v, buf));
    }
    Ok(())
}

pub fn scan_primary_secondary_rev(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    plan: &IndexPlan,
    primary: &Vec<IndexKey>,
    slots: &Vec<u64>,
    trim: Option<u64>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    if has_second_phase(plan) {
        return Err(Error::Unsupported);
    }
    let cap: u64 = trim.unwrap_or(u64::MAX);
    let lits = &q.lits;
    let mut b = scan_buffers(p);
    let mut seen = trim_seen_new(trim, acc.results.retained);
    let result: Result<_, Error> = (|| {
        let mut target: Vec<OwnedVal> = Vec::new();
        loop {
            let mut c = IndexCursor::open_borrowed(p, plan.root, None);
            let mut hits = 0u64;
            while hits < cap && !acc.stopped {
                let Some(idx) = c.prev(p, plan, lits)? else {
                    break;
                };
                let (ord, _) = c.entry(p, idx, plan, lits, slots, &mut target)?;
                if matches!(ord, Ordering::Less) {
                    break;
                }
                if matches!(ord, Ordering::Greater) {
                    return Err(Error::Corrupt);
                }
                hits += 1;
                let hit = primary_hit_at(p, t, primary, &target, &mut b)?;
                trim_seen_record(&mut seen, hit, acc)?;
                trim_seen_emit(
                    &mut seen,
                    p,
                    q,
                    t,
                    &b.page[..usable(p) as usize],
                    hit.cell,
                    &mut b.rec,
                    &mut b.bytes,
                    acc,
                    out,
                )?;
            }
            if !{
                let emitted = acc.seen;
                trim_seen_finish_pass(&mut seen, hits, emitted, &mut acc.results.retained)
            }? {
                break;
            }
        }
        Ok(index_plan(plan))
    })();
    acc.results.retained -= seen.charged;
    result
}

pub fn scan_secondary(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    s: &Schema,
    plan: &IndexPlan,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    if matches!(plan.tail, IndexTail::Clustered(_)) {
        return scan_clustered(p, q, t, s, plan, acc, out);
    }
    let IndexTail::Primary(i) = plan.tail else {
        return Err(Error::Corrupt);
    };
    let ix = &s.indexes[i as usize];
    let Some(ti) = s.table_index(&ix.table) else {
        return Err(Error::Corrupt);
    };
    let Some(k) = &s.tables[ti as usize].cluster else {
        return Err(Error::Unsupported);
    };
    if !k.ordered {
        return Err(Error::Unsupported);
    }
    let primary = k.terms.clone();
    let slots = locator_slots(&ix.layout.keys, &primary)?;
    // Keep the planner's unbounded order proof (and reverse traversal direction)
    // independent of the `MAX_INDEX_IDS` cap on early truncation and `seen` tracking.
    let trim = match trim_index_order(s, q, t, plan, u64::MAX) {
        Some((limit, reverse)) => {
            let bounded = if limit <= MAX_INDEX_IDS {
                Some(limit)
            } else {
                None
            };
            if reverse {
                return scan_primary_secondary_rev(
                    p, q, t, plan, &primary, &slots, bounded, acc, out,
                );
            }
            bounded
        }
        None => None,
    };
    let cap: u64 = trim.unwrap_or(u64::MAX);
    let mut target: Vec<OwnedVal> = Vec::new();
    let mut b = scan_buffers(p);
    let mut seen = trim_seen_new(trim, acc.results.retained);
    let result: Result<_, Error> = (|| {
        let lits = &q.lits;
        loop {
            let mut eff = plan_for_phase(plan, 0);
            let mut c = IndexCursor::open_borrowed(p, plan.root, Some(eff));
            let mut hits = 0u64;
            while hits < cap && !acc.stopped {
                let Some(j) = c.next(p, lits)? else {
                    break;
                };
                let (ord, _) = c.entry(p, j, &eff, lits, &slots, &mut target)?;
                if matches!(ord, Ordering::Greater) {
                    if c.advance_phase(p, plan) {
                        eff = plan_for_phase_like(plan, 1);
                        continue;
                    }
                    break;
                }
                if matches!(ord, Ordering::Less) {
                    return Err(Error::Corrupt);
                }
                hits += 1;
                let hit = primary_hit_at(p, t, &primary, &target, &mut b)?;
                trim_seen_record(&mut seen, hit, acc)?;
                trim_seen_emit(
                    &mut seen,
                    p,
                    q,
                    t,
                    &b.page[..usable(p) as usize],
                    hit.cell,
                    &mut b.rec,
                    &mut b.bytes,
                    acc,
                    out,
                )?;
            }
            if !{
                let emitted = acc.seen;
                trim_seen_finish_pass(&mut seen, hits, emitted, &mut acc.results.retained)
            }? {
                break;
            }
        }
        Ok(index_plan(plan))
    })();
    acc.results.retained -= seen.charged;
    result
}

pub fn index_plan(plan: &IndexPlan) -> Plan {
    match plan.access {
        IndexAccess::All => {
            if matches!(plan.tail, IndexTail::Clustered(_)) {
                Plan::PrimaryIndex
            } else {
                Plan::IndexScan
            }
        }
        IndexAccess::Bounded(_, _, b) => {
            if b.equal {
                Plan::IndexEq
            } else {
                Plan::IndexRange
            }
        }
        IndexAccess::Composite(s) => {
            if s.eq_count > 0 && !s.has_range {
                Plan::IndexEq
            } else {
                Plan::IndexRange
            }
        }
    }
}

#[inline]
pub fn index_local_payload_at(
    page: &[u8],
    h: PageLayout,
    at: u64,
    max_local: u64,
) -> Option<(u64, u64)> {
    let u = page.len() as u64;
    if u > MAX_PAGE_SIZE || at >= h.count || h.count > 0xffff || h.first < 8 || h.first > u {
        return None;
    }
    let ptr = h.first.wrapping_add(at << 1);
    if u < 2 || ptr > u.wrapping_sub(2) {
        return None;
    }
    let off = load_u16_be(page, ptr) as u64;
    let skip = h.first.wrapping_sub(8);
    let p_at = off.wrapping_add(skip);
    if off < h.content || p_at.wrapping_add(1) > u {
        return None;
    }
    let b0 = page[p_at as usize];
    if b0 == 0 || b0 >= 0x80 {
        return None;
    }
    let total = b0 as u64;
    let start = p_at.wrapping_add(1);
    if total > max_local || total > u.wrapping_sub(start) {
        return None;
    }
    Some((start, total))
}

/// Caller invariant: `gen != 0` and `!(p.phase is .Poisoned)`.
#[inline(always)]
pub fn index_resident_slot(
    p: &mut Pager,
    pgno: u32,
    gen_: u64,
    limit: u64,
) -> Result<Option<u32>, Error> {
    let n = p.memo.pages.len() as u64;
    if n != 0 {
        let m = p.memo.pages[(pgno as u64 & (n - 1)) as usize];
        if m.gen_ == gen_ && m.page == pgno {
            let slot = m.slot as u64;
            if slot < p.pool.frames.len() as u64
                && let Some(f) = p.pool.frames[slot as usize]
                && f.incarnation.raw == m.incarnation.raw
                && f.tag.page.raw == pgno
                && !matches!(f.tag.version, VersionKey::Private(_))
            {
                count_request(p)?;
                if frame_needs_touch(f.heat, ReadHint::Seek) {
                    touch_frame_slow(&mut p.pool, FrameId { raw: m.slot }, ReadHint::Seek);
                }
                return Ok(Some(m.slot));
            }
        }
    }
    let Some(t) = main_resident(p, pgno, limit) else {
        return Ok(None);
    };
    memo_note(p, gen_, t);
    count_request(p)?;
    touch_frame(&mut p.pool, t.slot, ReadHint::Seek);
    Ok(Some(t.slot.raw))
}

/// Resident-only exact lookup for a single-term BINARY TEXT leading key in a
/// unique clustered (WITHOUT ROWID) index B-tree. Returns `.None` when any page is
/// missing, the cell overflows/uses a multi-byte varint, or a non-text key or
/// structural anomaly is encountered so the caller replays on the full cursor.
pub fn seek_resident_index_text<'a>(
    p: &'a mut Pager,
    root: u32,
    target: &[u8],
    desc: bool,
) -> Result<Option<LocalRow<'a>>, Error> {
    if matches!(p.phase, Phase::Poisoned) || root < 2 {
        return Ok(None);
    }
    let gen_ = seek_memo_gen_fast(p);
    if gen_ == 0 {
        return Ok(None);
    }
    let u = usable(p);
    let max_pg = page_count(p);
    let limit = main_seek_limit(p);
    let max_local = max_local_1b(u);
    let tlen = target.len() as u64;
    let t0 = if tlen >= 8 { load_u64_be(target, 0) } else { 0 };
    let t_tail = if tlen >= 8 {
        load_u64_be(target, tlen.wrapping_sub(8))
    } else {
        0
    };
    let fl: u8 = if desc { 1 } else { 0 };
    let mut cur = root;
    for _depth in 0..MAX_BTREE_DEPTH {
        if cur < 2 || cur as u64 > max_pg {
            return Ok(None);
        }
        let Some(slot) = index_resident_slot(p, cur, gen_, limit)? else {
            return Ok(None);
        };
        match seek_text_index_step(
            &p.pool.slabs[slot as usize][..u as usize],
            target,
            fl,
            t0,
            t_tail,
            max_local,
        ) {
            TextIndexStep::Local { start, total } => {
                return Ok(Some(LocalRow::Local(
                    &p.pool.slabs[slot as usize]
                        [start as usize..start.wrapping_add(total) as usize],
                )));
            }
            TextIndexStep::Missing => return Ok(Some(LocalRow::Missing)),
            TextIndexStep::Descend(next) => {
                cur = next;
            }
            TextIndexStep::Fallback => return Ok(None),
        }
    }
    Ok(None)
}

#[derive(Clone, Copy, Debug)]
pub enum TextIndexStep {
    Local { start: u64, total: u64 },
    Missing,
    Descend(u32),
    Fallback,
}

#[inline]
pub fn seek_text_index_step(
    page: &[u8],
    target: &[u8],
    fl: u8,
    t0: u64,
    t_tail: u64,
    max_local: u64,
) -> TextIndexStep {
    let Ok(h) = index_page_layout(page) else {
        return TextIndexStep::Fallback;
    };
    let packed = seek_page_text_bin(page, target, pack_meta(h, fl) | (1 << 52), t0, t_tail);
    let at = packed & 0xffff;
    let tag = packed >> 32;
    if tag == 4 {
        return TextIndexStep::Fallback;
    }
    if tag == 0 {
        let Some((start, total)) = index_local_payload_at(page, h, at, max_local) else {
            return TextIndexStep::Fallback;
        };
        return TextIndexStep::Local { start, total };
    }
    if h.kind == PAGE_LEAF_INDEX {
        return TextIndexStep::Missing;
    }
    let next = if at == h.count {
        let Ok(rc) = page_right_child(page, 0) else {
            return TextIndexStep::Fallback;
        };
        rc
    } else {
        let Ok(co) = h.cell(page, at) else {
            return TextIndexStep::Fallback;
        };
        let Ok(ch) = be32(page, co) else {
            return TextIndexStep::Fallback;
        };
        ch
    };
    if next < 2 {
        TextIndexStep::Fallback
    } else {
        TextIndexStep::Descend(next)
    }
}

/// Disk-capable exact lookup for a single-term BINARY TEXT leading key in a
/// clustered (WITHOUT ROWID) index B-tree. Warms `memo.pages` on cold/WAL
/// pages; returns `.None` to hand overflow, non-text, or malformed cells to
/// the general cursor.
pub fn seek_local_index_text<'a>(
    p: &'a mut Pager,
    root: u32,
    target: &[u8],
    desc: bool,
) -> Result<Option<LocalRow<'a>>, Error> {
    if matches!(p.phase, Phase::Poisoned) || root < 2 {
        return Ok(None);
    }
    let gen_ = seek_memo_gen_fast(p);
    let u = usable(p);
    let max_pg = page_count(p);
    let max_local = max_local_1b(u);
    let tlen = target.len() as u64;
    let t0 = if tlen >= 8 { load_u64_be(target, 0) } else { 0 };
    let t_tail = if tlen >= 8 {
        load_u64_be(target, tlen.wrapping_sub(8))
    } else {
        0
    };
    let fl: u8 = if desc { 1 } else { 0 };
    let mut cur = root;
    for _depth in 0..MAX_BTREE_DEPTH {
        if cur < 2 || cur as u64 > max_pg {
            return Ok(None);
        }
        let t = seek_fetch_ticket(p, cur, gen_)?;
        if gen_ == 0 && (matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned)) {
            return Ok(None);
        }
        match seek_text_index_step(
            &p.pool.slabs[t.slot.raw as usize][..u as usize],
            target,
            fl,
            t0,
            t_tail,
            max_local,
        ) {
            TextIndexStep::Local { start, total } => {
                return Ok(Some(LocalRow::Local(
                    &p.pool.slabs[t.slot.raw as usize]
                        [start as usize..start.wrapping_add(total) as usize],
                )));
            }
            TextIndexStep::Missing => return Ok(Some(LocalRow::Missing)),
            TextIndexStep::Descend(next) => {
                cur = next;
            }
            TextIndexStep::Fallback => return Ok(None),
        }
    }
    Ok(None)
}
