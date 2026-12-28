//! `pkg/deflate/deflate/encode/huff.blood`.
use super::*;

// --------------------- canonical Huffman & spelling ---------------------
pub(crate) const REV4: [u32; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];

pub(crate) const fn build_rev8() -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut i_next__: u32 = 0;
    while i_next__ < 256u32 {
        let i = i_next__;
        i_next__ += 1;

        t[i as u64 as usize] =
            ((REV4[(i & 15) as u64 as usize] << 4) | REV4[((i >> 4) & 15) as u64 as usize]) as u8;
    }
    t
}

pub(crate) const REV8: [u8; 256] = build_rev8();

/// Reverses the low `len` bits of `code` (`len <= 16`) for LSB-first DEFLATE bit streams.
#[inline]
pub const fn reverse_bits(code: u32, len: u64) -> u32 {
    let r = ((REV8[(code & 255) as u64 as usize] as u32) << 8)
        | REV8[((code >> 8) & 255) as u64 as usize] as u32;
    r.wrapping_shr((16u64.wrapping_sub(len) & 31) as u32)
}

/// Clamps `lens` to `limit` bits using Kraft-inequality repair (falling back to a balanced
/// tree) over leaf symbol IDs ordered from rarest to most frequent. Entries with `s >= n`
/// are ignored sentinel slots from the fast path.
#[cold]
pub(crate) fn repair_huffman_lengths(order: &[u16], n: u64, limit: u64, lens: &mut [u8]) {
    let leaves_len: u64 = order.len() as u64;
    let mut bl = [0u16; 16];
    for m in 0..leaves_len {
        let s: u64 = order[m as usize] as u64;
        let d: u64 = if s < n { lens[s as usize] as u64 } else { 1 };
        if d > limit {
            bl[(limit & 15) as usize] = bl[(limit & 15) as usize].wrapping_add(1);
        } else {
            bl[(d & 15) as usize] = bl[(d & 15) as usize].wrapping_add(1);
        }
    }
    let target: u64 = 1u64 << (limit & 63);
    let mut kraft: u64 = 0;
    for bits in 1..limit.wrapping_add(1) {
        kraft = kraft
            .wrapping_add((bl[(bits & 15) as usize] as u64) << (limit.wrapping_sub(bits) & 63));
    }
    while kraft > target {
        let mut bits: u64 = limit.wrapping_sub(1);
        while bits > 0 && bl[(bits & 15) as usize] == 0 {
            bits = bits.wrapping_sub(1);
        }
        if bits == 0 || bl[(limit & 15) as usize] == 0 {
            break;
        }
        bl[(bits & 15) as usize] = bl[(bits & 15) as usize].wrapping_sub(1);
        bl[(bits.wrapping_add(1) & 15) as usize] =
            bl[(bits.wrapping_add(1) & 15) as usize].wrapping_add(2);
        bl[(limit & 15) as usize] = bl[(limit & 15) as usize].wrapping_sub(1);
        kraft = kraft.wrapping_sub(1);
    }
    for s in 0..n {
        lens[s as usize] = 0;
    }
    if kraft == target {
        let mut m: u64 = 0;
        let mut bits: u64 = limit;
        while bits > 0 {
            let mut count: u64 = bl[(bits & 15) as usize] as u64;
            while count > 0 && m < leaves_len {
                let s: u64 = order[m as usize] as u64;
                if s < n {
                    lens[s as usize] = bits as u8;
                }
                m = m.wrapping_add(1);
                count = count.wrapping_sub(1);
            }
            bits = bits.wrapping_sub(1);
        }
        return;
    }
    let mut depth: u64 = 0;
    let mut room: u64 = 1;
    while room < leaves_len {
        room <<= 1u64;
        depth = depth.wrapping_add(1);
    }
    let long_count: u64 = 2u64.wrapping_mul(leaves_len).wrapping_sub(room);
    for m in 0..leaves_len {
        let s: u64 = order[m as usize] as u64;
        if s < n {
            lens[s as usize] = if m < long_count {
                depth as u8
            } else {
                depth.wrapping_sub(1) as u8
            };
        }
    }
}

/// Fast path for `huffman_lengths_into` when every frequency fits in 22 bits (`< 4,194,304`)
/// and the frequency sum fits in `< 0x007f_fff0` (preserving the `0xffff_ffff` merge sentinel):
/// stable 1/2-pass 8-bit LSD radix sort (insertion-sort fallback for `max_f >= 65_536`) on
/// packed `(freq << 9) | sym`, in-place sentinel two-queue Huffman reusing
/// `packed` for internal weights/parents, and Kraft overflow repair.
pub(crate) fn huffman_lengths_fast(freqs: &[u32], limit: u64, lens: &mut [u8]) {
    let n: u64 = freqs.len() as u64;
    if n == 0 || n > 288 || (lens.len() as u64) < n || limit == 0 || limit > 15 {
        return;
    }
    let mut cnt_lo = [0u16; 256];
    let mut packed = [0u32; 512];
    let mut leaves_len: u64 = 0;
    let mut max_f: u32 = 0;
    for s in 0..n {
        let f: u32 = freqs[s as usize];
        if f > 0 {
            if f > max_f {
                max_f = f;
            }
            cnt_lo[(f & 255) as u64 as usize] = cnt_lo[(f & 255) as u64 as usize].wrapping_add(1);
            packed[(leaves_len & 511) as usize] = (f << 9u32) | s as u32;
            leaves_len = leaves_len.wrapping_add(1);
        }
    }
    while leaves_len < 2 && leaves_len < n {
        let mut s: u64 = 0;
        while s < n {
            if freqs[s as usize] == 0 {
                let present: bool = 'find_14: {
                    for k in 0..leaves_len {
                        if (packed[(k & 511) as usize] & 511) as u64 == s {
                            break 'find_14 true;
                        }
                    }
                    false
                };
                if !present {
                    packed[(leaves_len & 511) as usize] = (1u32 << 9u32) | s as u32;
                    leaves_len = leaves_len.wrapping_add(1);
                    break;
                }
            }
            s = s.wrapping_add(1);
        }
        if s >= n {
            break;
        }
    }
    if leaves_len == 0 || leaves_len > 288 {
        return;
    }
    if leaves_len == 1 {
        let s0: u64 = (packed[0] & 511) as u64;
        if s0 < n {
            lens[s0 as usize] = 1;
        }
        return;
    }
    if leaves_len == 2 {
        let s0: u64 = (packed[0] & 511) as u64;
        let s1: u64 = (packed[1] & 511) as u64;
        if s0 < n {
            lens[s0 as usize] = 1;
        }
        if s1 < n {
            lens[s1 as usize] = 1;
        }
        return;
    }
    // Stable 8-bit LSD radix sort on frequency (ascending `s` already preserved from the scan).
    let mut acc: u16 = 0;
    for b in 0..256u64 {
        let c: u16 = cnt_lo[b as usize];
        cnt_lo[b as usize] = acc;
        acc = acc.wrapping_add(c);
    }
    let mut sorted = [0u32; 512];
    for k in 0..leaves_len {
        let p: u32 = packed[k as usize];
        let b: u64 = ((p >> 9u32) & 255) as u64;
        let dst: u64 = cnt_lo[b as usize] as u64;
        cnt_lo[b as usize] = dst.wrapping_add(1) as u16;
        sorted[(dst & 511) as usize] = p;
    }
    if max_f >= 256 {
        let mut cnt_hi = [0u16; 256];
        for k in 0..leaves_len {
            let b: u64 = ((sorted[k as usize] >> 17u32) & 255) as u64;
            cnt_hi[b as usize] = cnt_hi[b as usize].wrapping_add(1);
        }
        let mut acc2: u16 = 0;
        for b in 0..256u64 {
            let c: u16 = cnt_hi[b as usize];
            cnt_hi[b as usize] = acc2;
            acc2 = acc2.wrapping_add(c);
        }
        for k in 0..leaves_len {
            let p: u32 = sorted[k as usize];
            let b: u64 = ((p >> 17u32) & 255) as u64;
            let dst: u64 = cnt_hi[b as usize] as u64;
            cnt_hi[b as usize] = dst.wrapping_add(1) as u16;
            packed[(dst & 511) as usize] = p;
        }
        for k in 0..leaves_len {
            sorted[k as usize] = packed[k as usize];
        }
        if max_f >= 65_536 {
            let mut k: u64 = 1;
            while k < leaves_len {
                let v: u32 = sorted[k as usize];
                let mut j: u64 = k;
                while j > 0 && sorted[j.wrapping_sub(1) as usize] > v {
                    sorted[j as usize] = sorted[j.wrapping_sub(1) as usize];
                    j = j.wrapping_sub(1);
                }
                sorted[j as usize] = v;
                k = k.wrapping_add(1);
            }
        }
    }
    // Sentinel-terminated two-queue Huffman merge (ties favor leaves, matching classic queue).
    // Once a leaf is popped, its upper 23 bits store its parent internal index; once an internal
    // node is popped, its slot in `packed` stores its parent internal index.
    sorted[leaves_len as usize] = 0xffff_ffff;
    packed[0] = 0xffff_ffff;
    let merges: u64 = leaves_len.wrapping_sub(1);
    let mut int_len: u64 = 0;
    let mut li: u64 = 0;
    let mut ii: u64 = 0;
    while int_len < merges {
        let lpi: u64 = li & 511;
        let ipi: u64 = ii & 511;
        let lp0: u32 = sorted[lpi as usize];
        let lw0: u32 = lp0 >> 9u32;
        let iw0: u32 = packed[ipi as usize];
        let wa: u32 = if lw0 <= iw0 {
            sorted[lpi as usize] = (lp0 & 511) | ((int_len as u32) << 9u32);
            li = li.wrapping_add(1);
            lw0
        } else {
            packed[ipi as usize] = int_len as u32;
            ii = ii.wrapping_add(1);
            iw0
        };
        let lpi1: u64 = li & 511;
        let ipi1: u64 = ii & 511;
        let lp1: u32 = sorted[lpi1 as usize];
        let lw1: u32 = lp1 >> 9u32;
        let iw1: u32 = packed[ipi1 as usize];
        let wb: u32 = if lw1 <= iw1 {
            sorted[lpi1 as usize] = (lp1 & 511) | ((int_len as u32) << 9u32);
            li = li.wrapping_add(1);
            lw1
        } else {
            packed[ipi1 as usize] = int_len as u32;
            ii = ii.wrapping_add(1);
            iw1
        };
        packed[int_len as usize] = wa.wrapping_add(wb);
        int_len = int_len.wrapping_add(1);
        packed[int_len as usize] = 0xffff_ffff;
    }
    let mut idx: u64 = int_len.wrapping_sub(1);
    packed[(idx & 511) as usize] = 0;
    while idx > 0 {
        idx = idx.wrapping_sub(1);
        let ix: u64 = idx & 511;
        packed[ix as usize] = packed[(packed[ix as usize] as u64 & 511) as usize].wrapping_add(1);
    }
    let mut maxlen: u64 = 0;
    for m in 0..leaves_len {
        let p: u32 = sorted[m as usize];
        let s: u64 = (p & 511) as u64;
        let d: u64 = (packed[((p >> 9u32) as u64 & 511) as usize] as u64).wrapping_add(1);
        if s < n {
            lens[s as usize] = d as u8;
        }
        if d > maxlen {
            maxlen = d;
        }
    }
    if maxlen <= limit {
        return;
    }
    let mut order = [0u16; 288];
    for m in 0..leaves_len {
        order[m as usize] = (sorted[m as usize] & 511) as u16;
    }
    repair_huffman_lengths(&order[..leaves_len as usize], n, limit, lens);
}

/// Code lengths for `freqs` (at most 288 symbols), limited to `limit` bits, written into `lens`
/// with zero heap allocations. Two-queue Huffman over frequency-sorted leaves, then overflow
/// repair reassigning the longest codes to the rarest symbols.
pub(crate) fn huffman_lengths_into(freqs: &[u32], limit: u64, lens: &mut [u8]) {
    let n: u64 = freqs.len() as u64;
    if n == 0 || n > 288 || (lens.len() as u64) < n {
        return;
    }
    let mut max_f: u32 = 0;
    let mut sum_f: u64 = 0;
    for s in 0..n {
        lens[s as usize] = 0;
        let f: u32 = freqs[s as usize];
        if f > max_f {
            max_f = f;
        }
        sum_f = sum_f.wrapping_add(f as u64);
    }
    if max_f < 0x0040_0000 && sum_f < 0x007f_fff0 {
        huffman_lengths_fast(freqs, limit, lens);
        return;
    }
    let mut leaves = [0u16; 288];
    let mut internals = [0u16; 288];
    let mut weight = [0u64; 576];
    let mut parent = [0u16; 576];
    huffman_lengths_with(
        freqs,
        limit,
        lens,
        &mut leaves,
        &mut internals,
        &mut weight,
        &mut parent,
    );
}

pub(crate) fn huffman_lengths_with(
    freqs: &[u32],
    limit: u64,
    lens: &mut [u8],
    leaves: &mut [u16],
    internals: &mut [u16],
    weight: &mut [u64],
    parent: &mut [u16],
) {
    let n: u64 = freqs.len() as u64;
    let mut leaves_len: u64 = 0;
    for s in 0..n {
        if freqs[s as usize] > 0 {
            leaves[leaves_len as usize] = s as u16;
            leaves_len = leaves_len.wrapping_add(1);
        }
    }
    while leaves_len < 2 && leaves_len < n {
        let mut pick: u64 = 0;
        let found: bool = 'find_31: {
            for s in 0..n {
                if freqs[s as usize] == 0 {
                    let present: bool = 'find_33: {
                        for k in 0..leaves_len {
                            if leaves[k as usize] as u64 == s {
                                break 'find_33 true;
                            }
                        }
                        false
                    };
                    if !present {
                        pick = s;
                        break 'find_31 true;
                    }
                }
            }
            false
        };
        if !found {
            break;
        }
        leaves[leaves_len as usize] = pick as u16;
        leaves_len = leaves_len.wrapping_add(1);
    }
    if leaves_len == 1 {
        lens[leaves[0] as u64 as usize] = 1;
        return;
    }
    for k in 0..leaves_len {
        let s = leaves[k as usize] as u64;
        let f = freqs[s as usize] as u64;
        weight[s as usize] = if f == 0 { 1 } else { f };
    }
    let mut k: u64 = 1;
    while k < leaves_len {
        let v: u16 = leaves[k as usize];
        let wv: u64 = weight[v as u64 as usize];
        let mut j: u64 = k;
        while j > 0 && weight[leaves[j.wrapping_sub(1) as usize] as u64 as usize] > wv {
            leaves[j as usize] = leaves[j.wrapping_sub(1) as usize];
            j = j.wrapping_sub(1);
        }
        leaves[j as usize] = v;
        k = k.wrapping_add(1);
    }
    let mut int_len: u64 = 0;
    let mut li: u64 = 0;
    let mut ii: u64 = 0;
    let mut next: u64 = n;
    while leaves_len
        .wrapping_sub(li)
        .wrapping_add(int_len.wrapping_sub(ii))
        > 1
    {
        let a: u64 = if li < leaves_len
            && (ii >= int_len
                || weight[leaves[li as usize] as u64 as usize]
                    <= weight[internals[ii as usize] as u64 as usize])
        {
            let v = leaves[li as usize] as u64;
            li = li.wrapping_add(1);
            v
        } else {
            let v = internals[ii as usize] as u64;
            ii = ii.wrapping_add(1);
            v
        };
        let b: u64 = if li < leaves_len
            && (ii >= int_len
                || weight[leaves[li as usize] as u64 as usize]
                    <= weight[internals[ii as usize] as u64 as usize])
        {
            let v = leaves[li as usize] as u64;
            li = li.wrapping_add(1);
            v
        } else {
            let v = internals[ii as usize] as u64;
            ii = ii.wrapping_add(1);
            v
        };
        weight[next as usize] = weight[a as usize].wrapping_add(weight[b as usize]);
        parent[a as usize] = next as u16;
        parent[b as usize] = next as u16;
        internals[int_len as usize] = next as u16;
        int_len = int_len.wrapping_add(1);
        next = next.wrapping_add(1);
    }
    parent[next.wrapping_sub(1) as usize] = 0;
    let mut idx: u64 = next.wrapping_sub(1);
    while idx > n {
        idx = idx.wrapping_sub(1);
        parent[idx as usize] = parent[parent[idx as usize] as u64 as usize].wrapping_add(1);
    }
    let mut maxlen: u64 = 0;
    for m in 0..leaves_len {
        let s = leaves[m as usize] as u64;
        let d = (parent[parent[s as usize] as u64 as usize] as u64).wrapping_add(1);
        lens[s as usize] = d as u8;
        if d > maxlen {
            maxlen = d;
        }
    }
    if maxlen <= limit {
        return;
    }
    repair_huffman_lengths(&leaves[..leaves_len as usize], n, limit, lens);
}

/// Widths come from the RFC's 0..15 code-length symbols or the encoder's
/// length-limited trees. Width zero omits a symbol from the code space.
#[inline]
pub(crate) const fn code_counts(lengths: &[u8]) -> [u32; 16] {
    let mut counts = [0u32; 16];
    let mut width_at__ = 0;
    while width_at__ < lengths.len() {
        let width = lengths[width_at__];
        width_at__ += 1;

        counts[(width & 15) as u64 as usize] = counts[(width & 15) as u64 as usize].wrapping_add(1);
    }
    counts[0] = 0;
    counts
}

#[inline]
pub(crate) const fn code_starts(counts: [u32; 16]) -> [u32; 16] {
    let mut next = [0u32; 16];
    let mut i_next__: u64 = 1;
    while i_next__ < 16u64 {
        let i = i_next__;
        i_next__ += 1;

        next[i as usize] = next[i.wrapping_sub(1) as usize]
            .wrapping_add(counts[i.wrapping_sub(1) as usize])
            << 1u32;
    }
    next
}

pub(crate) fn canonical_codes_into(lens: &[u8], codes: &mut [u32]) {
    let n: u64 = lens.len() as u64;
    if n > codes.len() as u64 {
        return;
    }
    let mut next = code_starts(code_counts(lens));
    for i in 0..n {
        let l: u64 = lens[i as usize] as u64;
        let li: u64 = l & 15;
        let c: u32 = next[li as usize];
        let nz: bool = l != 0;
        next[li as usize] = c.wrapping_add((if nz { 1 } else { 0 }));
        codes[i as usize] = if nz { reverse_bits(c, l) } else { 0 };
    }
}

pub const CL_ORDER: [u8; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Stack-allocated dynamic-block plan reused across blocks with zero heap allocations.
#[derive(Clone, Debug)]
pub(crate) struct BlockPlan {
    pub(crate) lit_lens: [u8; 288],
    pub(crate) dist_lens: [u8; 32],
    pub(crate) cl_lens: [u8; 20],
    pub(crate) run_syms: [u8; 320],
    pub(crate) run_extras: [u8; 320],
    pub(crate) run_len: u64,
    pub(crate) hlit: u64,
    pub(crate) hdist: u64,
    pub(crate) hclen: u64,
}

pub(crate) fn cl_extra(symbol: u64) -> u64 {
    if symbol == 16 {
        2
    } else if symbol == 17 {
        3
    } else if symbol == 18 {
        7
    } else {
        0
    }
}

pub(crate) fn plan_block_into(plan: &mut BlockPlan, lit_n: u64, dist_n: u64) {
    if lit_n < 257 || lit_n > 288 || dist_n < 1 || dist_n > 32 {
        return;
    }
    let mut hlit: u64 = 257;
    for i in 257u64..lit_n {
        if plan.lit_lens[i as usize] != 0 {
            hlit = i.wrapping_add(1);
        }
    }
    let mut hdist: u64 = 1;
    for i in 1u64..dist_n {
        if plan.dist_lens[i as usize] != 0 {
            hdist = i.wrapping_add(1);
        }
    }
    if hlit > 288 || hdist > 32 {
        return;
    }
    let total: u64 = hlit.wrapping_add(hdist);
    let mut all = [0u8; 512];
    for k in 0..hlit {
        all[(k & 511) as usize] = plan.lit_lens[k as usize] & 15;
    }
    for k in 0..hdist {
        all[(hlit.wrapping_add(k) & 511) as usize] = plan.dist_lens[k as usize] & 15;
    }
    all[(total & 511) as usize] = 255;
    let mut rl: u64 = 0;
    let mut cl_freq = [0u32; 19];
    let mut i: u64 = 0;
    while i < total && rl < 320 {
        let v: u8 = all[(i & 511) as usize];
        if v == 0 {
            let mut run: u64 = 1;
            while run < 138 && all[(i.wrapping_add(run) & 511) as usize] == 0 {
                run = run.wrapping_add(1);
            }
            if run >= 11 {
                plan.run_syms[rl as usize] = 18;
                plan.run_extras[rl as usize] = run.wrapping_sub(11) as u8;
                rl = rl.wrapping_add(1);
                cl_freq[18] = cl_freq[18].wrapping_add(1);
                i = i.wrapping_add(run);
            } else if run >= 3 {
                plan.run_syms[rl as usize] = 17;
                plan.run_extras[rl as usize] = run.wrapping_sub(3) as u8;
                rl = rl.wrapping_add(1);
                cl_freq[17] = cl_freq[17].wrapping_add(1);
                i = i.wrapping_add(run);
            } else {
                plan.run_syms[rl as usize] = 0;
                plan.run_extras[rl as usize] = 0;
                rl = rl.wrapping_add(1);
                cl_freq[0] = cl_freq[0].wrapping_add(1);
                i = i.wrapping_add(1);
            }
        } else {
            plan.run_syms[rl as usize] = v;
            plan.run_extras[rl as usize] = 0;
            rl = rl.wrapping_add(1);
            cl_freq[(v & 15) as u64 as usize] = cl_freq[(v & 15) as u64 as usize].wrapping_add(1);
            i = i.wrapping_add(1);
            let mut run: u64 = 0;
            while run < 6 && all[(i.wrapping_add(run) & 511) as usize] == v {
                run = run.wrapping_add(1);
            }
            if run >= 3 && rl < 320 {
                plan.run_syms[rl as usize] = 16;
                plan.run_extras[rl as usize] = run.wrapping_sub(3) as u8;
                rl = rl.wrapping_add(1);
                cl_freq[16] = cl_freq[16].wrapping_add(1);
                i = i.wrapping_add(run);
            }
        }
    }
    huffman_lengths_into(&cl_freq, 7, &mut plan.cl_lens);
    let mut hclen: u64 = 4;
    let mut k: u64 = 18;
    while k >= 4 {
        let sym: u64 = CL_ORDER[k as usize] as u64;
        if sym < 20 && plan.cl_lens[sym as usize] != 0 {
            hclen = k.wrapping_add(1);
            break;
        }
        k = k.wrapping_sub(1);
    }
    plan.run_len = rl;
    plan.hlit = hlit;
    plan.hdist = hdist;
    plan.hclen = hclen;
}

pub(crate) fn block_plan_bits(plan: &BlockPlan, lit_freq: &[u32], dist_freq: &[u32]) -> u64 {
    let hlit: u64 = plan.hlit;
    let hdist: u64 = plan.hdist;
    let rlen: u64 = plan.run_len;
    if hlit < 257
        || hlit > 286
        || hdist > 30
        || rlen > 320
        || (lit_freq.len() as u64) < hlit
        || (dist_freq.len() as u64) < hdist
    {
        return 0;
    }
    let mut total: u64 = 17u64.wrapping_add(plan.hclen.wrapping_mul(3));
    for k in 0..rlen {
        let si: u64 = plan.run_syms[k as usize] as u64;
        if si < 20 {
            total =
                total.wrapping_add((plan.cl_lens[si as usize] as u64).wrapping_add(cl_extra(si)));
        }
    }
    for s in 0..257u64 {
        total = total.wrapping_add(
            (lit_freq[s as usize] as u64).wrapping_mul(plan.lit_lens[s as usize] as u64),
        );
    }
    for s in 257u64..hlit {
        total = total.wrapping_add(
            (lit_freq[s as usize] as u64).wrapping_mul(
                (plan.lit_lens[s as usize] as u64)
                    .wrapping_add(LENGTH_EXTRA[s.wrapping_sub(257) as usize] as u64),
            ),
        );
    }
    for d in 0..hdist {
        total = total.wrapping_add((dist_freq[d as usize] as u64).wrapping_mul(
            (plan.dist_lens[d as usize] as u64).wrapping_add(DIST_EXTRA[d as usize] as u64),
        ));
    }
    total
}

pub(crate) const fn fixed_code(symbol: u64) -> (u32, u64) {
    if symbol < 144 {
        (0x30u32.wrapping_add(symbol as u32), 8)
    } else if symbol < 256 {
        (0x190u32.wrapping_add(symbol.wrapping_sub(144) as u32), 9)
    } else if symbol < 280 {
        (symbol.wrapping_sub(256) as u32, 7)
    } else {
        (0xc0u32.wrapping_add(symbol.wrapping_sub(280) as u32), 8)
    }
}

pub(crate) const fn build_fixed_enc_lit() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut s_next__: u64 = 0;
    while s_next__ < 256u64 {
        let s = s_next__;
        s_next__ += 1;

        let (c, b) = fixed_code(s);
        t[s as usize] = (reverse_bits(c, b) << 4) | b as u32;
    }
    t
}

pub(crate) const FIXED_ENC_LIT: [u32; 256] = build_fixed_enc_lit();

// Unpacked SoA single-base-pointer spelling table (12.5 KiB):
//   first_val[lo]: first code + length extra bits (u64 for folded or-from-memory)
//   first_len[lo]: first bit count (u8, 0..20)
//   mul[s]:        second multiplier 1 << dlen (u32 for folded imul-from-memory; 0 for literals)
//   less[s]:       wrapping u32 offset subtracted from (tok >> 9) * mul; absorbs
//                  ((di + 1) << 15) * mul so (tok >> 9) needs no 0x7fff mask. Exact mod 2^32
//                  since (dm1 - base) * mul + code < 2^28.
//   sec_len[s]:    second bit count (u64 for folded add-from-memory)
#[derive(Clone, Debug)]
pub(crate) struct Spelling {
    pub(crate) first_val: [u64; 512],
    pub(crate) first_len: [u8; 512],
    pub(crate) mul: [u32; 512],
    pub(crate) less: [u32; 512],
    pub(crate) sec_len: [u64; 512],
}

pub(crate) const fn build_spelling(
    lit_codes: &[u32],
    lit_lens: &[u8],
    hlit: u64,
    dist_codes: &[u32],
    dist_lens: &[u8],
    hdist: u64,
) -> Spelling {
    let mut sp = Spelling {
        first_val: [0u64; 512],
        first_len: [0u8; 512],
        mul: [0u32; 512],
        less: [0u32; 512],
        sec_len: [0u64; 512],
    };
    if lit_codes.len() < 286
        || lit_lens.len() < 286
        || dist_codes.len() < 30
        || dist_lens.len() < 30
        || hlit > 286
        || hdist > 30
    {
        return sp;
    }
    let mut s: u64 = 0;
    while s < 256 {
        let c: u32 = lit_codes[s as usize];
        let l: u8 = lit_lens[s as usize];
        sp.first_val[s as usize] = c as u64;
        sp.first_len[s as usize] = l;
        sp.less[256u64.wrapping_add(s) as usize] = 0u32.wrapping_sub(c);
        sp.sec_len[256u64.wrapping_add(s) as usize] = l as u64;
        s = s.wrapping_add(1);
    }
    let mut len: u64 = 3;
    while len < 259 {
        let li: u64 = LEN_SYM[len as usize] as u64 & 31;
        let sym: u64 = 257u64.wrapping_add(li);
        if li < 29 && sym < hlit {
            let l: u32 = lit_lens[sym as usize] as u32;
            if l > 0 {
                let extra: u32 = len.wrapping_sub(LENGTH_BASE[li as usize] as u64) as u32;
                let cnt: u8 = l.wrapping_add(LENGTH_EXTRA[li as usize] as u32) as u8;
                sp.first_val[253u64.wrapping_add(len) as usize] =
                    (lit_codes[sym as usize] | (extra << (l & 31))) as u64;
                sp.first_len[253u64.wrapping_add(len) as usize] = cnt;
            }
        }
        len = len.wrapping_add(1);
    }
    let mut di: u64 = 0;
    while di < hdist {
        let l: u32 = dist_lens[di as usize] as u32;
        if l > 0 {
            let mul: u32 = 1u32 << (l & 31);
            let base: u32 = DIST_BASE[di as usize].wrapping_sub(1) as u32;
            let hi_off: u32 = (di as u32).wrapping_add(1) << 15u32;
            let less: u32 = base
                .wrapping_add(hi_off)
                .wrapping_mul(mul)
                .wrapping_sub(dist_codes[di as usize]);
            let bits: u64 = l.wrapping_add(DIST_EXTRA[di as usize] as u32) as u64;
            let idx: u64 = di.wrapping_add(1) << 1u64;
            sp.mul[idx as usize] = mul;
            sp.less[idx as usize] = less;
            sp.sec_len[idx as usize] = bits;
            sp.mul[idx.wrapping_add(1) as usize] = mul;
            sp.less[idx.wrapping_add(1) as usize] = less;
            sp.sec_len[idx.wrapping_add(1) as usize] = bits;
        }
        di = di.wrapping_add(1);
    }
    sp
}

pub(crate) const fn build_fixed_spelling() -> Spelling {
    let mut lc = [0u32; 288];
    let mut ll = [0u8; 288];
    let mut s_next__: u64 = 0;
    while s_next__ < 286u64 {
        let s = s_next__;
        s_next__ += 1;

        let (c, b) = fixed_code(s);
        lc[s as usize] = reverse_bits(c, b);
        ll[s as usize] = b as u8;
    }
    let mut dc = [0u32; 32];
    let mut dl = [0u8; 32];
    let mut d_next__: u64 = 0;
    while d_next__ < 30u64 {
        let d = d_next__;
        d_next__ += 1;

        dc[d as usize] = reverse_bits(d as u32, 5);
        dl[d as usize] = 5;
    }
    build_spelling(&lc, &ll, 286, &dc, &dl, 30)
}

pub(crate) const FIXED_SPELLING: Spelling = build_fixed_spelling();

/// Out-of-line cold capacity growth wrapper for block output buffers.
#[cold]
pub(crate) fn emit_grow_u8(b: &mut Vec<u8>, used: u64, new_cap: u64) {
    deflate_grow_u8(b, used, new_cap);
}

/// Lean two-token fast loop over up to 8,192 pairs (`end_lim - i_in <= 16,384`) into a 65,544-byte
/// output window starting at `base_p`. Merges the first token into `acc` before decoding the second
/// so its value and length do not stay live across the second lookup. Each accepted pair fits in
/// `<= 63` bits (flushing `<= 7` bytes), so `lp <= 57,344 < 65,536` on every store.
#[inline(always)]
pub(crate) fn emit_pairs_core(
    toks: &[u32],
    end_lim: u64,
    sp: &Spelling,
    dst: &mut [u8],
    base_p: u64,
    i_in: u64,
    acc_in: u64,
    nb_in: u64,
    win_bytes: u64,
    max_toks: u64,
    pmask: u64,
) -> (u64, u64, u64) {
    let ntoks: u64 = toks.len() as u64;
    let dlen: u64 = dst.len() as u64;
    if ntoks < 2 || dlen < win_bytes || dlen > (1u64 << 60) || base_p > dlen.wrapping_sub(win_bytes)
    {
        return (i_in, acc_in, nb_in & 7);
    }
    if end_lim >= ntoks || i_in >= end_lim || end_lim.wrapping_sub(i_in) > max_toks {
        return (i_in, acc_in, nb_in & 7);
    }
    let mut i: u64 = i_in;
    let mut lp: u64 = 0;
    let mut acc: u64 = acc_in;
    let mut nb: u64 = nb_in & 7;
    while i < end_lim {
        let t0: u64 = toks[i as usize] as u64;
        let lo0: u64 = t0 & 511;
        let s0: u64 = t0 >> 23u64;
        let r0: u32 = ((t0 >> 9u64) as u32)
            .wrapping_mul(sp.mul[s0 as usize])
            .wrapping_sub(sp.less[s0 as usize]);
        let c0: u64 = sp.first_len[lo0 as usize] as u64;
        let v0: u64 = ((r0 as u64) << (c0 & 63)) | sp.first_val[lo0 as usize];
        acc |= v0 << (nb & 63);
        let nb0: u64 = nb.wrapping_add(c0).wrapping_add(sp.sec_len[s0 as usize]);
        let t1: u64 = toks[i.wrapping_add(1) as usize] as u64;
        let lo1: u64 = t1 & 511;
        let s1: u64 = t1 >> 23u64;
        let c1: u64 = sp.first_len[lo1 as usize] as u64;
        let nb01: u64 = nb0.wrapping_add(c1).wrapping_add(sp.sec_len[s1 as usize]);
        if nb01 > 63 {
            store_u64_le(dst, base_p.wrapping_add((lp & pmask)), acc);
            lp = lp.wrapping_add(nb0 >> 3u64);
            acc >>= nb0 & 0x38;
            nb = nb0 & 7;
            return (i.wrapping_add(1), acc, (lp << 8u64) | nb);
        }
        let r1: u32 = ((t1 >> 9u64) as u32)
            .wrapping_mul(sp.mul[s1 as usize])
            .wrapping_sub(sp.less[s1 as usize]);
        let v1: u64 = ((r1 as u64) << (c1 & 63)) | sp.first_val[lo1 as usize];
        acc |= v1 << (nb0 & 63);
        store_u64_le(dst, base_p.wrapping_add((lp & pmask)), acc);
        lp = lp.wrapping_add(nb01 >> 3u64);
        acc >>= nb01 & 0x38;
        nb = nb01 & 7;
        i = i.wrapping_add(2);
    }
    (i, acc, (lp << 8u64) | nb)
}

pub(crate) fn emit_pairs_64k(
    toks: &[u32],
    end_lim: u64,
    sp: &Spelling,
    dst: &mut [u8],
    base_p: u64,
    i_in: u64,
    acc_in: u64,
    nb_in: u64,
) -> (u64, u64, u64) {
    emit_pairs_core(
        toks, end_lim, sp, dst, base_p, i_in, acc_in, nb_in, 65_544, 16_384, 65_535,
    )
}

/// Lean two-token fast loop over up to 128 pairs (`end_lim - i_in <= 256`) into a 1,032-byte
/// output window starting at `base_p`.
pub(crate) fn emit_pairs_1k(
    toks: &[u32],
    end_lim: u64,
    sp: &Spelling,
    dst: &mut [u8],
    base_p: u64,
    i_in: u64,
    acc_in: u64,
    nb_in: u64,
) -> (u64, u64, u64) {
    emit_pairs_core(
        toks, end_lim, sp, dst, base_p, i_in, acc_in, nb_in, 1_032, 256, 1_023,
    )
}

/// Branchless two-token emitter using overlapping 64-bit little-endian reservoir stores and an
/// unpacked SoA spelling table. Pairs totaling `<= 56` bits combine in parallel and emit in one
/// 8-byte store; rare pairs exceeding 56 bits emit the first token and continue.
pub(crate) fn emit_tokens_packed(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    toks: &[u32],
    sp: &Spelling,
    eob_code: u64,
    eob_len: u64,
    max_payload_bits: u64,
) {
    let base: u64 = out.len() as u64;
    let raw_need: u64 =
        (w.nb.wrapping_add(max_payload_bits).wrapping_add(7) >> 3u64).wrapping_add(24);
    let need: u64 = if out.len() >= 262_144 && raw_need <= (1u64 << 59) {
        raw_need.wrapping_add(65_544)
    } else {
        raw_need
    };
    if base > (1u64 << 60)
        || max_payload_bits > (1u64 << 60)
        || w.nb > 64
        || need < 24
        || need > (1u64 << 60)
    {
        return;
    }
    if (out.len() as u64) < base.wrapping_add(need) {
        emit_grow_u8(out, base, base.wrapping_add(need));
    }
    if (out.len() as u64) < base.wrapping_add(need) {
        return;
    }
    let bp: u64 = {
        let dst = &mut out[base as usize..base.wrapping_add(need) as usize];
        let dlen: u64 = dst.len() as u64;
        if dlen < 24 || dlen > (1u64 << 60) {
            return;
        }
        let mut acc: u64 = w.acc;
        let mut nb: u64 = w.nb;
        let mut p: u64 = 0;
        while nb >= 8 && p < dlen {
            dst[p as usize] = acc as u8;
            acc >>= 8u64;
            nb = nb.wrapping_sub(8);
            p = p.wrapping_add(1);
        }
        let ntoks: u64 = toks.len() as u64;
        if ntoks > (1u64 << 60) {
            return;
        }
        let dst_lim: u64 = dlen.wrapping_sub(8);
        let mut i: u64 = 0;
        if ntoks >= 2 {
            let limit: u64 = ntoks.wrapping_sub(1);
            if dlen >= 65_544 {
                let win_lim64: u64 = dlen.wrapping_sub(65_544);
                while i < limit && p <= win_lim64 {
                    let rem_l: u64 = limit.wrapping_sub(i);
                    let end_lim: u64 =
                        i.wrapping_add((if rem_l < 16_384 { rem_l } else { 16_384 }));
                    let (ni, nacc, packed) = emit_pairs_64k(toks, end_lim, sp, dst, p, i, acc, nb);
                    if ni <= i {
                        break;
                    }
                    i = ni;
                    acc = nacc;
                    p = p.wrapping_add(packed >> 8u64);
                    nb = packed & 7;
                }
            }
            if dlen >= 1_032 {
                let win_lim: u64 = dlen.wrapping_sub(1_032);
                while i < limit && p <= win_lim {
                    let rem_l: u64 = limit.wrapping_sub(i);
                    let end_lim: u64 = i.wrapping_add((if rem_l < 256 { rem_l } else { 256 }));
                    let (ni, nacc, packed) = emit_pairs_1k(toks, end_lim, sp, dst, p, i, acc, nb);
                    if ni <= i {
                        break;
                    }
                    i = ni;
                    acc = nacc;
                    p = p.wrapping_add(packed >> 8u64);
                    nb = packed & 7;
                }
            }
            while i < limit && p <= dst_lim {
                let t0: u32 = toks[i as usize];
                let lo0: u64 = (t0 & 511) as u64;
                let s0: u64 = (t0 >> 23u32) as u64;
                let r0: u32 = (t0 >> 9u32)
                    .wrapping_mul(sp.mul[s0 as usize])
                    .wrapping_sub(sp.less[s0 as usize]);
                let c0: u64 = sp.first_len[lo0 as usize] as u64;
                let v0: u64 = ((r0 as u64) << (c0 & 63)) | sp.first_val[lo0 as usize];
                let n0: u64 = c0.wrapping_add(sp.sec_len[s0 as usize]);
                let t1: u32 = toks[i.wrapping_add(1) as usize];
                let lo1: u64 = (t1 & 511) as u64;
                let s1: u64 = (t1 >> 23u32) as u64;
                let r1: u32 = (t1 >> 9u32)
                    .wrapping_mul(sp.mul[s1 as usize])
                    .wrapping_sub(sp.less[s1 as usize]);
                let c1: u64 = sp.first_len[lo1 as usize] as u64;
                let v1: u64 = ((r1 as u64) << (c1 & 63)) | sp.first_val[lo1 as usize];
                let n01: u64 = n0.wrapping_add(c1).wrapping_add(sp.sec_len[s1 as usize]);
                if n01 > 56 {
                    acc |= v0 << (nb & 63);
                    nb = nb.wrapping_add(n0);
                    store_u64_le(dst, p, acc);
                    p = p.wrapping_add(nb >> 3u64);
                    acc >>= nb & 0x38;
                    nb &= 7;
                    i = i.wrapping_add(1);
                    continue;
                }
                let v01: u64 = v0 | (v1 << (n0 & 63));
                acc |= v01 << (nb & 63);
                nb = nb.wrapping_add(n01);
                store_u64_le(dst, p, acc);
                p = p.wrapping_add(nb >> 3u64);
                acc >>= nb & 0x38;
                nb &= 7;
                i = i.wrapping_add(2);
            }
        }
        while i < ntoks && p <= dst_lim {
            let t0: u32 = toks[i as usize];
            let lo0: u64 = (t0 & 511) as u64;
            let s0: u64 = (t0 >> 23u32) as u64;
            let r0: u32 = (t0 >> 9u32)
                .wrapping_mul(sp.mul[s0 as usize])
                .wrapping_sub(sp.less[s0 as usize]);
            let c0: u64 = sp.first_len[lo0 as usize] as u64;
            let v0: u64 = ((r0 as u64) << (c0 & 63)) | sp.first_val[lo0 as usize];
            let n0: u64 = c0.wrapping_add(sp.sec_len[s0 as usize]);
            acc |= v0 << (nb & 63);
            nb = nb.wrapping_add(n0);
            store_u64_le(dst, p, acc);
            p = p.wrapping_add(nb >> 3u64);
            acc >>= nb & 0x38;
            nb &= 7;
            i = i.wrapping_add(1);
        }
        acc |= eob_code << (nb & 63);
        nb = nb.wrapping_add(eob_len);
        while nb >= 8 && p < dlen {
            dst[p as usize] = acc as u8;
            acc >>= 8u64;
            nb = nb.wrapping_sub(8);
            p = p.wrapping_add(1);
        }
        w.acc = acc;
        w.nb = nb;
        p
    };
    out.truncate(base.wrapping_add(bp) as usize);
}

pub(crate) fn emit_dynamic_packed(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    final_: bool,
    toks: &[u32],
    plan: &BlockPlan,
    max_bits: u64,
) {
    let hlit: u64 = plan.hlit;
    let hdist: u64 = plan.hdist;
    let hclen: u64 = plan.hclen;
    let rlen: u64 = plan.run_len;
    let base: u64 = out.len() as u64;
    if hlit < 257 || hlit > 286 || hdist < 1 || hdist > 30 || hclen < 4 || hclen > 19 || rlen > 320
    {
        return;
    }
    if base > (1u64 << 60) || max_bits > (1u64 << 60) || w.nb > 64 {
        return;
    }
    let mut cl_codes = [0u32; 19];
    canonical_codes_into(&plan.cl_lens[..19], &mut cl_codes);
    let mut lit_codes = [0u32; 288];
    canonical_codes_into(&plan.lit_lens[..hlit as usize], &mut lit_codes);
    let mut dist_codes = [0u32; 32];
    canonical_codes_into(&plan.dist_lens[..hdist as usize], &mut dist_codes);
    // Pre-reserve header + payload + 24-byte overlapping-store slack once per block.
    let hdr_bits: u64 = 17u64
        .wrapping_add(hclen.wrapping_mul(3))
        .wrapping_add(rlen.wrapping_mul(14));
    let need: u64 = (w
        .nb
        .wrapping_add(hdr_bits)
        .wrapping_add(max_bits)
        .wrapping_add(7)
        >> 3u64)
        .wrapping_add(24);
    if need < 24 || need > (1u64 << 60) {
        return;
    }
    if (out.len() as u64) < base.wrapping_add(need) {
        emit_grow_u8(out, base, base.wrapping_add(need));
    }
    if (out.len() as u64) < base.wrapping_add(need) {
        return;
    }
    let hp: u64 = {
        let dst = &mut out[base as usize..base.wrapping_add(need) as usize];
        let dlen: u64 = dst.len() as u64;
        if dlen < 24 || dlen > (1u64 << 60) {
            return;
        }
        let mut acc: u64 = w.acc;
        let mut nb: u64 = w.nb;
        let mut p: u64 = 0;
        while nb >= 8 && p < dlen {
            dst[p as usize] = acc as u8;
            acc >>= 8u64;
            nb = nb.wrapping_sub(8);
            p = p.wrapping_add(1);
        }
        let hdr: u64 = (if final_ { 1 } else { 0 })
            | (2u64 << 1u64)
            | (hlit.wrapping_sub(257) << 3u64)
            | (hdist.wrapping_sub(1) << 8u64)
            | (hclen.wrapping_sub(4) << 13u64);
        acc |= hdr << (nb & 63);
        nb = nb.wrapping_add(17);
        while nb >= 8 && p < dlen {
            dst[p as usize] = acc as u8;
            acc >>= 8u64;
            nb = nb.wrapping_sub(8);
            p = p.wrapping_add(1);
        }
        let dst_lim: u64 = dlen.wrapping_sub(8);
        let mut i: u64 = 0;
        while i < hclen {
            let s: u64 = CL_ORDER[i as usize] as u64;
            if s < 20 {
                acc |= (plan.cl_lens[s as usize] as u64) << (nb & 63);
                nb = nb.wrapping_add(3);
            }
            i = i.wrapping_add(1);
            if nb >= 48 && p <= dst_lim {
                store_u64_le(dst, p, acc);
                p = p.wrapping_add(nb >> 3u64);
                acc >>= nb & 0x38;
                nb &= 7;
            }
        }
        if p <= dst_lim {
            store_u64_le(dst, p, acc);
            p = p.wrapping_add(nb >> 3u64);
            acc >>= nb & 0x38;
            nb &= 7;
        }
        let mut k: u64 = 0;
        while k < rlen {
            let s: u64 = plan.run_syms[k as usize] as u64;
            if s < 19 {
                acc |= (cl_codes[s as usize] as u64) << (nb & 63);
                nb = nb.wrapping_add(plan.cl_lens[s as usize] as u64);
                acc |= (plan.run_extras[k as usize] as u64) << (nb & 63);
                nb = nb.wrapping_add(cl_extra(s));
                if nb >= 32 && p <= dst_lim {
                    store_u64_le(dst, p, acc);
                    p = p.wrapping_add(nb >> 3u64);
                    acc >>= nb & 0x38;
                    nb &= 7;
                }
            }
            k = k.wrapping_add(1);
        }
        while nb >= 8 && p < dlen {
            dst[p as usize] = acc as u8;
            acc >>= 8u64;
            nb = nb.wrapping_sub(8);
            p = p.wrapping_add(1);
        }
        w.acc = acc;
        w.nb = nb;
        p
    };
    out.truncate(base.wrapping_add(hp) as usize);
    let sp = build_spelling(
        &lit_codes,
        &plan.lit_lens,
        hlit,
        &dist_codes,
        &plan.dist_lens,
        hdist,
    );
    emit_tokens_packed(
        w,
        out,
        toks,
        &sp,
        lit_codes[256] as u64,
        plan.lit_lens[256] as u64,
        max_bits,
    );
}

pub(crate) fn fixed_bits(lit_freq: &[u32], dist_freq: &[u32]) -> u64 {
    let mut total: u64 = 3;
    for s in 0u64..144 {
        total = total.wrapping_add((lit_freq[s as usize] as u64).wrapping_mul(8));
    }
    for s in 144u64..256 {
        total = total.wrapping_add((lit_freq[s as usize] as u64).wrapping_mul(9));
    }
    total = total.wrapping_add((lit_freq[256] as u64).wrapping_mul(7));
    for s in 257u64..280 {
        total = total
            .wrapping_add((lit_freq[s as usize] as u64).wrapping_mul(
                7u64.wrapping_add(LENGTH_EXTRA[s.wrapping_sub(257) as usize] as u64),
            ));
    }
    for s in 280u64..286 {
        total = total
            .wrapping_add((lit_freq[s as usize] as u64).wrapping_mul(
                8u64.wrapping_add(LENGTH_EXTRA[s.wrapping_sub(257) as usize] as u64),
            ));
    }
    for d in 0u64..30 {
        total = total.wrapping_add(
            (dist_freq[d as usize] as u64)
                .wrapping_mul(5u64.wrapping_add(DIST_EXTRA[d as usize] as u64)),
        );
    }
    total
}

pub(crate) fn emit_fixed_packed(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    final_: bool,
    toks: &[u32],
    max_bits: u64,
) {
    put_bits(w, out, if final_ { 1 } else { 0 }, 1);
    put_bits(w, out, 1, 2);
    emit_tokens_packed(w, out, toks, &FIXED_SPELLING, 0, 7, max_bits);
}

/// Bits a stored block occupies from the writer's current offset: the three header bits, the
/// padding that follows them to the next byte, the 16-bit LEN/NLEN pair, and the raw bytes.
pub(crate) fn stored_bits(w: BitWriter, len: u64) -> u64 {
    3 + ((8 - ((w.nb + 3) & 7)) & 7) + 32 + len * 8
}

pub(crate) fn stored_bits_multi(w: BitWriter, len: u64) -> u64 {
    stored_bits(w, len) + (stored_block_count(len) - 1) * 40
}

pub(crate) fn emit_stored(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    start: u64,
    end: u64,
    final_: bool,
) {
    put_bits(w, out, if final_ { 1 } else { 0 }, 1);
    put_bits(w, out, 0, 2);
    let pad: u64 = (8 - (w.nb & 7)) & 7;
    put_bits(w, out, 0, pad);
    let len: u64 = end - start;
    let nlen: u64 = (!len) & 0xffff;
    put_bits(w, out, len & 0xff, 8);
    put_bits(w, out, (len >> 8) & 0xff, 8);
    put_bits(w, out, nlen & 0xff, 8);
    put_bits(w, out, (nlen >> 8) & 0xff, 8);
    out.extend_from_slice(&input[start as usize..end as usize]);
}

pub(crate) fn emit_stored_multi(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    start: u64,
    end: u64,
    final_: bool,
) {
    if start == end {
        emit_stored(w, out, input, start, start, final_);
        return;
    }
    let mut pos: u64 = start;
    while pos < end {
        let chunk: u64 = if end - pos > MAX_STORED {
            MAX_STORED
        } else {
            end - pos
        };
        let next: u64 = pos + chunk;
        emit_stored(w, out, input, pos, next, final_ && next == end);
        pos = next;
    }
}

/// Emits whichever of dynamic, fixed, or stored RFC 1951 encoding takes the fewest bits.
pub(crate) fn emit_block_choice(
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    start: u64,
    end: u64,
    final_: bool,
    toks: &[u32],
    lit_freq: &[u32],
    dist_freq: &[u32],
    plan: &mut BlockPlan,
) {
    let fixed: u64 = fixed_bits(lit_freq, dist_freq);
    let stored: u64 = stored_bits_multi(*w, end - start);
    huffman_lengths_into(lit_freq, 15, &mut plan.lit_lens);
    huffman_lengths_into(dist_freq, 15, &mut plan.dist_lens);
    plan_block_into(plan, 286, 30);
    let dynamic: u64 = block_plan_bits(plan, lit_freq, dist_freq);
    if dynamic <= fixed && dynamic <= stored {
        emit_dynamic_packed(w, out, final_, toks, plan, dynamic);
    } else if fixed <= stored {
        emit_fixed_packed(w, out, final_, toks, fixed);
    } else {
        emit_stored_multi(w, out, input, start, end, final_);
    }
}
