//! `pkg/zstd/zstd/decode/huff.blood`.
use super::*;

/// Dual-mode Huffman table:
/// - `rows`: 4 KiB L1-resident 11-bit 1-symbol table `nb | (sym << 8)`.
/// - `rows2`: 16 KiB lazy 12-bit 2-symbol table `tot_bits | (out_bits << 8) | ((s1 | (s2 << 8)) << 16)`,
///   built on demand for low-entropy 4-stream blocks (`>= 16384` B, or `>= 2048` B when already cached, `rem_s * 16 <= size * 10`, `<= 5.0` bits/sym) and cached across `kind == 3` blocks.
#[derive(Clone, Debug)]
pub(crate) struct Huff {
    pub(crate) log: u64,
    pub(crate) rows: Vec<u16>,
    pub(crate) rows2: Vec<u32>,
    pub(crate) has_rows2: bool,
}

pub(crate) fn huff_read(
    input: &[u8],
    at: &mut u64,
    min_rem: u64,
    table: &mut Huff,
) -> Result<(), Error> {
    if *at >= input.len() as u64 {
        return Err(Error::Truncated);
    }
    let header: u64 = input[*at as usize] as u64;
    *at = (*at).wrapping_add(1);
    let mut weights: [u8; 256] = [0u8; 256];
    let mut wcount: [u16; 16] = [0u16; 16];
    let mut w_len: u64 = 0;
    if header >= 128 {
        let count: u64 = header.wrapping_sub(127);
        let nbytes: u64 = count.wrapping_add(1) >> 1u64;
        if nbytes > (input.len() as u64).wrapping_sub(*at) {
            return Err(Error::Truncated);
        }
        for i in 0..nbytes {
            let byte: u64 = input[(*at).wrapping_add(i) as usize] as u64;
            let hi: u64 = byte >> 4u64;
            if hi > 11 {
                return Err(Error::Corrupt);
            }
            weights[(w_len & 255) as usize] = hi as u8;
            wcount[(hi & 15) as usize] = wcount[(hi & 15) as usize].wrapping_add(1);
            w_len = w_len.wrapping_add(1);
            if w_len < count {
                let lo: u64 = byte & 15;
                if lo > 11 {
                    return Err(Error::Corrupt);
                }
                weights[(w_len & 255) as usize] = lo as u8;
                wcount[(lo & 15) as usize] = wcount[(lo & 15) as usize].wrapping_add(1);
                w_len = w_len.wrapping_add(1);
            }
        }
        *at = (*at).wrapping_add(nbytes);
    } else {
        if header > (input.len() as u64).wrapping_sub(*at) {
            return Err(Error::Truncated);
        }
        let end: u64 = (*at).wrapping_add(header);
        let mut counts: [i16; 64] = [0i16; 64];
        let (acc, count_len): (u64, u64) =
            fse_read_counts_i16(&input[..end as usize], at, 11, 6, &mut counts)?;
        if acc < 5 || acc > 6 || count_len > 12 {
            return Err(Error::Corrupt);
        }
        let fsize: u64 = 1u64 << (acc & 15);
        let fsize_i: i64 = fsize as i64;
        let mut fsyms: [u8; 64] = [0u8; 64];
        let mut fnext: [u16; 16] = [0u16; 16];
        let mut fspread: [u8; 72] = [0u8; 72];
        let mut fsum: u64 = 0;
        let mut factive: u64 = 0;
        let mut fhigh: u64 = fsize;
        let mut fsp: u64 = 0;
        let mut fsv: u64 = 0;
        for sym in 0..count_len {
            let c: i64 = counts[(sym & 15) as usize] as i64;
            if c < -1 || c > fsize_i {
                return Err(Error::Corrupt);
            }
            if c == -1 {
                fhigh = fhigh.wrapping_sub(1);
                fsyms[(fhigh & 63) as usize] = sym as u8;
                fnext[(sym & 15) as usize] = (fsize << 1u64).wrapping_add(1) as u16;
                factive = factive.wrapping_add(1);
                fsum = fsum.wrapping_add(1);
            } else {
                let c_u: u64 = c as u64;
                fnext[(sym & 15) as usize] = (fsize << 1u64).wrapping_add(c_u) as u16;
                factive = factive.wrapping_add((if c_u > 0 { 1 } else { 0 }));
                fsum = fsum.wrapping_add(c_u);
                if fsp <= 64 {
                    store_u64_le(&mut fspread, fsp, fsv);
                    let mut k: u64 = 8;
                    while k < c_u && fsp.wrapping_add(k) <= 64 {
                        store_u64_le(&mut fspread, fsp.wrapping_add(k), fsv);
                        k = k.wrapping_add(8);
                    }
                }
                fsp = fsp.wrapping_add(c_u);
            }
            fsv = fsv.wrapping_add(0x0101_0101_0101_0101);
        }
        if fsum != fsize || factive < 2 {
            return Err(Error::Corrupt);
        }
        let fstep: u64 = (fsize >> 1u64)
            .wrapping_add((fsize >> 3u64))
            .wrapping_add(3);
        let fmask: u64 = fsize.wrapping_sub(1);
        let mut fpos: u64 = 0;
        let mut ftbl: [u32; 64] = [0u32; 64];
        if fsize <= 64 {
            if fhigh == fsize {
                let finv: u64 = if acc == 5 { 7 } else { 3 };
                let mut fsp2: u64 = 0;
                for i in 0..fsize {
                    let sym: u64 = fspread[(fsp2 & 63) as usize] as u64 & 15;
                    fsp2 = fsp2.wrapping_add(finv) & fmask;
                    let n: u64 = fnext[sym as usize] as u64;
                    fnext[sym as usize] = n.wrapping_add(1) as u16;
                    ftbl[i as usize] = (sym | (FSE_PACK_LUT64[(n & 255) as usize] >> 32u64)) as u32;
                }
            } else {
                for s2 in 0..fhigh {
                    fsyms[(fpos & 63) as usize] = fspread[(s2 & 63) as usize];
                    fpos = fpos.wrapping_add(fstep) & fmask;
                    while fpos >= fhigh {
                        fpos = fpos.wrapping_add(fstep) & fmask;
                    }
                }
                if fpos != 0 {
                    return Err(Error::Corrupt);
                }
                for i in 0..fsize {
                    let sym: u64 = fsyms[i as usize] as u64 & 15;
                    let n: u64 = fnext[sym as usize] as u64;
                    fnext[sym as usize] = n.wrapping_add(1) as u16;
                    ftbl[i as usize] = (sym | (FSE_PACK_LUT64[(n & 255) as usize] >> 32u64)) as u32;
                }
            }
        }
        let stream = &input[*at as usize..end as usize];
        let slen: u64 = stream.len() as u64;
        let mut br: RevBits = RevBits {
            bits: 0,
            ptr: 0,
            bc: 0,
        };
        let mut first: u64 = 0;
        let mut second: u64 = 0;
        if slen >= 8 {
            let mut wcount2: [u16; 16] = [0u16; 16];
            let last: u64 = stream[slen.wrapping_sub(1) as usize] as u64;
            if last == 0 {
                return Err(Error::Corrupt);
            }
            let pad: u64 = (last.leading_zeros() as u64).wrapping_sub(55);
            let slim: u64 = slen.wrapping_sub(8);
            let mut ptr: u64 = slim;
            let mut bits: u64 = load_u64_le(stream, slim);
            let amask: u64 = fmask;
            let mut bc: u64 = pad.wrapping_add(acc);
            first = (bits >> (64u64.wrapping_sub(bc) & 63)) & amask;
            bc = bc.wrapping_add(acc);
            second = (bits >> (64u64.wrapping_sub(bc) & 63)) & amask;
            while ptr >= 7 && ptr <= slim && w_len <= 244 {
                ptr = ptr.wrapping_sub(((bc >> 3u64) & 7));
                let mut rb: u64 = 64u64.wrapping_sub((bc & 7));
                bits = load_u64_le(stream, ptr);
                let mut e1: u64 = ftbl[(first & 63) as usize] as u64;
                let mut w1: u64 = e1 & 15;
                wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
                weights[w_len as usize] = w1 as u8;
                let mut nb1: u64 = (e1 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb1);
                first = (e1 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb1 as u32).wrapping_sub(1)),
                );
                let mut e2: u64 = ftbl[(second & 63) as usize] as u64;
                let mut w2: u64 = e2 & 15;
                wcount2[w2 as usize] = wcount2[w2 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(1) as usize] = w2 as u8;
                let mut nb2: u64 = (e2 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb2);
                second = (e2 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb2 as u32).wrapping_sub(1)),
                );
                e1 = ftbl[(first & 63) as usize] as u64;
                w1 = e1 & 15;
                wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(2) as usize] = w1 as u8;
                nb1 = (e1 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb1);
                first = (e1 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb1 as u32).wrapping_sub(1)),
                );
                e2 = ftbl[(second & 63) as usize] as u64;
                w2 = e2 & 15;
                wcount2[w2 as usize] = wcount2[w2 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(3) as usize] = w2 as u8;
                nb2 = (e2 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb2);
                second = (e2 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb2 as u32).wrapping_sub(1)),
                );
                e1 = ftbl[(first & 63) as usize] as u64;
                w1 = e1 & 15;
                wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(4) as usize] = w1 as u8;
                nb1 = (e1 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb1);
                first = (e1 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb1 as u32).wrapping_sub(1)),
                );
                e2 = ftbl[(second & 63) as usize] as u64;
                w2 = e2 & 15;
                wcount2[w2 as usize] = wcount2[w2 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(5) as usize] = w2 as u8;
                nb2 = (e2 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb2);
                second = (e2 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb2 as u32).wrapping_sub(1)),
                );
                e1 = ftbl[(first & 63) as usize] as u64;
                w1 = e1 & 15;
                wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(6) as usize] = w1 as u8;
                nb1 = (e1 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb1);
                first = (e1 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb1 as u32).wrapping_sub(1)),
                );
                e2 = ftbl[(second & 63) as usize] as u64;
                w2 = e2 & 15;
                wcount2[w2 as usize] = wcount2[w2 as usize].wrapping_add(1);
                weights[w_len.wrapping_add(7) as usize] = w2 as u8;
                nb2 = (e2 >> 8u64) & 15;
                rb = rb.wrapping_sub(nb2);
                second = (e2 >> 16u64).wrapping_add(
                    ((bits >> (rb & 63)) & 1u64.wrapping_shl(nb2 as u32).wrapping_sub(1)),
                );
                w_len = w_len.wrapping_add(8);
                bc = 64u64.wrapping_sub(rb);
            }
            loop {
                if bc > 48 {
                    let skip: u64 = bc >> 3u64;
                    if ptr < skip {
                        break;
                    }
                    ptr = ptr.wrapping_sub(skip);
                    bc = bc & 7;
                    if ptr > slim {
                        break;
                    }
                    bits = load_u64_le(stream, ptr);
                }
                if w_len >= 253 {
                    return Err(Error::Corrupt);
                }
                let e1: u64 = ftbl[(first & 63) as usize] as u64;
                let w1: u64 = e1 & 15;
                weights[w_len as usize] = w1 as u8;
                wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
                let nb1: u64 = (e1 >> 8u64) & 15;
                let rb1: u64 = 0u64.wrapping_sub(bc.wrapping_add(nb1));
                first = (e1 >> 16u64).wrapping_add(
                    ((bits >> (rb1 & 63)) & 1u64.wrapping_shl(nb1 as u32).wrapping_sub(1)),
                );
                let e2: u64 = ftbl[(second & 63) as usize] as u64;
                let w2: u64 = e2 & 15;
                weights[w_len.wrapping_add(1) as usize] = w2 as u8;
                wcount[w2 as usize] = wcount[w2 as usize].wrapping_add(1);
                w_len = w_len.wrapping_add(2);
                let nb2: u64 = (e2 >> 8u64) & 15;
                let rb2: u64 = rb1.wrapping_sub(nb2);
                second = (e2 >> 16u64).wrapping_add(
                    ((bits >> (rb2 & 63)) & 1u64.wrapping_shl(nb2 as u32).wrapping_sub(1)),
                );
                bc = 0u64.wrapping_sub(rb2);
            }
            for w in 1u64..12 {
                wcount[w as usize] = wcount[w as usize].wrapping_add(wcount2[w as usize]);
            }
            br = RevBits { bits, ptr, bc };
        } else {
            br = rev_init(stream)?;
            first = rev_read_checked(stream, &mut br, acc)?;
            second = rev_read_checked(stream, &mut br, acc)?;
        }
        let mut t_bits: u64 = br.bits;
        let mut t_ptr: u64 = br.ptr;
        let mut t_bc: u64 = br.bc;
        let t_slim: u64 = if slen >= 8 { slen.wrapping_sub(8) } else { 0 };
        loop {
            if w_len >= 254 {
                return Err(Error::Corrupt);
            }
            let e1: u64 = ftbl[(first & 63) as usize] as u64;
            let w1: u64 = e1 & 15;
            weights[w_len as usize] = w1 as u8;
            wcount[w1 as usize] = wcount[w1 as usize].wrapping_add(1);
            w_len = w_len.wrapping_add(1);
            let nb: u64 = (e1 >> 8u64) & 15;
            if t_ptr != 0 && slen >= 8 {
                let skip: u64 = t_bc >> 3u64;
                if t_ptr >= skip {
                    let np: u64 = t_ptr.wrapping_sub(skip);
                    if np <= t_slim {
                        t_ptr = np;
                        t_bc = t_bc & 7;
                        t_bits = load_u64_le(stream, t_ptr);
                    }
                } else {
                    t_bc = t_bc.wrapping_sub((t_ptr << 3u64));
                    t_ptr = 0;
                    t_bits = load_u64_le(stream, 0);
                }
            }
            if nb > (t_ptr << 3u64).wrapping_add(64u64.wrapping_sub(t_bc)) {
                let w2: u64 = ftbl[(second & 63) as usize] as u64 & 15;
                weights[w_len as usize] = w2 as u8;
                wcount[w2 as usize] = wcount[w2 as usize].wrapping_add(1);
                w_len = w_len.wrapping_add(1);
                break;
            }
            t_bc = t_bc.wrapping_add(nb);
            let next_st: u64 = (e1 >> 16u64).wrapping_add(
                ((t_bits >> (64u64.wrapping_sub(t_bc) & 63))
                    & 1u64.wrapping_shl(nb as u32).wrapping_sub(1)),
            );
            first = second;
            second = next_st;
        }
        *at = end;
    }
    let mut total: u64 = 0;
    for w in 1..12u64 {
        total =
            total.wrapping_add(((wcount[(w & 15) as usize] as u64) << (w.wrapping_sub(1) & 15)));
    }
    if total == 0 {
        return Err(Error::Corrupt);
    }
    let depth: u64 = log2(total).wrapping_add(1);
    if depth > 11 {
        return Err(Error::Corrupt);
    }
    let left: u64 = (1u64 << (depth & 15)).wrapping_sub(total);
    if (left & left.wrapping_sub(1)) != 0 {
        return Err(Error::Corrupt);
    }
    let last_w: u64 = log2(left).wrapping_add(1);
    weights[(w_len & 255) as usize] = last_w as u8;
    wcount[(last_w & 15) as usize] = wcount[(last_w & 15) as usize].wrapping_add(1);
    w_len = w_len.wrapping_add(1);
    let wc1: u64 = wcount[1] as u64;
    if wc1 < 2 || (wc1 & 1) != 0 {
        return Err(Error::Corrupt);
    }
    let mut off: [u16; 16] = [0u16; 16];
    off[0] = 256;
    let mut cur_off: u64 = 0;
    for w in 1..depth.wrapping_add(1) {
        let wc: u64 = wcount[(w & 15) as usize] as u64;
        off[(w & 15) as usize] = cur_off as u16;
        cur_off = cur_off.wrapping_add(wc);
    }
    if (input.len() as u64).wrapping_sub(*at) < min_rem {
        return Err(Error::Truncated);
    }
    // Counting-sort symbols by weight (weight 0 routed to discard half [256..511]) so each weight's fill is a tight, uniform-stride loop.
    let mut sorted: [u8; 512] = [0u8; 512];
    let mut symbol: u64 = 0;
    let w_lim8: u64 = if w_len <= 256 { w_len & 504 } else { 0 };
    while symbol < w_lim8 {
        let ww: u64 = load_u64_le(&weights, symbol);
        if ww != 0 {
            let w0: u64 = ww & 15;
            let d0: u64 = off[w0 as usize] as u64;
            sorted[(d0 & 511) as usize] = symbol as u8;
            off[w0 as usize] = d0.wrapping_add(1) as u16;
            let w1: u64 = (ww >> 8u64) & 15;
            let d1: u64 = off[w1 as usize] as u64;
            sorted[(d1 & 511) as usize] = symbol.wrapping_add(1) as u8;
            off[w1 as usize] = d1.wrapping_add(1) as u16;
            let w2: u64 = (ww >> 16u64) & 15;
            let d2: u64 = off[w2 as usize] as u64;
            sorted[(d2 & 511) as usize] = symbol.wrapping_add(2) as u8;
            off[w2 as usize] = d2.wrapping_add(1) as u16;
            let w3: u64 = (ww >> 24u64) & 15;
            let d3: u64 = off[w3 as usize] as u64;
            sorted[(d3 & 511) as usize] = symbol.wrapping_add(3) as u8;
            off[w3 as usize] = d3.wrapping_add(1) as u16;
            let w4: u64 = (ww >> 32u64) & 15;
            let d4: u64 = off[w4 as usize] as u64;
            sorted[(d4 & 511) as usize] = symbol.wrapping_add(4) as u8;
            off[w4 as usize] = d4.wrapping_add(1) as u16;
            let w5: u64 = (ww >> 40u64) & 15;
            let d5: u64 = off[w5 as usize] as u64;
            sorted[(d5 & 511) as usize] = symbol.wrapping_add(5) as u8;
            off[w5 as usize] = d5.wrapping_add(1) as u16;
            let w6: u64 = (ww >> 48u64) & 15;
            let d6: u64 = off[w6 as usize] as u64;
            sorted[(d6 & 511) as usize] = symbol.wrapping_add(6) as u8;
            off[w6 as usize] = d6.wrapping_add(1) as u16;
            let w7: u64 = (ww >> 56u64) & 15;
            let d7: u64 = off[w7 as usize] as u64;
            sorted[(d7 & 511) as usize] = symbol.wrapping_add(7) as u8;
            off[w7 as usize] = d7.wrapping_add(1) as u16;
        }
        symbol = symbol.wrapping_add(8);
    }
    while symbol < w_len {
        let w: u64 = weights[(symbol & 255) as usize] as u64 & 15;
        let dst_idx: u64 = off[w as usize] as u64;
        sorted[(dst_idx & 511) as usize] = symbol as u8;
        off[w as usize] = dst_idx.wrapping_add(1) as u16;
        symbol = symbol.wrapping_add(1);
    }
    if table.rows.len() < 2048 {
        huff_grow_rows(table);
    }
    let hr = &mut table.rows[..2048];
    let scale: u64 = 11u64.wrapping_sub(depth);
    let dp1: u64 = depth.wrapping_add(1);
    let mut pos: u64 = 0;
    let mut s_start: u64 = 0;
    for w in 1..depth.wrapping_add(1) {
        let wc: u64 = wcount[(w & 15) as usize] as u64;
        let s_end: u64 = s_start.wrapping_add(wc);
        let fill: u64 = 1u64 << (w.wrapping_sub(1).wrapping_add(scale) & 15);
        let nb: u64 = dp1.wrapping_sub(w);
        if wc > 0 {
            if fill == 1 {
                let p0: u64 = pos;
                if wc <= 2048 && p0 <= 2048u64.wrapping_sub(wc) {
                    for j in 0..wc {
                        hr[p0.wrapping_add(j) as usize] = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                    }
                    pos = p0.wrapping_add(wc);
                }
            } else if fill == 2 {
                let p0: u64 = pos;
                if wc <= 1024 && p0 <= 2048u64.wrapping_sub((wc << 1u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let p: u64 = p0.wrapping_add((j << 1u64));
                        hr[p as usize] = e;
                        hr[p.wrapping_add(1) as usize] = e;
                    }
                    pos = p0.wrapping_add((wc << 1u64));
                }
            } else if fill == 4 {
                let p0: u64 = pos;
                if wc <= 512 && p0 <= 2048u64.wrapping_sub((wc << 2u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let p: u64 = p0.wrapping_add((j << 2u64));
                        hr[p as usize] = e;
                        hr[p.wrapping_add(1) as usize] = e;
                        hr[p.wrapping_add(2) as usize] = e;
                        hr[p.wrapping_add(3) as usize] = e;
                    }
                    pos = p0.wrapping_add((wc << 2u64));
                }
            } else if fill == 8 {
                let p0: u64 = pos;
                if wc <= 256 && p0 <= 2048u64.wrapping_sub((wc << 3u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let p: u64 = p0.wrapping_add((j << 3u64));
                        hr[p as usize] = e;
                        hr[p.wrapping_add(1) as usize] = e;
                        hr[p.wrapping_add(2) as usize] = e;
                        hr[p.wrapping_add(3) as usize] = e;
                        hr[p.wrapping_add(4) as usize] = e;
                        hr[p.wrapping_add(5) as usize] = e;
                        hr[p.wrapping_add(6) as usize] = e;
                        hr[p.wrapping_add(7) as usize] = e;
                    }
                    pos = p0.wrapping_add((wc << 3u64));
                }
            } else if fill == 16 {
                let p0: u64 = pos;
                if wc <= 128 && p0 <= 2048u64.wrapping_sub((wc << 4u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        U16x16::splat(e).store(hr, p0.wrapping_add((j << 4u64)) as usize);
                    }
                    pos = p0.wrapping_add((wc << 4u64));
                }
            } else if fill == 32 {
                let p0: u64 = pos;
                if wc <= 64 && p0 <= 2048u64.wrapping_sub((wc << 5u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let v: U16x16 = U16x16::splat(e);
                        let p: u64 = p0.wrapping_add((j << 5u64));
                        v.store(hr, p as usize);
                        v.store(hr, p.wrapping_add(16) as usize);
                    }
                    pos = p0.wrapping_add((wc << 5u64));
                }
            } else if fill == 64 {
                let p0: u64 = pos;
                if wc <= 32 && p0 <= 2048u64.wrapping_sub((wc << 6u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let v: U16x16 = U16x16::splat(e);
                        let p: u64 = p0.wrapping_add((j << 6u64));
                        v.store(hr, p as usize);
                        v.store(hr, p.wrapping_add(16) as usize);
                        v.store(hr, p.wrapping_add(32) as usize);
                        v.store(hr, p.wrapping_add(48) as usize);
                    }
                    pos = p0.wrapping_add((wc << 6u64));
                }
            } else if fill == 128 {
                let p0: u64 = pos;
                if wc <= 16 && p0 <= 2048u64.wrapping_sub((wc << 7u64)) {
                    for j in 0..wc {
                        let e: u16 = (nb
                            | ((sorted[(s_start.wrapping_add(j) & 255) as usize] as u64) << 8u64))
                            as u16;
                        let v: U16x16 = U16x16::splat(e);
                        let p: u64 = p0.wrapping_add((j << 7u64));
                        v.store(hr, p as usize);
                        v.store(hr, p.wrapping_add(16) as usize);
                        v.store(hr, p.wrapping_add(32) as usize);
                        v.store(hr, p.wrapping_add(48) as usize);
                        v.store(hr, p.wrapping_add(64) as usize);
                        v.store(hr, p.wrapping_add(80) as usize);
                        v.store(hr, p.wrapping_add(96) as usize);
                        v.store(hr, p.wrapping_add(112) as usize);
                    }
                    pos = p0.wrapping_add((wc << 7u64));
                }
            } else {
                for k in s_start..s_end {
                    let e: u16 = (nb | ((sorted[(k & 255) as usize] as u64) << 8u64)) as u16;
                    let v: U16x16 = U16x16::splat(e);
                    let mut j: u64 = 0;
                    while j.wrapping_add(128) <= fill && pos.wrapping_add(j) <= 1920 {
                        v.store(hr, pos.wrapping_add(j) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(16) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(32) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(48) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(64) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(80) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(96) as usize);
                        v.store(hr, pos.wrapping_add(j).wrapping_add(112) as usize);
                        j = j.wrapping_add(128);
                    }
                    pos = pos.wrapping_add(fill);
                }
            }
        }
        s_start = s_end;
    }
    table.log = depth;
    table.has_rows2 = false;
    Ok(())
}

pub(crate) fn huff_ensure_rows2(table: &mut Huff) {
    if table.has_rows2 || table.rows.len() < 2048 {
        return;
    }
    if table.rows2.len() < 4096 {
        huff_grow_rows2(table);
    }
    if table.rows2.len() < 4096 {
        return;
    }
    let hr1 = &table.rows[..2048];
    let hr2 = &mut table.rows2[..4096];
    if hr1.len() >= 2048 && hr2.len() >= 4096 {
        let min_l: u64 = hr1[2047] as u64 & 15;
        if min_l == 0 || min_l > 11 {
            return;
        }
        let mut pos1: u64 = 0;
        while pos1 < 2048 {
            let e1: u64 = hr1[(pos1 & 2047) as usize] as u64;
            let l1: u64 = e1 & 15;
            if l1 == 0 || l1 > 11 {
                return;
            }
            let s1: u64 = e1 >> 8u64;
            let rem1: u64 = 12u64.wrapping_sub(l1);
            let fill1: u64 = 1u64 << (11u64.wrapping_sub(l1) & 15);
            let fill12: u64 = fill1 << 1u64;
            let pos: u64 = pos1 << 1u64;
            let ent1: u32 = (l1 | (8u64 << 8u64) | (s1 << 16u64)) as u32;
            if min_l > rem1 {
                if pos <= 4096 && fill12 <= 4096u64.wrapping_sub(pos) {
                    for k in 0..fill12 {
                        hr2[pos.wrapping_add(k) as usize] = ent1;
                    }
                }
                pos1 = pos1.wrapping_add(fill1);
                continue;
            }
            let base_ent2: u64 = (16u64 << 8u64) | (s1 << 16u64);
            let sh: u64 = l1.wrapping_sub(1) & 15;
            let mut j: u64 = 0;
            while j < fill12 {
                let e2: u64 = hr1[(j.wrapping_shl(sh as u32) & 2047) as usize] as u64;
                let l2: u64 = e2 & 15;
                if l2 > 0 && l2 <= rem1 {
                    let s2: u64 = e2 >> 8u64;
                    let run: u64 = 1u64 << (rem1.wrapping_sub(l2) & 15);
                    let ent: u32 = (base_ent2 | l1.wrapping_add(l2) | (s2 << 24u64)) as u32;
                    let dst_at: u64 = pos.wrapping_add(j);
                    if dst_at <= 4096 && run <= 4096u64.wrapping_sub(dst_at) {
                        for k in 0..run {
                            hr2[dst_at.wrapping_add(k) as usize] = ent;
                        }
                    }
                    j = j.wrapping_add(run);
                } else {
                    hr2[(pos.wrapping_add(j) & 4095) as usize] = ent1;
                    j = j.wrapping_add(1);
                }
            }
            pos1 = pos1.wrapping_add(fill1);
        }
        table.has_rows2 = true;
    }
}

pub(crate) fn huff_tail(
    input: &[u8],
    count: u64,
    i0: u64,
    br0: RevBits,
    log: u64,
    rows: &[u16],
    dst: &mut [u8],
    out_at: u64,
) -> Result<(), Error> {
    if log == 0 || log > 11 || rows.len() < 2048 {
        return Err(Error::Corrupt);
    }
    if out_at > dst.len() as u64 || count > (dst.len() as u64).wrapping_sub(out_at) {
        return Err(Error::Corrupt);
    }
    let tbl = &rows[..2048];
    let mut i: u64 = i0;
    let mut bits: u64 = br0.bits;
    let mut ptr: u64 = br0.ptr;
    let mut bc: u64 = br0.bc;
    let ilen: u64 = input.len() as u64;
    if count >= 5
        && ilen >= 16
        && bc <= 64
        && ptr >= 8
        && ptr <= ilen.wrapping_sub(8)
        && dst.len() <= 1_073_741_824
        && out_at <= (dst.len() as u64).wrapping_sub(count)
    {
        let slim: u64 = ilen.wrapping_sub(8);
        let lim_i: u64 = count.wrapping_sub(5);
        let mut p: u64 = ptr.wrapping_sub((bc >> 3u64));
        let mut rbc: u64 = bc & 7;
        while i <= lim_i && p >= 8 && p <= slim {
            let mut k: u64 = load_u64_le(input, p).wrapping_shl(rbc as u32);
            let e1: u64 = tbl[(k >> 53u64) as usize] as u64;
            k = k << (e1 & 63);
            dst[out_at.wrapping_add(i) as usize] = (e1 >> 8u64) as u8;
            let e2: u64 = tbl[(k >> 53u64) as usize] as u64;
            k = k << (e2 & 63);
            dst[out_at.wrapping_add(i).wrapping_add(1) as usize] = (e2 >> 8u64) as u8;
            let e3: u64 = tbl[(k >> 53u64) as usize] as u64;
            k = k << (e3 & 63);
            dst[out_at.wrapping_add(i).wrapping_add(2) as usize] = (e3 >> 8u64) as u8;
            let e4: u64 = tbl[(k >> 53u64) as usize] as u64;
            k = k << (e4 & 63);
            dst[out_at.wrapping_add(i).wrapping_add(3) as usize] = (e4 >> 8u64) as u8;
            let e5: u64 = tbl[(k >> 53u64) as usize] as u64;
            dst[out_at.wrapping_add(i).wrapping_add(4) as usize] = (e5 >> 8u64) as u8;
            // Each entry has 1 <= nb <= 11 with bits 4..7 clear, so 5 * 11 = 55 <= 63 never carries into symbol bits.
            let nb: u64 = rbc.wrapping_add(
                (e1.wrapping_add(e2)
                    .wrapping_add(e3)
                    .wrapping_add(e4)
                    .wrapping_add(e5)
                    & 63),
            );
            p = p.wrapping_sub((nb >> 3u64));
            rbc = nb & 7;
            i = i.wrapping_add(5);
        }
        if i > i0 && p <= slim {
            ptr = p;
            bc = rbc;
            if ptr == 0 && i < count {
                bits = load_u64_le(input, p);
            }
        }
    }
    if ilen >= 8 && bc <= 64 {
        let slim: u64 = ilen.wrapping_sub(8);
        while ptr > 0 && i < count {
            let skip: u64 = bc >> 3u64;
            if ptr >= skip {
                ptr = ptr.wrapping_sub(skip);
                bc = bc & 7;
                if ptr <= slim {
                    bits = load_u64_le(input, ptr);
                } else {
                    break;
                }
            } else {
                bc = bc.wrapping_sub((ptr << 3u64));
                ptr = 0;
                bits = load_u64_le(input, 0);
            }
            if count >= 4 && i <= count.wrapping_sub(4) && bc <= 20 {
                let mut k: u64 = bits << (bc & 63);
                while bc <= 20 && i <= count.wrapping_sub(4) {
                    let e1: u64 = tbl[(k >> 53u64) as usize] as u64;
                    k = k << (e1 & 63);
                    dst[out_at.wrapping_add(i) as usize] = (e1 >> 8u64) as u8;
                    let e2: u64 = tbl[(k >> 53u64) as usize] as u64;
                    k = k << (e2 & 63);
                    dst[out_at.wrapping_add(i).wrapping_add(1) as usize] = (e2 >> 8u64) as u8;
                    let e3: u64 = tbl[(k >> 53u64) as usize] as u64;
                    k = k << (e3 & 63);
                    dst[out_at.wrapping_add(i).wrapping_add(2) as usize] = (e3 >> 8u64) as u8;
                    let e4: u64 = tbl[(k >> 53u64) as usize] as u64;
                    k = k << (e4 & 63);
                    dst[out_at.wrapping_add(i).wrapping_add(3) as usize] = (e4 >> 8u64) as u8;
                    bc = bc
                        .wrapping_add((e1.wrapping_add(e2).wrapping_add(e3).wrapping_add(e4) & 63));
                    i = i.wrapping_add(4);
                }
            } else {
                let lim_bc: u64 = 64u64.wrapping_sub(log);
                while i < count && bc <= lim_bc {
                    let e: u64 = tbl[((bits << (bc & 63)) >> 53u64) as usize] as u64;
                    bc = bc.wrapping_add((e & 15));
                    dst[out_at.wrapping_add(i) as usize] = (e >> 8u64) as u8;
                    i = i.wrapping_add(1);
                }
                if ptr == 0 {
                    break;
                }
            }
        }
    }
    if ptr == 0 && bc <= 64 {
        let mut k: u64 = if bc < 64 {
            bits.wrapping_shl(bc as u32)
        } else {
            0
        };
        if count >= 4 {
            let lim4: u64 = count.wrapping_sub(4);
            while i <= lim4 && bc <= 20 {
                let e1: u64 = tbl[(k >> 53u64) as usize] as u64;
                k = k << (e1 & 63);
                dst[out_at.wrapping_add(i) as usize] = (e1 >> 8u64) as u8;
                let e2: u64 = tbl[(k >> 53u64) as usize] as u64;
                k = k << (e2 & 63);
                dst[out_at.wrapping_add(i).wrapping_add(1) as usize] = (e2 >> 8u64) as u8;
                let e3: u64 = tbl[(k >> 53u64) as usize] as u64;
                k = k << (e3 & 63);
                dst[out_at.wrapping_add(i).wrapping_add(2) as usize] = (e3 >> 8u64) as u8;
                let e4: u64 = tbl[(k >> 53u64) as usize] as u64;
                k = k << (e4 & 63);
                dst[out_at.wrapping_add(i).wrapping_add(3) as usize] = (e4 >> 8u64) as u8;
                bc = bc.wrapping_add((e1.wrapping_add(e2).wrapping_add(e3).wrapping_add(e4) & 63));
                i = i.wrapping_add(4);
            }
        }
        while i < count {
            let e: u64 = tbl[(k >> 53u64) as usize] as u64;
            let nb: u64 = e & 15;
            if bc.wrapping_add(nb) > 64 {
                return Err(Error::Corrupt);
            }
            bc = bc.wrapping_add(nb);
            k = k << (nb & 63);
            dst[out_at.wrapping_add(i) as usize] = (e >> 8u64) as u8;
            i = i.wrapping_add(1);
        }
        if bc != 64 {
            return Err(Error::Corrupt);
        }
        return Ok(());
    }
    if ptr != 0 || bc != 64 {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub(crate) fn huff_stream(
    input: &[u8],
    count: u64,
    log: u64,
    rows: &[u16],
    dst: &mut [u8],
    out_at: u64,
) -> Result<(), Error> {
    if log == 0 || log > 11 || rows.len() < 2048 {
        return Err(Error::Corrupt);
    }
    if out_at > dst.len() as u64 || count > (dst.len() as u64).wrapping_sub(out_at) {
        return Err(Error::Corrupt);
    }
    huff_tail(input, count, 0, rev_init(input)?, log, rows, dst, out_at)
}

/// 4-stream 2-symbol 64-bit-accumulated Huffman loop (`Depth=1`, zero inner bounds-check traps).
pub(crate) fn huff_4stream_2sym(
    src: &[u8],
    n1: u64,
    n2: u64,
    n3: u64,
    each: u64,
    last_n: u64,
    log: u64,
    rows1: &[u16],
    rows2: &[u32],
    dst: &mut [u8],
) -> Result<(), Error> {
    let dlen: u64 = dst.len() as u64;
    if log == 0 || log > 11 || rows1.len() < 2048 || rows2.len() < 4096 {
        return Err(Error::Corrupt);
    }
    let total_out: u64 = each.wrapping_mul(3).wrapping_add(last_n);
    if each > BLOCK_MAX
        || last_n > each
        || total_out != dlen
        || (dlen as i64) < 0
        || dlen > BLOCK_MAX
        || (src.len() as u64 as i64) < 0
        || src.len() as u64 > BLOCK_MAX
    {
        return Err(Error::Corrupt);
    }
    let off2: u64 = n1;
    let off3: u64 = n1.wrapping_add(n2);
    let off4: u64 = off3.wrapping_add(n3);
    if n1 > BLOCK_MAX || n2 > BLOCK_MAX || n3 > BLOCK_MAX || off4 >= src.len() as u64 {
        return Err(Error::Corrupt);
    }
    let n4: u64 = (src.len() as u64).wrapping_sub(off4);
    let tbl1 = &rows1[..2048];
    let tbl2 = &rows2[..4096];
    let mut o1: u64 = 0;
    let mut o2: u64 = each;
    let mut o3: u64 = each.wrapping_mul(2);
    let mut o4: u64 = each.wrapping_mul(3);
    let pad_o: u64 = 23;
    let min_n: u64 = 16;
    if last_n >= pad_o
        && dlen >= pad_o
        && src.len() as u64 >= min_n.wrapping_mul(4)
        && n1 >= min_n
        && n2 >= min_n
        && n3 >= min_n
        && n4 >= min_n
        && off2 >= min_n
        && off2 < src.len() as u64
        && off3 >= min_n.wrapping_mul(2)
        && off3 < src.len() as u64
        && off4 >= min_n.wrapping_mul(3)
        && off4 < src.len() as u64
    {
        let l1: u64 = src[off2.wrapping_sub(1) as usize] as u64;
        let l2: u64 = src[off3.wrapping_sub(1) as usize] as u64;
        let l3: u64 = src[off4.wrapping_sub(1) as usize] as u64;
        let l4: u64 = src[(src.len() as u64).wrapping_sub(1) as usize] as u64;
        if l1 == 0 || l2 == 0 || l3 == 0 || l4 == 0 {
            return Err(Error::Corrupt);
        }
        let pad1: u64 = (l1.leading_zeros() as u64).wrapping_sub(55);
        let pad2: u64 = (l2.leading_zeros() as u64).wrapping_sub(55);
        let pad3: u64 = (l3.leading_zeros() as u64).wrapping_sub(55);
        let pad4: u64 = (l4.leading_zeros() as u64).wrapping_sub(55);
        let mut p1: u64 = off2.wrapping_sub(8).wrapping_sub((pad1 >> 3u64));
        let mut p2: u64 = off3.wrapping_sub(8).wrapping_sub((pad2 >> 3u64));
        let mut p3: u64 = off4.wrapping_sub(8).wrapping_sub((pad3 >> 3u64));
        let mut p4: u64 = (src.len() as u64)
            .wrapping_sub(8)
            .wrapping_sub((pad4 >> 3u64));
        let slim: u64 = (src.len() as u64).wrapping_sub(8);
        let dlim: u64 = dlen.wrapping_sub(pad_o);
        let lim1: u64 = each.wrapping_sub(pad_o);
        let lim2: u64 = o3.wrapping_sub(pad_o);
        let lim3: u64 = o4.wrapping_sub(pad_o);
        let lim4: u64 = dlim;
        let lo1: u64 = 8;
        let lo2: u64 = off2.wrapping_add(lo1);
        let lo3: u64 = off3.wrapping_add(lo1);
        let lo4: u64 = off4.wrapping_add(lo1);
        if p1 <= slim && p2 <= slim && p3 <= slim && p4 <= slim {
            let mut k1: u64 = (load_u64_le(src, p1) | 1) << (pad1 & 7);
            let mut k2: u64 = (load_u64_le(src, p2) | 1) << (pad2 & 7);
            let mut k3: u64 = (load_u64_le(src, p3) | 1) << (pad3 & 7);
            let mut k4: u64 = (load_u64_le(src, p4) | 1) << (pad4 & 7);
            loop {
                if o1 > lim1
                    || o2 > lim2
                    || o3 > lim3
                    || o4 > lim4
                    || p1 < lo1
                    || p2 < lo2
                    || p3 < lo3
                    || p4 < lo4
                {
                    break;
                }
                let bo1: u64 = (lim1.wrapping_sub(o1) >> 3u64).wrapping_add(1);
                let bo2: u64 = (lim2.wrapping_sub(o2) >> 3u64).wrapping_add(1);
                let bo3: u64 = (lim3.wrapping_sub(o3) >> 3u64).wrapping_add(1);
                let bo4: u64 = (lim4.wrapping_sub(o4) >> 3u64).wrapping_add(1);
                let bp1: u64 = (p1.wrapping_sub(lo1) >> 3u64).wrapping_add(1);
                let bp2: u64 = (p2.wrapping_sub(lo2) >> 3u64).wrapping_add(1);
                let bp3: u64 = (p3.wrapping_sub(lo3) >> 3u64).wrapping_add(1);
                let bp4: u64 = (p4.wrapping_sub(lo4) >> 3u64).wrapping_add(1);
                let mut b: u64 = min_u64(
                    min_u64(min_u64(bo1, bo2), min_u64(bo3, bo4)),
                    min_u64(min_u64(bp1, bp2), min_u64(bp3, bp4)),
                );
                while b > 0 {
                    if o1 > dlim || o2 > dlim || o3 > dlim || o4 > dlim {
                        break;
                    }
                    let mut e1: u64 = 0;
                    let mut e2: u64 = 0;
                    let mut w1: u64 = 0;
                    let mut w2: u64 = 0;
                    let mut f1: u64 = 0;
                    let mut f2: u64 = 0;
                    e1 = tbl2[(k1 >> 52u64) as usize] as u64;
                    k1 = k1 << (e1 & 63);
                    w1 = e1 >> 16u64;
                    f1 = (e1 >> 8u64) & 31;
                    e2 = tbl2[(k2 >> 52u64) as usize] as u64;
                    k2 = k2 << (e2 & 63);
                    w2 = e2 >> 16u64;
                    f2 = (e2 >> 8u64) & 31;
                    e1 = tbl2[(k1 >> 52u64) as usize] as u64;
                    k1 = k1 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k2 >> 52u64) as usize] as u64;
                    k2 = k2 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    e1 = tbl2[(k1 >> 52u64) as usize] as u64;
                    k1 = k1 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k2 >> 52u64) as usize] as u64;
                    k2 = k2 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    e1 = tbl2[(k1 >> 52u64) as usize] as u64;
                    k1 = k1 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k2 >> 52u64) as usize] as u64;
                    k2 = k2 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    store_u64_le(dst, o1, w1);
                    o1 = o1.wrapping_add(((f1 >> 3u64) & 15));
                    store_u64_le(dst, o2, w2);
                    o2 = o2.wrapping_add(((f2 >> 3u64) & 15));
                    let c1: u64 = k1.trailing_zeros() as u64;
                    p1 = p1.wrapping_sub(((c1 >> 3u64) & 7));
                    let c2: u64 = k2.trailing_zeros() as u64;
                    p2 = p2.wrapping_sub(((c2 >> 3u64) & 7));
                    let rp1: u64 = if p1 <= slim { p1 } else { slim };
                    let rp2: u64 = if p2 <= slim { p2 } else { slim };
                    k1 = (load_u64_le(src, rp1) | 1) << (c1 & 7);
                    k2 = (load_u64_le(src, rp2) | 1) << (c2 & 7);
                    e1 = tbl2[(k3 >> 52u64) as usize] as u64;
                    k3 = k3 << (e1 & 63);
                    w1 = e1 >> 16u64;
                    f1 = (e1 >> 8u64) & 31;
                    e2 = tbl2[(k4 >> 52u64) as usize] as u64;
                    k4 = k4 << (e2 & 63);
                    w2 = e2 >> 16u64;
                    f2 = (e2 >> 8u64) & 31;
                    e1 = tbl2[(k3 >> 52u64) as usize] as u64;
                    k3 = k3 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k4 >> 52u64) as usize] as u64;
                    k4 = k4 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    e1 = tbl2[(k3 >> 52u64) as usize] as u64;
                    k3 = k3 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k4 >> 52u64) as usize] as u64;
                    k4 = k4 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    e1 = tbl2[(k3 >> 52u64) as usize] as u64;
                    k3 = k3 << (e1 & 63);
                    w1 = w1 | (e1 >> 16u64).wrapping_shl(f1 as u32);
                    f1 = f1.wrapping_add(((e1 >> 8u64) & 31));
                    e2 = tbl2[(k4 >> 52u64) as usize] as u64;
                    k4 = k4 << (e2 & 63);
                    w2 = w2 | (e2 >> 16u64).wrapping_shl(f2 as u32);
                    f2 = f2.wrapping_add(((e2 >> 8u64) & 31));
                    store_u64_le(dst, o3, w1);
                    o3 = o3.wrapping_add(((f1 >> 3u64) & 15));
                    store_u64_le(dst, o4, w2);
                    o4 = o4.wrapping_add(((f2 >> 3u64) & 15));
                    let c3: u64 = k3.trailing_zeros() as u64;
                    p3 = p3.wrapping_sub(((c3 >> 3u64) & 7));
                    let c4: u64 = k4.trailing_zeros() as u64;
                    p4 = p4.wrapping_sub(((c4 >> 3u64) & 7));
                    let rp3: u64 = if p3 <= slim { p3 } else { slim };
                    let rp4: u64 = if p4 <= slim { p4 } else { slim };
                    k3 = (load_u64_le(src, rp3) | 1) << (c3 & 7);
                    k4 = (load_u64_le(src, rp4) | 1) << (c4 & 7);
                    b = b.wrapping_sub(1);
                }
            }
            if p1 > slim
                || p2 < off2
                || p2 > slim
                || p3 < off3
                || p3 > slim
                || p4 < off4
                || p4 > slim
            {
                return Err(Error::Corrupt);
            }
            if o1 > each
                || o2 < each
                || o2 > each.wrapping_mul(2)
                || o3 < each.wrapping_mul(2)
                || o3 > each.wrapping_mul(3)
                || o4 < each.wrapping_mul(3)
                || o4 > dlen
            {
                return Err(Error::Corrupt);
            }
            let b1: RevBits = RevBits {
                ptr: p1,
                bits: load_u64_le(src, p1),
                bc: k1.trailing_zeros() as u64 & 7,
            };
            let b2: RevBits = RevBits {
                ptr: p2.wrapping_sub(off2),
                bits: load_u64_le(src, p2),
                bc: k2.trailing_zeros() as u64 & 7,
            };
            let b3: RevBits = RevBits {
                ptr: p3.wrapping_sub(off3),
                bits: load_u64_le(src, p3),
                bc: k3.trailing_zeros() as u64 & 7,
            };
            let b4: RevBits = RevBits {
                ptr: p4.wrapping_sub(off4),
                bits: load_u64_le(src, p4),
                bc: k4.trailing_zeros() as u64 & 7,
            };
            if off2 > off3 || off3 > off4 || off4 > src.len() as u64 {
                return Err(Error::Corrupt);
            }
            huff_tail(
                &src[..off2 as usize],
                each,
                o1,
                b1,
                log,
                tbl1,
                &mut dst[..dlen as usize],
                0,
            )?;
            huff_tail(
                &src[off2 as usize..off3 as usize],
                each,
                o2.wrapping_sub(each),
                b2,
                log,
                tbl1,
                &mut dst[..dlen as usize],
                each,
            )?;
            huff_tail(
                &src[off3 as usize..off4 as usize],
                each,
                o3.wrapping_sub(each.wrapping_mul(2)),
                b3,
                log,
                tbl1,
                &mut dst[..dlen as usize],
                each.wrapping_mul(2),
            )?;
            huff_tail(
                &src[off4 as usize..src.len()],
                last_n,
                o4.wrapping_sub(each.wrapping_mul(3)),
                b4,
                log,
                tbl1,
                &mut dst[..dlen as usize],
                each.wrapping_mul(3),
            )?;
            return Ok(());
        }
    }
    huff_4stream_small(
        src,
        off2,
        off3,
        off4,
        each,
        last_n,
        log,
        tbl1,
        &mut dst[..dlen as usize],
    )
}

#[cold]
pub(crate) fn huff_4stream_small(
    src: &[u8],
    off2: u64,
    off3: u64,
    off4: u64,
    each: u64,
    last_n: u64,
    log: u64,
    tbl: &[u16],
    dst: &mut [u8],
) -> Result<(), Error> {
    let dlen: u64 = dst.len() as u64;
    if each > BLOCK_MAX || last_n > each || each * 3 + last_n != dlen {
        return Err(Error::Corrupt);
    }
    if off2 > off3 || off3 > off4 || off4 > src.len() as u64 {
        return Err(Error::Corrupt);
    }
    huff_tail(
        &src[..off2 as usize],
        each,
        0,
        rev_init(&src[..off2 as usize])?,
        log,
        tbl,
        &mut dst[..dlen as usize],
        0,
    )?;
    huff_tail(
        &src[off2 as usize..off3 as usize],
        each,
        0,
        rev_init(&src[off2 as usize..off3 as usize])?,
        log,
        tbl,
        &mut dst[..dlen as usize],
        each,
    )?;
    huff_tail(
        &src[off3 as usize..off4 as usize],
        each,
        0,
        rev_init(&src[off3 as usize..off4 as usize])?,
        log,
        tbl,
        &mut dst[..dlen as usize],
        each * 2,
    )?;
    huff_tail(
        &src[off4 as usize..src.len()],
        last_n,
        0,
        rev_init(&src[off4 as usize..src.len()])?,
        log,
        tbl,
        &mut dst[..dlen as usize],
        each * 3,
    )
}

/// Out-of-line tail handoff from `huff_4stream` for the remaining 4 substream symbols.
/// Enforces per-substream pointer bounds (`off_i <= p_i <= off_{i+1} - 8`),
/// bit counts (`s1..s4 <= 64`), and output partitioning (`each * 3 + last_n == dst.len`).
#[cold]
pub(crate) fn huff_4stream_finish(
    src: &[u8],
    off2: u64,
    off3: u64,
    off4: u64,
    each: u64,
    last_n: u64,
    done: u64,
    p1: u64,
    s1: u64,
    p2: u64,
    s2: u64,
    p3: u64,
    s3: u64,
    p4: u64,
    s4: u64,
    log: u64,
    tbl: &[u16],
    dst: &mut [u8],
) -> Result<(), Error> {
    let dlen: u64 = dst.len() as u64;
    if each > BLOCK_MAX
        || last_n > each
        || done > last_n
        || each.wrapping_mul(3).wrapping_add(last_n) != dlen
    {
        return Err(Error::Corrupt);
    }
    if src.len() < 8
        || off2 > off3
        || off3 > off4
        || off4 > src.len() as u64
        || off2 < 8
        || off3.wrapping_sub(off2) < 8
        || off4.wrapping_sub(off3) < 8
        || (src.len() as u64).wrapping_sub(off4) < 8
    {
        return Err(Error::Corrupt);
    }
    let slim: u64 = (src.len() as u64).wrapping_sub(8);
    if p1 > slim
        || p1 > off2.wrapping_sub(8)
        || p2 < off2
        || p2 > slim
        || p2 > off3.wrapping_sub(8)
        || p3 < off3
        || p3 > slim
        || p3 > off4.wrapping_sub(8)
        || p4 < off4
        || p4 > slim
        || s1 > 64
        || s2 > 64
        || s3 > 64
        || s4 > 64
    {
        return Err(Error::Corrupt);
    }
    huff_tail(
        &src[..off2 as usize],
        each,
        done,
        RevBits {
            bits: load_u64_le(src, p1),
            ptr: p1,
            bc: s1,
        },
        log,
        tbl,
        &mut dst[..dlen as usize],
        0,
    )?;
    huff_tail(
        &src[off2 as usize..off3 as usize],
        each,
        done,
        RevBits {
            bits: load_u64_le(src, p2),
            ptr: p2.wrapping_sub(off2),
            bc: s2,
        },
        log,
        tbl,
        &mut dst[..dlen as usize],
        each,
    )?;
    huff_tail(
        &src[off3 as usize..off4 as usize],
        each,
        done,
        RevBits {
            bits: load_u64_le(src, p3),
            ptr: p3.wrapping_sub(off3),
            bc: s3,
        },
        log,
        tbl,
        &mut dst[..dlen as usize],
        each.wrapping_mul(2),
    )?;
    huff_tail(
        &src[off4 as usize..src.len()],
        last_n,
        done,
        RevBits {
            bits: load_u64_le(src, p4),
            ptr: p4.wrapping_sub(off4),
            bc: s4,
        },
        log,
        tbl,
        &mut dst[..dlen as usize],
        each.wrapping_mul(3),
    )
}

/// 4-stream 1-symbol Huffman loop: 2-way interleaved pairs (1+2, 3+4), direct byte stores, pipelined bit windows.
pub(crate) fn huff_4stream(
    src: &[u8],
    n1: u64,
    n2: u64,
    n3: u64,
    each: u64,
    last_n: u64,
    log: u64,
    rows: &[u16],
    dst: &mut [u8],
) -> Result<(), Error> {
    let dlen: u64 = dst.len() as u64;
    if log == 0 || log > 11 || rows.len() < 2048 {
        return Err(Error::Corrupt);
    }
    let total_out: u64 = each.wrapping_mul(3).wrapping_add(last_n);
    if each > BLOCK_MAX
        || last_n > each
        || total_out != dlen
        || (dlen as i64) < 0
        || dlen > BLOCK_MAX
        || (src.len() as u64 as i64) < 0
        || src.len() as u64 > BLOCK_MAX
    {
        return Err(Error::Corrupt);
    }
    let off2: u64 = n1;
    let off3: u64 = n1.wrapping_add(n2);
    let off4: u64 = off3.wrapping_add(n3);
    if n1 > BLOCK_MAX || n2 > BLOCK_MAX || n3 > BLOCK_MAX || off4 >= src.len() as u64 {
        return Err(Error::Corrupt);
    }
    let n4: u64 = (src.len() as u64).wrapping_sub(off4);
    let tbl = &rows[..2048];
    if last_n >= 26
        && dlen >= 26
        && src.len() >= 64
        && n1 >= 16
        && n2 >= 16
        && n3 >= 16
        && n4 >= 16
        && off2 >= 16
        && off2 < src.len() as u64
        && off3 >= 32
        && off3 < src.len() as u64
        && off4 >= 48
        && off4 < src.len() as u64
    {
        let l1: u64 = src[off2.wrapping_sub(1) as usize] as u64;
        let l2: u64 = src[off3.wrapping_sub(1) as usize] as u64;
        let l3: u64 = src[off4.wrapping_sub(1) as usize] as u64;
        let l4: u64 = src[(src.len() as u64).wrapping_sub(1) as usize] as u64;
        if l1 == 0 || l2 == 0 || l3 == 0 || l4 == 0 {
            return Err(Error::Corrupt);
        }
        let pad1: u64 = (l1.leading_zeros() as u64).wrapping_sub(55);
        let pad2: u64 = (l2.leading_zeros() as u64).wrapping_sub(55);
        let pad3: u64 = (l3.leading_zeros() as u64).wrapping_sub(55);
        let pad4: u64 = (l4.leading_zeros() as u64).wrapping_sub(55);
        let mut p1: u64 = off2.wrapping_sub(8).wrapping_sub((pad1 >> 3u64));
        let mut p2: u64 = off3.wrapping_sub(8).wrapping_sub((pad2 >> 3u64));
        let mut p3: u64 = off4.wrapping_sub(8).wrapping_sub((pad3 >> 3u64));
        let mut p4: u64 = (src.len() as u64)
            .wrapping_sub(8)
            .wrapping_sub((pad4 >> 3u64));
        let slim: u64 = (src.len() as u64).wrapping_sub(8);
        let dlim: u64 = dlen.wrapping_sub(26);
        let lim: u64 = last_n.wrapping_sub(26);
        let each2: u64 = each.wrapping_mul(2);
        let each3: u64 = each.wrapping_mul(3);
        let lo2: u64 = off2.wrapping_add(36);
        let lo3: u64 = off3.wrapping_add(36);
        let lo4: u64 = off4.wrapping_add(36);
        if p1 <= slim && p2 <= slim && p3 <= slim && p4 <= slim {
            let mut k1: u64 = (load_u64_le(src, p1) | 1) << (pad1 & 7);
            let mut k2: u64 = (load_u64_le(src, p2) | 1) << (pad2 & 7);
            let mut k3: u64 = (load_u64_le(src, p3) | 1) << (pad3 & 7);
            let mut k4: u64 = (load_u64_le(src, p4) | 1) << (pad4 & 7);
            let mut done: u64 = 0;
            while done <= lim
                && p1 >= 36
                && p2 >= lo2
                && p3 >= lo3
                && p4 >= lo4
                && p1 <= slim
                && p2 <= slim
                && p3 <= slim
                && p4 <= slim
            {
                let o2: u64 = each.wrapping_add(done);
                let o3: u64 = each2.wrapping_add(done);
                let o4: u64 = each3.wrapping_add(done);
                if done > dlim || o2 > dlim || o3 > dlim || o4 > dlim {
                    return Err(Error::Corrupt);
                }
                let mut e: u64 = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(0) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                let c1_0: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1_0 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1_0 & 7);
                let c2_0: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2_0 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2_0 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(0) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(0) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3_0: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3_0 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3_0 & 7);
                let c4_0: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4_0 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4_0 & 7);
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(5) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(6) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(7) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(8) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(9) as usize] = (e >> 8u64) as u8;
                let c1_1: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1_1 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1_1 & 7);
                let c2_1: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2_1 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2_1 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(5) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(5) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(6) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(6) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(7) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(7) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(8) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(8) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(9) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(9) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3_1: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3_1 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3_1 & 7);
                let c4_1: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4_1 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4_1 & 7);
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(10) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(11) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(12) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(13) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(14) as usize] = (e >> 8u64) as u8;
                let c1_2: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1_2 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1_2 & 7);
                let c2_2: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2_2 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2_2 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(10) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(10) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(11) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(11) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(12) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(12) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(13) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(13) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(14) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(14) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3_2: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3_2 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3_2 & 7);
                let c4_2: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4_2 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4_2 & 7);
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(15) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(16) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(17) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(18) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(19) as usize] = (e >> 8u64) as u8;
                let c1_3: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1_3 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1_3 & 7);
                let c2_3: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2_3 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2_3 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(15) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(15) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(16) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(16) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(17) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(17) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(18) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(18) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(19) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(19) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3_3: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3_3 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3_3 & 7);
                let c4_3: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4_3 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4_3 & 7);
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(20) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(21) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(22) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(23) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(24) as usize] = (e >> 8u64) as u8;
                let c1_4: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1_4 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1_4 & 7);
                let c2_4: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2_4 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2_4 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(20) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(20) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(21) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(21) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(22) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(22) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(23) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(23) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(24) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(24) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3_4: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3_4 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3_4 & 7);
                let c4_4: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4_4 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4_4 & 7);
            }
            let dlim_s: u64 = dlen.wrapping_sub(6);
            let lim_s: u64 = last_n.wrapping_sub(6);
            let lo2_s: u64 = off2.wrapping_add(8);
            let lo3_s: u64 = off3.wrapping_add(8);
            let lo4_s: u64 = off4.wrapping_add(8);
            while done <= lim_s
                && p1 >= 8
                && p2 >= lo2_s
                && p3 >= lo3_s
                && p4 >= lo4_s
                && p1 <= slim
                && p2 <= slim
                && p3 <= slim
                && p4 <= slim
            {
                let o2: u64 = each.wrapping_add(done);
                let o3: u64 = each2.wrapping_add(done);
                let o4: u64 = each3.wrapping_add(done);
                if done > dlim_s || o2 > dlim_s || o3 > dlim_s || o4 > dlim_s {
                    return Err(Error::Corrupt);
                }
                let mut e: u64 = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2 as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k1 >> 53u64) as usize] as u64;
                k1 = k1 << (e & 63);
                dst[done.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k2 >> 53u64) as usize] as u64;
                k2 = k2 << (e & 63);
                dst[o2.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                let c1: u64 = k1.trailing_zeros() as u64;
                p1 = p1.wrapping_sub(((c1 >> 3u64) & 7));
                k1 = (load_u64_le(src, p1) | 1) << (c1 & 7);
                let c2: u64 = k2.trailing_zeros() as u64;
                p2 = p2.wrapping_sub(((c2 >> 3u64) & 7));
                k2 = (load_u64_le(src, p2) | 1) << (c2 & 7);
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3 as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4 as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(1) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(2) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(3) as usize] = (e >> 8u64) as u8;
                e = tbl[(k3 >> 53u64) as usize] as u64;
                k3 = k3 << (e & 63);
                dst[o3.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                e = tbl[(k4 >> 53u64) as usize] as u64;
                k4 = k4 << (e & 63);
                dst[o4.wrapping_add(4) as usize] = (e >> 8u64) as u8;
                done = done.wrapping_add(5);
                let c3: u64 = k3.trailing_zeros() as u64;
                p3 = p3.wrapping_sub(((c3 >> 3u64) & 7));
                k3 = (load_u64_le(src, p3) | 1) << (c3 & 7);
                let c4: u64 = k4.trailing_zeros() as u64;
                p4 = p4.wrapping_sub(((c4 >> 3u64) & 7));
                k4 = (load_u64_le(src, p4) | 1) << (c4 & 7);
            }
            huff_4stream_finish(
                src,
                off2,
                off3,
                off4,
                each,
                last_n,
                done,
                p1,
                k1.trailing_zeros() as u64 & 7,
                p2,
                k2.trailing_zeros() as u64 & 7,
                p3,
                k3.trailing_zeros() as u64 & 7,
                p4,
                k4.trailing_zeros() as u64 & 7,
                log,
                tbl,
                &mut dst[..dlen as usize],
            )?;
            return Ok(());
        }
    }
    huff_4stream_small(
        src,
        off2,
        off3,
        off4,
        each,
        last_n,
        log,
        tbl,
        &mut dst[..dlen as usize],
    )
}
