//! Streaming zero-`Tree` summary scanner (`WalkSink` impl, `< 4 MiB` 1T / `~6 MiB` 8T Peak RSS on `/usr`)
//! with hardlink-deduplicated `--by-ext` / `top_files` and `file_names` compaction.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumDir {
    pub parent_ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub hl_stamp: u32,
    pub only_child_ticket: u32,
    pub dsize: usize,
    pub asize: usize,
    pub items: usize,
    pub name_off: NameOff,
    pub name_len: u16,
    pub present: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumTopFile {
    pub parent_ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub kind: EntryKind,
    pub dsize: usize,
    pub asize: usize,
    pub name_off: NameOff,
    pub name_len: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumHlHit {
    pub parent_ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub kind: EntryKind,
    pub dev: usize,
    pub ino: usize,
    pub dsize: usize,
    pub asize: usize,
    pub name_off: NameOff,
    pub name_len: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumWorkerDir {
    pub ticket: u32,
    pub parent_ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub only_child_ticket: u32,
    pub dsize: usize,
    pub asize: usize,
    pub items: usize,
    pub name_off: NameOff,
    pub name_len: u16,
}

#[derive(Debug)]
pub struct ExtTable {
    pub stats: Vec<ExtStat>,
    pub slots: Vec<u32>,
    pub scratch: Vec<u8>,
}

impl ExtTable {
    pub fn new() -> ExtTable {
        ExtTable {
            stats: Vec::new(),
            slots: Vec::new(),
            scratch: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct SummaryReport {
    pub root_path: String,
    pub root_raw: Vec<u8>,
    pub root_is_dir: bool,
    pub root_kind: EntryKind,
    pub root_dsize: usize,
    pub root_asize: usize,
    pub dirs: Vec<SumDir>,
    pub names: NameSlab,
    pub top_files: Vec<SumTopFile>,
    pub hl_dup_files: Vec<SumTopFile>,
    pub exts: Vec<ExtStat>,
    pub diag_errors: Vec<ScanErrDiag>,
    pub file_count: usize,
    pub symlink_count: usize,
    pub dir_count: usize,
    pub error_count: usize,
    pub excluded_count: usize,
    pub scan_ms: usize,
    /// File rows the uncapped `entries` view would list (hardlinks counted at their credited
    /// name), so `--json` can say how many rows a `--top` cut away.
    pub file_rows: usize,
    /// Non-zero when the root directory existed and was statted, but could not be opened for reading.
    pub root_open_errno: i32,
}

#[inline]
pub fn sum_file_sz(f: SumTopFile, apparent: bool) -> usize {
    if apparent { f.asize } else { f.dsize }
}

#[inline]
pub fn top_slab_thresh(limit: usize) -> usize {
    if limit > 4 {
        limit.saturating_mul(256)
    } else {
        1024
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelSpan {
    pub off: usize,
    pub len: usize,
}

/// Bounded, compacted relative parent paths kept parallel to a worker's `top_files` so equal
/// `(size, leaf)` cutoff ties break by path rather than dynamic `parent_ticket`.
#[derive(Debug)]
pub struct TopRelPaths {
    pub spans: Vec<RelSpan>,
    pub bytes: Vec<u8>,
    pub compact_at: usize,
}

impl TopRelPaths {
    pub fn new() -> TopRelPaths {
        TopRelPaths {
            spans: Vec::new(),
            bytes: Vec::new(),
            compact_at: 0,
        }
    }
}

impl TopRelPaths {
    pub fn insert_at(&mut self, pos: usize, evicted: bool, limit: usize, rel: &[u8]) {
        let off = self.bytes.len();
        let rlen = rel.len();
        if rlen > 0 {
            self.bytes.extend_from_slice(rel);
        }
        let span = RelSpan { off, len: rlen };
        if !evicted {
            self.spans.push(span);
        }
        let mut k = self.spans.len() - 1;
        while k > pos {
            self.spans[k] = self.spans[k - 1];
            k -= 1;
        }
        self.spans[pos] = span;
        let base = top_slab_thresh(limit);
        let thresh: usize = if self.compact_at > base {
            self.compact_at
        } else {
            base
        };
        if evicted && self.bytes.len() > thresh {
            let mut live: usize = 0;
            for i in 0..self.spans.len() {
                live += self.spans[i].len;
            }
            let mut fresh = Vec::with_capacity(live);
            for i in 0..self.spans.len() {
                let sp = self.spans[i];
                let noff = fresh.len();
                if sp.len > 0 {
                    fresh.extend_from_slice(&self.bytes[sp.off..sp.off + sp.len]);
                }
                self.spans[i] = RelSpan {
                    off: noff,
                    len: sp.len,
                };
            }
            self.bytes = fresh;
            self.compact_at = live.saturating_mul(2);
        }
    }
}

pub fn compact_top_file_names(top: &mut [SumTopFile], slab: &mut NameSlab) {
    let mut fresh = Vec::with_capacity(top.len() * 32);
    for i in 0..top.len() {
        let fo = top[i].name_off.raw as usize;
        let new_off = fresh.len() as u32;
        fresh.extend_from_slice(&slab.bytes[fo..fo + top[i].name_len as usize]);
        top[i].name_off = NameOff { raw: new_off };
    }
    slab.bytes = fresh;
}

/// Appends a worker's file row without a size-cap or insertion sort; `--sort name|count` needs
/// every file before it can pick the leaders, exactly like the `Tree` rows it must match.
pub fn push_worker_top_file_unranked(
    top: &mut Vec<SumTopFile>,
    slab: &mut NameSlab,
    parent_ticket: u32,
    entry_ord: u32,
    depth: u32,
    kind: EntryKind,
    dsize: usize,
    asize: usize,
    raw_leaf: &[u8],
) {
    let (noff, nlen) = slab.push_bytes(raw_leaf);
    top.push(SumTopFile {
        parent_ticket,
        entry_ord,
        depth,
        kind,
        dsize,
        asize,
        name_off: noff,
        name_len: nlen,
    });
}

#[inline]
pub fn cmp_top_cand_at(
    top: &[SumTopFile],
    slab: &NameSlab,
    idx: usize,
    apparent: bool,
    sz: usize,
    leaf: &[u8],
    tie_cmp: &impl Fn(usize, SumTopFile) -> Ordering,
) -> Ordering {
    let other: SumTopFile = top[idx];
    let sc = sum_file_sz(other, apparent).cmp(&sz);
    if !matches!(sc, Ordering::Equal) {
        return sc;
    }
    let oo = other.name_off.raw as usize;
    let nc = cmp_byte_slices(leaf, &slab.bytes[oo..oo + other.name_len as usize]);
    if !matches!(nc, Ordering::Equal) {
        return nc;
    }
    tie_cmp(idx, other)
}

/// Shared bounded insertion into `top` (`top.len() <= limit`), rejecting below-cutoff rows
/// before writing to `slab` and compacting evicted leaf bytes past `top_slab_thresh(limit)`.
/// `tie_cmp(idx, other)` receives `other`'s original index before any shift.
pub fn consider_top_file(
    top: &mut Vec<SumTopFile>,
    slab: &mut NameSlab,
    limit: usize,
    apparent: bool,
    parent_ticket: u32,
    entry_ord: u32,
    depth: u32,
    kind: EntryKind,
    dsize: usize,
    asize: usize,
    raw_leaf: &[u8],
    tie_cmp: &impl Fn(usize, SumTopFile) -> Ordering,
) -> Option<usize> {
    if limit == 0 {
        return None;
    }
    let sz: usize = if apparent { asize } else { dsize };
    let full = top.len() == limit;
    if full && sz < sum_file_sz(top[limit - 1], apparent) {
        return None;
    }
    let leaf_n: usize = if raw_leaf.len() <= 65535 {
        raw_leaf.len()
    } else if std::str::from_utf8(raw_leaf).is_ok() {
        clamp_utf8_prefix(raw_leaf, 65535)
    } else {
        65535
    };
    let leaf = &raw_leaf[..leaf_n];
    if full
        && !matches!(
            cmp_top_cand_at(top, slab, limit - 1, apparent, sz, leaf, tie_cmp),
            Ordering::Less
        )
    {
        return None;
    }
    let (noff, nlen) = slab.push_bytes(leaf);
    let cand = SumTopFile {
        parent_ticket,
        entry_ord,
        depth,
        kind,
        dsize,
        asize,
        name_off: noff,
        name_len: nlen,
    };
    let mut pos: usize = if full {
        limit - 1
    } else {
        top.push(cand);
        top.len() - 1
    };
    while pos > 0 {
        if matches!(
            cmp_top_cand_at(top, slab, pos - 1, apparent, sz, leaf, tie_cmp),
            Ordering::Less
        ) {
            top[pos] = top[pos - 1];
            pos -= 1;
        } else {
            break;
        }
    }
    top[pos] = cand;
    if full && slab.bytes.len() > top_slab_thresh(limit) {
        compact_top_file_names(top, slab);
    }
    Some(pos)
}

pub fn consider_worker_top_file(
    top: &mut Vec<SumTopFile>,
    slab: &mut NameSlab,
    rels: &mut TopRelPaths,
    limit: usize,
    apparent: bool,
    parent_ticket: u32,
    entry_ord: u32,
    depth: u32,
    kind: EntryKind,
    dsize: usize,
    asize: usize,
    parent_rel: &[u8],
    raw_leaf: &[u8],
) {
    assert_eq!(rels.spans.len(), top.len());
    let was_full = top.len() == limit;
    let ins: Option<usize> = consider_top_file(
        top,
        slab,
        limit,
        apparent,
        parent_ticket,
        entry_ord,
        depth,
        kind,
        dsize,
        asize,
        raw_leaf,
        &|idx: usize, other: SumTopFile| {
            let sp = rels.spans[idx];
            let pc = cmp_byte_slices(parent_rel, &rels.bytes[sp.off..sp.off + sp.len]);
            if !matches!(pc, Ordering::Equal) {
                return pc;
            }
            parent_ticket
                .cmp(&other.parent_ticket)
                .then(entry_ord.cmp(&other.entry_ord))
        },
    );
    if let Some(pos) = ins {
        rels.insert_at(pos, was_full, limit, parent_rel);
    }
}

#[derive(Debug)]
pub struct SummarySink {
    pub rep_opts: ReportOpts,
    pub top_limit: usize,
    pub count_links: bool,
    pub deref: bool,
    pub keep_all_files: bool,
    pub dirs: Vec<SumWorkerDir>,
    pub dir_names: NameSlab,
    pub top_files: Vec<SumTopFile>,
    pub file_names: NameSlab,
    pub top_rels: TopRelPaths,
    pub hl_hits: Vec<SumHlHit>,
    pub hl_names: NameSlab,
    pub ext_tab: ExtTable,
    pub diags: Vec<ScanErrDiag>,
    pub files: usize,
    pub symlinks: usize,
    pub dirs_count: usize,
    pub errors: usize,
    pub excluded: usize,
    pub file_rows: usize,
    pub cur_acc_d: usize,
    pub cur_acc_a: usize,
    pub cur_acc_items: usize,
    pub cur_direct_non_dirs: u32,
}

pub fn new_summary_sink(rep_opts: ReportOpts, count_links: bool, deref: bool) -> SummarySink {
    SummarySink::new(rep_opts, count_links, deref)
}

impl SummarySink {
    pub fn new(rep_opts: ReportOpts, count_links: bool, deref: bool) -> SummarySink {
        SummarySink {
            rep_opts,
            top_limit: rep_opts.top.unwrap_or(20),
            count_links,
            deref,
            keep_all_files: matches!(rep_opts.sort, SortKey::Name)
                || matches!(rep_opts.sort, SortKey::Count),
            dirs: Vec::new(),
            dir_names: NameSlab::empty(),
            top_files: Vec::new(),
            file_names: NameSlab::empty(),
            top_rels: TopRelPaths::new(),
            hl_hits: Vec::new(),
            hl_names: NameSlab::empty(),
            ext_tab: ExtTable::new(),
            diags: Vec::new(),
            files: 0,
            symlinks: 0,
            dirs_count: 0,
            errors: 0,
            excluded: 0,
            file_rows: 0,
            cur_acc_d: 0,
            cur_acc_a: 0,
            cur_acc_items: 0,
            cur_direct_non_dirs: 0,
        }
    }
}

pub fn push_job_leaf_name(job: &heme_walk::DirJob, dir_names: &mut NameSlab) -> (NameOff, u16) {
    let nlen = job.leaf_len();
    if nlen == 0 {
        return (NameOff { raw: 0 }, 0);
    }
    let loff = job.leaf_off as usize;
    dir_names.push_bytes(&job.path_cstr[loff..loff + nlen])
}

impl WalkSink for SummarySink {
    fn want_mtime(&self) -> bool {
        false
    }
    fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta) {
        self.errors += 1;
        if own_err.errno_code != 0 {
            self.diags.push(ScanErrDiag {
                path: job_path_str(job),
                code: own_err.errno_code,
            });
        }
        let (d_noff, d_nlen) = push_job_leaf_name(job, &mut self.dir_names);
        self.dirs.push(SumWorkerDir {
            ticket: job.ticket,
            parent_ticket: job.parent_ticket,
            entry_ord: job.entry_ord,
            depth: job.depth,
            only_child_ticket: 0,
            dsize: own_err.own_dsize,
            asize: 0,
            items: 0,
            name_off: d_noff,
            name_len: d_nlen,
        });
    }
    fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta) {
        if own.read_err {
            self.errors += 1;
            if own.errno_code != 0 {
                self.diags.push(ScanErrDiag {
                    path: job_path_str(job),
                    code: own.errno_code,
                });
            }
        }
        self.cur_acc_d = own.own_dsize;
        self.cur_acc_a = 0;
        self.cur_acc_items = 0;
        self.cur_direct_non_dirs = 0;
    }
    fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32) {
        self.errors += 1;
        self.diags.push(ScanErrDiag {
            path: job_path_str(job),
            code,
        });
    }
    fn on_entry(
        &mut self,
        job: &heme_walk::DirJob,
        cur_ord: u32,
        raw_leaf: &[u8],
        valid_utf8: bool,
        e: RawEntry,
    ) -> usize {
        let _ = valid_utf8;
        let entry_ord = cur_ord;
        if !matches!(e.exclude, ExcludeKind::None) {
            self.excluded += 1;
            return 0;
        }
        self.cur_acc_items += 1;
        match e.kind {
            EntryKind::Dir => {
                self.dirs_count += 1;
                if e.read_err {
                    self.cur_direct_non_dirs += 1;
                }
            }
            EntryKind::File => {
                self.files += 1;
                self.cur_direct_non_dirs += 1;
            }
            EntryKind::Symlink => {
                self.symlinks += 1;
                self.cur_direct_non_dirs += 1;
            }
            EntryKind::Other => {
                self.cur_direct_non_dirs += 1;
            }
        }
        if e.read_err {
            self.errors += 1;
            if e.errno_code != 0 {
                self.diags.push(ScanErrDiag {
                    path: job_child_path_str(job, raw_leaf),
                    code: e.errno_code,
                });
            }
            return 0;
        }
        if matches!(e.kind, EntryKind::Dir) {
            return 0;
        }
        let child_depth = job.depth + 1;
        if should_dedupe_hardlink(self.count_links, self.deref, e.nlink, e.ino) {
            let (hoff, hlen) = if self.top_limit > 0 || self.keep_all_files || self.rep_opts.by_ext
            {
                self.hl_names.push_bytes(raw_leaf)
            } else {
                (NameOff { raw: 0 }, 0)
            };
            self.hl_hits.push(SumHlHit {
                parent_ticket: job.ticket,
                entry_ord,
                depth: child_depth,
                kind: e.kind,
                dev: e.dev,
                ino: e.ino,
                dsize: e.dsize,
                asize: e.asize,
                name_off: hoff,
                name_len: hlen,
            });
            return 0;
        }
        self.cur_acc_d = add_sat(self.cur_acc_d, e.dsize);
        self.cur_acc_a = add_sat(self.cur_acc_a, e.asize);
        let sz: usize = if self.rep_opts.apparent {
            e.asize
        } else {
            e.dsize
        };
        // Whether this file is a row at all is the filters' business, not the `--top` cap's: with
        // `--top 0` no row is stored, yet `total_entries` must still count them.
        if depth_ok(child_depth as usize, self.rep_opts.max_depth) && size_ok(sz, self.rep_opts) {
            self.file_rows += 1;
            if self.top_limit > 0 {
                if self.keep_all_files {
                    push_worker_top_file_unranked(
                        &mut self.top_files,
                        &mut self.file_names,
                        job.ticket,
                        entry_ord,
                        child_depth,
                        e.kind,
                        e.dsize,
                        e.asize,
                        raw_leaf,
                    );
                } else if self.top_files.len() < self.top_limit
                    || sz >= sum_file_sz(self.top_files[self.top_limit - 1], self.rep_opts.apparent)
                {
                    let parent_rel = &job.path_cstr[job.rel_off as usize..job.full_len()];
                    consider_worker_top_file(
                        &mut self.top_files,
                        &mut self.file_names,
                        &mut self.top_rels,
                        self.top_limit,
                        self.rep_opts.apparent,
                        job.ticket,
                        entry_ord,
                        child_depth,
                        e.kind,
                        e.dsize,
                        e.asize,
                        parent_rel,
                        raw_leaf,
                    );
                }
            }
        }
        if self.rep_opts.by_ext {
            record_ext_bytes(&mut self.ext_tab, raw_leaf, sz);
        }
        0
    }
    fn on_child_ticket(&mut self, sink_idx: usize, child_ticket: u32) {
        let _ = sink_idx;
        let _ = child_ticket;
    }
    fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32) {
        let only_child: u32 = if sub_count == 1 && self.cur_direct_non_dirs == 0 {
            first_child_ticket
        } else {
            0
        };
        let (d_noff, d_nlen) = push_job_leaf_name(job, &mut self.dir_names);
        self.dirs.push(SumWorkerDir {
            ticket: job.ticket,
            parent_ticket: job.parent_ticket,
            entry_ord: job.entry_ord,
            depth: job.depth,
            only_child_ticket: only_child,
            dsize: self.cur_acc_d,
            asize: self.cur_acc_a,
            items: self.cur_acc_items,
            name_off: d_noff,
            name_len: d_nlen,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumHlBucket {
    pub ino: usize,
    pub dev: usize,
    pub rec: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumHlCanon {
    pub has_val: bool,
    pub worker_idx: u32,
    pub hit_idx: u32,
    pub parent_ticket: u32,
    pub entry_ord: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumHlRec {
    pub dsize: usize,
    pub asize: usize,
    pub best: SumHlCanon,
    pub lca: u32,
    pub has_lca: bool,
}

/// Appends a directory ticket's relative path (root excluded) into `out` using a 256 B stack array.
pub fn push_sum_rel_path(dirs: &[SumDir], names: &NameSlab, ticket: u32, out: &mut Vec<u8>) {
    if ticket == 0 || ticket as usize >= dirs.len() {
        return;
    }
    let d0: SumDir = dirs[ticket as usize];
    if d0.parent_ticket == 0 {
        names.push_into(d0.name_off, d0.name_len, out);
        return;
    }
    let mut stack: [u32; 64] = [0; 64];
    let mut depth: usize = 0;
    let mut cur = ticket;
    while cur != 0 && (cur as usize) < dirs.len() && depth < 64 {
        stack[depth] = cur;
        depth += 1;
        cur = dirs[cur as usize].parent_ticket;
    }
    let sep = b'/';
    let start = out.len();
    if cur != 0 && (cur as usize) < dirs.len() {
        let mut ov: Vec<u32> = Vec::new();
        while cur != 0 && (cur as usize) < dirs.len() {
            ov.push(cur);
            cur = dirs[cur as usize].parent_ticket;
        }
        let mut k = ov.len();
        while k > 0 {
            k -= 1;
            if out.len() > start {
                out.push(sep);
            }
            let d: SumDir = dirs[ov[k] as usize];
            names.push_into(d.name_off, d.name_len, out);
        }
    }
    let mut k = depth;
    while k > 0 {
        k -= 1;
        if out.len() > start {
            out.push(sep);
        }
        let d: SumDir = dirs[stack[k] as usize];
        names.push_into(d.name_off, d.name_len, out);
    }
}

/// The lowest common ancestor ticket of two directories, walking the deeper one up first.
pub fn sum_dir_lca(dirs: &[SumDir], a: u32, b: u32) -> u32 {
    let mut x = a;
    let mut y = b;
    if x as usize >= dirs.len() || y as usize >= dirs.len() {
        return 0;
    }
    let mut dx: u32 = dirs[x as usize].depth;
    let mut dy: u32 = dirs[y as usize].depth;
    while dx > dy {
        x = dirs[x as usize].parent_ticket;
        dx -= 1;
    }
    while dy > dx {
        y = dirs[y as usize].parent_ticket;
        dy -= 1;
    }
    while x != y {
        x = dirs[x as usize].parent_ticket;
        y = dirs[y as usize].parent_ticket;
    }
    x
}

/// Whether hit `a` comes strictly before hit `b` in traversal order (zero-alloc O(depth)).
pub fn sum_hit_order_less(
    dirs: &[SumDir],
    outs: &[SummarySink],
    a: SumHlCanon,
    b: SumHlCanon,
) -> bool {
    let _ = outs;
    let mut ax = a.parent_ticket;
    let mut bx = b.parent_ticket;
    let mut a_ord = a.entry_ord;
    let mut b_ord = b.entry_ord;
    if ax == bx {
        return a_ord < b_ord;
    }
    let nd = dirs.len();
    let da0: u32 = if ax != 0 && (ax as usize) < nd {
        dirs[ax as usize].depth
    } else {
        0
    };
    let db0: u32 = if bx != 0 && (bx as usize) < nd {
        dirs[bx as usize].depth
    } else {
        0
    };
    let mut da = da0;
    let mut db = db0;
    while da > db && ax != 0 && (ax as usize) < nd {
        a_ord = dirs[ax as usize].entry_ord;
        ax = dirs[ax as usize].parent_ticket;
        da -= 1;
    }
    while db > da && bx != 0 && (bx as usize) < nd {
        b_ord = dirs[bx as usize].entry_ord;
        bx = dirs[bx as usize].parent_ticket;
        db -= 1;
    }
    while ax != bx && ax != 0 && bx != 0 && (ax as usize) < nd && (bx as usize) < nd {
        a_ord = dirs[ax as usize].entry_ord;
        b_ord = dirs[bx as usize].entry_ord;
        ax = dirs[ax as usize].parent_ticket;
        bx = dirs[bx as usize].parent_ticket;
    }
    if a_ord != b_ord {
        a_ord < b_ord
    } else {
        da0 < db0
    }
}

/// Path-deterministic tie-breaker for merged summary files: breaks equal `(size, leaf)` ties by
/// relative directory path instead of parallel worker ticket order.
pub fn cmp_sum_file_parents(
    dirs: &[SumDir],
    dir_names: &NameSlab,
    parent_ticket: u32,
    entry_ord: u32,
    other: SumTopFile,
) -> Ordering {
    if parent_ticket != other.parent_ticket {
        let mut ab = Vec::with_capacity(128);
        let mut bb = Vec::with_capacity(128);
        push_sum_rel_path(dirs, dir_names, parent_ticket, &mut ab);
        push_sum_rel_path(dirs, dir_names, other.parent_ticket, &mut bb);
        let pc = cmp_byte_slices(&ab[..], &bb[..]);
        if !matches!(pc, Ordering::Equal) {
            return pc;
        }
    }
    parent_ticket
        .cmp(&other.parent_ticket)
        .then(entry_ord.cmp(&other.entry_ord))
}

pub fn consider_merged_top_file(
    dirs: &[SumDir],
    dir_names: &NameSlab,
    top: &mut Vec<SumTopFile>,
    slab: &mut NameSlab,
    limit: usize,
    apparent: bool,
    parent_ticket: u32,
    entry_ord: u32,
    depth: u32,
    kind: EntryKind,
    dsize: usize,
    asize: usize,
    raw_leaf: &[u8],
) {
    let _ = consider_top_file(
        top,
        slab,
        limit,
        apparent,
        parent_ticket,
        entry_ord,
        depth,
        kind,
        dsize,
        asize,
        raw_leaf,
        &|_idx, other: SumTopFile| {
            cmp_sum_file_parents(dirs, dir_names, parent_ticket, entry_ord, other)
        },
    );
}

pub fn apply_summary_hardlinks(
    dirs: &mut [SumDir],
    names: &NameSlab,
    outs: &[SummarySink],
    rep_opts: ReportOpts,
    top_limit: usize,
    keep_all_files: bool,
    top_files: &mut Vec<SumTopFile>,
    hl_dup_files: &mut Vec<SumTopFile>,
    file_names: &mut NameSlab,
    merged_exts: &mut ExtTable,
    file_rows: &mut usize,
) {
    let mut total_hits: usize = 0;
    for w in 0..outs.len() {
        total_hits += outs[w].hl_hits.len();
    }
    if total_hits == 0 {
        return;
    }
    let mut cap: usize = 64;
    while cap * 7 <= total_hits * 10 {
        cap *= 2;
    }
    let mut buckets = vec![
        SumHlBucket {
            ino: 0,
            dev: 0,
            rec: 0
        };
        cap
    ];
    let mut recs = Vec::with_capacity(if total_hits > 32 {
        total_hits / 2
    } else {
        total_hits
    });
    let mask = cap - 1;
    let mut has_dups = false;
    for w in 0..outs.len() {
        for i in 0..outs[w].hl_hits.len() {
            let h: SumHlHit = outs[w].hl_hits[i];
            if h.ino == 0 {
                continue;
            }
            let mut slot = mix_dev_ino(h.dev, h.ino) & mask;
            let cand = SumHlCanon {
                has_val: true,
                worker_idx: w as u32,
                hit_idx: i as u32,
                parent_ticket: h.parent_ticket,
                entry_ord: h.entry_ord,
            };
            loop {
                let b = buckets[slot];
                if b.ino == 0 {
                    let id = recs.len() as u32;
                    recs.push(SumHlRec {
                        dsize: h.dsize,
                        asize: h.asize,
                        best: cand,
                        lca: h.parent_ticket,
                        has_lca: true,
                    });
                    buckets[slot] = SumHlBucket {
                        ino: h.ino,
                        dev: h.dev,
                        rec: id,
                    };
                    break;
                }
                if b.ino == h.ino && b.dev == h.dev {
                    has_dups = true;
                    let ri = b.rec as usize;
                    let prior = recs[ri].lca;
                    if prior != h.parent_ticket && prior != 0 {
                        recs[ri].lca = sum_dir_lca(dirs, prior, h.parent_ticket);
                    }
                    if sum_hit_order_less(dirs, outs, cand, recs[ri].best) {
                        recs[ri].best = cand;
                    }
                    break;
                }
                slot = (slot + 1) & mask;
            }
        }
    }
    for r in 0..recs.len() {
        let rec = recs[r];
        if !rec.best.has_val {
            continue;
        }
        let tk = rec.lca as usize;
        if tk >= dirs.len() || !dirs[tk].present {
            continue;
        }
        let mut cur = tk;
        loop {
            dirs[cur].dsize = add_sat(dirs[cur].dsize, rec.dsize);
            dirs[cur].asize = add_sat(dirs[cur].asize, rec.asize);
            if cur == 0 {
                break;
            }
            cur = dirs[cur].parent_ticket as usize;
        }
        let h: SumHlHit = outs[rec.best.worker_idx as usize].hl_hits[rec.best.hit_idx as usize];
        let ho = h.name_off.raw as usize;
        let hname: &[u8] =
            &outs[rec.best.worker_idx as usize].hl_names.bytes[ho..ho + h.name_len as usize];
        if rep_opts.by_ext {
            record_ext_bytes(
                merged_exts,
                hname,
                if rep_opts.apparent { h.asize } else { h.dsize },
            );
        }
        let sz: usize = if rep_opts.apparent { h.asize } else { h.dsize };
        if (h.name_len > 0 || (top_limit == 0 && !keep_all_files && !rep_opts.by_ext))
            && depth_ok(h.depth as usize, rep_opts.max_depth)
            && size_ok(sz, rep_opts)
        {
            // The credited hardlink name is a row even when `--top 0` stores none of them.
            *file_rows += 1;
            if h.name_len == 0 {
                continue;
            }
            if keep_all_files {
                push_worker_top_file_unranked(
                    top_files,
                    file_names,
                    h.parent_ticket,
                    h.entry_ord,
                    h.depth,
                    h.kind,
                    h.dsize,
                    h.asize,
                    hname,
                );
            } else {
                consider_merged_top_file(
                    dirs,
                    names,
                    top_files,
                    file_names,
                    top_limit,
                    rep_opts.apparent,
                    h.parent_ticket,
                    h.entry_ord,
                    h.depth,
                    h.kind,
                    h.dsize,
                    h.asize,
                    hname,
                );
            }
        }
    }
    if has_dups
        && !rep_opts.skip_hl_dups
        && size_ok(0, rep_opts)
        && (keep_all_files || top_limit > 0)
    {
        let mut dup_names = NameSlab::empty();
        for w in 0..outs.len() {
            for i in 0..outs[w].hl_hits.len() {
                let h: SumHlHit = outs[w].hl_hits[i];
                if h.ino == 0 || h.name_len == 0 || !depth_ok(h.depth as usize, rep_opts.max_depth)
                {
                    continue;
                }
                let ho = h.name_off.raw as usize;
                let hname: &[u8] = &outs[w].hl_names.bytes[ho..ho + h.name_len as usize];
                if !keep_all_files && hl_dup_files.len() == top_limit {
                    let wf = hl_dup_files[top_limit - 1];
                    let wo = wf.name_off.raw as usize;
                    if matches!(
                        cmp_byte_slices(hname, &dup_names.bytes[wo..wo + wf.name_len as usize]),
                        Ordering::Greater
                    ) {
                        continue;
                    }
                }
                let mut slot = mix_dev_ino(h.dev, h.ino) & mask;
                let rec_idx: u32 = loop {
                    let b = buckets[slot];
                    if b.ino == h.ino && b.dev == h.dev {
                        break b.rec;
                    }
                    slot = (slot + 1) & mask;
                };
                let best = recs[rec_idx as usize].best;
                if best.worker_idx == w as u32 && best.hit_idx == i as u32 {
                    continue;
                }
                if keep_all_files {
                    push_worker_top_file_unranked(
                        hl_dup_files,
                        &mut dup_names,
                        h.parent_ticket,
                        h.entry_ord,
                        h.depth,
                        h.kind,
                        0,
                        0,
                        hname,
                    );
                } else {
                    consider_merged_top_file(
                        dirs,
                        names,
                        hl_dup_files,
                        &mut dup_names,
                        top_limit,
                        rep_opts.apparent,
                        h.parent_ticket,
                        h.entry_ord,
                        h.depth,
                        h.kind,
                        0,
                        0,
                        hname,
                    );
                }
            }
        }
        let dbase = file_names.bytes.len() as u32;
        if !dup_names.bytes.is_empty() {
            file_names.bytes.extend_from_slice(&dup_names.bytes[..]);
        }
        for j in 0..hl_dup_files.len() {
            hl_dup_files[j].name_off = NameOff {
                raw: dbase + hl_dup_files[j].name_off.raw,
            };
        }
    }
}

pub fn scan_summary_body<H: OpenHook>(
    raw_root: &[u8],
    opts_in: ScanOpts,
    rep_opts: ReportOpts,
    start_ns: usize,
    plan: heme_walk::FdPlan,
    prog: &SlowProgress,
    hook: &H,
) -> Result<SummaryReport, i32> {
    let mut opts = opts_in;
    let p = probe_root_bytes_with_hook(raw_root, &opts, false, hook);
    prog.clear_active(0);
    if p.root_err {
        return Err(p.root_errno);
    }
    opts.kern_dev = p.kern_dev;
    // A kernfs root and a `--exclude-caches` root are both scanned-but-excluded: their own bytes
    // and every entry below them stay out of the totals and the listing.
    let skipped_root = p.root_is_kernfs || p.root_is_cache;
    if !skipped_root && matches!(p.root_kind, EntryKind::Dir) && !p.can_open_dir {
        let root_dir = SumDir {
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: p.own_d,
            asize: p.own_a,
            items: 0,
            name_off: NameOff { raw: 0 },
            name_len: 0,
            present: true,
        };
        return Ok(SummaryReport {
            root_path: p.clean.clone(),
            root_raw: p.clean_raw,
            root_is_dir: true,
            root_kind: EntryKind::Dir,
            root_dsize: p.own_d,
            root_asize: p.own_a,
            dirs: vec![root_dir],
            names: NameSlab::new(),
            top_files: Vec::new(),
            exts: Vec::new(),
            diag_errors: vec![ScanErrDiag {
                path: p.clean,
                code: p.root_errno,
            }],
            file_count: 0,
            symlink_count: 0,
            dir_count: 1,
            error_count: 1,
            excluded_count: 0,
            scan_ms: (now_ns() - start_ns) / 1_000_000,
            file_rows: 0,
            root_open_errno: p.root_errno,
            hl_dup_files: Vec::new(),
        });
    }
    if skipped_root || !matches!(p.root_kind, EntryKind::Dir) {
        let (fc, sc) = if skipped_root {
            (0, 0)
        } else {
            match p.root_kind {
                EntryKind::File => (1, 0),
                EntryKind::Symlink => (0, 1),
                EntryKind::Dir | EntryKind::Other => (0, 0),
            }
        };
        let exts = if !skipped_root && rep_opts.by_ext {
            let mut tab = ExtTable::new();
            record_root_ext_bytes(
                &mut tab,
                &p.clean_raw[..],
                if rep_opts.apparent { p.own_a } else { p.own_d },
            );
            finalize_ext_table(tab)
        } else {
            Vec::new()
        };
        return Ok(SummaryReport {
            root_path: p.clean,
            root_raw: p.clean_raw,
            root_is_dir: skipped_root,
            root_kind: p.root_kind,
            root_dsize: if skipped_root { 0 } else { p.own_d },
            root_asize: if skipped_root { 0 } else { p.own_a },
            dirs: Vec::new(),
            names: NameSlab::new(),
            top_files: Vec::new(),
            exts,
            diag_errors: Vec::new(),
            file_count: fc,
            symlink_count: sc,
            dir_count: if skipped_root { 1 } else { 0 },
            error_count: 0,
            excluded_count: if skipped_root { 1 } else { 0 },
            scan_ms: (now_ns() - start_ns) / 1_000_000,
            file_rows: 0,
            hl_dup_files: Vec::new(),
            root_open_errno: 0,
        });
    }
    let root_dev = p.root_dev;
    let pin_budget = plan.pin_budget;
    let mut seeds: Vec<heme_walk::DirJob> = vec![make_root_job_bytes(raw_root, &p)];
    let mut next_tk: u32 = 1;
    let mut sink0 = SummarySink::new(rep_opts, opts.count_links, opts.deref);
    let mut ws0 = WorkerScratch::new();
    let mut peel_opts = opts.clone_opts();
    peel_opts.stat_workers = plan.workers;
    peel_root_chain_into(
        &peel_opts,
        root_dev,
        0,
        prog,
        hook,
        &mut seeds,
        &mut next_tk,
        &mut ws0,
        &mut sink0,
    );
    let mut outs = Vec::with_capacity(plan.workers);
    let final_tk: u32 = if seeds.is_empty() {
        outs.push(sink0);
        next_tk
    } else {
        let sh = steal_shared(seeds, next_tk, plan.workers, 0);
        let mut w_opts = opts.clone_opts();
        w_opts.stat_workers = 1;
        if plan.workers <= 1 {
            let (sink_done, _leftover) = run_walk_worker_with_scratch(
                0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0,
            );
            outs.push(sink_done);
        } else {
            thread::scope(|scope| {
                let rest_t = scope.spawn(|| {
                    run_workers(plan.workers - 1, |k: usize| {
                        let (sink, _leftover) = run_walk_worker_with_hook(
                            k + 1,
                            &w_opts,
                            root_dev,
                            pin_budget,
                            &sh,
                            prog,
                            hook,
                            SummarySink::new(rep_opts, w_opts.count_links, w_opts.deref),
                        );
                        sink
                    })
                });
                let (sink_done, _leftover) = run_walk_worker_with_scratch(
                    0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0,
                );
                outs.push(sink_done);
                outs.extend(joined(rest_t));
            });
        }
        let (ftk, _rem) = sh.finish();
        ftk
    };
    Ok(finalize_summary_report(
        p.clean,
        p.clean_raw,
        p.own_d,
        p.own_a,
        rep_opts,
        start_ns,
        final_tk,
        outs,
    ))
}

pub fn finalize_summary_report(
    root_path: String,
    root_raw: Vec<u8>,
    own_d: usize,
    own_a: usize,
    rep_opts: ReportOpts,
    start_ns: usize,
    final_tk: u32,
    mut outs: Vec<SummarySink>,
) -> SummaryReport {
    let mut total_dir_name_bytes: usize = 0;
    let mut file_count: usize = 0;
    let mut symlink_count: usize = 0;
    let mut dir_count: usize = 1;
    let mut error_count: usize = 0;
    let mut excluded_count: usize = 0;
    let mut file_rows: usize = 0;
    for w in 0..outs.len() {
        total_dir_name_bytes += outs[w].dir_names.bytes.len();
        file_count += outs[w].files;
        symlink_count += outs[w].symlinks;
        dir_count += outs[w].dirs_count;
        error_count += outs[w].errors;
        excluded_count += outs[w].excluded;
        file_rows += outs[w].file_rows;
    }
    let mut dirs = vec![
        SumDir {
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: 0,
            asize: 0,
            items: 0,
            name_off: NameOff { raw: 0 },
            name_len: 0,
            present: false
        };
        final_tk as usize
    ];
    let mut names = NameSlab {
        bytes: Vec::with_capacity(total_dir_name_bytes + 512),
    };
    for w in 0..outs.len() {
        let base_off = names.bytes.len() as u32;
        if !outs[w].dir_names.bytes.is_empty() {
            names.bytes.extend_from_slice(&outs[w].dir_names.bytes[..]);
        }
        outs[w].dir_names = NameSlab::empty();
        for i in 0..outs[w].dirs.len() {
            let wd = outs[w].dirs[i];
            if (wd.ticket as usize) < dirs.len() {
                dirs[wd.ticket as usize] = SumDir {
                    parent_ticket: wd.parent_ticket,
                    entry_ord: wd.entry_ord,
                    depth: wd.depth,
                    hl_stamp: 0,
                    only_child_ticket: wd.only_child_ticket,
                    dsize: wd.dsize,
                    asize: wd.asize,
                    items: wd.items,
                    name_off: NameOff {
                        raw: base_off + wd.name_off.raw,
                    },
                    name_len: wd.name_len,
                    present: true,
                };
            }
        }
        outs[w].dirs = Vec::new();
    }
    let mut tk = dirs.len();
    while tk > 1 {
        tk -= 1;
        if !dirs[tk].present {
            continue;
        }
        let p_tk = dirs[tk].parent_ticket as usize;
        let cd = dirs[tk].dsize;
        let ca = dirs[tk].asize;
        let ci = dirs[tk].items;
        dirs[p_tk].dsize = add_sat(dirs[p_tk].dsize, cd);
        dirs[p_tk].asize = add_sat(dirs[p_tk].asize, ca);
        dirs[p_tk].items = add_sat(dirs[p_tk].items, ci);
    }
    let top_limit = rep_opts.top.unwrap_or(20);
    let keep_all_files =
        matches!(rep_opts.sort, SortKey::Name) || matches!(rep_opts.sort, SortKey::Count);
    let mut top_files = Vec::with_capacity(top_limit);
    let mut hl_dup_files: Vec<SumTopFile> = Vec::new();
    let mut tmp_fnames = NameSlab::empty();
    if keep_all_files {
        let mut tf_n: usize = 0;
        let mut tf_b: usize = 0;
        for w in 0..outs.len() {
            tf_n += outs[w].top_files.len();
            tf_b += outs[w].file_names.bytes.len();
        }
        top_files.reserve(tf_n);
        tmp_fnames.bytes.reserve(tf_b);
        for w in 0..outs.len() {
            let bo = tmp_fnames.bytes.len() as u32;
            if !outs[w].file_names.bytes.is_empty() {
                tmp_fnames
                    .bytes
                    .extend_from_slice(&outs[w].file_names.bytes[..]);
            }
            for i in 0..outs[w].top_files.len() {
                let wf = outs[w].top_files[i];
                top_files.push(SumTopFile {
                    parent_ticket: wf.parent_ticket,
                    entry_ord: wf.entry_ord,
                    depth: wf.depth,
                    kind: wf.kind,
                    dsize: wf.dsize,
                    asize: wf.asize,
                    name_off: NameOff {
                        raw: bo + wf.name_off.raw,
                    },
                    name_len: wf.name_len,
                });
            }
        }
    } else {
        for w in 0..outs.len() {
            for i in 0..outs[w].top_files.len() {
                let wf = outs[w].top_files[i];
                let fo = wf.name_off.raw as usize;
                consider_merged_top_file(
                    &dirs,
                    &names,
                    &mut top_files,
                    &mut tmp_fnames,
                    top_limit,
                    rep_opts.apparent,
                    wf.parent_ticket,
                    wf.entry_ord,
                    wf.depth,
                    wf.kind,
                    wf.dsize,
                    wf.asize,
                    &outs[w].file_names.bytes[fo..fo + wf.name_len as usize],
                );
            }
        }
    }
    let mut merged_exts = ExtTable::new();
    apply_summary_hardlinks(
        &mut dirs,
        &names,
        &outs,
        rep_opts,
        top_limit,
        keep_all_files,
        &mut top_files,
        &mut hl_dup_files,
        &mut tmp_fnames,
        &mut merged_exts,
        &mut file_rows,
    );
    let fbase = names.bytes.len() as u32;
    if !tmp_fnames.bytes.is_empty() {
        names.bytes.extend_from_slice(&tmp_fnames.bytes[..]);
    }
    for i in 0..top_files.len() {
        top_files[i].name_off = NameOff {
            raw: fbase + top_files[i].name_off.raw,
        };
    }
    for i in 0..hl_dup_files.len() {
        hl_dup_files[i].name_off = NameOff {
            raw: fbase + hl_dup_files[i].name_off.raw,
        };
    }
    let mut diags: Vec<ScanErrDiag> = Vec::new();
    for w_sink in outs {
        let SummarySink {
            ext_tab,
            diags: w_diags,
            ..
        } = w_sink;
        if rep_opts.by_ext {
            merge_ext_table(&mut merged_exts, &ext_tab);
        }
        diags.extend(w_diags);
    }
    SummaryReport {
        root_path,
        root_raw,
        root_is_dir: true,
        root_kind: EntryKind::Dir,
        root_dsize: if !dirs.is_empty() {
            dirs[0].dsize
        } else {
            own_d
        },
        root_asize: if !dirs.is_empty() {
            dirs[0].asize
        } else {
            own_a
        },
        dirs,
        names,
        top_files,
        hl_dup_files,
        exts: finalize_ext_table(merged_exts),
        diag_errors: diags,
        file_count,
        symlink_count,
        dir_count,
        error_count,
        excluded_count,
        scan_ms: (now_ns() - start_ns) / 1_000_000,
        file_rows,
        root_open_errno: 0,
    }
}

/// Runs streaming summary inline when `!opts_in.show_progress` (+0 ms, +0 B, +0 FDs), or forks
/// `probe_root_bytes` + `run_workers` onto `Tasks` (`PoolTasks`) while the caller waits in
/// `WaitFlag.wait_timeout(interval_ns)` and invokes `on_line` on each heartbeat.
pub fn run_summary_scan_bg<H: OpenHook>(
    raw_root: &[u8],
    w_opts: &ScanOpts,
    rep_opts: ReportOpts,
    start_ns: usize,
    plan: heme_walk::FdPlan,
    prog: &SlowProgress,
    hook: &H,
    done: &sync::WaitFlag,
) -> Result<SummaryReport, i32> {
    let _notify = done.on_drop();
    scan_summary_body(
        raw_root,
        w_opts.clone_opts(),
        rep_opts,
        start_ns,
        plan,
        prog,
        hook,
    )
}

/// Runs streaming summary inline when `!opts_in.show_progress` (+0 ms, +0 B, +0 FDs), or forks
/// `probe_root_bytes` + `run_workers` onto `Tasks` (`PoolTasks`) while the caller waits in
/// `WaitFlag.wait_timeout(interval_ns)` and notifies `ps` on each heartbeat.
pub fn scan_summary_with_hooks<H: OpenHook, P: ProgressSink>(
    raw_root: &[u8],
    opts_in: ScanOpts,
    rep_opts: ReportOpts,
    interval_ns: usize,
    hook: &H,
    ps: &mut ProgressOut<P>,
) -> Result<SummaryReport, i32> {
    let start_ns = now_ns();
    let plan = heme_walk::compute_fd_plan_reserved(
        if opts_in.deref { 1 } else { opts_in.threads },
        CLI_FD_RESERVE,
    );
    if !opts_in.show_progress {
        let prog = SlowProgress::new(plan.workers, start_ns, interval_ns, false);
        let res = scan_summary_body(raw_root, opts_in, rep_opts, start_ns, plan, &prog, hook);
        return res;
    }
    let prog = SlowProgress::new(plan.workers, start_ns, interval_ns, true);
    prog.set_active(0, raw_root, start_ns);
    let done = sync::WaitFlag::new();

    thread::scope(|scope| {
        let t = scope.spawn(|| {
            run_summary_scan_bg(
                raw_root, &opts_in, rep_opts, start_ns, plan, &prog, hook, &done,
            )
        });
        let mut line = Vec::new();
        while let Some(ts) = wait_progress_next(&done, &prog, &mut line) {
            ps.emit(&line[..], ts);
        }
        match t.join() {
            Ok(value) => value,
            Err(_) => Err(os::EINTR),
        }
    })
}

pub fn scan_summary_bytes(
    raw_root: &[u8],
    opts: ScanOpts,
    rep_opts: ReportOpts,
) -> Result<SummaryReport, i32> {
    let mut ps = ProgressOut::<NoProgressSink>::Stderr;
    scan_summary_with_hooks(
        raw_root,
        opts,
        rep_opts,
        SLOW_SCAN_INTERVAL_NS,
        &NoOpenHook {},
        &mut ps,
    )
}
