//! `pkg/diff/differ.blood`.
use crate::*;

/// An owned, immutable base and reusable storage for comparisons against
/// successive revisions. Only the base survives as text. The caller keeps
/// the revision and can discard it immediately after consuming the edits.
#[derive(Clone, Debug)]
pub struct Differ {
    pub(crate) base: Vec<u8>,
    pub(crate) left: Vec<u64>,
    pub(crate) right: Vec<u64>,
    pub(crate) dict: Dictionary,
    pub(crate) ids: Vec<u32>,
    pub(crate) classes: ClassScratch,
    pub(crate) scratch: EditScratch,
    pub(crate) right_dirty: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct EditScratch {
    pub(crate) edits: Vec<Edit>,
    pub(crate) trace: Vec<u32>,
    pub(crate) row: Vec<u32>,
    pub(crate) ta: Vec<u32>,
    pub(crate) tb: Vec<u32>,
    pub(crate) vf: Vec<i32>,
    pub(crate) vb: Vec<i32>,
}

impl Differ {
    /// Transfer the original file without copying it. Reserve for a similarly
    /// sized revision and a bounded edit trace before the first comparison.
    pub fn new(base: Vec<u8>) -> Differ {
        let starts = split_starts(&base);
        let rows = starts.len() as u64;
        let distance = trace_limit(rows * 2).min(128u64);
        let scratch = EditScratch {
            edits: Vec::with_capacity((distance * 2 + 1) as usize),
            trace: Vec::with_capacity(trace_row(distance + 1) as usize),
            row: Vec::new(),
            ta: Vec::new(),
            tb: Vec::new(),
            vf: Vec::new(),
            vb: Vec::new(),
        };
        Differ {
            base,
            left: starts,
            right: Vec::with_capacity(rows as usize),
            dict: Dictionary {
                slots: Vec::new(),
                items: Vec::new(),
                small: Vec::new(),
                active_cap: 0,
            },
            ids: Vec::new(),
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
            scratch,
            right_dirty: false,
        }
    }
}

impl Differ {
    pub fn original(&self) -> &[u8] {
        &self.base
    }
}

impl Differ {
    /// Borrow the most recent script. Consume it before refreshing the differ.
    #[inline(always)]
    pub fn edits(&self) -> &[Edit] {
        &self.scratch.edits
    }
}

impl Differ {
    /// No hashing is necessary on a sparse edit. On the first dense edit
    /// intern the base once. Subsequent revisions only reset occurrence counts,
    /// probe the table and make a working copy of the base IDs, never its bytes.
    pub fn update(&mut self, revision: &[u8], algorithm: Algorithm) {
        self.scratch.edits.clear();
        let base_v = &self.base[..];
        let n = self.left.len() as u64 - 1;
        let raw_p = common_prefix_bytes(base_v, revision);
        if raw_p == base_v.len() as u64 && raw_p == revision.len() as u64 {
            if n > 0 {
                emit(&mut self.scratch.edits, EditOp::Equal, 0, n, 0, n);
            }
            self.right_dirty = true;
            return;
        }
        if raw_p >= TRIM_MIN_BYTES {
            let pref = snap_prefix_line(base_v, raw_p);
            let suf = common_suffix_lines(base_v, revision, pref);
            if pref + suf >= TRIM_MIN_BYTES {
                let pl = through(&self.left, 0, n, pref);
                let ae = through(&self.left, pl, n, base_v.len() as u64 - suf);
                if self.left[pl as usize] == pref
                    && self.left[ae as usize] == base_v.len() as u64 - suf
                    && try_single_raw_edit(
                        base_v,
                        revision,
                        pref,
                        pl,
                        suf,
                        n - ae,
                        ae - pl,
                        false,
                        &mut self.scratch.edits,
                    )
                {
                    self.right_dirty = true;
                    return;
                }
            }
        }
        index_into(revision, &mut self.right);
        self.right_dirty = false;
        if sparse_script_into(
            &self.base,
            &self.left,
            revision,
            &self.right,
            &mut self.scratch.trace,
            &mut self.scratch.row,
            &mut self.scratch.ta,
            &mut self.scratch.tb,
            &mut self.scratch.edits,
        ) {
            return;
        }
        let n = self.left.len() as u64 - 1;
        let m = self.right.len() as u64 - 1;
        if n < SLOT_LIMIT && m < SLOT_LIMIT {
            if self.ids.is_empty() {
                buf_reserve(&mut self.ids, n);
                self.dict = index_classes(&self.base, &self.left, &mut self.ids);
            } else {
                for item in self.dict.items.iter_mut() {
                    item.right = 0;
                }
            }
            self.classes.cb.clear();
            buf_reserve(&mut self.classes.cb, m);
            if probe_classes(
                &mut self.dict,
                &self.base,
                &self.left,
                revision,
                &self.right,
                &self.ids,
                &mut self.classes.cb,
            ) {
                self.classes.ca.clear();
                self.classes.ca.extend_from_slice(&self.ids);
                let mode = if matches!(algorithm, Algorithm::Minimal) {
                    SearchKind::Exact(u64::MAX)
                } else {
                    SearchKind::Bounded
                };
                let mut work = Work {
                    steps: if matches!(algorithm, Algorithm::Minimal) {
                        u64::MAX
                    } else {
                        WORK_BUDGET
                    },
                };
                solve_classes(
                    &self.base,
                    &self.left,
                    revision,
                    &self.right,
                    0,
                    0,
                    mode,
                    &self.dict.items,
                    Side::Left,
                    &mut self.classes,
                    &mut self.scratch.edits,
                    &mut work,
                    &mut self.scratch.vf,
                    &mut self.scratch.vb,
                );
                return;
            }
        }
        emit(&mut self.scratch.edits, EditOp::Delete, 0, n, 0, 0);
        emit(&mut self.scratch.edits, EditOp::Insert, n, 0, 0, m);
    }
}

pub(crate) fn hashed(bytes: &[u8], starts: Vec<u64>) -> Lines {
    let st = &starts[..];
    let n = (st.len() as u64).wrapping_sub(1);
    let mut hashes: Vec<u64> = Vec::with_capacity(n as usize);
    if st.len() as u64 == n.wrapping_add(1) {
        let mut prev = st[0];
        for i in 1..st.len() as u64 {
            let cur = st[i as usize];
            hashes.push(hash_line(&bytes[prev as usize..cur as usize]));
            prev = cur;
        }
    }
    Lines { starts, hashes }
}

pub(crate) fn editor_script(a: &[u8], b: &[u8]) -> Vec<Edit> {
    let left = split_starts(a);
    let right = split_starts(b);
    let mut out = Vec::with_capacity(16);
    let mut trace: Vec<u32> = Vec::with_capacity(64);
    let mut row: Vec<u32> = Vec::new();
    if sparse_script(a, &left, b, &right, &mut trace, &mut row, &mut out) {
        return out;
    }
    let n = left.len() as u64 - 1;
    let m = right.len() as u64 - 1;
    if n + m < ANCHOR_MIN {
        let mut sa: u64 = 0;
        let mut sb: u64 = 0;
        while sa < n && sb < m && line_eq_at(a, &left, sa, b, &right, sb) {
            sa += 1;
            sb += 1;
        }
        let mut ea = n;
        let mut eb = m;
        while ea > sa && eb > sb && line_eq_at(a, &left, ea - 1, b, &right, eb - 1) {
            ea -= 1;
            eb -= 1;
        }
        if sa > 0 {
            emit(&mut out, EditOp::Equal, 0, sa, 0, sb);
        }
        if sa == ea {
            if eb > sb {
                emit(&mut out, EditOp::Insert, sa, 0, sb, eb - sb);
            }
        } else if sb == eb {
            emit(&mut out, EditOp::Delete, sa, ea - sa, sb, 0);
        } else {
            let mut work = Work { steps: WORK_BUDGET };
            let mut vf: Vec<i32> = Vec::new();
            let mut vb: Vec<i32> = Vec::new();
            class_range(
                a,
                &(&left)[sa as usize..(ea + 1) as usize],
                b,
                &(&right)[sb as usize..(eb + 1) as usize],
                sa,
                sb,
                SearchKind::Bounded,
                &mut out,
                &mut work,
                &mut vf,
                &mut vb,
            );
        }
        if eb < m {
            emit(&mut out, EditOp::Equal, ea, n - ea, eb, m - eb);
        }
        return merge_edits(out);
    }
    diff_prepared(a, &hashed(a, left), b, &hashed(b, right))
}
