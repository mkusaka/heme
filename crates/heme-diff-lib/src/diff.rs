//! `pkg/diff/diff.blood`.
use crate::*;

/// What one edit does: keep both sides, drop a run of A's lines, or add a run of B's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditOp {
    Equal,
    Delete,
    Insert,
}

/// One maximal run of the same edit. `a_len` lines of A at 0-based line `a_start` are kept or
/// dropped, and `b_len` lines of B at `b_start` are kept or added: a `Delete` has `b_len == 0`
/// and an `Insert` has `a_len == 0`, so `a_len` and `b_len` sum to each side's line count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    pub op: EditOp,
    pub a_start: u64,
    pub a_len: u64,
    pub b_start: u64,
    pub b_len: u64,
}

/// A unified hunk: one change group with its context, and the 1-based starts the `@@` header
/// prints. A side with no lines in the hunk starts at the line before it, as `diff -u` writes it.
#[derive(Clone, Debug)]
pub struct Hunk {
    pub a_start: u64,
    pub a_count: u64,
    pub b_start: u64,
    pub b_count: u64,
    pub edits: Vec<Edit>,
}

/// How many lines each side gained, lost and kept.
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub added: u64,
    pub deleted: u64,
    pub equal: u64,
}

/// The work one diff may still spend: decremented by every frontier step and every anchor pass,
/// so a pair of files sharing nothing runs out of budget instead of quadratic time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Work {
    pub(crate) steps: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchor {
    pub(crate) ai: u64,
    pub(crate) bi: u64,
}

/// Outcome of the patience anchor probe over `[a0, a1)` vs `[b0, b1)`.
#[derive(Clone, Debug)]
pub(crate) enum AnchorResult {
    /// Non-empty strictly increasing anchor chain (both `ai` and `bi` increase).
    Found(Vec<Anchor>),
    /// Zero line hashes overlapped between the two ranges, so no lines can match.
    NoneShared,
    /// Range skipped (small/budget/size) or hashes overlapped without any unique pair.
    NoUnique,
}

/// Maximum depth of the patience fallback on a small or retried range.
pub(crate) const MAX_D: u64 = 3000;

/// Frontier steps one diff may spend before every remaining range is replaced whole.
pub(crate) const WORK_BUDGET: u64 = 8000000;

/// Global work ceiling for standard reports, independent of patience anchoring.
pub(crate) const REPORT_BUDGET: u64 = 1_500_000_000;

/// Max steps one heuristic-miss exact probe may spend (~d = 1000), and the budget floor kept in
/// reserve so hopeless duplicate-heavy ranges can never starve later ranges in the same diff.
pub(crate) const RETRY_PROBE_MAX: u64 = 2000000;

pub(crate) const RETRY_RESERVE: u64 = WORK_BUDGET / 2;

/// How deep ranges may split before the remainder is replaced whole.
pub(crate) const MAX_DEPTH: u64 = 24;

/// The smallest range worth anchoring. Below it Myers alone decides, and its answer is the one
/// `diff -u` prints; above it the ranges are big enough that patience anchors both keep the
/// search linear and read better on duplicate-heavy files, where GNU's own heuristics also
/// diverge from a plain Myers script.
pub(crate) const ANCHOR_MIN: u64 = 2000;

pub(crate) const NONE: u64 = u64::MAX;

/// Minimum trimmed prefix + suffix bytes before skipping `split_lines` on untouched edges.
pub(crate) const TRIM_MIN_BYTES: u64 = 4096;

/// 4-byte open-addressed anchor slot flags (`0` = empty; bits 0..29 = 1-based index).
pub(crate) const SLOT_DUP: u32 = 0x8000_0000;

pub(crate) const SLOT_MATCH: u32 = 0x4000_0000;

pub(crate) const SLOT_VAL_MASK: u32 = 0x3fff_ffff;

pub(crate) const SLOT_LIMIT: u64 = 0x3fff_ffff;

/// Steele & Vigna (2021) spectral-optimal 64-bit multiplier for high-bit Fibonacci indexing.
pub(crate) const HASH_MIX: u64 = 0xd134_2543_de82_ef95;

#[inline]
pub(crate) fn emit(
    out: &mut Vec<Edit>,
    op: EditOp,
    a_start: u64,
    a_len: u64,
    b_start: u64,
    b_len: u64,
) {
    out.push(Edit {
        op,
        a_start,
        a_len,
        b_start,
        b_len,
    });
}

/// The line edits between two byte strings, in order, each run maximal. Prefix and suffix lines
/// that agree are compared as raw bytes and skipped first, so the usual one-edit-in-a-big-file
/// case never hashes the unchanged edges or reaches the search.
pub fn diff_lines(a: &[u8], b: &[u8]) -> Vec<Edit> {
    if (a.len() as u64) < TRIM_MIN_BYTES || (b.len() as u64) < TRIM_MIN_BYTES {
        if a.len() == b.len() && rt::bytes::eq(a, b) {
            let n = line_count(a);
            let mut out: Vec<Edit> = Vec::new();
            if n > 0 {
                emit(&mut out, EditOp::Equal, 0, n, 0, n);
            }
            return out;
        }
        return editor_script(a, b);
    }
    // Count newlines in the same SIMD pass as prefix/suffix matching so identical and
    // lightly-edited files touch their untouched edges only once.
    let (raw_pref, pref_lines) = common_prefix_with_lines(a, b);
    if raw_pref == a.len() as u64 && raw_pref == b.len() as u64 {
        let n = if a[a.len() - 1] == b'\n' {
            pref_lines
        } else {
            pref_lines + 1
        };
        let mut out: Vec<Edit> = Vec::new();
        if n > 0 {
            emit(&mut out, EditOp::Equal, 0, n, 0, n);
        }
        return out;
    }
    let pref = snap_prefix_line(a, raw_pref);
    let (suf, suf_nl) = common_suffix_lines_counted(a, b, pref);
    if pref + suf >= TRIM_MIN_BYTES {
        let a_end = a.len() as u64 - suf;
        let b_end = b.len() as u64 - suf;
        let suf_lines = if suf == 0 {
            0
        } else if a[a.len() - 1] == b'\n' {
            suf_nl
        } else {
            suf_nl + 1
        };
        let ma = &a[pref as usize..a_end as usize];
        let mb = &b[pref as usize..b_end as usize];
        let mid = editor_script(ma, mb);
        let mut out: Vec<Edit> = Vec::with_capacity(mid.len() + 2);
        if pref_lines > 0 {
            emit(&mut out, EditOp::Equal, 0, pref_lines, 0, pref_lines);
        }
        for k in 0..mid.len() as u64 {
            let e = mid[k as usize];
            if e.op == EditOp::Equal && !out.is_empty() && out[out.len() - 1].op == EditOp::Equal {
                let last = out.len() as u64 - 1;
                out[last as usize].a_len += e.a_len;
                out[last as usize].b_len += e.b_len;
            } else {
                emit(
                    &mut out,
                    e.op,
                    e.a_start + pref_lines,
                    e.a_len,
                    e.b_start + pref_lines,
                    e.b_len,
                );
            }
        }
        if suf_lines > 0 {
            if !out.is_empty() && out[out.len() - 1].op == EditOp::Equal {
                let last = out.len() as u64 - 1;
                out[last as usize].a_len += suf_lines;
                out[last as usize].b_len += suf_lines;
            } else {
                let last = mid[mid.len() - 1];
                emit(
                    &mut out,
                    EditOp::Equal,
                    pref_lines + last.a_start + last.a_len,
                    suf_lines,
                    pref_lines + last.b_start + last.b_len,
                    suf_lines,
                );
            }
        }
        return out;
    }
    editor_script(a, b)
}

/// Recursive patience keeps one chain per active level. A child may reuse
/// the table and LIS piles immediately; return its chain only after walking it.
#[derive(Clone, Debug)]
pub(crate) struct AnchorPool {
    pub(crate) table: Vec<u32>,
    pub(crate) chains: Vec<Vec<Anchor>>,
    pub(crate) piles: Piles,
}

#[derive(Clone, Debug)]
pub(crate) struct RangeScratch {
    pub(crate) anchors: AnchorPool,
    pub(crate) dict: Dictionary,
    pub(crate) classes: ClassScratch,
}

/// `diff_lines` over files that are already split, for a caller that needs the lines too.
pub(crate) fn diff_prepared(a: &[u8], la: &Lines, b: &[u8], lb: &Lines) -> Vec<Edit> {
    let mut out: Vec<Edit> = Vec::new();
    let mut work = Work { steps: WORK_BUDGET };
    let mut vf: Vec<i32> = Vec::new();
    let mut vb: Vec<i32> = Vec::new();
    let mut scratch = RangeScratch {
        anchors: AnchorPool {
            table: Vec::new(),
            chains: Vec::new(),
            piles: Piles {
                tails: Vec::new(),
                values: Vec::new(),
                prev: Vec::new(),
            },
        },
        dict: Dictionary {
            slots: Vec::new(),
            items: Vec::new(),
            small: Vec::new(),
            active_cap: 0,
        },
        classes: ClassScratch {
            ca: Vec::new(),
            cb: Vec::new(),
            left: Vec::new(),
            right: Vec::new(),
            search: SearchScratch {
                todo: Vec::new(),
                hist: HistScratch {
                    head: Vec::new(),
                    count: Vec::new(),
                    next: Vec::new(),
                    touched: Vec::new(),
                },
                pos_a: Vec::new(),
                anchors: Vec::new(),
                piles: Piles {
                    tails: Vec::new(),
                    values: Vec::new(),
                    prev: Vec::new(),
                },
            },
        },
    };
    diff_range(
        a,
        la,
        b,
        lb,
        0,
        la.len(),
        0,
        lb.len(),
        &mut out,
        &mut work,
        MAX_DEPTH,
        &mut vf,
        &mut vb,
        &mut scratch,
    );
    merge_edits(out)
}

/// Diffs `[a0, a1)` of `la` against `[b0, b1)` of `lb`, appending to `out`. Strips the agreeing
/// prefix and suffix, then anchors the middle on lines that are unique to both files and recurses
/// between them; a large middle with zero unique anchors compacts unmatched lines into exact
/// `u32` equivalence classes and runs Myers with a bounded diagonal peel so pathological
/// duplicate-heavy inputs stay fast and accurate.
pub(crate) fn diff_range(
    a: &[u8],
    la: &Lines,
    b: &[u8],
    lb: &Lines,
    a0: u64,
    a1: u64,
    b0: u64,
    b1: u64,
    out: &mut Vec<Edit>,
    work: &mut Work,
    depth: u64,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
    scratch: &mut RangeScratch,
) {
    let mut sa = a0;
    let mut sb = b0;
    while sa < a1 && sb < b1 && la.same(a, sa, lb, b, sb) {
        sa += 1;
        sb += 1;
    }
    let mut ea = a1;
    let mut eb = b1;
    while ea > sa && eb > sb && la.same(a, ea - 1, lb, b, eb - 1) {
        ea -= 1;
        eb -= 1;
    }
    if sa > a0 {
        emit(out, EditOp::Equal, a0, sa - a0, b0, sb - b0);
    }
    if sa == ea {
        if eb > sb {
            emit(out, EditOp::Insert, sa, 0, sb, eb - sb);
        }
    } else if sb == eb {
        emit(out, EditOp::Delete, sa, ea - sa, sb, 0);
    } else if depth == 0 || work.steps == 0 {
        emit(out, EditOp::Delete, sa, ea - sa, sb, 0);
        emit(out, EditOp::Insert, ea, 0, sb, eb - sb);
    } else {
        match find_anchors(a, la, b, lb, sa, ea, sb, eb, work, &mut scratch.anchors) {
            AnchorResult::Found(anchors) => {
                let mut pa = sa;
                let mut pb = sb;
                let mut run_a = sa;
                let mut run_b = sb;
                let mut run_len: u64 = 0;
                for k in 0..anchors.len() as u64 {
                    let an = anchors[k as usize];
                    while pa < an.ai && pb < an.bi && la.same(a, pa, lb, b, pb) {
                        if run_len == 0 {
                            run_a = pa;
                            run_b = pb;
                        }
                        run_len += 1;
                        pa += 1;
                        pb += 1;
                    }
                    if an.ai == pa && an.bi == pb {
                        if run_len == 0 {
                            run_a = an.ai;
                            run_b = an.bi;
                        }
                        run_len += 1;
                    } else {
                        if run_len > 0 {
                            emit(out, EditOp::Equal, run_a, run_len, run_b, run_len);
                            run_len = 0;
                        }
                        diff_range(
                            a,
                            la,
                            b,
                            lb,
                            pa,
                            an.ai,
                            pb,
                            an.bi,
                            out,
                            work,
                            depth - 1,
                            vf,
                            vb,
                            scratch,
                        );
                        run_a = an.ai;
                        run_b = an.bi;
                        run_len = 1;
                    }
                    pa = an.ai + 1;
                    pb = an.bi + 1;
                }
                if run_len > 0 {
                    emit(out, EditOp::Equal, run_a, run_len, run_b, run_len);
                }
                if pa < ea || pb < eb {
                    diff_range(
                        a,
                        la,
                        b,
                        lb,
                        pa,
                        ea,
                        pb,
                        eb,
                        out,
                        work,
                        depth - 1,
                        vf,
                        vb,
                        scratch,
                    );
                }
                scratch.anchors.chains.push(anchors);
            }
            AnchorResult::NoneShared => {
                emit(out, EditOp::Delete, sa, ea - sa, sb, 0);
                emit(out, EditOp::Insert, ea, 0, sb, eb - sb);
            }
            AnchorResult::NoUnique => {
                let gn = ea - sa;
                let gm = eb - sb;
                let mut disjoint = (gn == 1 && gm <= 2) || (gn <= 2 && gm == 1);
                if !disjoint && gn <= 64 && gm <= 64 && gn * gm <= 64 {
                    disjoint = true;
                    let ah = &la.hashes[..];
                    let bh = &lb.hashes[..];
                    let mut ai = sa;
                    while ai < ea && disjoint {
                        let h = ah[ai as usize];
                        let mut bi = sb;
                        while bi < eb {
                            if bh[bi as usize] == h {
                                disjoint = false;
                                break;
                            }
                            bi += 1;
                        }
                        ai += 1;
                    }
                }
                if disjoint {
                    emit(out, EditOp::Delete, sa, gn, sb, 0);
                    emit(out, EditOp::Insert, ea, 0, sb, gm);
                } else {
                    class_range_into(
                        a,
                        &(&la.starts)[sa as usize..(ea + 1) as usize],
                        b,
                        &(&lb.starts)[sb as usize..(eb + 1) as usize],
                        sa,
                        sb,
                        SearchKind::Bounded,
                        out,
                        work,
                        vf,
                        vb,
                        &mut scratch.dict,
                        &mut scratch.classes,
                    );
                }
            }
        }
    }
    if eb < b1 {
        emit(out, EditOp::Equal, ea, a1 - ea, eb, b1 - eb);
    }
}

/// Lines that appear exactly once in each side, paired in a compact 4-byte open-addressed hash
/// table (zero sorting) and thinned to the longest run that keeps both files' order. Every hash
/// pair is confirmed against the bytes. Also detects zero hash overlap so disjoint ranges skip
/// Myers immediately.
pub(crate) fn find_anchors(
    a: &[u8],
    la: &Lines,
    b: &[u8],
    lb: &Lines,
    a0: u64,
    a1: u64,
    b0: u64,
    b1: u64,
    work: &mut Work,
    pool: &mut AnchorPool,
) -> AnchorResult {
    let n = a1.wrapping_sub(a0);
    let m = b1.wrapping_sub(b0);
    if n.wrapping_add(m) < ANCHOR_MIN
        || work.steps < n.wrapping_add(m)
        || n >= SLOT_LIMIT
        || m >= SLOT_LIMIT
    {
        return AnchorResult::NoUnique;
    }
    work.steps = work.steps.wrapping_sub(n.wrapping_add(m));
    // Power-of-two capacity with load <= 50% (`cap >= 2 * n`), at least 16 slots.
    let need = n << 1;
    let mut cap: u64 = 16;
    let mut bits: u64 = 4;
    while cap < need {
        cap <<= 1;
        bits = bits.wrapping_add(1);
    }
    let mask = cap.wrapping_sub(1);
    let shift = 64u64.wrapping_sub(bits);
    if (pool.table.len() as u64) < cap {
        pool.table = vec![0; cap as usize];
    } else {
        let clr = &mut pool.table[..cap as usize];
        for item in clr.iter_mut() {
            *item = 0;
        }
    }
    let ah = &(&la.hashes)[a0 as usize..a1 as usize];
    let bh = &(&lb.hashes)[b0 as usize..b1 as usize];
    let tbl = &mut pool.table[..cap as usize];
    // Pass 1: index every line hash in A (`0` = empty, low 30 bits = 1-based offset in `[a0, a1)`).
    if tbl.len() as u64 == cap && (cap & mask) == 0 {
        for off in 0..ah.len() as u64 {
            let h = ah[off as usize];
            let mut s = h.wrapping_mul(HASH_MIX).wrapping_shr(shift as u32) & mask;
            loop {
                let raw = tbl[s as usize];
                if raw == 0 {
                    tbl[s as usize] = off.wrapping_add(1) as u32;
                    break;
                }
                let prev_off = (raw & SLOT_VAL_MASK).wrapping_sub(1) as u64;
                if ah[prev_off as usize] == h {
                    if (raw & SLOT_DUP) == 0 {
                        tbl[s as usize] = raw | SLOT_DUP;
                    }
                    break;
                }
                s = s.wrapping_add(1) & mask;
            }
        }
    }
    // Pass 2: probe B in ascending order, emitting unique matches already sorted by `bi`.
    let max_cand = if n < m { n } else { m };
    let mut shared_hash = false;
    let mut cand: Vec<Anchor> = pool
        .chains
        .pop()
        .ok_or(NotFound {})
        .unwrap_or_else(|_| Vec::new());
    cand.clear();
    if tbl.len() as u64 == cap && (cap & mask) == 0 {
        for off in 0..bh.len() as u64 {
            let h = bh[off as usize];
            let mut s = h.wrapping_mul(HASH_MIX).wrapping_shr(shift as u32) & mask;
            loop {
                let raw = tbl[s as usize];
                if raw == 0 {
                    break;
                }
                if (raw & SLOT_MATCH) == 0 {
                    let a_off = (raw & SLOT_VAL_MASK).wrapping_sub(1) as u64;
                    if ah[a_off as usize] == h {
                        shared_hash = true;
                        if raw < SLOT_DUP {
                            let pos = cand.len() as u64;
                            if pos == 0 {
                                {
                                    let spare__ = max_cand;
                                    buf_reserve(&mut cand, spare__)
                                };
                            }
                            cand.push(Anchor {
                                ai: a0.wrapping_add(a_off),
                                bi: b0.wrapping_add(off),
                            });
                            tbl[s as usize] = pos.wrapping_add(1) as u32 | SLOT_MATCH;
                        }
                        break;
                    }
                } else {
                    let pos = (raw & SLOT_VAL_MASK).wrapping_sub(1) as u64;
                    let a_off = cand[pos as usize].ai.wrapping_sub(a0);
                    if ah[a_off as usize] == h {
                        shared_hash = true;
                        cand[pos as usize].bi = NONE;
                        tbl[s as usize] = a_off.wrapping_add(1) as u32 | SLOT_DUP;
                        break;
                    }
                }
                s = s.wrapping_add(1) & mask;
            }
        }
    }
    if cand.is_empty() {
        pool.chains.push(cand);
        return if shared_hash {
            AnchorResult::NoUnique
        } else {
            AnchorResult::NoneShared
        };
    }
    // Pass 3: drop B-duplicates and hash collisions, confirm contiguous anchor runs with a single
    // bulk `std.bytes.eq` (falling back per-line only on a hash collision), and skip LIS when
    // `ai` is already strictly increasing (the common case when no blocks moved).
    let mut write: u64 = 0;
    let mut monotonic = true;
    let mut last_ai: u64 = 0;
    let cn = cand.len() as u64;
    let mut k: u64 = 0;
    while k < cn {
        let first = cand[k as usize];
        if first.bi == NONE {
            k = k.wrapping_add(1);
            continue;
        }
        let mut r = k.wrapping_add(1);
        while r < cn
            && cand[r as usize].ai == first.ai.wrapping_add(r.wrapping_sub(k))
            && cand[r as usize].bi == first.bi.wrapping_add(r.wrapping_sub(k))
        {
            r = r.wrapping_add(1);
        }
        let rlen = r.wrapping_sub(k);
        let sa = la.starts[first.ai as usize];
        let ea = la.starts[first.ai.wrapping_add(rlen) as usize];
        let sb = lb.starts[first.bi as usize];
        let eb = lb.starts[first.bi.wrapping_add(rlen) as usize];
        if ea.wrapping_sub(sa) == eb.wrapping_sub(sb)
            && bytes_eq_inline(&a[sa as usize..ea as usize], &b[sb as usize..eb as usize])
        {
            if write > 0 && first.ai <= last_ai {
                monotonic = false;
            }
            last_ai = first.ai.wrapping_add(rlen).wrapping_sub(1);
            if write != k {
                for t in k..r {
                    cand[write as usize] = cand[t as usize];
                    write = write.wrapping_add(1);
                }
            } else {
                write = r;
            }
        } else {
            for t in k..r {
                let an = cand[t as usize];
                if !same_bytes(la, a, an.ai, lb, b, an.bi) {
                    continue;
                }
                if write > 0 && an.ai <= last_ai {
                    monotonic = false;
                }
                last_ai = an.ai;
                if write != t {
                    cand[write as usize] = an;
                }
                write = write.wrapping_add(1);
            }
        }
        k = r;
    }
    if write == 0 {
        pool.chains.push(cand);
        return AnchorResult::NoUnique;
    }
    cand.truncate(write as usize);
    if monotonic {
        return AnchorResult::Found(cand);
    }
    longest_increasing_ai(&mut cand, &mut pool.piles);
    AnchorResult::Found(cand)
}

#[derive(Clone, Debug)]
pub(crate) struct Piles {
    pub(crate) tails: Vec<u64>,
    pub(crate) values: Vec<u64>,
    pub(crate) prev: Vec<u64>,
}

/// The longest subsequence of `items` (ordered by `bi`) whose `ai` strictly increases, by
/// patience piles: every file line at most once, in one pass. Uses a dense `tail_vals` row to
/// avoid indirect indexing during binary search and an O(1) tail fast path for in-order runs.
pub(crate) fn longest_increasing_ai(items: &mut Vec<Anchor>, piles: &mut Piles) {
    let n = items.len() as u64;
    if n == 0 {
        return;
    }
    if (piles.tails.len() as u64) < n {
        piles.tails = vec![0; n as usize];
        piles.values = vec![0; n as usize];
        piles.prev = vec![NONE; n as usize];
    }
    let tails = &mut piles.tails[..n as usize];
    let values = &mut piles.values[..n as usize];
    let prev = &mut piles.prev[..n as usize];
    let it = &mut items[..n as usize];
    let mut tlen: u64 = 0;
    if tails.len() as u64 == n
        && values.len() as u64 == n
        && prev.len() as u64 == n
        && it.len() as u64 == n
    {
        for i in 0..n {
            let ai = it[i as usize].ai;
            if tlen == 0 || values[tlen.wrapping_sub(1) as usize] < ai {
                prev[i as usize] = if tlen > 0 {
                    tails[tlen.wrapping_sub(1) as usize]
                } else {
                    NONE
                };
                tails[tlen as usize] = i;
                values[tlen as usize] = ai;
                tlen = tlen.wrapping_add(1);
            } else {
                let mut lo: u64 = 0;
                let mut hi: u64 = tlen;
                while lo < hi {
                    let mid = lo.wrapping_add((hi.wrapping_sub(lo) >> 1));
                    if values[mid as usize] < ai {
                        lo = mid.wrapping_add(1);
                    } else {
                        hi = mid;
                    }
                }
                prev[i as usize] = if lo > 0 {
                    tails[lo.wrapping_sub(1) as usize]
                } else {
                    NONE
                };
                tails[lo as usize] = i;
                values[lo as usize] = ai;
            }
        }
        let mut k = tails[tlen.wrapping_sub(1) as usize];
        let mut at = tlen;
        while k != NONE {
            at = at.wrapping_sub(1);
            tails[at as usize] = k;
            k = prev[k as usize];
        }
        for i in 0..tlen {
            it[i as usize] = it[tails[i as usize] as usize];
        }
    }
    items.truncate(tlen as usize);
}

/// Joins the edits between two equal runs into one delete and one insert, deletions first, and
/// joins equal runs that touch. That is the shape `diff -u` prints, and it keeps the script the
/// search found: a change block still drops exactly the lines it dropped and adds what it added.
pub(crate) fn is_merged(edits: &Vec<Edit>) -> bool {
    let n = edits.len() as u64;
    for i in 0..n {
        let e = edits[i as usize];
        if e.op == EditOp::Equal {
            if e.a_len == 0 || (i + 1 < n && edits[(i + 1) as usize].op == EditOp::Equal) {
                return false;
            }
        } else if e.op == EditOp::Delete {
            if e.a_len == 0 || (i + 1 < n && edits[(i + 1) as usize].op == EditOp::Delete) {
                return false;
            }
        } else if e.b_len == 0 || (i + 1 < n && edits[(i + 1) as usize].op != EditOp::Equal) {
            return false;
        }
    }
    true
}

pub(crate) fn merge_edits(edits: Vec<Edit>) -> Vec<Edit> {
    if is_merged(&edits) {
        return edits;
    }
    let mut out: Vec<Edit> = Vec::new();
    merge_into(&edits, &mut out);
    out
}

pub(crate) fn merge_into(edits: &Vec<Edit>, out: &mut Vec<Edit>) {
    out.clear();
    buf_reserve(out, edits.len() as u64);
    let mut k: u64 = 0;
    while k < edits.len() as u64 {
        let e = edits[k as usize];
        if e.op == EditOp::Equal {
            if e.a_len > 0 {
                if !out.is_empty() && out[out.len() - 1].op == EditOp::Equal {
                    let last = out.len() as u64 - 1;
                    out[last as usize].a_len += e.a_len;
                    out[last as usize].b_len += e.b_len;
                } else {
                    out.push(e);
                }
            }
            k += 1;
        } else {
            let a_start = e.a_start;
            let b_start = e.b_start;
            let mut a_len: u64 = 0;
            let mut b_len: u64 = 0;
            while k < edits.len() as u64
                && (edits[k as usize].op != EditOp::Equal || edits[k as usize].a_len == 0)
            {
                a_len += edits[k as usize].a_len;
                b_len += edits[k as usize].b_len;
                k += 1;
            }
            if a_len > 0 {
                emit(out, EditOp::Delete, a_start, a_len, b_start, 0);
            }
            if b_len > 0 {
                emit(out, EditOp::Insert, a_start + a_len, 0, b_start, b_len);
            }
        }
    }
}

/// Lines added, removed and kept.
pub fn stats(edits: &[Edit]) -> Stats {
    let mut s = Stats {
        added: 0,
        deleted: 0,
        equal: 0,
    };
    for i in 0..edits.len() as u64 {
        match edits[i as usize].op {
            EditOp::Equal => {
                s.equal += edits[i as usize].a_len;
            }
            EditOp::Delete => {
                s.deleted += edits[i as usize].a_len;
            }
            EditOp::Insert => {
                s.added += edits[i as usize].b_len;
            }
        }
    }
    s
}

/// Exclusive end index of the change group starting at `from` (`edits[from].op != EditOp.Equal`),
/// absorbing subsequent changes separated by at most `gap` unchanged lines.
pub(crate) fn next_hunk_end(edits: &[Edit], from: u64, gap: u64) -> u64 {
    let mut last = from;
    let mut j = from + 1;
    while j < edits.len() as u64 {
        if edits[j as usize].op != EditOp::Equal {
            last = j;
            j += 1;
        } else if edits[j as usize].a_len > gap {
            break;
        } else {
            j += 1;
        }
    }
    last + 1
}

#[inline(always)]
pub fn context_gap(context: u64) -> u64 {
    if context > u64::MAX / 2 {
        u64::MAX
    } else {
        context * 2
    }
}

/// Groups `edits` into unified hunks: each change group with up to `context` unchanged lines
/// around it, and change groups no more than `2 * context` unchanged lines apart joined into one
/// hunk, which is where `diff -u` draws its `@@` lines.
pub fn group_hunks(edits: &[Edit], context: u64) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    // `-U` reaches here from the command line: two of any context that fits a u64 saturates
    // instead of trapping.
    let gap = context_gap(context);
    let mut i: u64 = 0;
    while i < edits.len() as u64 {
        if edits[i as usize].op == EditOp::Equal {
            i += 1;
        } else {
            let to = next_hunk_end(edits, i, gap);
            hunks.push(make_hunk(edits, i, to, context));
            i = to;
        }
    }
    hunks
}

pub(crate) fn make_hunk(edits: &[Edit], from: u64, to: u64, context: u64) -> Hunk {
    let h = section(edits, from, to, context);
    let mut parts = Vec::with_capacity(h.parts() as usize);
    for k in 0..h.parts() {
        let e = h.part(edits, k);
        if e.a_len + e.b_len > 0 {
            parts.push(e);
        }
    }
    Hunk {
        a_start: if h.a0 == h.a1 { h.a0 } else { h.a0 + 1 },
        a_count: h.a1 - h.a0,
        b_start: if h.b0 == h.b1 { h.b0 } else { h.b0 + 1 },
        b_count: h.b1 - h.b0,
        edits: parts,
    }
}
