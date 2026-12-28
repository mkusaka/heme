//! `pkg/deflate/deflate/encode/tokens.blood`.
use super::*;

// --------------------- token buffer & greedy block splitter ---------------------
#[derive(Clone, Debug)]
pub(crate) struct TokStream {
    pub(crate) from: u64,
    pub(crate) count: u64,
    pub(crate) cap: u64,
    pub(crate) tok_off: u64,
    pub(crate) rows_off: u64,
    pub(crate) apart: u64,
    pub(crate) mark_count: u64,
    pub(crate) max_marks: u64,
    pub(crate) seen: [u32; 320],
    pub(crate) mark_tok: [u64; 256],
    pub(crate) mark_byte: [u64; 256],
    pub(crate) plan: BlockPlan,
}

#[inline]
pub(crate) fn ts_literal(slab: &mut [u32], ts: &mut TokStream, byte: u8) {
    let b: u64 = byte as u64;
    slab[ts.tok_off.wrapping_add(ts.count) as usize] = b as u32;
    ts.count = ts.count.wrapping_add(1);
    ts.seen[b as usize] = ts.seen[b as usize].wrapping_add(1);
}

pub(crate) fn ts_literals(slab: &mut [u32], ts: &mut TokStream, data: &[u8], from: u64, to: u64) {
    let base: u64 = ts.tok_off;
    let mut c: u64 = ts.count;
    let mut i: u64 = from;
    if base.wrapping_add(c).wrapping_add(to.wrapping_sub(from)) <= slab.len() as u64
        && to <= data.len() as u64
    {
        while i.wrapping_add(8) <= to {
            let w: u64 = load_u64_le(data, i);
            let b0: u64 = w & 255;
            let b1: u64 = (w >> 8) & 255;
            let b2: u64 = (w >> 16) & 255;
            let b3: u64 = (w >> 24) & 255;
            let b4: u64 = (w >> 32) & 255;
            let b5: u64 = (w >> 40) & 255;
            let b6: u64 = (w >> 48) & 255;
            let b7: u64 = (w >> 56) & 255;
            slab[base.wrapping_add(c) as usize] = b0 as u32;
            slab[base.wrapping_add(c).wrapping_add(1) as usize] = b1 as u32;
            slab[base.wrapping_add(c).wrapping_add(2) as usize] = b2 as u32;
            slab[base.wrapping_add(c).wrapping_add(3) as usize] = b3 as u32;
            slab[base.wrapping_add(c).wrapping_add(4) as usize] = b4 as u32;
            slab[base.wrapping_add(c).wrapping_add(5) as usize] = b5 as u32;
            slab[base.wrapping_add(c).wrapping_add(6) as usize] = b6 as u32;
            slab[base.wrapping_add(c).wrapping_add(7) as usize] = b7 as u32;
            ts.seen[b0 as usize] = ts.seen[b0 as usize].wrapping_add(1);
            ts.seen[b1 as usize] = ts.seen[b1 as usize].wrapping_add(1);
            ts.seen[b2 as usize] = ts.seen[b2 as usize].wrapping_add(1);
            ts.seen[b3 as usize] = ts.seen[b3 as usize].wrapping_add(1);
            ts.seen[b4 as usize] = ts.seen[b4 as usize].wrapping_add(1);
            ts.seen[b5 as usize] = ts.seen[b5 as usize].wrapping_add(1);
            ts.seen[b6 as usize] = ts.seen[b6 as usize].wrapping_add(1);
            ts.seen[b7 as usize] = ts.seen[b7 as usize].wrapping_add(1);
            c = c.wrapping_add(8);
            i = i.wrapping_add(8);
        }
    }
    while i < to {
        let b: u64 = data[i as usize] as u64;
        slab[base.wrapping_add(c) as usize] = b as u32;
        ts.seen[b as usize] = ts.seen[b as usize].wrapping_add(1);
        c = c.wrapping_add(1);
        i = i.wrapping_add(1);
    }
    ts.count = c;
}

#[inline]
pub(crate) fn ts_match(slab: &mut [u32], ts: &mut TokStream, dist: u64, len: u64) {
    let li: u64 = LEN_SYM[len as usize] as u64;
    let di: u64 = distance_index(dist);
    slab[ts.tok_off.wrapping_add(ts.count) as usize] = pack_match(len, di, dist);
    ts.count = ts.count.wrapping_add(1);
    ts.seen[257u64.wrapping_add(li) as usize] =
        ts.seen[257u64.wrapping_add(li) as usize].wrapping_add(1);
    ts.seen[SYM_DIST.wrapping_add(di) as usize] =
        ts.seen[SYM_DIST.wrapping_add(di) as usize].wrapping_add(1);
}

#[inline]
pub(crate) fn ts_add_mark(slab: &mut [u32], ts: &mut TokStream, at: u64) {
    let idx: u64 = ts.mark_count;
    ts.mark_tok[idx as usize] = ts.count;
    ts.mark_byte[idx as usize] = at;
    let dst: u64 = ts.rows_off.wrapping_add(idx.wrapping_mul(SYM_STRIDE));
    for s in 0..SYM_STRIDE {
        slab[dst.wrapping_add(s) as usize] = ts.seen[s as usize];
    }
    ts.mark_count = idx.wrapping_add(1);
}

pub(crate) fn cut_weigh(slab: &[u32], a_off: u64, b_off: u64, from: u64, to: u64) -> u32 {
    let mut all: u32 = 0;
    let mut top: u32 = 0;
    let mut less: u32 = 0;
    let mut k: u64 = from;
    while k < to {
        let count: u32 =
            slab[b_off.wrapping_add(k) as usize].wrapping_sub(slab[a_off.wrapping_add(k) as usize]);
        all = all.wrapping_add(count);
        if count > top {
            top = count;
        }
        if count > 0 {
            less = less.wrapping_add(
                count
                    .wrapping_mul(approx_log2_u32(count))
                    .wrapping_sub(CUT_SYMBOL),
            );
        }
        k = k.wrapping_add(1);
    }
    if top > (all >> 1) {
        let rest: u32 = all.wrapping_sub(top);
        let both: u32 = rest
            .wrapping_mul(approx_log2_u32(rest))
            .wrapping_add(top.wrapping_mul(approx_log2_u32(top)));
        return both.wrapping_add((all << 8)).wrapping_sub(less);
    }
    all.wrapping_mul(approx_log2_u32(all)).wrapping_sub(less)
}

#[inline]
pub(crate) fn cut_price(slab: &[u32], rows_off: u64, from_m: u64, to_m: u64) -> u32 {
    let a_off: u64 = rows_off.wrapping_add(from_m.wrapping_mul(SYM_STRIDE));
    let b_off: u64 = rows_off.wrapping_add(to_m.wrapping_mul(SYM_STRIDE));
    cut_weigh(slab, a_off, b_off, 0, SYM_DIST)
        .wrapping_add(cut_weigh(
            slab,
            a_off,
            b_off,
            SYM_DIST,
            SYM_DIST.wrapping_add(30),
        ))
        .wrapping_add(CUT_HEADER)
}

/// Greedy agglomerative block splitter: merges adjacent candidate segments while doing so saves
/// estimated Huffman bits (best merge first). Returns `next_mark[m]` for each segment start.
pub(crate) fn cuts_plan(slab: &[u32], rows_off: u64, mark_count: u64) -> [u8; 256] {
    let last: u64 = mark_count.wrapping_sub(1);
    let mut next = [0u8; 256];
    let mut alone = [0u32; 256];
    let mut joint = [0u32; 256];
    for m in 0..last {
        next[m as usize] = m.wrapping_add(1) as u8;
        if last > 1 {
            alone[m as usize] = cut_price(slab, rows_off, m, m.wrapping_add(1));
            if m.wrapping_add(2) <= last {
                joint[m as usize] = cut_price(slab, rows_off, m, m.wrapping_add(2));
            }
        }
    }
    let mut left: u64 = last;
    while left > 1 {
        let mut best: u64 = last;
        let mut before_best: u64 = last;
        let mut best_gain: i64 = 0;
        let mut before: u64 = last;
        let mut at: u64 = 0;
        let mut turns: u64 = left;
        while turns > 1 {
            let after: u64 = next[at as usize] as u64;
            let gain: i64 = (alone[at as usize] as i64)
                .wrapping_add(alone[after as usize] as i64)
                .wrapping_sub(joint[at as usize] as i64);
            if gain >= best_gain {
                best = at;
                before_best = before;
                best_gain = gain;
            }
            before = at;
            at = after;
            turns = turns.wrapping_sub(1);
        }
        if best == last {
            break;
        }
        let mid: u64 = next[best as usize] as u64;
        let end: u64 = next[mid as usize] as u64;
        next[best as usize] = end as u8;
        alone[best as usize] = joint[best as usize];
        if end < last {
            joint[best as usize] = cut_price(slab, rows_off, best, next[end as usize] as u64);
        }
        if before_best < last {
            joint[before_best as usize] = cut_price(slab, rows_off, before_best, end);
        }
        left = left.wrapping_sub(1);
    }
    next
}

pub(crate) fn ts_write_front(
    slab: &mut [u32],
    ts: &mut TokStream,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    at: u64,
) {
    if ts.count > ts.mark_tok[ts.mark_count.wrapping_sub(1) as usize] {
        if ts.mark_count >= ts.max_marks {
            ts.mark_count = ts.max_marks.wrapping_sub(1);
        }
        ts_add_mark(slab, ts, at);
    }
    if ts.mark_count <= 2 {
        return;
    }
    let next: [u8; 256] = cuts_plan(slab, ts.rows_off, ts.mark_count);
    let mut lit_freq = [0u32; 286];
    let mut dist_freq = [0u32; 30];
    let base: u64 = ts.tok_off;
    let mut mark: u64 = 0;
    let mut done: u64 = 0;
    while true {
        let nm: u64 = next[mark as usize] as u64;
        if nm <= mark || nm.wrapping_add(1) >= ts.mark_count {
            break;
        }
        let t_end: u64 = ts.mark_tok[nm as usize];
        let b_start: u64 = ts.mark_byte[mark as usize];
        let b_end: u64 = ts.mark_byte[nm as usize];
        if t_end > done || b_end > b_start {
            let a_off: u64 = ts.rows_off.wrapping_add(mark.wrapping_mul(SYM_STRIDE));
            let b_off: u64 = ts.rows_off.wrapping_add(nm.wrapping_mul(SYM_STRIDE));
            for s in 0..286u64 {
                lit_freq[s as usize] = slab[b_off.wrapping_add(s) as usize]
                    .wrapping_sub(slab[a_off.wrapping_add(s) as usize]);
            }
            lit_freq[256] = 1;
            for d in 0..30u64 {
                dist_freq[d as usize] = slab[b_off.wrapping_add(SYM_DIST).wrapping_add(d) as usize]
                    .wrapping_sub(slab[a_off.wrapping_add(SYM_DIST).wrapping_add(d) as usize]);
            }
            emit_block_choice(
                w,
                out,
                input,
                b_start,
                b_end,
                false,
                &slab[base.wrapping_add(done) as usize..base.wrapping_add(t_end) as usize],
                &lit_freq,
                &dist_freq,
                &mut ts.plan,
            );
        }
        done = t_end;
        mark = nm;
    }
    if done > 0 {
        let rem: u64 = ts.count.wrapping_sub(done);
        for i in 0..rem {
            slab[base.wrapping_add(i) as usize] =
                slab[base.wrapping_add(done).wrapping_add(i) as usize];
        }
        ts.count = rem;
    }
    if mark > 0 {
        let keep: u64 = ts.mark_count.wrapping_sub(mark);
        for k in 0..keep {
            ts.mark_tok[k as usize] = ts.mark_tok[mark.wrapping_add(k) as usize].wrapping_sub(done);
            ts.mark_byte[k as usize] = ts.mark_byte[mark.wrapping_add(k) as usize];
            let src_r: u64 = ts
                .rows_off
                .wrapping_add(mark.wrapping_add(k).wrapping_mul(SYM_STRIDE));
            let dst_r: u64 = ts.rows_off.wrapping_add(k.wrapping_mul(SYM_STRIDE));
            for s in 0..SYM_STRIDE {
                slab[dst_r.wrapping_add(s) as usize] = slab[src_r.wrapping_add(s) as usize];
            }
        }
        ts.mark_count = keep;
        ts.from = ts.mark_byte[0];
    }
}

pub(crate) fn ts_write_all(
    slab: &mut [u32],
    ts: &mut TokStream,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    at: u64,
    final_: bool,
) {
    if ts.count == 0 && !final_ {
        ts.from = at;
        ts.mark_count = 1;
        ts.mark_tok[0] = 0;
        ts.mark_byte[0] = at;
        for s in 0..SYM_STRIDE {
            slab[ts.rows_off.wrapping_add(s) as usize] = ts.seen[s as usize];
        }
        return;
    }
    let mut lit_freq = [0u32; 286];
    let mut dist_freq = [0u32; 30];
    let a_off: u64 = ts.rows_off;
    for s in 0..286u64 {
        lit_freq[s as usize] =
            ts.seen[s as usize].wrapping_sub(slab[a_off.wrapping_add(s) as usize]);
    }
    lit_freq[256] = 1;
    for d in 0..30u64 {
        dist_freq[d as usize] = ts.seen[SYM_DIST.wrapping_add(d) as usize]
            .wrapping_sub(slab[a_off.wrapping_add(SYM_DIST).wrapping_add(d) as usize]);
    }
    let base: u64 = ts.tok_off;
    {
        let start = ts.from;
        emit_block_choice(
            w,
            out,
            input,
            start,
            at,
            final_,
            &slab[base as usize..base.wrapping_add(ts.count) as usize],
            &lit_freq,
            &dist_freq,
            &mut ts.plan,
        )
    };
    ts.from = at;
    ts.count = 0;
    ts.mark_count = 1;
    ts.mark_tok[0] = 0;
    ts.mark_byte[0] = at;
    if !final_ {
        for s in 0..SYM_STRIDE {
            slab[ts.rows_off.wrapping_add(s) as usize] = ts.seen[s as usize];
        }
    }
}

pub(crate) fn ts_reserve(
    slab: &mut [u32],
    ts: &mut TokStream,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
    at: u64,
    room: u64,
) {
    if ts.cap.wrapping_sub(ts.count) < room {
        if ts.apart < ts.cap {
            ts_write_front(slab, ts, w, out, input, at);
        }
        if ts.cap.wrapping_sub(ts.count) < room || ts.cap.wrapping_sub(ts.count) < ts.count {
            ts_write_all(slab, ts, w, out, input, at, false);
        }
    } else if ts.apart < ts.cap
        && ts.mark_count.wrapping_add(1) < ts.max_marks
        && ts
            .count
            .wrapping_sub(ts.mark_tok[ts.mark_count.wrapping_sub(1) as usize])
            >= ts.apart
    {
        ts_add_mark(slab, ts, at);
    }
}

pub(crate) fn ts_finish(
    slab: &mut [u32],
    ts: &mut TokStream,
    w: &mut BitWriter,
    out: &mut Vec<u8>,
    input: &[u8],
) {
    if ts.apart < ts.cap && ts.mark_count > 1 {
        ts_write_front(slab, ts, w, out, input, input.len() as u64);
    }
    ts_write_all(slab, ts, w, out, input, input.len() as u64, true);
}

// --------------------- decaying symbol price model ---------------------
#[derive(Clone, Debug)]
pub(crate) struct Counts {
    pub(crate) lately: [u32; 320],
    pub(crate) seen: [u32; 320],
}

pub(crate) fn counts_init_lately(lately: &mut [u32; 320], data: &[u8]) {
    let mut b1 = [0u32; 256];
    let len: u64 = if (data.len() as u64) < LINK_PART {
        data.len() as u64
    } else {
        LINK_PART
    };
    let mut i: u64 = 0;
    while i.wrapping_add(8) <= len {
        let w: u64 = load_u64_le(data, i);
        lately[(w & 255) as usize] = lately[(w & 255) as usize].wrapping_add(2);
        b1[((w >> 8) & 255) as usize] = b1[((w >> 8) & 255) as usize].wrapping_add(2);
        lately[((w >> 16) & 255) as usize] = lately[((w >> 16) & 255) as usize].wrapping_add(2);
        b1[((w >> 24) & 255) as usize] = b1[((w >> 24) & 255) as usize].wrapping_add(2);
        lately[((w >> 32) & 255) as usize] = lately[((w >> 32) & 255) as usize].wrapping_add(2);
        b1[((w >> 40) & 255) as usize] = b1[((w >> 40) & 255) as usize].wrapping_add(2);
        lately[((w >> 48) & 255) as usize] = lately[((w >> 48) & 255) as usize].wrapping_add(2);
        b1[((w >> 56) & 255) as usize] = b1[((w >> 56) & 255) as usize].wrapping_add(2);
        i = i.wrapping_add(8);
    }
    while i < len {
        lately[data[i as usize] as u64 as usize] =
            lately[data[i as usize] as u64 as usize].wrapping_add(2);
        i = i.wrapping_add(1);
    }
    for j in 0..256u64 {
        lately[j as usize] = lately[j as usize].wrapping_add(b1[j as usize]);
    }
    for j in 0..30u64 {
        lately[257u64.wrapping_add(j) as usize] =
            (len.wrapping_add(1_024) / 3u64.wrapping_mul(j).wrapping_add(3)) as u32;
        lately[SYM_DIST.wrapping_add(j) as usize] = j.wrapping_add(10) as u32;
    }
}

pub(crate) fn counts_learn(c: &mut Counts, cur_seen: [u32; 320]) {
    for i in 0..320u64 {
        let delta: u32 = cur_seen[i as usize].wrapping_sub(c.seen[i as usize]);
        c.lately[i as usize] =
            (c.lately[i as usize].wrapping_mul(3) >> 2).wrapping_add((delta << 3)) | 1;
        c.seen[i as usize] = cur_seen[i as usize];
    }
}

#[inline]
pub(crate) fn counts_sum(c: &Counts, from: u64, to: u64) -> u32 {
    let mut s: u32 = 0;
    for i in from..to {
        s = s.wrapping_add(c.lately[i as usize]);
    }
    s
}

#[inline(never)]
pub(crate) fn counts_doubt(c: &mut Counts) -> bool {
    let are_few: bool = counts_sum(c, 257, 286).wrapping_mul(32) < counts_sum(c, 0, 256);
    if are_few {
        for i in 0..256u64 {
            c.lately[i as usize] = 8;
        }
        for i in 0..30u64 {
            c.lately[257u64.wrapping_add(i) as usize] =
                (1_024 / 3u64.wrapping_mul(i).wrapping_add(3)) as u32;
            c.lately[SYM_DIST.wrapping_add(i) as usize] = i.wrapping_add(10) as u32;
        }
    }
    are_few
}

#[inline(never)]
pub(crate) fn counts_are_dear(c: &Counts, were: bool) -> bool {
    let all: u32 = counts_sum(c, 0, 256);
    if all <= 8_192 {
        return false;
    }
    let mut less: u32 = 0;
    for i in 0..256u64 {
        let v: u32 = c.lately[i as usize];
        less = less.wrapping_add(v.wrapping_mul(approx_log2_u32(v)));
    }
    let thresh: u32 = if were { 1_600 } else { 1_664 };
    all.wrapping_mul(approx_log2_u32(all)).wrapping_sub(less) > all.wrapping_mul(thresh)
}

#[inline]
pub(crate) fn sym_price(all_log: u32, count: u32, extra: u64) -> u64 {
    let diff: u32 = all_log.wrapping_sub(approx_log2_u32(count));
    let bits: u32 = if diff < 256 {
        256
    } else if diff > 3_328 {
        3_328
    } else {
        diff
    };
    (bits as u64).wrapping_add((extra << 8)) << 32
}

pub(crate) fn counts_price(c: &Counts, table: &mut [u64]) {
    if (table.len() as u64) < PLAN_TABLE {
        return;
    }
    let near_log: u32 = approx_log2_u32(counts_sum(c, 0, 286));
    let far_log: u32 = approx_log2_u32(counts_sum(c, SYM_DIST, SYM_DIST.wrapping_add(30)));
    let mut lit_bits = [0u32; 256];
    for i in 0..256u64 {
        let diff: u32 = near_log.wrapping_sub(approx_log2_u32(c.lately[i as usize]));
        lit_bits[i as usize] = if diff < 256 {
            256
        } else if diff > 3_328 {
            3_328
        } else {
            diff
        };
    }
    for i in 0..256u64 {
        table[i as usize] = ((lit_bits[i as usize] as u64) << 32u64) | i;
    }
    table[PLAN_LENGTHS.wrapping_sub(2) as usize] = PLAN_NEVER;
    table[PLAN_LENGTHS.wrapping_sub(1) as usize] = PLAN_NEVER;
    table[PLAN_LENGTHS as usize] = PLAN_NEVER;
    table[PLAN_LENGTHS.wrapping_add(1) as usize] = PLAN_NEVER;
    table[PLAN_LENGTHS.wrapping_add(2) as usize] = PLAN_NEVER;
    let mut lengths = [0u64; 29];
    for i in 0..29u64 {
        lengths[i as usize] = sym_price(
            near_log,
            c.lately[257u64.wrapping_add(i) as usize],
            LENGTH_EXTRA[i as usize] as u64,
        );
    }
    for i in 3..259u64 {
        // Store (253 + len) in low 9 bits so step values are ready-to-emit packed match tokens.
        let v: u64 = lengths[LEN_SYM[i as usize] as u64 as usize] | 253u64.wrapping_add(i);
        table[PLAN_LENGTHS.wrapping_add(i) as usize] = v;
        table[PLAN_DOWN.wrapping_add(258).wrapping_sub(i) as usize] = v;
    }
    // Indexed by (dist_sym + 1) in 1..=30 directly from (tag >> 24).
    table[PLAN_CLASSES as usize] = PLAN_NEVER;
    for i in 0..30u64 {
        table[PLAN_CLASSES.wrapping_add(i).wrapping_add(1) as usize] = sym_price(
            far_log,
            c.lately[SYM_DIST.wrapping_add(i) as usize],
            DIST_EXTRA[i as usize] as u64,
        );
    }
    table[PLAN_CLASSES.wrapping_add(31) as usize] = table[PLAN_CLASSES.wrapping_add(30) as usize];
}
