//! `pkg/zstd/zstd/encode/huff.blood`.
use super::*;

#[inline]
pub(crate) fn huff_merge_level_s(
    wts: [u64; 256],
    n: u64,
    pw: &mut [u64],
    prev_off: u64,
    cur_off: u64,
    pc: u64,
    cap: u64,
    pkgs: &mut [u16],
    row_off: u64,
) -> u64 {
    let npkg: u64 = pc >> 1u64;
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    let mut emitted: u64 = 0;
    if i < n && j < npkg && emitted < cap {
        let mut leaf_w: u64 = wts[0];
        let mut pkg_w: u64 =
            pw[prev_off as usize].wrapping_add(pw[prev_off.wrapping_add(1) as usize]);
        while emitted < cap {
            if leaf_w <= pkg_w {
                pw[cur_off.wrapping_add(emitted) as usize] = leaf_w;
                i = i.wrapping_add(1);
                emitted = emitted.wrapping_add(1);
                pkgs[row_off.wrapping_add(emitted) as usize] = j as u16;
                if i >= n {
                    break;
                }
                leaf_w = wts[(i & 255) as usize];
            } else {
                pw[cur_off.wrapping_add(emitted) as usize] = pkg_w;
                j = j.wrapping_add(1);
                emitted = emitted.wrapping_add(1);
                pkgs[row_off.wrapping_add(emitted) as usize] = j as u16;
                if j >= npkg {
                    break;
                }
                let a: u64 = prev_off.wrapping_add(((j << 1u64) & 511));
                pkg_w = pw[a as usize].wrapping_add(pw[a.wrapping_add(1) as usize]);
            }
        }
    }
    while emitted < cap && i < n {
        pw[cur_off.wrapping_add(emitted) as usize] = wts[(i & 255) as usize];
        i = i.wrapping_add(1);
        emitted = emitted.wrapping_add(1);
        pkgs[row_off.wrapping_add(emitted) as usize] = j as u16;
    }
    while emitted < cap && j < npkg {
        let a: u64 = prev_off.wrapping_add(((j << 1u64) & 511));
        pw[cur_off.wrapping_add(emitted) as usize] =
            pw[a as usize].wrapping_add(pw[a.wrapping_add(1) as usize]);
        j = j.wrapping_add(1);
        emitted = emitted.wrapping_add(1);
        pkgs[row_off.wrapping_add(emitted) as usize] = j as u16;
    }
    emitted
}

pub(crate) fn huff_lengths_scratch(
    hist: [u64; 256],
    lens: &mut [u8; 256],
    max_bits: u64,
    pw_buf: &mut Vec<u64>,
    pkgs_buf: &mut Vec<u16>,
) -> bool {
    for s in 0u64..256 {
        lens[s as usize] = 0;
    }
    if max_bits < 1 || max_bits > HUF_MAX_BITS {
        return false;
    }
    let mut order: [u16; 256] = [0u16; 256];
    let mut wts: [u64; 256] = [0u64; 256];
    let mut n: u64 = 0;
    for s in 0u64..256 {
        let c: u64 = hist[s as usize];
        if c > 0 {
            wts[n as usize] = c;
            order[n as usize] = s as u16;
            n = n.wrapping_add(1);
        }
    }
    if n < 2 || n > (1u64 << (max_bits & 63)) {
        return false;
    }
    let gaps: [u64; 5] = [57, 23, 10, 4, 1];
    for gi in 0u64..5 {
        let g: u64 = gaps[gi as usize];
        let mut i: u64 = g;
        while i < n {
            let cw: u64 = wts[(i & 255) as usize];
            let cs: u16 = order[(i & 255) as usize];
            let mut j: u64 = i;
            while j >= g && wts[(j.wrapping_sub(g) & 255) as usize] > cw {
                wts[(j & 255) as usize] = wts[(j.wrapping_sub(g) & 255) as usize];
                order[(j & 255) as usize] = order[(j.wrapping_sub(g) & 255) as usize];
                j = j.wrapping_sub(g);
            }
            wts[(j & 255) as usize] = cw;
            order[(j & 255) as usize] = cs;
            i = i.wrapping_add(1);
        }
    }
    // Fast O(n) two-queue Huffman tree; exact whenever unrestricted depths fit in max_bits.
    let mut node_w: [u64; 256] = [0u64; 256];
    let mut parent: [u16; 512] = [0u16; 512];
    let mut li: u64 = 0;
    let mut ni: u64 = 0;
    let n_int: u64 = n.wrapping_sub(1);
    for k in 0u64..n_int {
        let p_id: u16 = n.wrapping_add(k) as u16;
        let mut w_a: u64 = 0;
        if ni < k && (li >= n || node_w[(ni & 255) as usize] < wts[(li & 255) as usize]) {
            w_a = node_w[(ni & 255) as usize];
            parent[(n.wrapping_add(ni) & 511) as usize] = p_id;
            ni = ni.wrapping_add(1);
        } else {
            w_a = wts[(li & 255) as usize];
            parent[(li & 511) as usize] = p_id;
            li = li.wrapping_add(1);
        }
        let mut w_b: u64 = 0;
        if ni < k && (li >= n || node_w[(ni & 255) as usize] < wts[(li & 255) as usize]) {
            w_b = node_w[(ni & 255) as usize];
            parent[(n.wrapping_add(ni) & 511) as usize] = p_id;
            ni = ni.wrapping_add(1);
        } else {
            w_b = wts[(li & 255) as usize];
            parent[(li & 511) as usize] = p_id;
            li = li.wrapping_add(1);
        }
        node_w[(k & 255) as usize] = w_a.wrapping_add(w_b);
    }
    let mut depths: [u8; 512] = [0u8; 512];
    let mut d_idx: u64 = 2u64.wrapping_mul(n).wrapping_sub(2);
    let mut max_d: u64 = 0;
    while d_idx > 0 {
        d_idx = d_idx.wrapping_sub(1);
        let d: u64 =
            (depths[(parent[(d_idx & 511) as usize] as u64 & 511) as usize] as u64).wrapping_add(1);
        depths[(d_idx & 511) as usize] = d as u8;
        if d > max_d {
            max_d = d;
        }
    }
    if max_d <= max_bits {
        for i in 0u64..n {
            lens[(order[i as usize] as u64 & 255) as usize] = depths[(i & 511) as usize];
        }
        return true;
    }
    let mut total_cost: u64 = 0;
    let max_b: u64 = max_bits & 15;
    let budget: u64 = 1u64.wrapping_shl(max_b as u32);
    for i in 0u64..n {
        let d: u64 = depths[(i & 511) as usize] as u64;
        let dc: u64 = if d > max_b { max_b } else { d };
        depths[(i & 511) as usize] = dc as u8;
        total_cost = total_cost.wrapping_add(1u64.wrapping_shl(max_b.wrapping_sub(dc) as u32));
    }
    if total_cost > budget {
        let mut i: u64 = 0;
        while i < n && total_cost > budget {
            let d: u64 = depths[(i & 511) as usize] as u64;
            if d < max_b {
                depths[(i & 511) as usize] = d.wrapping_add(1) as u8;
                total_cost = total_cost
                    .wrapping_sub(1u64.wrapping_shl(max_b.wrapping_sub(d).wrapping_sub(1) as u32));
            }
            i = i.wrapping_add(1);
        }
        while total_cost > budget {
            let mut moved: bool = false;
            for k in 0u64..n {
                let d: u64 = depths[(k & 511) as usize] as u64;
                if d < max_b {
                    depths[(k & 511) as usize] = d.wrapping_add(1) as u8;
                    total_cost = total_cost.wrapping_sub(
                        1u64.wrapping_shl(max_b.wrapping_sub(d).wrapping_sub(1) as u32),
                    );
                    moved = true;
                    if total_cost <= budget {
                        break;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }
    while total_cost < budget {
        let mut slack: u64 = budget.wrapping_sub(total_cost);
        let mut k: u64 = n;
        let mut improved: bool = false;
        while k > 0 && slack > 0 {
            k = k.wrapping_sub(1);
            let d: u64 = depths[(k & 511) as usize] as u64;
            if d > 1 {
                let cost: u64 = 1u64.wrapping_shl(max_b.wrapping_sub(d) as u32);
                if cost <= slack {
                    depths[(k & 511) as usize] = d.wrapping_sub(1) as u8;
                    slack = slack.wrapping_sub(cost);
                    improved = true;
                }
            }
        }
        total_cost = budget.wrapping_sub(slack);
        if !improved {
            break;
        }
    }
    if total_cost == budget {
        for i in 0u64..n {
            lens[(order[i as usize] as u64 & 255) as usize] = depths[(i & 511) as usize];
        }
        return true;
    }
    let cap: u64 = 2u64.wrapping_mul(n).wrapping_sub(2);
    if pw_buf.len() < 1024 {
        *pw_buf = vec![0; 1024];
    }
    if pkgs_buf.len() < 5120 {
        *pkgs_buf = vec![0; 5120];
    }
    let pw = &mut pw_buf[..1024];
    let pkgs = &mut pkgs_buf[..5120];
    for i in 0u64..n {
        pw[i as usize] = wts[i as usize];
    }
    let mut pc: u64 = n;
    let mut level: u64 = 1;
    while level < max_bits {
        let row_off: u64 = level.wrapping_sub(1).wrapping_mul(512);
        let (poff, coff): (u64, u64) = if (level & 1) == 1 { (0, 512) } else { (512, 0) };
        pc = huff_merge_level_s(wts, n, pw, poff, coff, pc, cap, pkgs, row_off);
        level = level.wrapping_add(1);
    }
    let mut diff: [u16; 257] = [0u16; 257];
    let mut take_n: u64 = if pc < cap { pc } else { cap };
    let mut lvl: u64 = max_bits.wrapping_sub(1);
    while lvl > 0 {
        let pj: u64 =
            pkgs[lvl.wrapping_sub(1).wrapping_mul(512).wrapping_add(take_n) as usize] as u64;
        let leaves: u64 = take_n.wrapping_sub(pj);
        diff[leaves as usize] = diff[leaves as usize].wrapping_add(1);
        take_n = pj << 1u64;
        lvl = lvl.wrapping_sub(1);
    }
    diff[take_n as usize] = diff[take_n as usize].wrapping_add(1);
    let mut kraft: u64 = 0;
    let mut acc_len: u64 = 0;
    let mut k: u64 = n;
    while k > 0 {
        acc_len = acc_len.wrapping_add(diff[k as usize] as u64);
        k = k.wrapping_sub(1);
        if acc_len == 0 || acc_len > max_bits {
            return false;
        }
        kraft = kraft.wrapping_add((1u64 << (max_bits.wrapping_sub(acc_len) & 63)));
        lens[(order[k as usize] as u64 & 255) as usize] = acc_len as u8;
    }
    kraft == (1u64 << (max_bits & 63))
}

/// Packed canonical Huffman codes: `code | (bits << 16)`.
pub(crate) fn huff_codes_packed(lens: [u8; 256], depth: u64, pcodes: &mut [u32; 256]) -> bool {
    if depth == 0 || depth > HUF_MAX_BITS {
        return false;
    }
    let mut wcount: [u64; 16] = [0u64; 16];
    for s in 0u64..256 {
        pcodes[s as usize] = 0;
        let l: u64 = lens[s as usize] as u64;
        if l > 0 {
            let wi: u64 = depth.wrapping_add(1).wrapping_sub(l) & 15;
            wcount[wi as usize] = wcount[wi as usize].wrapping_add(1);
        }
    }
    let mut rank: [u64; 16] = [0u64; 16];
    for w in 1u64..depth.wrapping_add(1) {
        rank[(w.wrapping_add(1) & 15) as usize] = rank[(w & 15) as usize]
            .wrapping_add((wcount[(w & 15) as usize] << (w.wrapping_sub(1) & 15)));
    }
    if rank[(depth.wrapping_add(1) & 15) as usize] != (1u64 << (depth & 63)) {
        return false;
    }
    for s in 0u64..256 {
        let l: u64 = lens[s as usize] as u64;
        if l > 0 {
            let w: u64 = depth.wrapping_add(1).wrapping_sub(l);
            let code: u64 = rank[(w & 15) as usize] >> (w.wrapping_sub(1) & 63);
            pcodes[s as usize] = (code | (l << 16u64)) as u32;
            rank[(w & 15) as usize] =
                rank[(w & 15) as usize].wrapping_add((1u64 << (w.wrapping_sub(1) & 63)));
        }
    }
    true
}

/// Encodes one reverse Huffman stream using 4-byte loads and packed `code | (bits << 16)`.
pub(crate) fn huff_emit_single_packed(
    src: &[u8],
    pcodes: &[u32],
    dst: &mut [u8],
    off: u64,
    lim: u64,
) -> u64 {
    if pcodes.len() < 256 || lim < off.wrapping_add(8) || lim > dst.len() as u64 {
        return 0;
    }
    let dlim: u64 = lim.wrapping_sub(8);
    let mut v: u64 = 0;
    let mut u: u64 = 0;
    let mut p: u64 = off;
    let mut i: u64 = src.len() as u64;
    while i >= 4 {
        i = i.wrapping_sub(4);
        let w: u64 = load_u32_le(src, i) as u64;
        let c3: u64 = pcodes[((w >> 24u64) & 255) as usize] as u64;
        v = v | ((c3 & 65535) << (u & 63));
        u = u.wrapping_add((c3 >> 16u64));
        let c2: u64 = pcodes[((w >> 16u64) & 255) as usize] as u64;
        v = v | ((c2 & 65535) << (u & 63));
        u = u.wrapping_add((c2 >> 16u64));
        let c1: u64 = pcodes[((w >> 8u64) & 255) as usize] as u64;
        v = v | ((c1 & 65535) << (u & 63));
        u = u.wrapping_add((c1 >> 16u64));
        let c0: u64 = pcodes[(w & 255) as usize] as u64;
        v = v | ((c0 & 65535) << (u & 63));
        u = u.wrapping_add((c0 >> 16u64));
        if p > dlim {
            return 0;
        }
        store_u64_le(dst, p, v);
        p = p.wrapping_add((u >> 3u64));
        v = v >> (u & 56);
        u = u & 7;
    }
    while i > 0 {
        i = i.wrapping_sub(1);
        let c: u64 = pcodes[src[i as usize] as u64 as usize] as u64;
        v = v | ((c & 65535) << (u & 63));
        u = u.wrapping_add((c >> 16u64));
    }
    if p > dlim {
        return 0;
    }
    store_u64_le(dst, p, v);
    p = p.wrapping_add((u >> 3u64));
    v = v >> (u & 56);
    u = u & 7;
    if p >= lim {
        return 0;
    }
    dst[p as usize] = (v | 1u64.wrapping_shl(u as u32)) as u8;
    p.wrapping_add(1).wrapping_sub(off)
}

/// Encodes two independent reverse Huffman streams interleaved (2x ILP on shift-add chains).
pub(crate) fn huff_emit_pair(
    sa: &[u8],
    sb: &[u8],
    pcodes: &[u32],
    dst: &mut [u8],
    off_a: u64,
    lim_a: u64,
    off_b: u64,
    lim_b: u64,
) -> (u64, u64) {
    if pcodes.len() < 256
        || lim_a < off_a.wrapping_add(8)
        || lim_b < off_b.wrapping_add(8)
        || lim_b > dst.len() as u64
        || lim_a > off_b
    {
        return (0, 0);
    }
    let end_a: u64 = lim_a.wrapping_sub(8);
    let end_b: u64 = lim_b.wrapping_sub(8);
    let mut va: u64 = 0;
    let mut ua: u64 = 0;
    let mut pa: u64 = off_a;
    let mut ia: u64 = sa.len() as u64;
    let mut vb: u64 = 0;
    let mut ub: u64 = 0;
    let mut pb: u64 = off_b;
    let mut ib: u64 = sb.len() as u64;
    while ia >= 4 && ib >= 4 {
        ia = ia.wrapping_sub(4);
        ib = ib.wrapping_sub(4);
        let wa: u64 = load_u32_le(sa, ia) as u64;
        let wb: u64 = load_u32_le(sb, ib) as u64;
        let a3: u64 = pcodes[((wa >> 24u64) & 255) as usize] as u64;
        va = va | ((a3 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a3 >> 16u64));
        let b3: u64 = pcodes[((wb >> 24u64) & 255) as usize] as u64;
        vb = vb | ((b3 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b3 >> 16u64));
        let a2: u64 = pcodes[((wa >> 16u64) & 255) as usize] as u64;
        va = va | ((a2 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a2 >> 16u64));
        let b2: u64 = pcodes[((wb >> 16u64) & 255) as usize] as u64;
        vb = vb | ((b2 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b2 >> 16u64));
        let a1: u64 = pcodes[((wa >> 8u64) & 255) as usize] as u64;
        va = va | ((a1 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a1 >> 16u64));
        let b1: u64 = pcodes[((wb >> 8u64) & 255) as usize] as u64;
        vb = vb | ((b1 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b1 >> 16u64));
        let a0: u64 = pcodes[(wa & 255) as usize] as u64;
        va = va | ((a0 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a0 >> 16u64));
        let b0: u64 = pcodes[(wb & 255) as usize] as u64;
        vb = vb | ((b0 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b0 >> 16u64));
        if pa > end_a || pb > end_b {
            return (0, 0);
        }
        store_u64_le(dst, pa, va);
        store_u64_le(dst, pb, vb);
        pa = pa.wrapping_add((ua >> 3u64));
        va = va >> (ua & 56);
        ua = ua & 7;
        pb = pb.wrapping_add((ub >> 3u64));
        vb = vb >> (ub & 56);
        ub = ub & 7;
    }
    while ia >= 4 {
        ia = ia.wrapping_sub(4);
        let wa: u64 = load_u32_le(sa, ia) as u64;
        let a3: u64 = pcodes[((wa >> 24u64) & 255) as usize] as u64;
        va = va | ((a3 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a3 >> 16u64));
        let a2: u64 = pcodes[((wa >> 16u64) & 255) as usize] as u64;
        va = va | ((a2 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a2 >> 16u64));
        let a1: u64 = pcodes[((wa >> 8u64) & 255) as usize] as u64;
        va = va | ((a1 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a1 >> 16u64));
        let a0: u64 = pcodes[(wa & 255) as usize] as u64;
        va = va | ((a0 & 65535) << (ua & 63));
        ua = ua.wrapping_add((a0 >> 16u64));
        if pa > end_a {
            return (0, 0);
        }
        store_u64_le(dst, pa, va);
        pa = pa.wrapping_add((ua >> 3u64));
        va = va >> (ua & 56);
        ua = ua & 7;
    }
    while ia > 0 {
        ia = ia.wrapping_sub(1);
        let c: u64 = pcodes[sa[ia as usize] as u64 as usize] as u64;
        va = va | ((c & 65535) << (ua & 63));
        ua = ua.wrapping_add((c >> 16u64));
    }
    if pa > end_a {
        return (0, 0);
    }
    store_u64_le(dst, pa, va);
    pa = pa.wrapping_add((ua >> 3u64));
    va = va >> (ua & 56);
    ua = ua & 7;
    if pa >= lim_a {
        return (0, 0);
    }
    dst[pa as usize] = (va | 1u64.wrapping_shl(ua as u32)) as u8;
    let na: u64 = pa.wrapping_add(1).wrapping_sub(off_a);
    while ib >= 4 {
        ib = ib.wrapping_sub(4);
        let wb: u64 = load_u32_le(sb, ib) as u64;
        let b3: u64 = pcodes[((wb >> 24u64) & 255) as usize] as u64;
        vb = vb | ((b3 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b3 >> 16u64));
        let b2: u64 = pcodes[((wb >> 16u64) & 255) as usize] as u64;
        vb = vb | ((b2 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b2 >> 16u64));
        let b1: u64 = pcodes[((wb >> 8u64) & 255) as usize] as u64;
        vb = vb | ((b1 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b1 >> 16u64));
        let b0: u64 = pcodes[(wb & 255) as usize] as u64;
        vb = vb | ((b0 & 65535) << (ub & 63));
        ub = ub.wrapping_add((b0 >> 16u64));
        if pb > end_b {
            return (0, 0);
        }
        store_u64_le(dst, pb, vb);
        pb = pb.wrapping_add((ub >> 3u64));
        vb = vb >> (ub & 56);
        ub = ub & 7;
    }
    while ib > 0 {
        ib = ib.wrapping_sub(1);
        let c: u64 = pcodes[sb[ib as usize] as u64 as usize] as u64;
        vb = vb | ((c & 65535) << (ub & 63));
        ub = ub.wrapping_add((c >> 16u64));
    }
    if pb > end_b {
        return (0, 0);
    }
    store_u64_le(dst, pb, vb);
    pb = pb.wrapping_add((ub >> 3u64));
    vb = vb >> (ub & 56);
    ub = ub & 7;
    if pb >= lim_b {
        return (0, 0);
    }
    dst[pb as usize] = (vb | 1u64.wrapping_shl(ub as u32)) as u8;
    (na, pb.wrapping_add(1).wrapping_sub(off_b))
}

/// Emits the reverse FSE bitstream for `count` symbols over two interleaved states, exactly the
/// order `huff_read`'s weight decoder walks (first then second, alternating transitions).
pub(crate) fn fse_emit_two_state(
    syms: [u8; 256],
    count: u64,
    t: &FseTable,
    dst: &mut Vec<u8>,
    wb: &mut Vec<u8>,
) -> bool {
    if count < 2 {
        return false;
    }
    let need: u64 = count.wrapping_mul(2).wrapping_add(64);
    if (wb.len() as u64) < need {
        zstd_grow_u8(wb, 0, need);
    }
    let wd = &mut wb[..need as usize];
    let mut acc: BitAcc = BitAcc {
        bits: 0,
        used: 0,
        pos: 0,
    };
    let mut sa: u64 = 0;
    let mut sb: u64 = 0;
    let mut i: u64 = count;
    while i > 0 {
        i = i.wrapping_sub(1);
        let s: u64 = syms[(i & 255) as usize] as u64;
        if i.wrapping_add(2) >= count {
            if (i & 1) == 0 {
                sa = fse_head(t, s);
                if sa == FSE_NONE {
                    return false;
                }
            } else {
                sb = fse_head(t, s);
                if sb == FSE_NONE {
                    return false;
                }
            }
        } else if (i & 1) == 0 {
            sa = fse_step(t, s, sa, wd, &mut acc);
            if sa == FSE_NONE {
                return false;
            }
        } else {
            sb = fse_step(t, s, sb, wd, &mut acc);
            if sb == FSE_NONE {
                return false;
            }
        }
    }
    bits_put(wd, &mut acc, sb.wrapping_sub(t.size), t.log);
    bits_put(wd, &mut acc, sa.wrapping_sub(t.size), t.log);
    bits_put(wd, &mut acc, 1, 1);
    bits_flush(wd, &mut acc);
    if acc.used != 0 {
        wd[acc.pos as usize] = acc.bits as u8;
        acc.pos = acc.pos.wrapping_add(1);
    }
    if acc.pos == 0 {
        return false;
    }
    append_bytes(dst, wd, 0, acc.pos);
    true
}

/// Compresses up to 255 Huffman weights into the RFC 8878 weight-stream form (FSE table
/// description then the reverse symbol stream), returning the byte length or 0 when unusable.
pub(crate) fn fse_weight_stream(
    ws: [u8; 256],
    n: u64,
    dst: &mut Vec<u8>,
    wb: &mut Vec<u8>,
) -> Result<u64, Error> {
    let base: u64 = dst.len() as u64;
    if n < 2 {
        return Ok(0);
    }
    let mut hist: [u64; 64] = [0u64; 64];
    for i in 0u64..n {
        let w: u64 = ws[(i & 255) as usize] as u64;
        hist[(w & 63) as usize] = hist[(w & 63) as usize].wrapping_add(1);
    }
    let mut counts: [i64; 64] = [0i64; 64];
    let (acc, clen): (u64, u64) = fse_normalize(hist, 11, 6, &mut counts);
    if acc == 0 {
        return Ok(0);
    }
    let mut t: FseTable = fse_table_new();
    if !fse_table_custom(counts, clen, acc, &mut t)? {
        return Ok(0);
    }
    fse_write_desc(counts, clen, acc, dst);
    if !fse_emit_two_state(ws, n, &t, dst, wb) {
        dst.truncate(base as usize);
        return Ok(0);
    }
    Ok((dst.len() as u64).wrapping_sub(base))
}

/// Emits the RFC 8878 Huffman tree description for `lens`: the weights of symbols
/// `0..max_sym`, with the last present symbol's weight implied exactly as `huff_read` expects.
/// Direct 4-bit weights are used when they fit and are no longer than the FSE form.
pub(crate) fn huff_write_desc(
    lens: [u8; 256],
    max_sym: u64,
    depth: u64,
    dst: &mut Vec<u8>,
    wb: &mut Vec<u8>,
) -> bool {
    let mut ws: [u8; 256] = [0u8; 256];
    for s in 0u64..max_sym {
        let l: u64 = lens[(s & 255) as usize] as u64;
        ws[(s & 255) as usize] = if l > 0 {
            depth.wrapping_add(1).wrapping_sub(l) as u8
        } else {
            0
        };
    }
    let direct_len: u64 = 1u64.wrapping_add((max_sym.wrapping_add(1) >> 1u64));
    let at: u64 = dst.len() as u64;
    dst.push(0);
    let fse_len: u64 = fse_weight_stream(ws, max_sym, dst, wb).unwrap_or(0);
    if max_sym <= 128 && (fse_len == 0 || direct_len <= 1u64.wrapping_add(fse_len)) {
        dst.truncate(at as usize);
        dst.push(max_sym.wrapping_add(127) as u8);
        let mut i: u64 = 0;
        while i < max_sym {
            let hi: u64 = ws[(i & 255) as usize] as u64;
            let lo: u64 = if i.wrapping_add(1) < max_sym {
                ws[(i.wrapping_add(1) & 255) as usize] as u64
            } else {
                0
            };
            dst.push(((hi << 4u64) | lo) as u8);
            i = i.wrapping_add(2);
        }
        return true;
    }
    if fse_len == 0 || fse_len >= 128 {
        dst.truncate(at as usize);
        return false;
    }
    dst[at as usize] = fse_len as u8;
    true
}

/// Whether every byte of `run` is `run[0]`: one splat, then 32 bytes a compare, then a byte at
/// a time. An empty run holds one value.
pub(crate) fn is_all_same(run: &[u8]) -> bool {
    if run.is_empty() {
        return true;
    }
    let b: u8 = run[0];
    let w: U8x32 = U8x32::splat(b);
    let mut i: u64 = 0;
    if run.len() >= 32 {
        let lim: u64 = (run.len() as u64).wrapping_sub(32);
        while i <= lim {
            if (!U8x32::load(run, i as usize).eq(w)).any() {
                return false;
            }
            i = i.wrapping_add(32);
        }
    }
    while i < run.len() as u64 {
        if run[i as usize] != b {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

/// RFC 8878 raw/RLE literals header: 1 byte under 32, 2 bytes under 4 KiB, else 3 bytes.
#[inline]
pub(crate) fn lit_header(kind: u64, size: u64) -> (u64, u64) {
    if size < 32 {
        ((size << 3u64) | kind, 1)
    } else if size < 4096 {
        ((size << 4u64) | 4 | kind, 2)
    } else {
        ((size << 4u64) | 12 | kind, 3)
    }
}

/// Emits raw, RLE, compressed (kind 2), or treeless repeat (kind 3) literals using scratch
/// package-merge buffers and 2-stream interleaved encoding. Returns true when a new Huffman tree
/// was emitted (stored in `new_lens` / `new_pcodes`) so `encode_block` can commit it on success.
pub(crate) fn emit_literal_section_fast(
    blk: &mut Vec<u8>,
    lits: &[u8],
    len: u64,
    sbuf: &mut Vec<u8>,
    pw_buf: &mut Vec<u64>,
    pkgs_buf: &mut Vec<u16>,
    prev_valid: bool,
    prev_lens: &[u8],
    prev_codes: &[u32],
    new_lens: &mut [u8; 256],
    new_pcodes: &mut [u32; 256],
) -> bool {
    let (rh, rn): (u64, u64) = lit_header(0, len);
    let raw_len: u64 = rn.wrapping_add(len);
    let (hh, hn): (u64, u64) = lit_header(1, len);
    if len > 0 && is_all_same(&lits[..len as usize]) {
        if hn.wrapping_add(1) < raw_len {
            put(blk, hh, hn);
            blk.push(lits[0]);
            return false;
        }
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    if len < (if prev_valid { 24 } else { 64 }) {
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    let mut hist: [u64; 256] = [0u64; 256];
    let mut hi: u64 = 0;
    if len >= 2048 {
        let mut h0: [u32; 256] = [0u32; 256];
        let mut h1: [u32; 256] = [0u32; 256];
        let mut h2: [u32; 256] = [0u32; 256];
        let mut h3: [u32; 256] = [0u32; 256];
        let hlim: u64 = len.wrapping_sub(4);
        while hi <= hlim {
            let w: u64 = load_u32_le(lits, hi) as u64;
            let b0: u64 = w & 255;
            h0[b0 as usize] = h0[b0 as usize].wrapping_add(1);
            let b1: u64 = (w >> 8u64) & 255;
            h1[b1 as usize] = h1[b1 as usize].wrapping_add(1);
            let b2: u64 = (w >> 16u64) & 255;
            h2[b2 as usize] = h2[b2 as usize].wrapping_add(1);
            let b3: u64 = (w >> 24u64) & 255;
            h3[b3 as usize] = h3[b3 as usize].wrapping_add(1);
            hi = hi.wrapping_add(4);
        }
        while hi < len {
            let b: u64 = lits[hi as usize] as u64;
            h0[b as usize] = h0[b as usize].wrapping_add(1);
            hi = hi.wrapping_add(1);
        }
        for s in 0u64..256 {
            hist[s as usize] = h0[s as usize]
                .wrapping_add(h1[s as usize])
                .wrapping_add(h2[s as usize])
                .wrapping_add(h3[s as usize]) as u64;
        }
    } else {
        if len >= 4 {
            let hlim: u64 = len.wrapping_sub(4);
            while hi <= hlim {
                let w: u64 = load_u32_le(lits, hi) as u64;
                let b0: u64 = w & 255;
                hist[b0 as usize] = hist[b0 as usize].wrapping_add(1);
                let b1: u64 = (w >> 8u64) & 255;
                hist[b1 as usize] = hist[b1 as usize].wrapping_add(1);
                let b2: u64 = (w >> 16u64) & 255;
                hist[b2 as usize] = hist[b2 as usize].wrapping_add(1);
                let b3: u64 = (w >> 24u64) & 255;
                hist[b3 as usize] = hist[b3 as usize].wrapping_add(1);
                hi = hi.wrapping_add(4);
            }
        }
        while hi < len {
            let b: u64 = lits[hi as usize] as u64;
            hist[b as usize] = hist[b as usize].wrapping_add(1);
            hi = hi.wrapping_add(1);
        }
    }
    let mut can_rep: bool = prev_valid && prev_lens.len() >= 256 && prev_codes.len() >= 256;
    let mut rep_bits: u64 = 0;
    if can_rep {
        for s in 0u64..256 {
            let c: u64 = hist[s as usize];
            if c > 0 {
                let pl: u64 = prev_lens[s as usize] as u64;
                if pl == 0 {
                    can_rep = false;
                    break;
                }
                rep_bits = rep_bits.wrapping_add(c.wrapping_mul(pl));
            }
        }
    }
    let four: bool = len > 1023;
    let hdr_len: u64 = if !four {
        3
    } else if len <= 16383 {
        4
    } else {
        5
    };
    let jlen: u64 = if four { 6 } else { 0 };
    let sentinels: u64 = if four { 4 } else { 1 };
    let rep_est: u64 = if can_rep {
        hdr_len.wrapping_add(jlen).wrapping_add(
            (rep_bits
                .wrapping_add(sentinels)
                .wrapping_add((if four { 28 } else { 7 }))
                >> 3u64),
        )
    } else {
        u64::MAX
    };
    let mut have_new: bool = huff_lengths_scratch(hist, new_lens, HUF_MAX_BITS, pw_buf, pkgs_buf);
    let mut max_sym: u64 = 0;
    let mut depth: u64 = 0;
    let mut new_bits: u64 = 0;
    if have_new {
        for s in 0u64..256 {
            let l: u64 = new_lens[s as usize] as u64;
            if l > 0 {
                max_sym = s;
                if l > depth {
                    depth = l;
                }
                new_bits = new_bits.wrapping_add(hist[s as usize].wrapping_mul(l));
            }
        }
        if max_sym == 0 {
            have_new = false;
        }
    }
    // Direct 4-bit weights (`max_sym <= 128`) take `1 + ceil(max_sym / 2)` bytes; an
    // FSE-compressed weight stream (RFC 8878 §4.2.1.2) takes 1 header byte, `>= 2` bytes for its
    // FSE descriptor (`acc >= 5`, `>= 2` distinct weights via [[fse_min_desc_bytes]]), and `>= 2`
    // bytes for its two-state bitstream (`2 * acc + 1 >= 11` bits), so `>= 5` bytes total.
    let min_desc: u64 = if have_new {
        min_u64(1u64.wrapping_add((max_sym.wrapping_add(1) >> 1u64)), 5)
    } else {
        0
    };
    let new_floor: u64 = if have_new {
        hdr_len
            .wrapping_add(jlen)
            .wrapping_add(min_desc)
            .wrapping_add((new_bits.wrapping_add(sentinels).wrapping_add(7) >> 3u64))
    } else {
        u64::MAX
    };
    let best_floor: u64 = min_u64(rep_est, new_floor);
    if best_floor >= raw_len {
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    let base: u64 = blk.len() as u64;
    let mut use_rep: bool = false;
    if can_rep
        && (!have_new
            || rep_bits <= new_bits.wrapping_add((min_desc << 3u64))
            || rep_est <= new_floor)
    {
        use_rep = true;
    } else if have_new {
        put(blk, 0, hdr_len);
        let desc_start: u64 = blk.len() as u64;
        let desc_ok: bool = huff_write_desc(*new_lens, max_sym, depth, blk, sbuf);
        let desc_len: u64 = (blk.len() as u64).wrapping_sub(desc_start);
        let new_est: u64 = hdr_len
            .wrapping_add(jlen)
            .wrapping_add(desc_len)
            .wrapping_add(
                (new_bits
                    .wrapping_add(sentinels)
                    .wrapping_add((if four { 28 } else { 7 }))
                    >> 3u64),
            );
        if !desc_ok || (can_rep && rep_est <= new_est) {
            blk.truncate(base as usize);
            if can_rep {
                use_rep = true;
            } else {
                put(blk, rh, rn);
                append_bytes(blk, lits, 0, len);
                return false;
            }
        } else if hdr_len
            .wrapping_add(jlen)
            .wrapping_add(desc_len)
            .wrapping_add((new_bits.wrapping_add(sentinels).wrapping_add(7) >> 3u64))
            >= raw_len
        {
            blk.truncate(base as usize);
            put(blk, rh, rn);
            append_bytes(blk, lits, 0, len);
            return false;
        }
    } else {
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    if use_rep {
        put(blk, 0, hdr_len);
    } else if !huff_codes_packed(*new_lens, depth, new_pcodes) {
        blk.truncate(base as usize);
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    let use_codes = if use_rep {
        prev_codes
    } else {
        &new_pcodes[..256]
    };
    if four {
        let each: u64 = len.wrapping_add(3) >> 2u64;
        let slot: u64 = each.wrapping_mul(2).wrapping_add(64);
        let need: u64 = slot.wrapping_mul(2);
        if (sbuf.len() as u64) < need {
            zstd_grow_u8(sbuf, 0, need);
        }
        let wd = &mut sbuf[..need as usize];
        put(blk, 0, 6);
        let js: u64 = (blk.len() as u64).wrapping_sub(6);
        let (n1, n2): (u64, u64) = huff_emit_pair(
            &lits[..each as usize],
            &lits[each as usize..each.wrapping_mul(2) as usize],
            use_codes,
            wd,
            0,
            slot,
            slot,
            need,
        );
        if n1 == 0 || n2 == 0 || n1 > 65535 || n2 > 65535 {
            blk.truncate(base as usize);
            put(blk, rh, rn);
            append_bytes(blk, lits, 0, len);
            return false;
        }
        append_bytes(blk, wd, 0, n1);
        append_bytes(blk, wd, slot, n2);
        let (n3, n4): (u64, u64) = huff_emit_pair(
            &lits[each.wrapping_mul(2) as usize..each.wrapping_mul(3) as usize],
            &lits[each.wrapping_mul(3) as usize..len as usize],
            use_codes,
            wd,
            0,
            slot,
            slot,
            need,
        );
        if n3 == 0 || n4 == 0 || n3 > 65535 {
            blk.truncate(base as usize);
            put(blk, rh, rn);
            append_bytes(blk, lits, 0, len);
            return false;
        }
        append_bytes(blk, wd, 0, n3);
        append_bytes(blk, wd, slot, n4);
        blk[js as usize] = (n1 & 255) as u8;
        blk[js.wrapping_add(1) as usize] = ((n1 >> 8u64) & 255) as u8;
        blk[js.wrapping_add(2) as usize] = (n2 & 255) as u8;
        blk[js.wrapping_add(3) as usize] = ((n2 >> 8u64) & 255) as u8;
        blk[js.wrapping_add(4) as usize] = (n3 & 255) as u8;
        blk[js.wrapping_add(5) as usize] = ((n3 >> 8u64) & 255) as u8;
    } else {
        let need: u64 = len.wrapping_mul(2).wrapping_add(64);
        if (sbuf.len() as u64) < need {
            zstd_grow_u8(sbuf, 0, need);
        }
        let wd = &mut sbuf[..need as usize];
        let n1: u64 = huff_emit_single_packed(&lits[..len as usize], use_codes, wd, 0, need);
        if n1 == 0 {
            blk.truncate(base as usize);
            put(blk, rh, rn);
            append_bytes(blk, lits, 0, len);
            return false;
        }
        append_bytes(blk, wd, 0, n1);
    }
    let total: u64 = (blk.len() as u64).wrapping_sub(base);
    if total >= raw_len {
        blk.truncate(base as usize);
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    let compressed: u64 = total.wrapping_sub(hdr_len);
    let width: u64 = if hdr_len == 3 {
        10
    } else if hdr_len == 4 {
        14
    } else {
        18
    };
    if compressed > (1u64 << (width & 63)).wrapping_sub(1) {
        blk.truncate(base as usize);
        put(blk, rh, rn);
        append_bytes(blk, lits, 0, len);
        return false;
    }
    let kind_bit: u64 = if use_rep { 3 } else { 2 };
    let hdr: u64 = if hdr_len == 3 {
        kind_bit | (len << 4u64) | (compressed << 14u64)
    } else if hdr_len == 4 {
        (kind_bit | 8) | (len << 4u64) | (compressed << 18u64)
    } else {
        (kind_bit | 12) | (len << 4u64) | (compressed << 22u64)
    };
    for i in 0u64..hdr_len {
        blk[base.wrapping_add(i) as usize] =
            (hdr.wrapping_shr(i.wrapping_mul(8) as u32) & 255) as u8;
    }
    !use_rep
}
