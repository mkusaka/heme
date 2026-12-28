//! `pkg/diff/align.blood`.
use crate::*;

/// A run of changed lines can trade its last line for the identical one just
/// before it, or its first for the line after it. Slide both ways to join runs.
/// If the opposite side also has a change, prefer the last position that aligns
/// the two. Otherwise use the last possible position. Never move through the
/// common file edges: both the prefix and suffix have already been committed.
pub(crate) fn slide(d: &[u8], starts: &[u64], changed: &mut Vec<u8>, opposite: &[u8]) {
    let n = changed.len() as u64;
    if n == 0 || (starts.len() as u64) <= n {
        return;
    }
    let ch = &mut changed[..n as usize];
    if ch.len() as u64 != n {
        return;
    }
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    while i < n {
        while i < n && ch[i as usize] == KEEP {
            while j < opposite.len() as u64 && opposite[j as usize] != KEEP {
                j = j.wrapping_add(1);
            }
            i = i.wrapping_add(1);
            j = j.wrapping_add(1);
        }
        if i == n {
            break;
        }
        let mut start = i;
        while i < n && ch[i as usize] != KEEP {
            i = i.wrapping_add(1);
        }
        while j < opposite.len() as u64 && opposite[j as usize] != KEEP {
            j = j.wrapping_add(1);
        }
        let mut align: Option<u64> = None;
        loop {
            let size = i.wrapping_sub(start);
            while start > 0
                && bytes_eq_inline(
                    &d[starts[start.wrapping_sub(1) as usize] as usize
                        ..starts[start as usize] as usize],
                    &d[starts[i.wrapping_sub(1) as usize] as usize..starts[i as usize] as usize],
                )
            {
                start = start.wrapping_sub(1);
                i = i.wrapping_sub(1);
                ch[start as usize] = DROP;
                ch[i as usize] = KEEP;
                while start > 0 && ch[start.wrapping_sub(1) as usize] != KEEP {
                    start = start.wrapping_sub(1);
                }
                j = j.wrapping_sub(1);
                while j > 0 && opposite[j as usize] != KEEP {
                    j = j.wrapping_sub(1);
                }
            }
            align = if j > 0 && opposite[j.wrapping_sub(1) as usize] != KEEP {
                Some(i)
            } else {
                None
            };
            while i < n
                && bytes_eq_inline(
                    &d[starts[start as usize] as usize
                        ..starts[start.wrapping_add(1) as usize] as usize],
                    &d[starts[i as usize] as usize..starts[i.wrapping_add(1) as usize] as usize],
                )
            {
                ch[start as usize] = KEEP;
                ch[i as usize] = DROP;
                start = start.wrapping_add(1);
                i = i.wrapping_add(1);
                while i < n && ch[i as usize] != KEEP {
                    i = i.wrapping_add(1);
                }
                j = j.wrapping_add(1);
                while j < opposite.len() as u64 && opposite[j as usize] != KEEP {
                    align = Some(i);
                    j = j.wrapping_add(1);
                }
            }
            if i.wrapping_sub(start) == size {
                break;
            }
        }
        if let Some(stop) = align {
            while stop < i {
                start = start.wrapping_sub(1);
                i = i.wrapping_sub(1);
                ch[start as usize] = DROP;
                ch[i as usize] = KEEP;
                j = j.wrapping_sub(1);
                while j > 0 && opposite[j as usize] != KEEP {
                    j = j.wrapping_sub(1);
                }
            }
        }
    }
}

/// Consume unchanged lines in pairs. Each group of marked lines becomes
/// one delete then one insert, without a per-line match or traceback vector.
pub(crate) fn append_script(out: &mut Vec<Edit>, left: &[u8], right: &[u8], a0: u64, b0: u64) {
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    while i < left.len() as u64 || j < right.len() as u64 {
        let ai = i;
        let bj = j;
        while i < left.len() as u64 && left[i as usize] != KEEP {
            i = i.wrapping_add(1);
        }
        while j < right.len() as u64 && right[j as usize] != KEEP {
            j = j.wrapping_add(1);
        }
        if i > ai {
            emit(
                out,
                EditOp::Delete,
                a0.wrapping_add(ai),
                i.wrapping_sub(ai),
                b0.wrapping_add(bj),
                0,
            );
        }
        if j > bj {
            emit(
                out,
                EditOp::Insert,
                a0.wrapping_add(i),
                0,
                b0.wrapping_add(bj),
                j.wrapping_sub(bj),
            );
        }
        let first = i;
        let other = j;
        while i < left.len() as u64
            && j < right.len() as u64
            && left[i as usize] == KEEP
            && right[j as usize] == KEEP
        {
            i = i.wrapping_add(1);
            j = j.wrapping_add(1);
        }
        if i > first {
            emit(
                out,
                EditOp::Equal,
                a0.wrapping_add(first),
                i.wrapping_sub(first),
                b0.wrapping_add(other),
                i.wrapping_sub(first),
            );
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ClassScratch {
    pub(crate) ca: Vec<u32>,
    pub(crate) cb: Vec<u32>,
    pub(crate) left: Vec<u8>,
    pub(crate) right: Vec<u8>,
    pub(crate) search: SearchScratch,
}

/// Class IDs are consumed by compaction and the wavefront. Only the
/// representative table and the prepared base IDs survive across updates.
pub(crate) fn solve_classes(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    a0: u64,
    b0: u64,
    mode: SearchKind,
    classes: &[Class],
    indexed: Side,
    st: &mut ClassScratch,
    out: &mut Vec<Edit>,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) {
    compact(&mut st.ca, classes, indexed, mode, &mut st.left);
    compact(
        &mut st.cb,
        classes,
        if matches!(indexed, Side::Left) {
            Side::Right
        } else {
            Side::Left
        },
        mode,
        &mut st.right,
    );
    mark_changes_anchored(
        &mut st.ca,
        &mut st.cb,
        classes,
        mode,
        work,
        vf,
        vb,
        &mut st.search,
    );
    expand_changes(&mut st.left, &st.ca);
    expand_changes(&mut st.right, &st.cb);
    slide(a, sa, &mut st.left, &st.right);
    slide(b, sb, &mut st.right, &st.left);
    append_script(out, &st.left, &st.right, a0, b0);
}

pub(crate) fn class_range(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    a0: u64,
    b0: u64,
    mode: SearchKind,
    out: &mut Vec<Edit>,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) {
    let mut st = ClassScratch {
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
    };
    let mut dict = Dictionary {
        slots: Vec::new(),
        items: Vec::new(),
        small: Vec::new(),
        active_cap: 0,
    };
    class_range_into(
        a, sa, b, sb, a0, b0, mode, out, work, vf, vb, &mut dict, &mut st,
    );
}

pub(crate) fn class_range_into(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    a0: u64,
    b0: u64,
    mode: SearchKind,
    out: &mut Vec<Edit>,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
    dict: &mut Dictionary,
    st: &mut ClassScratch,
) {
    let n = sa.len() as u64 - 1;
    let m = sb.len() as u64 - 1;
    if n > 0 && m > 0 && n < SLOT_LIMIT && m < SLOT_LIMIT {
        st.ca.clear();
        st.cb.clear();
        buf_reserve(&mut st.ca, n);
        buf_reserve(&mut st.cb, m);
        // Index the shorter side. A large insertion and its reverse must
        // have the same dictionary footprint, even with unique rows.
        let shared = if n <= m {
            classify_lines(a, sa, b, sb, &mut st.ca, &mut st.cb, dict)
        } else {
            classify_lines(b, sb, a, sa, &mut st.cb, &mut st.ca, dict)
        };
        if shared {
            solve_classes(
                a,
                sa,
                b,
                sb,
                a0,
                b0,
                mode,
                &dict.items,
                if n <= m { Side::Left } else { Side::Right },
                st,
                out,
                work,
                vf,
                vb,
            );
            return;
        }
    }
    if n > 0 {
        emit(out, EditOp::Delete, a0, n, b0, 0);
    }
    if m > 0 {
        emit(out, EditOp::Insert, a0 + n, 0, b0, m);
    }
}

pub(crate) const SYNC_MIN_LINES: u64 = 512;

pub(crate) const SYNC_WIN: u64 = 24;

pub(crate) const SYNC_CONFIRM_LINES: u64 = 4;

pub(crate) const SYNC_CONFIRM_SHORT: u64 = 8;

pub(crate) const SYNC_CONFIRM_BYTES: u64 = 128;

/// Whether `a` starting at line `i` and `b` starting at line `j` agree for a firm anchor run
/// (`>= 4` lines and `>= 128` bytes, or `>= 8` lines, or all remaining lines to `(ae, be)`).
#[inline]
pub(crate) fn sync_confirmed(
    a: &[u8],
    sa: &[u64],
    ae: u64,
    i: u64,
    b: &[u8],
    sb: &[u64],
    be: u64,
    j: u64,
) -> bool {
    let rem_a = ae - i;
    let rem_b = be - j;
    let rem = rem_a.min(rem_b);
    if rem == 0 {
        return rem_a == 0 && rem_b == 0;
    }
    if !line_eq_at(a, sa, i, b, sb, j) {
        return false;
    }
    let want_n = rem.min(SYNC_CONFIRM_SHORT);
    let bytes_a = sa[(i + want_n) as usize] - sa[i as usize];
    let bytes_b = sb[(j + want_n) as usize] - sb[j as usize];
    if bytes_a == bytes_b
        && rt::bytes::eq(
            &a[sa[i as usize] as usize..sa[(i + want_n) as usize] as usize],
            &b[sb[j as usize] as usize..sb[(j + want_n) as usize] as usize],
        )
    {
        return want_n >= SYNC_CONFIRM_SHORT || (rem_a == rem_b && i + want_n == ae);
    }
    if rem >= SYNC_CONFIRM_LINES {
        let ba4 = sa[(i + SYNC_CONFIRM_LINES) as usize] - sa[i as usize];
        let bb4 = sb[(j + SYNC_CONFIRM_LINES) as usize] - sb[j as usize];
        if ba4 >= SYNC_CONFIRM_BYTES
            && ba4 == bb4
            && rt::bytes::eq(
                &a[sa[i as usize] as usize..sa[(i + SYNC_CONFIRM_LINES) as usize] as usize],
                &b[sb[j as usize] as usize..sb[(j + SYNC_CONFIRM_LINES) as usize] as usize],
            )
        {
            return true;
        }
    }
    false
}

/// Find the smallest local edit `(di, dj)` with `1 <= di + dj <= SYNC_WIN` where `a[i+di..]`
/// and `b[j+dj..]` firmly re-synchronize, then check longer one-sided moves. Returns `None` on a miss so
/// the caller hands the remaining range to `class_range` (Patience + Histogram + Myers).
pub(crate) fn find_local_resync(
    a: &[u8],
    sa: &[u64],
    ae: u64,
    i: u64,
    b: &[u8],
    sb: &[u64],
    be: u64,
    j: u64,
    allow_band: bool,
) -> Option<(u64, u64)> {
    let max_a = SYNC_WIN.min(ae - i);
    let max_b = SYNC_WIN.min(be - j);
    let max_d = SYNC_WIN.min(max_a + max_b);
    for d in 1..max_d + 1 {
        let lo_a = if d > max_b { d - max_b } else { 0 };
        let hi_a = d.min(max_a);
        for di in lo_a..hi_a + 1 {
            let dj = d - di;
            if sync_confirmed(a, sa, ae, i + di, b, sb, be, j + dj) {
                return Some((di, dj));
            }
        }
    }
    // Bridge short near-diagonal edit clusters (`|di - dj| <= 3`) once the prefix has already
    // proven sparse, so dense diffs bail immediately without probing wider bands.
    if allow_band {
        let band_lim = (ae - i).min(be - j).min(48u64);
        if band_lim > SYNC_WIN / 2 {
            for s in SYNC_WIN / 2 + 1..band_lim + 1 {
                if sync_confirmed(a, sa, ae, i + s, b, sb, be, j + s) {
                    return Some((s, s));
                }
                for off in 1..4u64 {
                    if s >= off && sync_confirmed(a, sa, ae, i + s - off, b, sb, be, j + s) {
                        return Some((s - off, s));
                    }
                    if s >= off && sync_confirmed(a, sa, ae, i + s, b, sb, be, j + s - off) {
                        return Some((s, s - off));
                    }
                }
            }
        }
    }
    // Try a single moved block before building a dictionary for the
    // remainder. Demand a longer run than the small local window: in a
    // repeated file even eight equal lines can be an accidental match.
    let confirm: u64 = 32;
    let limit = (ae - i).max(be - j).min(1024u64);
    for d in SYNC_WIN + 1..limit + 1 {
        if i + d + confirm <= ae
            && j + confirm <= be
            && rt::bytes::eq(
                &a[sa[(i + d) as usize] as usize..sa[(i + d + confirm) as usize] as usize],
                &b[sb[j as usize] as usize..sb[(j + confirm) as usize] as usize],
            )
        {
            return Some((d, 0));
        }
        if j + d + confirm <= be
            && i + confirm <= ae
            && rt::bytes::eq(
                &a[sa[i as usize] as usize..sa[(i + confirm) as usize] as usize],
                &b[sb[(j + d) as usize] as usize..sb[(j + d + confirm) as usize] as usize],
            )
        {
            return Some((0, d));
        }
    }
    None
}

/// Fast SIMD equal-run + local-resync pass for large `Standard` diffs: jumps across unchanged
/// multi-KiB/MiB stretches at memory bandwidth without hashing or indexing unchanged lines,
/// falling back to `class_range` (Patience + Histogram + Myers) on any non-local change.
pub(crate) fn sync_range(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    head: u64,
    ae: u64,
    be: u64,
    mode: SearchKind,
    out: &mut Vec<Edit>,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) {
    let mut i = head;
    let mut j = head;
    let left = &sa[..ae.wrapping_add(1) as usize];
    let right = &sb[..be.wrapping_add(1) as usize];
    // Matching bytes prove a run is real, not that jumping to it is
    // cheap. Treat local edits as provisional until the box is solved.
    // Keep skewed jumps (`|di - dj| > 4`) tightly capped at 1/64 of the shorter
    // side so repetitive moved blocks fall back to class search, while charging
    // near-diagonal clusters only for their actual unmatched lines up to 1/8.
    let checkpoint = out.len() as u64;
    let short = ae.min(be).wrapping_sub(head);
    let wide_limit = short / 64;
    let total_limit = short / 8;
    let mut wide_lost: u64 = 0;
    let mut total_lost: u64 = 0;
    let mut probed = false;
    let mut dict = Dictionary {
        slots: Vec::new(),
        items: Vec::new(),
        small: Vec::new(),
        active_cap: 0,
    };
    let mut cls = ClassScratch {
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
    };
    while i < ae && j < be {
        // 1. Peel synchronized byte-identical lines via 64-byte SIMD prefix scan.
        let end = snake(a, left, i, b, right, j);
        if end > i {
            emit(
                out,
                EditOp::Equal,
                i,
                end.wrapping_sub(i),
                j,
                end.wrapping_sub(i),
            );
            j = j.wrapping_add(end.wrapping_sub(i));
            i = end;
            if i >= ae || j >= be {
                break;
            }
        }
        // 2. Try a tiny local re-sync; on failure hand the rest to Patience + Histogram + Myers.
        let seen_now = i.wrapping_sub(head);
        let allow_band = seen_now >= 64 && total_lost.wrapping_mul(8) <= seen_now;
        match find_local_resync(a, sa, ae, i, b, sb, be, j, allow_band) {
            Some((di, dj)) => {
                // A wider local choice can hide a much better alignment
                // in repetitive data. Try the bounded trace once per file.
                if !probed && di.wrapping_add(dj) > 2 && di.wrapping_add(dj) <= SYNC_WIN {
                    probed = true;
                    if append_sparse(
                        a,
                        &sa[i as usize..ae.wrapping_add(1) as usize],
                        b,
                        &sb[j as usize..be.wrapping_add(1) as usize],
                        i,
                        j,
                        out,
                    ) {
                        return;
                    }
                }
                let skew = if di > dj {
                    di.wrapping_sub(dj)
                } else {
                    dj.wrapping_sub(di)
                };
                if di == 0 {
                    emit(out, EditOp::Insert, i, 0, j, dj);
                    if skew > 4 {
                        wide_lost = wide_lost.wrapping_add(dj);
                    }
                    total_lost = total_lost.wrapping_add(dj);
                } else if dj == 0 {
                    emit(out, EditOp::Delete, i, di, j, 0);
                    if skew > 4 {
                        wide_lost = wide_lost.wrapping_add(di);
                    }
                    total_lost = total_lost.wrapping_add(di);
                } else if di == 1 && dj == 1 {
                    emit(out, EditOp::Delete, i, 1, j, 0);
                    emit(out, EditOp::Insert, i.wrapping_add(1), 0, j, 1);
                    total_lost = total_lost.wrapping_add(1);
                } else {
                    let before = out.len() as u64;
                    class_range_into(
                        a,
                        &sa[i as usize..i.wrapping_add(di).wrapping_add(1) as usize],
                        b,
                        &sb[j as usize..j.wrapping_add(dj).wrapping_add(1) as usize],
                        i,
                        j,
                        mode,
                        out,
                        work,
                        vf,
                        vb,
                        &mut dict,
                        &mut cls,
                    );
                    let mut del_n: u64 = 0;
                    let mut ins_n: u64 = 0;
                    for k in before..out.len() as u64 {
                        if matches!(out[k as usize].op, EditOp::Delete) {
                            del_n = del_n.wrapping_add(out[k as usize].a_len);
                        } else if matches!(out[k as usize].op, EditOp::Insert) {
                            ins_n = ins_n.wrapping_add(out[k as usize].b_len);
                        }
                    }
                    let lost = del_n.max(ins_n);
                    if skew > 4 || lost.wrapping_mul(3) > di.min(dj).wrapping_mul(2) {
                        wide_lost = wide_lost.wrapping_add(lost);
                    }
                    total_lost = total_lost.wrapping_add(lost);
                }
                i = i.wrapping_add(di);
                j = j.wrapping_add(dj);
                let seen = i.wrapping_sub(head);
                if wide_lost > wide_limit
                    || total_lost > total_limit
                    || (seen >= 128 && total_lost.wrapping_mul(8) > seen)
                {
                    break;
                }
                // Slide a trailing pure delete/insert past identical lines at the sub-box edge
                // so sub-box tie-breaks match full-file `slide`.
                if out.len() as u64 > checkpoint && (di > 0 && dj > 0) {
                    let last = (out.len() as u64).wrapping_sub(1);
                    let op = out[last as usize].op;
                    if matches!(op, EditOp::Delete) {
                        let mut shift: u64 = 0;
                        while i < ae
                            && j < be
                            && line_eq_at(a, sa, i, b, sb, j)
                            && line_eq_at(
                                a,
                                sa,
                                out[last as usize].a_start.wrapping_add(shift),
                                a,
                                sa,
                                i,
                            )
                        {
                            i = i.wrapping_add(1);
                            j = j.wrapping_add(1);
                            shift = shift.wrapping_add(1);
                        }
                        if shift > 0 {
                            let e = out[last as usize];
                            out[last as usize] = Edit {
                                op: EditOp::Equal,
                                a_start: e.a_start,
                                a_len: shift,
                                b_start: e.b_start,
                                b_len: shift,
                            };
                            emit(
                                out,
                                EditOp::Delete,
                                e.a_start.wrapping_add(shift),
                                e.a_len,
                                e.b_start.wrapping_add(shift),
                                0,
                            );
                        }
                    } else if matches!(op, EditOp::Insert)
                        && (last == checkpoint
                            || !matches!(out[last.wrapping_sub(1) as usize].op, EditOp::Delete))
                    {
                        let mut shift: u64 = 0;
                        while i < ae
                            && j < be
                            && line_eq_at(a, sa, i, b, sb, j)
                            && line_eq_at(
                                b,
                                sb,
                                out[last as usize].b_start.wrapping_add(shift),
                                b,
                                sb,
                                j,
                            )
                        {
                            i = i.wrapping_add(1);
                            j = j.wrapping_add(1);
                            shift = shift.wrapping_add(1);
                        }
                        if shift > 0 {
                            let e = out[last as usize];
                            out[last as usize] = Edit {
                                op: EditOp::Equal,
                                a_start: e.a_start,
                                a_len: shift,
                                b_start: e.b_start,
                                b_len: shift,
                            };
                            emit(
                                out,
                                EditOp::Insert,
                                e.a_start.wrapping_add(shift),
                                0,
                                e.b_start.wrapping_add(shift),
                                e.b_len,
                            );
                        }
                    }
                }
            }
            None => {
                if !probed
                    && append_sparse(
                        a,
                        &sa[i as usize..ae.wrapping_add(1) as usize],
                        b,
                        &sb[j as usize..be.wrapping_add(1) as usize],
                        i,
                        j,
                        out,
                    )
                {
                    return;
                }
                break;
            }
        }
    }
    if i < ae && j < be {
        out.truncate(checkpoint as usize);
        class_range_into(
            a,
            &sa[head as usize..ae.wrapping_add(1) as usize],
            b,
            &sb[head as usize..be.wrapping_add(1) as usize],
            head,
            head,
            mode,
            out,
            work,
            vf,
            vb,
            &mut dict,
            &mut cls,
        );
        return;
    }
    if i < ae {
        emit(out, EditOp::Delete, i, ae.wrapping_sub(i), j, 0);
    }
    if j < be {
        emit(out, EditOp::Insert, i, 0, j, be.wrapping_sub(j));
    }
}

#[inline(always)]
pub(crate) fn line_eq_at(a: &[u8], sa: &[u64], i: u64, b: &[u8], sb: &[u64], j: u64) -> bool {
    let a0 = sa[i as usize];
    let a1 = sa[i.wrapping_add(1) as usize];
    let b0 = sb[j as usize];
    let b1 = sb[j.wrapping_add(1) as usize];
    a1.wrapping_sub(a0) == b1.wrapping_sub(b0)
        && bytes_eq_inline(&a[a0 as usize..a1 as usize], &b[b0 as usize..b1 as usize])
}

/// Fast path for a single non-sliding contiguous change (pure insert, pure delete, or 1-for-1
/// replacement) inside `[head, ae)` vs `[head, be)`. Skips allocating a `Dictionary` and
/// `ClassScratch` whenever neither boundary line matches its neighbor so `slide` is a no-op.
pub(crate) fn try_single_change(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    head: u64,
    ae: u64,
    be: u64,
    tail: u64,
    out: &mut Vec<Edit>,
) -> bool {
    let mut a0 = head;
    let mut b0 = head;
    while a0 < ae && b0 < be && line_eq_at(a, sa, a0, b, sb, b0) {
        a0 = a0.wrapping_add(1);
        b0 = b0.wrapping_add(1);
    }
    let mut a1 = ae;
    let mut b1 = be;
    while a1 > a0 && b1 > b0 && line_eq_at(a, sa, a1.wrapping_sub(1), b, sb, b1.wrapping_sub(1)) {
        a1 = a1.wrapping_sub(1);
        b1 = b1.wrapping_sub(1);
    }
    let da = a1.wrapping_sub(a0);
    let db = b1.wrapping_sub(b0);
    if da == 0 && db == 0 {
        let total = ae.wrapping_add(tail);
        if total > 0 {
            emit(out, EditOp::Equal, 0, total, 0, total);
        }
        return true;
    }
    if da == 0 {
        if (b0 > head && line_eq_at(b, sb, b0.wrapping_sub(1), b, sb, b1.wrapping_sub(1)))
            || (b1 < be && line_eq_at(b, sb, b0, b, sb, b1))
        {
            return false;
        }
    } else if db == 0 {
        if (a0 > head && line_eq_at(a, sa, a0.wrapping_sub(1), a, sa, a1.wrapping_sub(1)))
            || (a1 < ae && line_eq_at(a, sa, a0, a, sa, a1))
        {
            return false;
        }
    } else if da == 1 && db == 1 {
        if (a0 > head && line_eq_at(a, sa, a0.wrapping_sub(1), a, sa, a0))
            || (a1 < ae && line_eq_at(a, sa, a0, a, sa, a1))
            || (b0 > head && line_eq_at(b, sb, b0.wrapping_sub(1), b, sb, b0))
            || (b1 < be && line_eq_at(b, sb, b0, b, sb, b1))
        {
            return false;
        }
    } else {
        return false;
    }
    if a0 > 0 {
        emit(out, EditOp::Equal, 0, a0, 0, b0);
    }
    if da > 0 {
        emit(out, EditOp::Delete, a0, da, b0, 0);
    }
    if db > 0 {
        emit(out, EditOp::Insert, a1, 0, b0, db);
    }
    let trail = ae.wrapping_sub(a1).wrapping_add(tail);
    if trail > 0 {
        emit(out, EditOp::Equal, a1, trail, b1, trail);
    }
    true
}

/// Decide the horizon on raw bytes, before any case folding or whitespace
/// handling. An extra equal line introduced by normalization stays movable.
pub(crate) fn aligned(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    head: u64,
    tail: u64,
    algorithm: Algorithm,
) -> Vec<Edit> {
    let ae = sa.len() as u64 - 1 - tail;
    let be = sb.len() as u64 - 1 - tail;
    if !matches!(algorithm, Algorithm::Minimal) && (ae - head) + (be - head) < SYNC_MIN_LINES {
        let mut fast = Vec::with_capacity(4);
        if try_single_change(a, sa, b, sb, head, ae, be, tail, &mut fast) {
            return fast;
        }
    }
    let mut out: Vec<Edit> = Vec::new();
    let mode = if matches!(algorithm, Algorithm::Minimal) {
        SearchKind::Exact(u64::MAX)
    } else {
        SearchKind::Standard
    };
    let mut work = Work {
        steps: if matches!(algorithm, Algorithm::Minimal) {
            u64::MAX
        } else {
            REPORT_BUDGET
        },
    };
    let mut vf: Vec<i32> = Vec::new();
    let mut vb: Vec<i32> = Vec::new();
    if head > 0 {
        emit(&mut out, EditOp::Equal, 0, head, 0, head);
    }
    let left = &sa[head as usize..(ae + 1) as usize];
    let right = &sb[head as usize..(be + 1) as usize];
    if !matches!(mode, SearchKind::Exact(_)) && (ae - head) + (be - head) >= SYNC_MIN_LINES {
        sync_range(
            a, sa, b, sb, head, ae, be, mode, &mut out, &mut work, &mut vf, &mut vb,
        );
    } else if !matches!(mode, SearchKind::Exact(_))
        || !append_sparse(a, left, b, right, head, head, &mut out)
    {
        class_range(
            a, left, b, right, head, head, mode, &mut out, &mut work, &mut vf, &mut vb,
        );
    }
    if tail > 0 {
        emit(&mut out, EditOp::Equal, ae, tail, be, tail);
    }
    merge_edits(out)
}
