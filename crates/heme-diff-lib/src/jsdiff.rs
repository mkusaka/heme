//! `pkg/diff/jsdiff.blood`.
use crate::*;

/// Header blocks a jsdiff patch may carry, the bits `formatPatch` takes as `headerOptions`:
/// the Index line when both names agree, the 67 '=' underline, and the ---/+++ pair.
pub const JSF_INDEX: u32 = 1;

pub const JSF_UNDERLINE: u32 = 2;

pub const JSF_FILE_HEADERS: u32 = 4;

pub const JSF_ALL: u32 = 7;

/// The deepest exact search: the trace is one `i32` per diagonal, `(D+1)(D+2)/2` of them, so
/// `4096` is ~33 MiB at worst, and it is only reached by a rewrite jsdiff itself would take
/// minutes over, which is exactly the case the bounded fallback exists for.
pub(crate) const JS_MAX_D: u64 = 4096;

/// Work one exact diff may spend before the bounded patience-Myers fallback answers.
/// Every live diagonal costs two steps plus one per matching line after its edit.
pub(crate) const JS_WORK_BUDGET: u64 = 8000000;

/// Lines one exact search may hold, so an `i32` trace slot can name any position.
pub(crate) const JS_MAX_LINES: u64 = 0x3fff_ffff;

/// A jsdiff-compatible diff: the runs in jsdiff's own order, and whether the exact search
/// answered them. `exact == false` means the budget ran out and the bounded patience-Myers
/// diff supplied a valid script instead (same round trip, not the same tie-break).
#[derive(Clone, Debug)]
pub struct JsDiff {
    pub runs: Vec<Edit>,
    pub exact: bool,
}

/// What a formatted jsdiff patch is: its bytes and the counts `fileDiff` reports.
#[derive(Clone, Debug)]
pub struct JsPatch {
    pub patch: Bytes,
    pub additions: u64,
    pub deletions: u64,
    pub hunks: u64,
}

/// `jsdiff 8.0.4`'s line diff: a forward Myers search with its exact tie-break ("branch from the
/// path whose old position is farther along, an insertion when they tie"), its diagonal-window
/// pruning at the edges, and its run order. Everything here is deterministic, so the hunks come
/// out byte for byte what `diff@8.0.4` writes whenever the search stays inside `JS_MAX_D`.
pub fn jsdiff_runs(a: &[u8], la: &Lines, b: &[u8], lb: &Lines) -> JsDiff {
    let mut work = JsScratch {
        vf: Vec::new(),
        row: Vec::new(),
        ta: Vec::new(),
        tb: Vec::new(),
        trace: Vec::new(),
        rev: Vec::new(),
    };
    let mut runs: Vec<Edit> = Vec::new();
    if js_exact(a, &la.starts, b, &lb.starts, &mut work, &mut runs) {
        JsDiff { runs, exact: true }
    } else {
        JsDiff {
            runs: diff_prepared(a, la, b, lb),
            exact: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct JsScratch {
    pub(crate) vf: Vec<i32>,
    pub(crate) row: Vec<i32>,
    pub(crate) ta: Vec<u32>,
    pub(crate) tb: Vec<u32>,
    pub(crate) trace: Vec<i32>,
    pub(crate) rev: Vec<Edit>,
}

#[inline(always)]
pub(crate) fn js_step_row(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    ta: &[u32],
    tb: &[u32],
    n: u64,
    m: u64,
    dd: i64,
    lo: i64,
    hi: i64,
    off: i64,
    vf: &mut [i32],
    tr: &mut [i32],
    min_k: &mut i64,
    max_k: &mut i64,
    steps: &mut u64,
) -> Option<i64> {
    let ni = n as i32;
    let mi = m as i32;
    let mut mk = *min_k;
    let mut xk = *max_k;
    let mut st = *steps;
    let mut k: i64 = lo;
    let mut ridx = lo.wrapping_add(off) as u64;
    let mut slot = (lo.wrapping_add(dd) >> 1i64) as u64;
    let cnt = (hi.wrapping_sub(lo) >> 1i64).wrapping_add(1) as u64;
    if ridx == 0
        || ridx.wrapping_add(cnt.wrapping_mul(2)).wrapping_sub(1) >= vf.len() as u64
        || slot.wrapping_add(cnt) > tr.len() as u64
    {
        return None;
    }
    let mut lv = vf[ridx.wrapping_sub(1) as usize];
    for _ in 0..cnt {
        let rv = vf[ridx.wrapping_add(1) as usize];
        let ki = k as i32;
        let add_pos = rv.wrapping_sub(1).wrapping_sub(ki);
        let can_add = rv >= 0 && add_pos >= 0 && add_pos < mi;
        let can_remove = lv >= 0 && lv < ni;
        if !can_add && !can_remove {
            vf[ridx as usize] = -1;
            tr[slot as usize] = i32::MIN;
            lv = rv;
            k = k.wrapping_add(2);
            ridx = ridx.wrapping_add(2);
            slot = slot.wrapping_add(1);
            continue;
        }
        let take_add = !can_remove || (can_add && lv < rv);
        let base: i32 = if take_add { rv } else { lv.wrapping_add(1) };
        lv = rv;
        tr[slot as usize] = if take_add {
            base
        } else {
            0i32.wrapping_sub(base).wrapping_sub(1)
        };
        let bu = base as u64;
        let yu = base.wrapping_sub(ki) as u64;
        let x: i32 = if ta.len() as u64 == n && tb.len() as u64 == m {
            if bu < n && yu < m && ta[bu as usize] == tb[yu as usize] {
                snake_exact(a, sa, bu, b, sb, yu) as i32
            } else {
                base
            }
        } else {
            snake(a, sa, bu, b, sb, yu) as i32
        };
        let y = x.wrapping_sub(ki);
        st = st.wrapping_add((x.wrapping_sub(base) as u64).wrapping_add(2));
        vf[ridx as usize] = x;
        if x >= ni && y >= mi {
            *min_k = mk;
            *max_k = xk;
            *steps = st;
            return Some(k);
        }
        if x >= ni && k.wrapping_sub(1) < xk {
            xk = k.wrapping_sub(1);
        }
        if y >= mi && k.wrapping_add(1) > mk {
            mk = k.wrapping_add(1);
        }
        k = k.wrapping_add(2);
        ridx = ridx.wrapping_add(2);
        slot = slot.wrapping_add(1);
    }
    *min_k = mk;
    *max_k = xk;
    *steps = st;
    None
}

/// Retain the same jsdiff diagonal bounds, tie-break and work accounting.
/// Search line offsets directly; equal snakes skip whole byte runs.
pub(crate) fn js_exact(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    work: &mut JsScratch,
    out: &mut Vec<Edit>,
) -> bool {
    let n = (sa.len() as u64).wrapping_sub(1);
    let m = (sb.len() as u64).wrapping_sub(1);
    out.clear();
    if n > JS_MAX_LINES || m > JS_MAX_LINES {
        return false;
    }
    // d = 0: the opening snake, which is the whole answer when the files already agree.
    let x0 = snake(a, sa, 0, b, sb, 0);
    if x0 == n && x0 == m {
        if n > 0 {
            out.push(Edit {
                op: EditOp::Equal,
                a_start: 0,
                a_len: n,
                b_start: 0,
                b_len: n,
            });
        }
        return true;
    }
    let total = n.wrapping_add(m);
    let cap_d = if total < JS_MAX_D { total } else { JS_MAX_D };
    let span = cap_d.wrapping_mul(2).wrapping_add(3);
    let off: i64 = (cap_d as i64).wrapping_add(1);
    if (work.vf.len() as u64) < span {
        work.vf = vec![-1; span as usize];
    } else {
        let clr = &mut work.vf[..span as usize];
        for item in clr.iter_mut() {
            *item = -1;
        }
    }
    work.trace.clear();
    work.trace.push(x0 as i32);
    work.row.clear();
    buf_reserve(&mut work.row, cap_d.wrapping_add(1));
    work.row.push(i32::MIN);
    let vf = &mut work.vf[..span as usize];
    vf[off as u64 as usize] = x0 as i32;
    let empty: [u32; 0] = [];
    let use_tags = total <= 262144 && cap_d >= 32;
    let split = if use_tags {
        32u64
    } else {
        cap_d.wrapping_add(1)
    };
    let mut steps: u64 = 0;
    let mut min_k: i64 = off.wrapping_neg();
    let mut max_k: i64 = off;
    let mut d: u64 = 1;
    let mut fin_d: u64 = 0;
    let mut fin_k: i64 = 0;
    let mut found = false;
    while d < split && !found {
        let dd = d as i64;
        work.row.push(i32::MIN);
        let tr = &mut work.row[..d.wrapping_add(1) as usize];
        let lo = if min_k > 0i64.wrapping_sub(dd) {
            min_k
        } else {
            0i64.wrapping_sub(dd)
        };
        let hi = if max_k < dd { max_k } else { dd };
        let hit: Option<i64> = if lo <= hi {
            js_step_row(
                a, sa, b, sb, &empty, &empty, n, m, dd, lo, hi, off, vf, tr, &mut min_k,
                &mut max_k, &mut steps,
            )
        } else {
            None
        };
        work.trace.extend_from_slice(&work.row);
        if let Some(hk) = hit {
            fin_d = d;
            fin_k = hk;
            found = true;
        } else if steps > JS_WORK_BUDGET {
            return false;
        }
        d = d.wrapping_add(1);
    }
    if !found && d <= cap_d {
        build_line_tags_into(a, sa, &mut work.ta);
        build_line_tags_into(b, sb, &mut work.tb);
        let ta = &(&work.ta)[..n as usize];
        let tb = &(&work.tb)[..m as usize];
        while d <= cap_d && !found {
            let dd = d as i64;
            work.row.push(i32::MIN);
            let tr = &mut work.row[..d.wrapping_add(1) as usize];
            let lo = if min_k > 0i64.wrapping_sub(dd) {
                min_k
            } else {
                0i64.wrapping_sub(dd)
            };
            let hi = if max_k < dd { max_k } else { dd };
            let hit: Option<i64> = if lo <= hi {
                js_step_row(
                    a, sa, b, sb, ta, tb, n, m, dd, lo, hi, off, vf, tr, &mut min_k, &mut max_k,
                    &mut steps,
                )
            } else {
                None
            };
            work.trace.extend_from_slice(&work.row);
            if let Some(hk) = hit {
                fin_d = d;
                fin_k = hk;
                found = true;
            } else if steps > JS_WORK_BUDGET {
                return false;
            }
            d = d.wrapping_add(1);
        }
    }
    if !found {
        return false;
    }
    // Walk the trace back from the meeting point, one move at a time, then turn the reversed
    // sequence the right way round and join runs that touch.
    work.rev.clear();
    buf_reserve(&mut work.rev, fin_d.wrapping_add(1).wrapping_mul(2));
    let mut dd = fin_d;
    let mut kk = fin_k;
    let mut xe = n as i64;
    while dd > 0 {
        let row = dd.wrapping_mul(dd.wrapping_add(1)) / 2;
        let slot = row.wrapping_add((kk.wrapping_add(dd as i64) / 2) as u64);
        let val = work.trace[slot as usize];
        if val == i32::MIN {
            return false;
        }
        let remove = val < 0;
        let xb: i64 = if remove {
            0i32.wrapping_sub(val).wrapping_sub(1) as i64
        } else {
            val as i64
        };
        let ye = xe.wrapping_sub(kk);
        let snake = xe.wrapping_sub(xb);
        if snake > 0 {
            work.rev.push(Edit {
                op: EditOp::Equal,
                a_start: xb as u64,
                a_len: snake as u64,
                b_start: ye.wrapping_sub(snake) as u64,
                b_len: snake as u64,
            });
        }
        if remove {
            work.rev.push(Edit {
                op: EditOp::Delete,
                a_start: xb.wrapping_sub(1) as u64,
                a_len: 1,
                b_start: xb.wrapping_sub(kk) as u64,
                b_len: 0,
            });
            kk = kk.wrapping_sub(1);
            xe = xb.wrapping_sub(1);
        } else {
            // An insertion branches from diagonal k + 1, so the line it adds is the one at
            // y = x - (k + 1): the position before the move incremented it.
            work.rev.push(Edit {
                op: EditOp::Insert,
                a_start: xb as u64,
                a_len: 0,
                b_start: xb.wrapping_sub(kk).wrapping_sub(1) as u64,
                b_len: 1,
            });
            kk = kk.wrapping_add(1);
            xe = xb;
        }
        dd = dd.wrapping_sub(1);
    }
    if xe > 0 {
        work.rev.push(Edit {
            op: EditOp::Equal,
            a_start: 0,
            a_len: xe as u64,
            b_start: 0,
            b_len: xe as u64,
        });
    }
    buf_reserve(out, work.rev.len() as u64);
    let mut i = work.rev.len() as u64;
    while i > 0 {
        i = i.wrapping_sub(1);
        let e = work.rev[i as usize];
        let len = out.len() as u64;
        if len > 0 && out[len.wrapping_sub(1) as usize].op == e.op {
            let last = len.wrapping_sub(1);
            out[last as usize].a_len = out[last as usize].a_len.wrapping_add(e.a_len);
            out[last as usize].b_len = out[last as usize].b_len.wrapping_add(e.b_len);
        } else {
            out.push(e);
        }
    }
    true
}

/// Only needed when jsdiff exceeds its exact budget. Keep this cold state
/// out of the handle's common take/put path, including both hash arrays.
#[derive(Clone, Debug)]
pub(crate) struct JsFallback {
    pub(crate) left: Lines,
    pub(crate) right: Lines,
    pub(crate) ranges: RangeScratch,
    pub(crate) raw: Vec<Edit>,
}

pub(crate) fn js_bounded_runs(d: &mut Differ, saved: &mut Vec<JsFallback>, revision: &[u8]) {
    if saved.is_empty() {
        saved.push(JsFallback {
            left: split_lines(&d.base),
            right: Lines {
                starts: Vec::new(),
                hashes: Vec::new(),
            },
            ranges: RangeScratch {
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
            },
            raw: Vec::new(),
        });
    }
    solve_js_bounded(d, &mut saved[0], revision);
}

pub(crate) fn solve_js_bounded(d: &mut Differ, scratch: &mut JsFallback, revision: &[u8]) {
    scratch.right.starts.clear();
    scratch.right.starts.extend_from_slice(&d.right);
    scratch.right.hashes.clear();
    buf_reserve(&mut scratch.right.hashes, d.right.len() as u64 - 1);
    for i in 0..d.right.len() as u64 - 1 {
        scratch.right.hashes.push(hash_line(
            &revision[d.right[i as usize] as usize..d.right[(i + 1) as usize] as usize],
        ));
    }
    let mut work = Work { steps: WORK_BUDGET };
    scratch.raw.clear();
    {
        let a1 = d.left.len() as u64 - 1;
        let b1 = d.right.len() as u64 - 1;
        diff_range(
            &d.base,
            &scratch.left,
            revision,
            &scratch.right,
            0,
            a1,
            0,
            b1,
            &mut scratch.raw,
            &mut work,
            MAX_DEPTH,
            &mut d.scratch.vf,
            &mut d.scratch.vb,
            &mut scratch.ranges,
        )
    };
    merge_into(&scratch.raw, &mut d.scratch.edits);
}

/// A `@@` field the way jsdiff always writes it: `12,3` and `12,1`, never bare `12`.
pub(crate) fn push_field(out: &mut Bytes, start: u64, count: u64) {
    rt::bytes::bytes_::push_u64(out, start);
    rt::push_byte(out, b',');
    rt::bytes::bytes_::push_u64(out, count);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PatchCounts {
    pub(crate) additions: u64,
    pub(crate) deletions: u64,
    pub(crate) hunks: u64,
}

/// `structuredPatch` + `formatPatch` over `runs`, byte for byte: the same hunk grouping (a gap
/// of more than `2 * context` equal lines splits two hunks), the same context windows, the same
/// `\ No newline at end of file` placement, and the same `Index:` / `===` / `---` / `+++` header
/// block when `flags` asks for it.
pub fn jsdiff_patch(
    a: &[u8],
    la: &Lines,
    b: &[u8],
    lb: &Lines,
    runs: &[Edit],
    flags: u32,
    file_a: &[u8],
    file_b: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u64,
) -> JsPatch {
    let ctx = context.min(la.len().max(lb.len()));
    let mut patch = Bytes::with_capacity(estimate_jsdiff_bytes(
        la, lb, runs, flags, file_a, file_b, hdr_a, hdr_b, ctx,
    ) as usize);
    let mut cur = Bytes::new();
    let counts = jsdiff_patch_into(
        a, &la.starts, b, &lb.starts, runs, flags, file_a, file_b, hdr_a, hdr_b, ctx, &mut patch,
        &mut cur,
    );
    JsPatch {
        patch,
        additions: counts.additions,
        deletions: counts.deletions,
        hunks: counts.hunks,
    }
}

/// Share the jsdiff header, grouping and missing-newline rules across both ABIs.
/// Clear the two buffers without releasing their high-water capacity.
pub(crate) fn jsdiff_patch_into(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    runs: &[Edit],
    flags: u32,
    file_a: &[u8],
    file_b: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u64,
    out: &mut Bytes,
    cur: &mut Bytes,
) -> PatchCounts {
    jsdiff_patch_into_at(
        a, sa, b, sb, runs, flags, file_a, file_b, hdr_a, hdr_b, context, 0, out, cur,
    )
}

pub(crate) fn jsdiff_patch_into_at(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    runs: &[Edit],
    flags: u32,
    file_a: &[u8],
    file_b: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u64,
    line_base: u64,
    out: &mut Bytes,
    cur: &mut Bytes,
) -> PatchCounts {
    let max_s = (sa.len() as u64).max(sb.len() as u64);
    let ctx = if max_s > 0 { context.min(max_s - 1) } else { 0 };
    out.clear();
    cur.clear();
    if (flags & JSF_INDEX) != 0 && rt::bytes::eq(file_a, file_b) {
        rt::push_bytes(out, "Index: ".as_bytes());
        rt::push_bytes(out, file_a);
        rt::push_byte(out, b'\n');
    }
    if (flags & JSF_UNDERLINE) != 0 {
        rt::push_bytes(
            out,
            "===================================================================\n".as_bytes(),
        );
    }
    if (flags & JSF_FILE_HEADERS) != 0 {
        rt::push_bytes(out, "--- ".as_bytes());
        rt::push_bytes(out, file_a);
        if !hdr_a.is_empty() {
            rt::push_byte(out, b'\t');
            rt::push_bytes(out, hdr_a);
        }
        rt::push_byte(out, b'\n');
        rt::push_bytes(out, "+++ ".as_bytes());
        rt::push_bytes(out, file_b);
        if !hdr_b.is_empty() {
            rt::push_byte(out, b'\t');
            rt::push_bytes(out, hdr_b);
        }
        rt::push_byte(out, b'\n');
    }
    let mut add: u64 = 0;
    let mut del: u64 = 0;
    let mut hunks: u64 = 0;
    let mut old_line: u64 = 1 + line_base;
    let mut new_line: u64 = 1 + line_base;
    let mut open = false;
    let mut old_start: u64 = 0;
    let mut new_start: u64 = 0;
    let mut count_a: u64 = 0;
    let mut count_b: u64 = 0;
    let n = runs.len() as u64;
    // The virtual empty equal run at the end is jsdiff's `diff.push({value: '', lines: []})`:
    // it is what closes a hunk that is still open when the last change is the last run.
    let mut i: u64 = 0;
    while i <= n {
        let last_run = i == n;
        let e = if last_run {
            Edit {
                op: EditOp::Equal,
                a_start: 0,
                a_len: 0,
                b_start: 0,
                b_len: 0,
            }
        } else {
            runs[i as usize]
        };
        if e.op == EditOp::Equal {
            if open {
                let overlapping = e.a_len <= ctx * 2 && i + 1 < n;
                if overlapping {
                    push_lines(cur, a, sa, e.a_start, e.a_len, " ");
                    count_a += e.a_len;
                    count_b += e.a_len;
                } else {
                    let keep = if e.a_len < ctx { e.a_len } else { ctx };
                    push_lines(cur, a, sa, e.a_start, keep, " ");
                    count_a += keep;
                    count_b += keep;
                    // Unified-diff quirk jsdiff keeps: a zero-length side names the line before
                    // it, which is what /bin/patch expects from a pure insertion or deletion.
                    let a_at = if count_a == 0 {
                        old_start - 1
                    } else {
                        old_start
                    };
                    let b_at = if count_b == 0 {
                        new_start - 1
                    } else {
                        new_start
                    };
                    rt::push_bytes(out, "@@ -".as_bytes());
                    push_field(out, a_at, count_a);
                    rt::push_bytes(out, " +".as_bytes());
                    push_field(out, b_at, count_b);
                    rt::push_bytes(out, " @@\n".as_bytes());
                    rt::push_bytes(out, cur);
                    cur.clear();
                    hunks += 1;
                    open = false;
                    count_a = 0;
                    count_b = 0;
                }
            }
            old_line += e.a_len;
            new_line += e.a_len;
        } else {
            if !open {
                open = true;
                old_start = old_line;
                new_start = new_line;
                if i > 0 {
                    let prev = runs[(i - 1) as usize];
                    let lead = if ctx == 0 {
                        0
                    } else if prev.a_len < ctx {
                        prev.a_len
                    } else {
                        ctx
                    };
                    old_start -= lead;
                    new_start -= lead;
                    push_lines(cur, a, sa, prev.a_start + prev.a_len - lead, lead, " ");
                    count_a += lead;
                    count_b += lead;
                }
            }
            if e.op == EditOp::Delete {
                push_lines(cur, a, sa, e.a_start, e.a_len, "-");
                old_line += e.a_len;
                count_a += e.a_len;
                del += e.a_len;
            } else {
                push_lines(cur, b, sb, e.b_start, e.b_len, "+");
                new_line += e.b_len;
                count_b += e.b_len;
                add += e.b_len;
            }
        }
        i += 1;
    }
    // `formatPatch` ends in `lines.join("\n") + "\n"`, and a patch with no header option and no
    // hunk has no lines at all: two identical files, formatted headerless, are one newline.
    if out.is_empty() {
        rt::push_byte(out, b'\n');
    }
    PatchCounts {
        additions: add,
        deletions: del,
        hunks,
    }
}

/// Upper bound on `jsdiff_patch`'s output: the header block, every changed line's bytes, and a
/// generous allowance for context lines, so the buffer is allocated once.
pub fn estimate_jsdiff_bytes(
    la: &Lines,
    lb: &Lines,
    runs: &[Edit],
    flags: u32,
    file_a: &[u8],
    file_b: &[u8],
    hdr_a: &[u8],
    hdr_b: &[u8],
    context: u64,
) -> u64 {
    let mut total: u64 = 128
        + file_a.len() as u64 * 2
        + file_b.len() as u64 * 2
        + hdr_a.len() as u64
        + hdr_b.len() as u64;
    for k in 0..runs.len() as u64 {
        let e = runs[k as usize];
        match e.op {
            EditOp::Equal => {
                total += 2 * (e.a_len + 32);
            }
            EditOp::Delete => {
                total += e.a_len + 32;
            }
            EditOp::Insert => {
                total += e.b_len + 32;
            }
        }
        if e.op == EditOp::Delete {
            total += la.starts[(e.a_start + e.a_len) as usize] - la.starts[e.a_start as usize];
        } else if e.op == EditOp::Insert {
            total += lb.starts[(e.b_start + e.b_len) as usize] - lb.starts[e.b_start as usize];
        }
    }
    total + 64 * (context + 4)
}
