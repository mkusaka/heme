//! Unified `trait ReportSource` renderers (`--top N`, `--by-ext`, `--flat`, `--tree`, `--json`,
//! `--paths-only`, `-0`, `--max-depth`, `--min-bytes`) shared bit-for-bit across `Tree` and `SummaryReport`.
use crate::*;

pub const TOP_K_FAST_CAP: usize = 256;

/// Identifies the entry backing a `ReportRow` inside its `ReportSource` without sentinel
/// integers: `Entry` holds a source-local `u32` slot (`Tree` `NodeId.raw`, or `SummaryReport`
/// dir/file index) and `RootFile` names the standalone file of a single-file `SummaryReport`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryHandle {
    Entry(u32),
    RootFile,
}

/// Trailing separator appended to directory names in human output: `\` on Windows, `/` on POSIX.
pub fn dir_trail_sep(os: u8) -> u8 {
    if os == 2 { b'\\' } else { b'/' }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFilter {
    Dirs,
    Files,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests ask for it"))]
    All,
}

impl RowFilter {
    pub fn matches(self, is_dir: bool) -> bool {
        match self {
            RowFilter::Dirs => is_dir,
            RowFilter::Files => !is_dir,
            RowFilter::All => true,
        }
    }
}

/// How a `du`-style size field is counted: a fixed unit for `-b`/`-k`/`-m`, `Human` for `-h`,
/// and `Blocks` for `-B SIZE`, which carries the multiplier the command line named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockUnit {
    Bytes,
    KiB,
    MiB,
    Human,
    Blocks { size: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportOpts {
    pub top: Option<usize>,
    pub max_depth: Option<usize>,
    pub min_bytes: usize,
    pub max_bytes: Option<usize>,
    pub apparent: bool,
    pub by_ext: bool,
    pub flat: bool,
    pub tree_view: bool,
    pub paths_only: bool,
    pub nul_delim: bool,
    pub si: bool,
    pub scan_ms: usize,
    pub sort: SortKey,
    pub summarize: bool,
    pub total: bool,
    pub skip_hl_dups: bool,
    pub block: BlockUnit,
    pub separate_dirs: bool,
    pub inodes: bool,
    pub show_time: bool,
}

impl Default for ReportOpts {
    fn default() -> ReportOpts {
        ReportOpts {
            top: None,
            max_depth: None,
            min_bytes: 0,
            max_bytes: None,
            apparent: false,
            by_ext: false,
            flat: false,
            tree_view: false,
            paths_only: false,
            nul_delim: false,
            si: false,
            scan_ms: 0,
            sort: SortKey::Size,
            summarize: false,
            total: false,
            block: BlockUnit::KiB,
            separate_dirs: false,
            inodes: false,
            show_time: false,
            skip_hl_dups: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExtStat {
    pub ext: String,
    pub bytes: usize,
    pub count: usize,
}

#[inline]
pub fn depth_ok(depth: usize, limit: Option<usize>) -> bool {
    match limit {
        None => true,
        Some(v) => depth <= v,
    }
}

#[inline]
pub fn size_ok(sz: usize, opts: ReportOpts) -> bool {
    sz >= opts.min_bytes
        && (match opts.max_bytes {
            None => true,
            Some(lim) => sz <= lim,
        })
}

#[inline]
pub fn opt_min(limit: Option<usize>, total: usize) -> usize {
    match limit {
        Some(k) => {
            if k < total {
                k
            } else {
                total
            }
        }
        None => total,
    }
}

#[inline]
pub fn opt_zero(limit: Option<usize>) -> bool {
    match limit {
        Some(k) => k == 0,
        None => false,
    }
}

pub fn depth_of(t: &Tree, id: NodeId) -> usize {
    let mut d: usize = 0;
    let mut cur = id;
    while cur != ROOT_ID {
        d += 1;
        cur = t.nodes[cur.raw as usize].parent;
    }
    d
}

pub fn hash_bytes_fnv(raw: &[u8]) -> usize {
    let mut h: usize = 0xCBF2_9CE4_8422_2325;
    for i in 0..raw.len() {
        h = (h ^ raw[i] as usize).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h ^ (h >> 33)
}

pub fn str_eq_bytes(s: &str, raw: &[u8]) -> bool {
    if s.len() != raw.len() {
        return false;
    }
    for i in 0..raw.len() {
        if s.as_bytes()[i] != raw[i] {
            return false;
        }
    }
    true
}

pub fn grow_ext_slots(stats: &[ExtStat], slots: &mut Vec<u32>) {
    let new_cap: usize = if slots.is_empty() {
        64
    } else {
        slots.len() * 2
    };
    let mut ns = vec![0; new_cap];
    let mask = new_cap - 1;
    let mut scratch = Vec::new();
    for i in 0..stats.len() {
        scratch.clear();
        scratch.extend_from_slice(stats[i].ext.as_bytes());
        let mut p = hash_bytes_fnv(&scratch[..]) & mask;
        while ns[p] != 0 {
            p = (p + 1) & mask;
        }
        ns[p] = (i + 1) as u32;
    }
    *slots = ns;
}

pub fn fill_ext_from_slice(raw: &[u8], scratch: &mut Vec<u8>) {
    scratch.clear();
    let mut end = raw.len();
    loop {
        let mut d = end;
        let mut i = end;
        while i > 0 {
            i -= 1;
            if raw[i] == b'.' {
                d = i;
                break;
            }
        }
        if d == 0 || d + 1 >= end {
            break;
        }
        let mut all_digits = true;
        for k in (d + 1)..end {
            if !is_ascii_digit(raw[k]) {
                all_digits = false;
                break;
            }
        }
        if all_digits {
            end = d;
        } else {
            break;
        }
    }
    let mut dot = end;
    let mut j = end;
    while j > 0 {
        j -= 1;
        if raw[j] == b'.' {
            dot = j;
            break;
        }
    }
    if dot == 0 || dot + 1 >= end {
        scratch.extend_from_slice(b"(no ext)");
        return;
    }
    let ext_slice = &raw[dot..end];
    if std::str::from_utf8(ext_slice).is_ok() {
        let take = clamp_utf8_prefix(ext_slice, 256);
        for k in 0..take {
            scratch.push(ascii_lower(ext_slice[k]));
        }
    } else {
        let mut tmp = Vec::with_capacity(ext_slice.len() + 4);
        let _ = push_sanitized_utf8(ext_slice, 256, &mut tmp);
        for k in 0..tmp.len() {
            scratch.push(ascii_lower(tmp[k]));
        }
    }
}

pub fn record_ext_key_bytes(
    stats: &mut Vec<ExtStat>,
    slots: &mut Vec<u32>,
    ext_raw: &[u8],
    sz: usize,
    count: usize,
) {
    if slots.is_empty() || (stats.len() + 1) * 10 >= slots.len() * 7 {
        grow_ext_slots(stats, slots);
    }
    let mask = slots.len() - 1;
    let mut p = hash_bytes_fnv(ext_raw) & mask;
    loop {
        let v = slots[p];
        if v == 0 {
            stats.push(ExtStat {
                ext: from_utf8_lossy(ext_raw),
                bytes: sz,
                count,
            });
            slots[p] = stats.len() as u32;
            return;
        }
        let idx = (v - 1) as usize;
        if str_eq_bytes(&stats[idx].ext, ext_raw) {
            stats[idx].bytes = add_sat(stats[idx].bytes, sz);
            stats[idx].count = add_sat(stats[idx].count, count);
            return;
        }
        p = (p + 1) & mask;
    }
}

pub fn record_ext_bytes(tab: &mut ExtTable, raw_leaf: &[u8], sz: usize) {
    let n = raw_leaf.len();
    let mut i = n;
    let mut all_digits = true;
    let mut all_lower_ascii = true;
    let mut dot = n;
    while i > 0 {
        i -= 1;
        let b = raw_leaf[i];
        if b == b'.' {
            dot = i;
            break;
        }
        if !(48..=57).contains(&b) {
            all_digits = false;
        }
        if (65..=90).contains(&b) || b >= 128 {
            all_lower_ascii = false;
            break;
        }
    }
    if all_lower_ascii {
        if dot == n || dot == 0 || dot + 1 >= n {
            record_ext_key_bytes(&mut tab.stats, &mut tab.slots, b"(no ext)", sz, 1);
            return;
        }
        if !all_digits && (n - dot) <= 256 {
            record_ext_key_bytes(&mut tab.stats, &mut tab.slots, &raw_leaf[dot..n], sz, 1);
            return;
        }
    }
    fill_ext_from_slice(raw_leaf, &mut tab.scratch);
    record_ext_key_bytes(&mut tab.stats, &mut tab.slots, &tab.scratch[..], sz, 1);
}

/// Records the extension of a single-file root using its basename only, so a dot in a parent
/// directory never turns into a bogus extension.
pub fn record_root_ext_bytes(tab: &mut ExtTable, raw_path: &[u8], sz: usize) {
    let (start, end, _) = single_root_bounds(raw_path);
    record_ext_bytes(tab, &raw_path[start..end], sz);
}

pub fn merge_ext_table(dst: &mut ExtTable, src: &ExtTable) {
    for i in 0..src.stats.len() {
        let e = &src.stats[i];
        dst.scratch.clear();
        dst.scratch.extend_from_slice(e.ext.as_bytes());
        record_ext_key_bytes(
            &mut dst.stats,
            &mut dst.slots,
            &dst.scratch[..],
            e.bytes,
            e.count,
        );
    }
}

pub fn finalize_ext_table(tab: ExtTable) -> Vec<ExtStat> {
    let ExtTable { mut stats, .. } = tab;
    stats.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.ext.cmp(&b.ext)));
    stats
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportRow {
    pub handle: EntryHandle,
    pub is_dir: bool,
    pub kind: EntryKind,
    pub dsize: usize,
    pub asize: usize,
    pub items: usize,
    pub depth: u32,
    pub tie_a: u32,
    pub tie_b: u32,
}

#[inline]
pub fn row_sz(r: ReportRow, apparent: bool) -> usize {
    if apparent { r.asize } else { r.dsize }
}

pub trait ReportSource {
    fn root_path(&self) -> String;
    fn root_dsize(&self) -> usize;
    fn root_asize(&self) -> usize;
    fn file_count(&self) -> usize;
    fn symlink_count(&self) -> usize;
    fn dir_count(&self) -> usize;
    fn error_count(&self) -> usize;
    fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering;
    fn push_row_path(&self, r: ReportRow, out: &mut Vec<u8>);
    /// The row's own name as the raw bytes the filesystem holds (never a lossy rendering), so
    /// `--json` can tell a non-UTF-8 name from one that only looks like its replacement.
    fn push_row_name_raw(&self, r: ReportRow, out: &mut Vec<u8>);
    /// The scan root's raw bytes, for the same reason.
    fn push_root_raw(&self, out: &mut Vec<u8>);
    fn top_dirs_and_files(
        &self,
        opts: ReportOpts,
        limit: Option<usize>,
        exact: bool,
        include_hl_dups: bool,
    ) -> (Vec<ReportRow>, Vec<ReportRow>);
    fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat>;
    /// How many rows the uncapped `entries` view would list: a `--top` that is smaller than this
    /// is what `"truncated": true` reports, and this number is `"total_entries"`.
    fn ranked_entry_count(&self, opts: ReportOpts) -> usize;
}

/// Display order: `--sort size` ranks by the current size column, `name` is ascending bytes,
/// and `count` ranks by recursive item count. Name then stable tie-breakers keep it total.
pub fn cmp_rows_ordered<S: ReportSource>(
    src: &S,
    a: ReportRow,
    b: ReportRow,
    apparent: bool,
    sort: SortKey,
) -> Ordering {
    let primary = match sort {
        // Name order compares whole paths, not just the leaf, so equal basenames stay stable by
        // location instead of falling through to a scan-order tie-breaker.
        SortKey::Name => {
            let mut ab = Vec::with_capacity(160);
            let mut bb = Vec::with_capacity(160);
            src.push_row_path(a, &mut ab);
            src.push_row_path(b, &mut bb);
            cmp_byte_slices(&ab[..], &bb[..])
        }
        SortKey::Count => b.items.cmp(&a.items),
        SortKey::Size | SortKey::Apparent => row_sz(b, apparent).cmp(&row_sz(a, apparent)),
    };
    if !matches!(primary, Ordering::Equal) {
        return primary;
    }
    let c = src.cmp_row_names(a, b);
    if !matches!(c, Ordering::Equal) {
        return c;
    }
    if !matches!(sort, SortKey::Name) {
        let mut ab = Vec::with_capacity(160);
        let mut bb = Vec::with_capacity(160);
        src.push_row_path(a, &mut ab);
        src.push_row_path(b, &mut bb);
        let pc = cmp_byte_slices(&ab[..], &bb[..]);
        if !matches!(pc, Ordering::Equal) {
            return pc;
        }
    }
    a.tie_a.cmp(&b.tie_a).then(a.tie_b.cmp(&b.tie_b))
}

pub fn insert_row_top_k<S: ReportSource>(
    src: &S,
    out: &mut Vec<ReportRow>,
    cand: ReportRow,
    limit: usize,
    apparent: bool,
    sort: SortKey,
) {
    let sz = row_sz(cand, apparent);
    if limit > 0 && out.len() == limit {
        let worst = out[limit - 1];
        let wsz = row_sz(worst, apparent);
        if sz < wsz
            || (sz == wsz
                && !matches!(
                    cmp_rows_ordered(src, cand, worst, apparent, sort),
                    Ordering::Less
                ))
        {
            return;
        }
        out[limit - 1] = cand;
    } else {
        out.push(cand);
    }
    let mut pos = out.len() - 1;
    while pos > 0 {
        let prev = out[pos - 1];
        if matches!(
            cmp_rows_ordered(src, cand, prev, apparent, sort),
            Ordering::Less
        ) {
            out[pos] = prev;
            out[pos - 1] = cand;
            pos -= 1;
        } else {
            break;
        }
    }
}

pub fn sort_row_slice_by_path<S: ReportSource>(src: &S, sl: &mut [ReportRow]) {
    let m = sl.len();
    let cap_bytes: usize = if m > 1048576 { 33554432 } else { m * 32 };
    let mut arena = Vec::with_capacity(cap_bytes);
    let mut ties = Vec::with_capacity(m);
    for i in 0..m {
        let off = arena.len();
        src.push_row_path(sl[i], &mut arena);
        let end = arena.len();
        ties.push(TieSortKey {
            pfx: prefix8_be(&arena[off..end]),
            off,
            len: end - off,
            id: i as u32,
        });
    }
    let av = &arena[..];
    sort_tie_keys(&mut ties, &|a: TieSortKey, b: TieSortKey| {
        let pc = cmp_tie_tail(av, a, b);
        if !matches!(pc, Ordering::Equal) {
            return pc;
        }
        let ra = sl[a.id as usize];
        let rb = sl[b.id as usize];
        let nc = src.cmp_row_names(ra, rb);
        if !matches!(nc, Ordering::Equal) {
            nc
        } else {
            ra.tie_a.cmp(&rb.tie_a).then(ra.tie_b.cmp(&rb.tie_b))
        }
    });
    let mut tmp = Vec::with_capacity(m);
    for i in 0..m {
        tmp.push(sl[ties[i].id as usize]);
    }
    sl.copy_from_slice(&tmp);
}

/// Sorts `rows` in `cmp_rows_ordered` order. For `SortKey.Name` and non-`Name` basename tie runs
/// of at least 16 rows, materializes every row's full path once into a contiguous byte arena and
/// sorts an index vector instead of allocating and rebuilding paths on every comparator call.
pub fn sort_rows_ordered<S: ReportSource>(
    src: &S,
    rows: &mut [ReportRow],
    apparent: bool,
    sort: SortKey,
) {
    let n = rows.len();
    if n < 2 {
        return;
    }
    if !matches!(sort, SortKey::Name) {
        if n >= 64 {
            let by_cnt = matches!(sort, SortKey::Count);
            rows.sort_by_key(|r| {
                usize::MAX
                    - (if by_cnt {
                        r.items
                    } else {
                        row_sz(*r, apparent)
                    })
            });
            let mut lo: usize = 0;
            while lo < n {
                let p0: usize = if by_cnt {
                    rows[lo].items
                } else {
                    row_sz(rows[lo], apparent)
                };
                let mut hi = lo + 1;
                while hi < n
                    && (if by_cnt {
                        rows[hi].items
                    } else {
                        row_sz(rows[hi], apparent)
                    }) == p0
                {
                    hi += 1;
                }
                let rlen = hi - lo;
                if rlen > 1 {
                    if rlen >= 16 {
                        let sl0 = &mut rows[lo..hi];
                        sl0.sort_unstable_by(|a, b| src.cmp_row_names(*a, *b));
                        let mut nlo: usize = 0;
                        while nlo < rlen {
                            let mut nhi = nlo + 1;
                            while nhi < rlen
                                && matches!(
                                    src.cmp_row_names(rows[lo + nlo], rows[lo + nhi]),
                                    Ordering::Equal
                                )
                            {
                                nhi += 1;
                            }
                            if nhi - nlo >= 16 {
                                let sub = &mut rows[lo + nlo..lo + nhi];
                                sort_row_slice_by_path(src, sub);
                            } else if nhi - nlo > 1 {
                                let sub = &mut rows[lo + nlo..lo + nhi];
                                sub.sort_unstable_by(|a, b| {
                                    cmp_rows_ordered(src, *a, *b, apparent, sort)
                                });
                            }
                            nlo = nhi;
                        }
                    } else {
                        let sl = &mut rows[lo..hi];
                        sl.sort_unstable_by(|a, b| cmp_rows_ordered(src, *a, *b, apparent, sort));
                    }
                }
                lo = hi;
            }
            return;
        }
        rows.sort_unstable_by(|a, b| cmp_rows_ordered(src, *a, *b, apparent, sort));
        return;
    }
    let all = &mut rows[0..n];
    sort_row_slice_by_path(src, all);
}

pub fn merge_top_rows<S: ReportSource>(
    src: &S,
    a: &[ReportRow],
    b: &[ReportRow],
    limit: Option<usize>,
    apparent: bool,
    sort: SortKey,
) -> Vec<ReportRow> {
    let total = a.len() + b.len();
    let cap = opt_min(limit, total);
    let mut out = Vec::with_capacity(cap);
    let mut ia: usize = 0;
    let mut ib: usize = 0;
    if matches!(sort, SortKey::Name) && !a.is_empty() && !b.is_empty() {
        let mut ab = Vec::with_capacity(160);
        let mut bb = Vec::with_capacity(160);
        let mut ab_idx = a.len();
        let mut bb_idx = b.len();
        while out.len() < cap {
            if ia < a.len() && ib < b.len() {
                if ab_idx != ia {
                    ab.clear();
                    src.push_row_path(a[ia], &mut ab);
                    ab_idx = ia;
                }
                if bb_idx != ib {
                    bb.clear();
                    src.push_row_path(b[ib], &mut bb);
                    bb_idx = ib;
                }
                let ra = a[ia];
                let rb = b[ib];
                let pc = cmp_byte_slices(&ab[..], &bb[..]);
                let ord = if !matches!(pc, Ordering::Equal) {
                    pc
                } else {
                    let nc = src.cmp_row_names(ra, rb);
                    if !matches!(nc, Ordering::Equal) {
                        nc
                    } else {
                        ra.tie_a.cmp(&rb.tie_a).then(ra.tie_b.cmp(&rb.tie_b))
                    }
                };
                if matches!(ord, Ordering::Less) {
                    out.push(ra);
                    ia += 1;
                } else {
                    out.push(rb);
                    ib += 1;
                }
            } else if ia < a.len() {
                out.push(a[ia]);
                ia += 1;
            } else if ib < b.len() {
                out.push(b[ib]);
                ib += 1;
            } else {
                break;
            }
        }
        return out;
    }
    while out.len() < cap {
        if ia < a.len()
            && (ib >= b.len()
                || matches!(
                    cmp_rows_ordered(src, a[ia], b[ib], apparent, sort),
                    Ordering::Less
                ))
        {
            out.push(a[ia]);
            ia += 1;
        } else if ib < b.len() {
            out.push(b[ib]);
            ib += 1;
        } else {
            break;
        }
    }
    out
}

pub fn tree_handle_node(h: EntryHandle) -> NodeId {
    match h {
        EntryHandle::Entry(raw) => NodeId { raw },
        EntryHandle::RootFile => ROOT_ID,
    }
}

pub fn tree_node_row(t: &Tree, id: NodeId, depth: usize) -> ReportRow {
    let n = t.nodes[id.raw as usize];
    let kind = n.flags.kind();
    ReportRow {
        handle: EntryHandle::Entry(id.raw),
        is_dir: matches!(kind, EntryKind::Dir),
        kind,
        dsize: n.dsize,
        asize: n.asize,
        items: t.items_of(id),
        depth: depth as u32,
        tie_a: id.raw,
        tie_b: 0,
    }
}

pub fn collect_top_rows(
    t: &Tree,
    opts: ReportOpts,
    filter: RowFilter,
    limit: Option<usize>,
) -> Vec<ReportRow> {
    collect_top_rows_mode(t, opts, filter, limit, false)
}

/// `exact` turns single-child folding off: every directory keeps its own row and its own byte
/// count, so `-d N`, `--flat`, `--json` and `--paths-only` match GNU `du` row for row.
/// Folding stays on for the interactive/ranked summary view only.
pub fn collect_top_rows_mode(
    t: &Tree,
    opts: ReportOpts,
    filter: RowFilter,
    limit: Option<usize>,
    exact: bool,
) -> Vec<ReportRow> {
    collect_top_rows_ex(t, opts, filter, limit, exact, false)
}

pub fn collect_top_rows_ex(
    t: &Tree,
    opts: ReportOpts,
    filter: RowFilter,
    limit: Option<usize>,
    exact: bool,
    include_hl_dups: bool,
) -> Vec<ReportRow> {
    if opt_zero(limit) {
        return Vec::new();
    }
    if !t.is_dir(ROOT_ID) {
        let rn = t.nodes[0];
        let ok = filter.matches(false)
            && !rn.flags.has(FLAG_DELETED)
            && matches!(rn.flags.exclude(), ExcludeKind::None)
            && size_ok(if opts.apparent { rn.asize } else { rn.dsize }, opts)
            && depth_ok(0, opts.max_depth);
        return if ok {
            vec![tree_node_row(t, ROOT_ID, 0)]
        } else {
            Vec::new()
        };
    }
    let cap: usize = match limit {
        Some(k) if k <= TOP_K_FAST_CAP => k,
        _ => 0,
    };
    // A non-size order needs every row before it can pick the leaders, so skip the top-k heap.
    let bounded = cap > 0 && matches!(opts.sort, SortKey::Size);
    let has_depth = opts.max_depth.is_some();
    let mut rows = if bounded {
        Vec::with_capacity(cap)
    } else {
        Vec::new()
    };
    for i in 1..t.nodes.len() {
        let n = t.nodes[i];
        if n.flags.has(FLAG_DELETED) || !matches!(n.flags.exclude(), ExcludeKind::None) {
            continue;
        }
        let is_d = matches!(n.flags.kind(), EntryKind::Dir);
        if !filter.matches(is_d) {
            continue;
        }
        let sz: usize = if opts.apparent { n.asize } else { n.dsize };
        if !size_ok(sz, opts) {
            continue;
        }
        if !is_d
            && bounded
            && !n.flags.has(FLAG_HARDLINK)
            && rows.len() == cap
            && sz < row_sz(rows[cap - 1], opts.apparent)
        {
            continue;
        }
        let id = NodeId { raw: i as u32 };
        let d = depth_of(t, id);
        if has_depth && !depth_ok(d, opts.max_depth) {
            continue;
        }
        let row = tree_node_row(t, id, d);
        if is_d {
            if !exact {
                // Fold a single-child wrapper away, but keep the surviving row's own bytes/items:
                // the path printed is the child's, so its size must be the child's too.
                if let Some(cid) = t.single_child_dir(id)
                    && depth_ok(d + 1, opts.max_depth)
                    && size_ok(t.bytes_of(cid, opts.apparent), opts)
                {
                    continue;
                }
            }
            if bounded
                && rows.len() == cap
                && row_sz(row, opts.apparent) < row_sz(rows[cap - 1], opts.apparent)
            {
                continue;
            }
        } else if !include_hl_dups && n.flags.has(FLAG_HARDLINK) {
            // Only the inode's one credited path is a row; the other names carry 0 bytes.
            if t.hl.recs[n.aux as usize].first_node != id {
                continue;
            }
        }
        if bounded {
            insert_row_top_k(t, &mut rows, row, cap, opts.apparent, opts.sort);
        } else {
            rows.push(row);
        }
    }
    if !bounded {
        sort_rows_ordered(t, &mut rows, opts.apparent, opts.sort);
        rows.truncate(opt_min(limit, rows.len()));
    }
    rows
}

impl ReportSource for Tree {
    fn root_path(&self) -> String {
        self.root_path.clone()
    }
    fn root_dsize(&self) -> usize {
        self.nodes[0].dsize
    }
    fn root_asize(&self) -> usize {
        self.nodes[0].asize
    }
    fn file_count(&self) -> usize {
        self.file_count
    }
    fn symlink_count(&self) -> usize {
        self.symlink_count
    }
    fn dir_count(&self) -> usize {
        self.dir_count
    }
    fn error_count(&self) -> usize {
        self.error_count
    }
    fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering {
        let na: Node = self.nodes[tree_handle_node(a.handle).raw as usize];
        let nb: Node = self.nodes[tree_handle_node(b.handle).raw as usize];
        self.names
            .cmp_at(na.name_off, na.name_len, nb.name_off, nb.name_len)
    }
    fn push_row_path(&self, r: ReportRow, out: &mut Vec<u8>) {
        self.push_path_into(tree_handle_node(r.handle), out);
    }
    fn push_row_name_raw(&self, r: ReportRow, out: &mut Vec<u8>) {
        let n: Node = self.nodes[tree_handle_node(r.handle).raw as usize];
        self.names.push_into(n.name_off, n.name_len, out);
    }
    fn push_root_raw(&self, out: &mut Vec<u8>) {
        self.push_root_raw_into(out);
    }
    fn top_dirs_and_files(
        &self,
        opts: ReportOpts,
        limit: Option<usize>,
        exact: bool,
        include_hl_dups: bool,
    ) -> (Vec<ReportRow>, Vec<ReportRow>) {
        let dirs = if exact {
            collect_top_rows_mode(self, opts, RowFilter::Dirs, limit, true)
        } else {
            collect_top_rows(self, opts, RowFilter::Dirs, limit)
        };
        let files = if include_hl_dups {
            collect_top_rows_ex(self, opts, RowFilter::Files, limit, exact, true)
        } else if exact {
            collect_top_rows_mode(self, opts, RowFilter::Files, limit, true)
        } else {
            collect_top_rows(self, opts, RowFilter::Files, limit)
        };
        (dirs, files)
    }
    fn ranked_entry_count(&self, opts: ReportOpts) -> usize {
        // `--top 0` hides every row, but `total_entries` names how many rows the view hid, so it
        // is the tree's whole count rather than zero.
        if !self.is_dir(ROOT_ID) {
            let rn: Node = self.nodes[0];
            let ok = !rn.flags.has(FLAG_DELETED)
                && matches!(rn.flags.exclude(), ExcludeKind::None)
                && size_ok(if opts.apparent { rn.asize } else { rn.dsize }, opts)
                && depth_ok(0, opts.max_depth);
            return if ok { 1 } else { 0 };
        }
        let mut n: usize = 0;
        for i in 1..self.nodes.len() {
            let node: Node = self.nodes[i];
            if node.flags.has(FLAG_DELETED) || !matches!(node.flags.exclude(), ExcludeKind::None) {
                continue;
            }
            let id = NodeId { raw: i as u32 };
            let is_d = matches!(node.flags.kind(), EntryKind::Dir);
            let sz: usize = if opts.apparent {
                node.asize
            } else {
                node.dsize
            };
            if !size_ok(sz, opts) {
                continue;
            }
            if !depth_ok(depth_of(self, id), opts.max_depth) {
                continue;
            }
            if !is_d
                && node.flags.has(FLAG_HARDLINK)
                && self.hl.recs[node.aux as usize].first_node != id
            {
                continue;
            }
            n += 1;
        }
        n
    }
    fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat> {
        let mut tab = ExtTable::new();
        {
            let slab_raw = &self.names.bytes[..];
            for i in 0..self.nodes.len() {
                let n: Node = self.nodes[i];
                if n.flags.has(FLAG_DELETED)
                    || matches!(n.flags.kind(), EntryKind::Dir)
                    || !matches!(n.flags.exclude(), ExcludeKind::None)
                {
                    continue;
                }
                if n.flags.has(FLAG_HARDLINK)
                    && self.hl.recs[n.aux as usize].first_node.raw != i as u32
                {
                    continue;
                }
                let fo = n.name_off.raw as usize;
                let raw = &slab_raw[fo..(fo + n.name_len as usize)];
                let sz: usize = if opts.apparent { n.asize } else { n.dsize };
                if i == 0 {
                    record_root_ext_bytes(&mut tab, raw, sz);
                } else {
                    record_ext_bytes(&mut tab, raw, sz);
                }
            }
        }
        finalize_ext_table(tab)
    }
}

pub fn push_sum_root_raw(rep: &SummaryReport, out: &mut Vec<u8>) {
    if !rep.root_raw.is_empty() {
        out.extend_from_slice(&rep.root_raw[..]);
    } else {
        out.extend_from_slice(rep.root_path.as_bytes());
    }
}

pub fn push_sum_dir_path(rep: &SummaryReport, dir_tk: u32, out: &mut Vec<u8>) {
    push_sum_root_raw(rep, out);
    if dir_tk == 0 || dir_tk as usize >= rep.dirs.len() {
        return;
    }
    push_path_sep_if_needed(out);
    push_sum_rel_path(&rep.dirs, &rep.names, dir_tk, out);
}

pub fn sum_file_at(rep: &SummaryReport, idx: usize) -> SumTopFile {
    if idx < rep.top_files.len() {
        rep.top_files[idx]
    } else {
        rep.hl_dup_files[idx - rep.top_files.len()]
    }
}

pub fn sum_row_name(rep: &SummaryReport, raw: u32, is_dir: bool) -> (NameOff, u16) {
    if is_dir {
        let d = rep.dirs[raw as usize];
        (d.name_off, d.name_len)
    } else {
        let f = sum_file_at(rep, raw as usize);
        (f.name_off, f.name_len)
    }
}

impl ReportSource for SummaryReport {
    fn root_path(&self) -> String {
        self.root_path.clone()
    }
    fn root_dsize(&self) -> usize {
        self.root_dsize
    }
    fn root_asize(&self) -> usize {
        self.root_asize
    }
    fn file_count(&self) -> usize {
        self.file_count
    }
    fn symlink_count(&self) -> usize {
        self.symlink_count
    }
    fn dir_count(&self) -> usize {
        self.dir_count
    }
    fn error_count(&self) -> usize {
        self.error_count
    }
    fn cmp_row_names(&self, a: ReportRow, b: ReportRow) -> Ordering {
        match (a.handle, b.handle) {
            (EntryHandle::Entry(ra), EntryHandle::Entry(rb)) => {
                let (ao, al) = sum_row_name(self, ra, a.is_dir);
                let (bo, bl) = sum_row_name(self, rb, b.is_dir);
                self.names.cmp_at(ao, al, bo, bl)
            }
            (ha, hb) => ha.cmp(&hb),
        }
    }
    fn push_row_path(&self, r: ReportRow, out: &mut Vec<u8>) {
        match r.handle {
            EntryHandle::RootFile => {
                push_sum_root_raw(self, out);
            }
            EntryHandle::Entry(raw) => {
                if r.is_dir {
                    push_sum_dir_path(self, raw, out);
                    return;
                }
                let f = sum_file_at(self, raw as usize);
                push_sum_dir_path(self, f.parent_ticket, out);
                push_path_sep_if_needed(out);
                self.names.push_into(f.name_off, f.name_len, out);
            }
        }
    }
    fn push_row_name_raw(&self, r: ReportRow, out: &mut Vec<u8>) {
        match r.handle {
            EntryHandle::RootFile => {
                push_sum_root_raw(self, out);
            }
            EntryHandle::Entry(raw) => {
                let (no, nl) = sum_row_name(self, raw, r.is_dir);
                self.names.push_into(no, nl, out);
            }
        }
    }
    fn push_root_raw(&self, out: &mut Vec<u8>) {
        push_sum_root_raw(self, out);
    }
    fn top_dirs_and_files(
        &self,
        opts: ReportOpts,
        limit: Option<usize>,
        exact: bool,
        include_hl_dups: bool,
    ) -> (Vec<ReportRow>, Vec<ReportRow>) {
        if opt_zero(limit) {
            return (Vec::new(), Vec::new());
        }
        if !self.root_is_dir {
            let ok = self.excluded_count == 0
                && size_ok(
                    if opts.apparent {
                        self.root_asize
                    } else {
                        self.root_dsize
                    },
                    opts,
                )
                && depth_ok(0, opts.max_depth);
            return (
                Vec::new(),
                if ok {
                    vec![ReportRow {
                        handle: EntryHandle::RootFile,
                        is_dir: false,
                        kind: self.root_kind,
                        dsize: self.root_dsize,
                        asize: self.root_asize,
                        items: 1,
                        depth: 0,
                        tie_a: 0,
                        tie_b: 0,
                    }]
                } else {
                    Vec::new()
                },
            );
        }
        let mut d_rows: Vec<ReportRow> = Vec::new();
        let cap = limit.unwrap_or(0);
        let bounded = cap > 0 && cap <= TOP_K_FAST_CAP && matches!(opts.sort, SortKey::Size);
        if self.dirs.len() > 1 {
            if bounded {
                d_rows.reserve(cap);
            }
            for tk in 1..self.dirs.len() {
                let d: SumDir = self.dirs[tk];
                if !d.present {
                    continue;
                }
                let sz: usize = if opts.apparent { d.asize } else { d.dsize };
                if !size_ok(sz, opts) || !depth_ok(d.depth as usize, opts.max_depth) {
                    continue;
                }
                if !exact {
                    let c_tk = d.only_child_ticket as usize;
                    if c_tk > 0 && c_tk < self.dirs.len() && self.dirs[c_tk].present {
                        let cd: SumDir = self.dirs[c_tk];
                        if depth_ok(cd.depth as usize, opts.max_depth)
                            && size_ok(if opts.apparent { cd.asize } else { cd.dsize }, opts)
                        {
                            continue;
                        }
                    }
                }
                if bounded && d_rows.len() == cap && sz < row_sz(d_rows[cap - 1], opts.apparent) {
                    continue;
                }
                let row = ReportRow {
                    handle: EntryHandle::Entry(tk as u32),
                    is_dir: true,
                    kind: EntryKind::Dir,
                    dsize: d.dsize,
                    asize: d.asize,
                    items: d.items,
                    depth: d.depth,
                    tie_a: d.parent_ticket,
                    tie_b: d.entry_ord,
                };
                if bounded {
                    insert_row_top_k(self, &mut d_rows, row, cap, opts.apparent, opts.sort);
                } else {
                    d_rows.push(row);
                }
            }
        }
        if !bounded {
            sort_rows_ordered(self, &mut d_rows, opts.apparent, opts.sort);
            d_rows.truncate(opt_min(limit, d_rows.len()));
        }
        // A name/count order ranks every file before truncating; taking the first `cap` rows of
        // the size-sorted list here would silently drop the smallest names.
        let need_resort = !matches!(opts.sort, SortKey::Size)
            || (include_hl_dups && !self.hl_dup_files.is_empty());
        let nf: usize = if need_resort {
            self.top_files.len()
        } else if cap > 0 && self.top_files.len() > cap {
            cap
        } else {
            self.top_files.len()
        };
        let mut f_rows = Vec::with_capacity(
            nf + (if include_hl_dups {
                self.hl_dup_files.len()
            } else {
                0
            }),
        );
        for i in 0..nf {
            let f: SumTopFile = self.top_files[i];
            f_rows.push(ReportRow {
                handle: EntryHandle::Entry(i as u32),
                is_dir: false,
                kind: f.kind,
                dsize: f.dsize,
                asize: f.asize,
                items: 1,
                depth: f.depth,
                tie_a: f.parent_ticket,
                tie_b: f.entry_ord,
            });
        }
        if include_hl_dups {
            let base = self.top_files.len();
            for j in 0..self.hl_dup_files.len() {
                let f: SumTopFile = self.hl_dup_files[j];
                let sz: usize = if opts.apparent { f.asize } else { f.dsize };
                if !size_ok(sz, opts) || !depth_ok(f.depth as usize, opts.max_depth) {
                    continue;
                }
                f_rows.push(ReportRow {
                    handle: EntryHandle::Entry((base + j) as u32),
                    is_dir: false,
                    kind: f.kind,
                    dsize: f.dsize,
                    asize: f.asize,
                    items: 1,
                    depth: f.depth,
                    tie_a: f.parent_ticket,
                    tie_b: f.entry_ord,
                });
            }
        }
        if need_resort {
            sort_rows_ordered(self, &mut f_rows, opts.apparent, opts.sort);
            f_rows.truncate(opt_min(limit, f_rows.len()));
        }
        (d_rows, f_rows)
    }
    fn ranked_entry_count(&self, opts: ReportOpts) -> usize {
        if !self.root_is_dir {
            let ok = self.excluded_count == 0
                && size_ok(
                    if opts.apparent {
                        self.root_asize
                    } else {
                        self.root_dsize
                    },
                    opts,
                )
                && depth_ok(0, opts.max_depth);
            return if ok { 1 } else { 0 };
        }
        let mut d_n: usize = 0;
        if self.root_is_dir {
            for tk in 1..self.dirs.len() {
                let d: SumDir = self.dirs[tk];
                if !d.present {
                    continue;
                }
                let sz: usize = if opts.apparent { d.asize } else { d.dsize };
                if !size_ok(sz, opts) || !depth_ok(d.depth as usize, opts.max_depth) {
                    continue;
                }
                d_n += 1;
            }
        }
        d_n + self.file_rows
    }
    fn by_ext(&self, opts: ReportOpts) -> Vec<ExtStat> {
        let _ = opts.apparent;
        self.exts.clone()
    }
}

pub fn push_row_prefix_with(
    out: &mut Vec<u8>,
    sz: usize,
    total: usize,
    si: bool,
    sbuf: &mut Vec<u8>,
) {
    sbuf.clear();
    push_bytes_human(sbuf, sz, si);
    let slen = sbuf.len();
    if slen < 10 {
        out.extend_from_slice(&b"          "[..(10 - slen)]);
    }
    out.extend_from_slice(&sbuf[..]);
    out.extend_from_slice(b"  ");
    push_pct(out, sz, total);
    out.extend_from_slice(b"  [");
    push_bar(
        out,
        if sz == 0 {
            0
        } else {
            scale_ratio(sz, total, 1000, false)
        },
        12,
    );
    out.extend_from_slice(b"]  ");
}

pub fn push_row_prefix(out: &mut Vec<u8>, sz: usize, total: usize, si: bool) {
    let mut sbuf = Vec::with_capacity(16);
    push_row_prefix_with(out, sz, total, si, &mut sbuf);
}

pub fn push_human_header<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Vec<u8>) {
    let dsize = src.root_dsize();
    let asize = src.root_asize();
    out.extend_from_slice(b"hdu: ");
    push_human_str(&src.root_path(), out);
    out.extend_from_slice(b"  total=");
    if opts.apparent {
        push_bytes_human(out, asize, opts.si);
        out.extend_from_slice(b" (apparent; disk=");
        push_bytes_human(out, dsize, opts.si);
    } else {
        push_bytes_human(out, dsize, opts.si);
        out.extend_from_slice(b" (disk; apparent=");
        push_bytes_human(out, asize, opts.si);
    }
    out.extend_from_slice(b")  files=");
    push_u64(out, src.file_count());
    let syms = src.symlink_count();
    if syms > 0 {
        out.extend_from_slice(b" symlinks=");
        push_u64(out, syms);
    }
    out.extend_from_slice(b" dirs=");
    push_u64(out, src.dir_count());
    out.extend_from_slice(b" errors=");
    push_u64(out, src.error_count());
    out.extend_from_slice(b" scan=");
    push_u64(out, opts.scan_ms);
    out.extend_from_slice(b"ms\n");
}

pub fn push_ranked_src_rows<S: ReportSource>(
    src: &S,
    rows: &[ReportRow],
    limit: usize,
    total: usize,
    opts: ReportOpts,
    out: &mut Vec<u8>,
) {
    let n: usize = if rows.len() < limit {
        rows.len()
    } else {
        limit
    };
    let mut pbuf = Vec::with_capacity(128);
    for i in 0..n {
        let r = rows[i];
        push_row_prefix(out, row_sz(r, opts.apparent), total, opts.si);
        pbuf.clear();
        src.push_row_path(r, &mut pbuf);
        push_human_sanitized(&pbuf[..], usize::MAX, out);
        if r.is_dir {
            out.push(dir_trail_sep(os::target_os()));
            out.extend_from_slice(b" (");
            push_u64(out, r.items);
            out.push(b')');
        }
        out.push(b'\n');
    }
}

pub fn push_by_ext_human(
    exts: &[ExtStat],
    limit: usize,
    total: usize,
    opts: ReportOpts,
    out: &mut Vec<u8>,
) {
    if limit == 0 {
        return;
    }
    out.extend_from_slice(b"\nBy extension:\n");
    let mut emitted: usize = 0;
    for i in 0..exts.len() {
        let e = &exts[i];
        if !size_ok(e.bytes, opts) {
            continue;
        }
        push_pad_left(out, &format_bytes_str(e.bytes, opts.si), 10);
        out.extend_from_slice(b"  ");
        push_pct(out, e.bytes, total);
        out.extend_from_slice(b"  ");
        push_pad_left(out, &format!("{}", e.count), 7);
        out.extend_from_slice(b"  ");
        push_human_str(&e.ext, out);
        out.push(b'\n');
        emitted += 1;
        if emitted == limit {
            break;
        }
    }
}

/// Pre-order walk over a tree view's rows: siblings largest first, a directory's children pushed
/// as soon as it is yielded, and `--top` / `--max-depth` / `--min-bytes` honored. The in-memory
/// and streaming renderers both drive this one state machine, so they cannot drift.
#[derive(Debug)]
pub struct TreeWalk {
    pub stack: Vec<NodeId>,
    pub depths: Vec<usize>,
    pub shown: usize,
}

impl TreeWalk {
    pub fn new() -> TreeWalk {
        TreeWalk {
            stack: vec![ROOT_ID],
            depths: vec![0],
            shown: 0,
        }
    }
}

pub fn tree_walk_next_with(
    t: &Tree,
    opts: ReportOpts,
    w: &mut TreeWalk,
    kids: &mut Vec<NodeId>,
) -> Option<(NodeId, usize)> {
    let key = if opts.apparent {
        SortKey::Apparent
    } else {
        SortKey::Size
    };
    while !w.stack.is_empty() {
        if !(match opts.top {
            None => true,
            Some(lim) => w.shown < lim,
        }) {
            return None;
        }
        let cid = match w.stack.pop() {
            Some(v) => v,
            None => {
                return None;
            }
        };
        let d = w.depths.pop().unwrap_or_default();
        let nd = t.nodes[cid.raw as usize];
        if nd.flags.has(FLAG_DELETED) {
            continue;
        }
        let sz: usize = if opts.apparent { nd.asize } else { nd.dsize };
        if d > 0 && !size_ok(sz, opts) {
            continue;
        }
        w.shown += 1;
        if matches!(nd.flags.kind(), EntryKind::Dir) && depth_ok(d + 1, opts.max_depth) {
            let dm = t.dirs[nd.aux as usize];
            let cs = dm.child_start as usize;
            let cl = dm.child_len as usize;
            kids.clear();
            kids.reserve(cl);
            for i in cs..(cs + cl) {
                let kid = t.children[i];
                if matches!(t.nodes[kid.raw as usize].flags.exclude(), ExcludeKind::None) {
                    kids.push(kid);
                }
            }
            if kids.len() > 1 {
                t.sort_ids(kids, key, SortOrder::Desc, false);
            }
            let mut k = kids.len();
            while k > 0 {
                k -= 1;
                w.stack.push(kids[k]);
                w.depths.push(d + 1);
            }
        }
        return Some((cid, d));
    }
    None
}

/// One `--tree` row into `out`: the size prefix, the depth's indent, the name (root path at
/// depth 0) and a directory's trailing `/`.
#[inline(always)]
pub fn push_tree_line(
    t: &Tree,
    nb: &[u8],
    psep: u8,
    opts: ReportOpts,
    total: usize,
    id: NodeId,
    d: usize,
    sbuf: &mut Vec<u8>,
    pfx: &mut Vec<u8>,
    prev_sz: &mut usize,
    out: &mut Vec<u8>,
) {
    let nd = t.nodes[id.raw as usize];
    let sz: usize = if opts.apparent { nd.asize } else { nd.dsize };
    if pfx.is_empty() || sz != *prev_sz {
        pfx.clear();
        push_row_prefix_with(pfx, sz, total, opts.si, sbuf);
        *prev_sz = sz;
    }
    out.extend_from_slice(&pfx[..]);
    if d <= 8 {
        out.extend_from_slice(&b"                "[..(d * 2)]);
    } else {
        for _k in 0..d {
            out.extend_from_slice(b"  ");
        }
    }
    if d == 0 {
        push_human_str(&t.root_path, out);
    } else {
        let no = nd.name_off.raw as usize;
        push_human_sanitized(&nb[no..(no + nd.name_len as usize)], usize::MAX, out);
    }
    if d > 0 && matches!(nd.flags.kind(), EntryKind::Dir) {
        out.push(psep);
    }
    out.push(b'\n');
}

pub fn render_tree_lines(t: &Tree, opts: ReportOpts, total: usize, out: &mut Vec<u8>) {
    let mut w = TreeWalk::new();
    let mut kids: Vec<NodeId> = Vec::new();
    let mut prev_sz: usize = 0;
    let mut sbuf = Vec::with_capacity(16);
    let mut pfx = Vec::with_capacity(48);
    let nb = &t.names.bytes[..];
    let psep = dir_trail_sep(os::target_os());
    while let Some((cid, d)) = tree_walk_next_with(t, opts, &mut w, &mut kids) {
        push_tree_line(
            t,
            nb,
            psep,
            opts,
            total,
            cid,
            d,
            &mut sbuf,
            &mut pfx,
            &mut prev_sz,
            out,
        );
    }
}

/// `--tree` written as it is walked: a 200k-row tree is megabytes of text, and none of it has to
/// be held once it is on stdout.
pub fn render_tree_stream(
    t: &Tree,
    opts: ReportOpts,
    ob: &mut StdoutWriter,
) -> Result<(), sys::IoError> {
    let total = t.bytes_of(ROOT_ID, opts.apparent);
    let mut batch = Vec::with_capacity(66048);
    push_human_header(t, opts, &mut batch);
    batch.push(10);
    let mut w = TreeWalk::new();
    let mut kids: Vec<NodeId> = Vec::new();
    let mut prev_sz: usize = 0;
    let mut sbuf = Vec::with_capacity(16);
    let mut pfx = Vec::with_capacity(48);
    let nb = &t.names.bytes[..];
    let psep = dir_trail_sep(os::target_os());
    while let Some((cid, d)) = tree_walk_next_with(t, opts, &mut w, &mut kids) {
        push_tree_line(
            t,
            nb,
            psep,
            opts,
            total,
            cid,
            d,
            &mut sbuf,
            &mut pfx,
            &mut prev_sz,
            &mut batch,
        );
        if batch.len() >= 65536 {
            ob.write_bytes(&batch[..])?;
            batch.clear();
        }
    }
    if opts.by_ext {
        push_by_ext_human(
            &t.by_ext(opts),
            opts.top.unwrap_or(20),
            total,
            opts,
            &mut batch,
        );
    }
    if !batch.is_empty() {
        ob.write_bytes(&batch[..])?;
    }
    Ok(())
}

pub fn render_human_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Vec<u8>) {
    let total: usize = if opts.apparent {
        src.root_asize()
    } else {
        src.root_dsize()
    };
    push_human_header(src, opts, out);
    let limit = opts.top.unwrap_or(20);
    if opts.by_ext
        && !opts.flat
        && !opts.tree_view
        && opts.top.is_none()
        && opts.max_depth.is_none()
        && opts.min_bytes == 0
        && opts.max_bytes.is_none()
    {
        // `--by-ext` alone is the extension view: the two ranked sections would push the table off
        // the first screen, which is exactly what `bdu --by-ext . | head` must show.
        push_by_ext_human(&src.by_ext(opts), limit, total, opts, out);
        return;
    }
    let exact = opts.flat || opts.paths_only || opts.max_depth.is_some();
    let (dirs, files) = src.top_dirs_and_files(opts, Some(limit), exact, opts.flat);
    if opts.flat {
        let rows = merge_top_rows(src, &dirs, &files, Some(limit), opts.apparent, opts.sort);
        if !rows.is_empty() {
            out.extend_from_slice(b"\nTop entries:\n");
            push_ranked_src_rows(src, &rows, limit, total, opts, out);
        }
    } else {
        if !dirs.is_empty() {
            out.extend_from_slice(b"\nLargest directories:\n");
            push_ranked_src_rows(src, &dirs, limit, total, opts, out);
        }
        // Symlinks are their own section: a symlink-only root must never print an empty
        // "Largest files:" header (its lstat size is usually 0 disk blocks).
        let mut real_files: Vec<ReportRow> = Vec::new();
        let mut sym_files: Vec<ReportRow> = Vec::new();
        for i in 0..files.len() {
            if matches!(files[i].kind, EntryKind::Symlink) {
                sym_files.push(files[i]);
            } else {
                real_files.push(files[i]);
            }
        }
        if !real_files.is_empty() {
            out.extend_from_slice(b"\nLargest files:\n");
            push_ranked_src_rows(src, &real_files, limit, total, opts, out);
        }
        if !sym_files.is_empty() {
            out.extend_from_slice(b"\nLargest symlinks:\n");
            push_ranked_src_rows(src, &sym_files, limit, total, opts, out);
        }
    }
    if opts.by_ext {
        push_by_ext_human(&src.by_ext(opts), limit, total, opts, out);
    }
}

pub fn render_paths_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Vec<u8>) {
    let (dirs, files) = src.top_dirs_and_files(opts, opts.top, true, true);
    let all = merge_top_rows(src, &dirs, &files, opts.top, opts.apparent, opts.sort);
    let take = opt_min(opts.top, all.len());
    let sep: u8 = if opts.nul_delim { 0 } else { b'\n' };
    for i in 0..take {
        src.push_row_path(all[i], out);
        out.push(sep);
    }
}

pub fn kind_str(k: EntryKind) -> String {
    match k {
        EntryKind::File => "file".to_string(),
        EntryKind::Dir => "dir".to_string(),
        EntryKind::Symlink => "symlink".to_string(),
        EntryKind::Other => "other".to_string(),
    }
}

/// The bytes `--json` cannot carry in its `"path"`/`"name"` strings, written as the
/// `*_raw_hex` field that keeps the entry identifiable and the document valid RFC 8259.
pub fn push_raw_hex_field(out: &mut Vec<u8>, key: &str, raw: &[u8]) {
    if std::str::from_utf8(raw).is_ok() {
        return;
    }
    out.extend_from_slice(b",\"");
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(b"\":");
    push_hex_quoted(out, raw);
}

pub fn push_json_src_rows<S: ReportSource>(
    src: &S,
    rows: &[ReportRow],
    limit: Option<usize>,
    total: usize,
    apparent: bool,
    path_buf: &mut Vec<u8>,
    name_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
) {
    out.push(b'[');
    // .None is the whole list (`--tree` without a `--top`), so no row is dropped silently.
    let n_emit: usize = match limit {
        Some(k) => {
            if rows.len() < k {
                rows.len()
            } else {
                k
            }
        }
        None => rows.len(),
    };
    for i in 0..n_emit {
        if i > 0 {
            out.push(b',');
        }
        let r = rows[i];
        let sz = row_sz(r, apparent);
        let pct_x100 = scale_ratio(sz, total, 10000, true);
        path_buf.clear();
        src.push_row_path(r, path_buf);
        out.extend_from_slice(b"{\"path\":");
        push_json_bytes(out, &path_buf[..]);
        push_raw_hex_field(out, "path_raw_hex", &path_buf[..]);
        name_buf.clear();
        src.push_row_name_raw(r, name_buf);
        out.extend_from_slice(b",\"name\":");
        push_json_bytes(out, &name_buf[..]);
        push_raw_hex_field(out, "name_raw_hex", &name_buf[..]);
        push_kv_str(out, "kind", &kind_str(r.kind));
        push_kv_u64(out, "bytes", sz);
        push_kv_u64(out, "disk_bytes", r.dsize);
        push_kv_u64(out, "apparent_bytes", r.asize);
        out.extend_from_slice(b",\"share_pct\":");
        push_u64(out, pct_x100 / 100);
        out.push(b'.');
        let rem = pct_x100 % 100;
        if rem < 10 {
            out.push(b'0');
        }
        push_u64(out, rem);
        push_kv_u64(out, "items", r.items);
        push_kv_u64(out, "depth", r.depth as usize);
        out.push(b'}');
    }
    out.push(b']');
}

pub fn render_json_src<S: ReportSource>(src: &S, opts: ReportOpts, out: &mut Vec<u8>) {
    let total: usize = if opts.apparent {
        src.root_asize()
    } else {
        src.root_dsize()
    };
    // `--tree` promises the whole tree, so its JSON is uncapped unless `--top` names a cap;
    // every other JSON view keeps the documented default of 20 rows.
    let limit: Option<usize> = match opts.top {
        Some(k) => Some(k),
        None => {
            if opts.tree_view {
                None
            } else {
                Some(20)
            }
        }
    };
    let (top_dirs, top_files) = src.top_dirs_and_files(opts, limit, true, false);
    let entries = merge_top_rows(src, &top_dirs, &top_files, limit, opts.apparent, opts.sort);
    let rp = src.root_path();
    let mut path_buf = Vec::with_capacity(rp.len() + 64);
    let mut name_buf = Vec::with_capacity(96);
    let mut root_buf = Vec::with_capacity(rp.len() + 8);
    src.push_root_raw(&mut root_buf);
    out.extend_from_slice(b"{\"root\":");
    json::push_str_bytes(out, rp.as_bytes());
    push_raw_hex_field(out, "root_raw_hex", &root_buf[..]);
    push_kv_u64(out, "total_bytes", total);
    push_kv_u64(out, "disk_bytes", src.root_dsize());
    push_kv_u64(out, "apparent_bytes", src.root_asize());
    push_kv_u64(out, "file_count", src.file_count());
    push_kv_u64(out, "symlink_count", src.symlink_count());
    push_kv_u64(out, "dir_count", src.dir_count());
    push_kv_u64(out, "error_count", src.error_count());
    push_kv_u64(out, "scan_ms", opts.scan_ms);
    out.extend_from_slice(b",\"top_dirs\":");
    push_json_src_rows(
        src,
        &top_dirs,
        limit,
        total,
        opts.apparent,
        &mut path_buf,
        &mut name_buf,
        out,
    );
    out.extend_from_slice(b",\"top_files\":");
    push_json_src_rows(
        src,
        &top_files,
        limit,
        total,
        opts.apparent,
        &mut path_buf,
        &mut name_buf,
        out,
    );
    out.extend_from_slice(b",\"entries\":");
    push_json_src_rows(
        src,
        &entries,
        limit,
        total,
        opts.apparent,
        &mut path_buf,
        &mut name_buf,
        out,
    );
    // A `--top` that hides rows must say so, and name how many there were: a script reading
    // `entries` otherwise cannot tell a complete list from the first twenty of a million.
    let total_entries = src.ranked_entry_count(opts);
    push_kv_u64(out, "total_entries", total_entries);
    if total_entries > entries.len() {
        out.extend_from_slice(b",\"truncated\":true");
    }
    if opts.by_ext {
        out.extend_from_slice(b",\"by_ext\":[");
        if !opt_zero(limit) {
            let exts = src.by_ext(opts);
            let mut emitted: usize = 0;
            for i in 0..exts.len() {
                let e = &exts[i];
                if !size_ok(e.bytes, opts) {
                    continue;
                }
                if emitted > 0 {
                    out.push(b',');
                }
                emitted += 1;
                out.extend_from_slice(b"{\"ext\":");
                json::push_str_bytes(out, e.ext.as_bytes());
                out.extend_from_slice(b",\"bytes\":");
                push_u64(out, e.bytes);
                out.extend_from_slice(b",\"count\":");
                push_u64(out, e.count);
                out.push(b'}');
                if match limit {
                    Some(k) => emitted == k,
                    None => false,
                } {
                    break;
                }
            }
        }
        out.push(b']');
    }
    out.extend_from_slice(b"}\n");
}

/// `--json`'s answer when the scan root itself cannot be opened: the same document shape, zero
/// counts and an `"error"` naming the failure, so a script that parses stdout always gets JSON
/// (the non-zero exit is what says the scan failed).
pub fn render_json_root_error(root: &str, message: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(b"{\"root\":");
    json::push_str_bytes(out, root.as_bytes());
    out.extend_from_slice(b",\"error\":");
    json::push_str_bytes(out, message.as_bytes());
    out.extend_from_slice(b",\"total_bytes\":0,\"disk_bytes\":0,\"apparent_bytes\":0,\"file_count\":0,\"symlink_count\":0");
    out.extend_from_slice(b",\"dir_count\":0,\"error_count\":1,\"scan_ms\":0");
    out.extend_from_slice(
        b",\"top_dirs\":[],\"top_files\":[],\"entries\":[],\"total_entries\":0}\n",
    );
}

pub fn render_human(t: &Tree, opts: ReportOpts, out: &mut Vec<u8>) {
    if opts.tree_view {
        let total = t.bytes_of(ROOT_ID, opts.apparent);
        push_human_header(t, opts, out);
        out.push(b'\n');
        render_tree_lines(t, opts, total, out);
        if opts.by_ext {
            push_by_ext_human(&t.by_ext(opts), opts.top.unwrap_or(20), total, opts, out);
        }
        return;
    }
    render_human_src(t, opts, out);
}

/// Whether `id` is a `--paths-only` row: visible, unfiltered, big enough and shallow enough.
/// Every directory keeps its own row (`exact` semantics) and every hardlinked name appears.
pub fn path_row_ok(t: &Tree, id: NodeId, opts: ReportOpts, d: usize) -> bool {
    let n = t.nodes[id.raw as usize];
    if n.flags.has(FLAG_DELETED) || !matches!(n.flags.exclude(), ExcludeKind::None) {
        return false;
    }
    let sz: usize = if opts.apparent { n.asize } else { n.dsize };
    if !size_ok(sz, opts) {
        return false;
    }
    depth_ok(d, opts.max_depth)
}

pub const TIE_ARENA_CAP: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathSortKey {
    pub primary: usize,
    pub name_pfx: usize,
    pub name_off: u32,
    pub name_len: u16,
    pub id: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TieSortKey {
    pub pfx: usize,
    pub off: usize,
    pub len: usize,
    pub id: u32,
}

#[inline(always)]
pub fn cmp_path_key_tail(nb: &[u8], a: PathSortKey, b: PathSortKey) -> Ordering {
    if a.name_len <= 8 && b.name_len <= 8 {
        return a.name_len.cmp(&b.name_len);
    }
    if a.name_len <= 8 {
        return Ordering::Less;
    }
    if b.name_len <= 8 {
        return Ordering::Greater;
    }
    let ao = a.name_off as usize + 8;
    let bo = b.name_off as usize + 8;
    cmp_byte_slices(
        &nb[ao..(ao + a.name_len as usize - 8)],
        &nb[bo..(bo + b.name_len as usize - 8)],
    )
}

#[inline(always)]
pub fn cmp_tie_tail(av: &[u8], a: TieSortKey, b: TieSortKey) -> Ordering {
    if a.len > 8 && b.len > 8 {
        cmp_byte_slices(
            &av[(a.off + 8)..(a.off + a.len)],
            &av[(b.off + 8)..(b.off + b.len)],
        )
    } else {
        a.len.cmp(&b.len)
    }
}

pub fn sort_tie_keys(
    ties: &mut [TieSortKey],
    cmp_tail: &impl Fn(TieSortKey, TieSortKey) -> Ordering,
) {
    let n = ties.len();
    if n < 2 {
        return;
    }
    if n >= 64 {
        ties.sort_by_key(|k| k.pfx);
        let mut lo: usize = 0;
        while lo < n {
            let p0 = ties[lo].pfx;
            let mut hi = lo + 1;
            while hi < n && ties[hi].pfx == p0 {
                hi += 1;
            }
            if hi - lo > 1 {
                let sl = &mut ties[lo..hi];
                sl.sort_unstable_by(|a, b| cmp_tail(*a, *b));
            }
            lo = hi;
        }
        return;
    }
    ties.sort_unstable_by(|a, b| {
        if a.pfx != b.pfx {
            if a.pfx < b.pfx {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        } else {
            cmp_tail(*a, *b)
        }
    });
}

#[inline]
pub fn push_rel_path_fast(
    t: &Tree,
    nodes: &[Node],
    nb: &[u8],
    psep: u8,
    id: NodeId,
    stack: &mut [u32; 64],
    out: &mut Vec<u8>,
) {
    if id == ROOT_ID {
        return;
    }
    let nd = nodes[id.raw as usize];
    if nd.parent == ROOT_ID {
        let no = nd.name_off.raw as usize;
        out.extend_from_slice(&nb[no..(no + nd.name_len as usize)]);
        return;
    }
    let mut d: usize = 0;
    let mut cur = id;
    while cur != ROOT_ID && d < 64 {
        stack[d] = cur.raw;
        d += 1;
        cur = nodes[cur.raw as usize].parent;
    }
    if cur != ROOT_ID {
        t.push_rel_path_into(id, out);
        return;
    }
    while d > 0 {
        d -= 1;
        let cn = nodes[stack[d] as usize];
        let no = cn.name_off.raw as usize;
        out.extend_from_slice(&nb[no..(no + cn.name_len as usize)]);
        if d > 0 {
            out.push(psep);
        }
    }
}

pub fn sort_tie_run_pairwise(
    t: &Tree,
    keys: &[PathSortKey],
    lo: usize,
    hi: usize,
    ids: &mut [NodeId],
) {
    for i in lo..hi {
        ids[i] = NodeId { raw: keys[i].id };
    }
    let mut pa = Vec::new();
    let mut pb = Vec::new();
    let sub = &mut ids[lo..hi];
    sub.sort_unstable_by(|a, b| {
        if a.raw == b.raw {
            return Ordering::Equal;
        }
        pa.clear();
        pb.clear();
        t.push_rel_path_into(*a, &mut pa);
        t.push_rel_path_into(*b, &mut pb);
        let pc = cmp_byte_slices(&pa[..], &pb[..]);
        if !matches!(pc, Ordering::Equal) {
            pc
        } else {
            a.raw.cmp(&b.raw)
        }
    });
}

pub fn sort_path_ids_ordered(t: &Tree, ids: &mut [NodeId], apparent: bool, sort: SortKey) {
    sort_path_ids_ordered_capped(t, ids, apparent, sort, TIE_ARENA_CAP);
}

pub fn sort_path_ids_ordered_capped(
    t: &Tree,
    ids: &mut [NodeId],
    apparent: bool,
    sort: SortKey,
    tie_cap: usize,
) {
    let n = ids.len();
    if n < 2 {
        return;
    }
    if !matches!(sort, SortKey::Name) {
        let by_count = matches!(sort, SortKey::Count);
        let mut keys = Vec::with_capacity(n);
        let nb = &t.names.bytes[..];
        let nodes = &t.nodes[..];
        let mut pri_sorted = true;
        let mut prev_pri = usize::MAX;
        for i in 0..n {
            let id = ids[i];
            let nd = nodes[id.raw as usize];
            let pri: usize = if by_count {
                t.items_of(id)
            } else if apparent {
                nd.asize
            } else {
                nd.dsize
            };
            if pri > prev_pri {
                pri_sorted = false;
            }
            prev_pri = pri;
            let no = nd.name_off.raw as usize;
            keys.push(PathSortKey {
                primary: pri,
                name_pfx: prefix8_be(&nb[no..(no + nd.name_len as usize)]),
                name_off: nd.name_off.raw,
                name_len: nd.name_len,
                id: id.raw,
            });
        }
        if n >= 64 {
            if !pri_sorted {
                keys.sort_by_key(|k| usize::MAX - k.primary);
            }
            let mut plo: usize = 0;
            while plo < n {
                let p0 = keys[plo].primary;
                let mut phi = plo + 1;
                while phi < n && keys[phi].primary == p0 {
                    phi += 1;
                }
                let rlen = phi - plo;
                if rlen >= 64 {
                    {
                        let sl = &mut keys[plo..phi];
                        sl.sort_by_key(|k| k.name_pfx);
                    }
                    let mut qlo = plo;
                    while qlo < phi {
                        let f0 = keys[qlo].name_pfx;
                        let l0 = keys[qlo].name_len;
                        let mut qhi = qlo + 1;
                        let mut need_tail = l0 > 8;
                        while qhi < phi && keys[qhi].name_pfx == f0 {
                            let ql = keys[qhi].name_len;
                            if ql != l0 || ql > 8 {
                                need_tail = true;
                            }
                            qhi += 1;
                        }
                        if qhi - qlo > 1 && need_tail {
                            let sl = &mut keys[qlo..qhi];
                            sl.sort_unstable_by(|a, b| cmp_path_key_tail(nb, *a, *b));
                        }
                        qlo = qhi;
                    }
                } else if rlen > 1 {
                    let sl = &mut keys[plo..phi];
                    sl.sort_unstable_by(|a, b| {
                        if a.name_pfx != b.name_pfx {
                            if a.name_pfx < b.name_pfx {
                                Ordering::Less
                            } else {
                                Ordering::Greater
                            }
                        } else {
                            cmp_path_key_tail(nb, *a, *b)
                        }
                    });
                }
                plo = phi;
            }
        } else {
            keys.sort_unstable_by(|a, b| {
                if b.primary != a.primary {
                    return if b.primary < a.primary {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
                if a.name_pfx != b.name_pfx {
                    return if a.name_pfx < b.name_pfx {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
                cmp_path_key_tail(nb, *a, *b)
            });
        }
        let mut arena = Vec::new();
        let mut ties: Vec<TieSortKey> = Vec::new();
        let psep = dir_trail_sep(os::target_os());
        let mut stack: [u32; 64] = [0; 64];
        let mut lo: usize = 0;
        while lo < n {
            let k0 = keys[lo];
            let mut hi = lo + 1;
            while hi < n
                && keys[hi].primary == k0.primary
                && keys[hi].name_pfx == k0.name_pfx
                && keys[hi].name_len == k0.name_len
                && (k0.name_len <= 8
                    || matches!(
                        cmp_byte_slices(
                            &nb[(keys[hi].name_off as usize + 8)
                                ..(keys[hi].name_off as usize + k0.name_len as usize)],
                            &nb[(k0.name_off as usize + 8)
                                ..(k0.name_off as usize + k0.name_len as usize)]
                        ),
                        Ordering::Equal
                    ))
            {
                hi += 1;
            }
            let run = hi - lo;
            if run == 1 {
                ids[lo] = NodeId { raw: k0.id };
            } else if run == 2 {
                arena.clear();
                push_rel_path_fast(
                    t,
                    nodes,
                    nb,
                    psep,
                    NodeId { raw: k0.id },
                    &mut stack,
                    &mut arena,
                );
                let mid = arena.len();
                let k1 = keys[lo + 1];
                push_rel_path_fast(
                    t,
                    nodes,
                    nb,
                    psep,
                    NodeId { raw: k1.id },
                    &mut stack,
                    &mut arena,
                );
                let pc = cmp_byte_slices(&arena[0..mid], &arena[mid..arena.len()]);
                if matches!(pc, Ordering::Greater)
                    || (matches!(pc, Ordering::Equal) && k1.id < k0.id)
                {
                    ids[lo] = NodeId { raw: k1.id };
                    ids[lo + 1] = NodeId { raw: k0.id };
                } else {
                    ids[lo] = NodeId { raw: k0.id };
                    ids[lo + 1] = NodeId { raw: k1.id };
                }
            } else {
                arena.clear();
                ties.clear();
                ties.reserve(run);
                let mut overflow = false;
                for r in 0..run {
                    let off = arena.len();
                    let nid = keys[lo + r].id;
                    push_rel_path_fast(
                        t,
                        nodes,
                        nb,
                        psep,
                        NodeId { raw: nid },
                        &mut stack,
                        &mut arena,
                    );
                    let end = arena.len();
                    if end > tie_cap {
                        overflow = true;
                        break;
                    }
                    ties.push(TieSortKey {
                        pfx: prefix8_be(&arena[off..end]),
                        off,
                        len: end - off,
                        id: nid,
                    });
                }
                if overflow {
                    arena = Vec::new();
                    ties = Vec::new();
                    sort_tie_run_pairwise(t, &keys, lo, hi, ids);
                    lo = hi;
                    continue;
                }
                let av = &arena[..];
                sort_tie_keys(&mut ties, &|a: TieSortKey, b: TieSortKey| {
                    let pc = cmp_tie_tail(av, a, b);
                    if !matches!(pc, Ordering::Equal) {
                        pc
                    } else {
                        a.id.cmp(&b.id)
                    }
                });
                for r in 0..run {
                    ids[lo + r] = NodeId { raw: ties[r].id };
                }
            }
            lo = hi;
        }
        return;
    }
    let cap_bytes: usize = if n > 1048576 { 33554432 } else { n * 24 };
    let mut arena = Vec::with_capacity(cap_bytes);
    let mut ties = Vec::with_capacity(n);
    let nodes = &t.nodes[..];
    let nb = &t.names.bytes[..];
    let psep = dir_trail_sep(os::target_os());
    let mut stack: [u32; 64] = [0; 64];
    for i in 0..n {
        let off = arena.len();
        push_rel_path_fast(t, nodes, nb, psep, ids[i], &mut stack, &mut arena);
        let end = arena.len();
        ties.push(TieSortKey {
            pfx: prefix8_be(&arena[off..end]),
            off,
            len: end - off,
            id: ids[i].raw,
        });
    }
    let av = &arena[..];
    sort_tie_keys(&mut ties, &|a: TieSortKey, b: TieSortKey| {
        let pc = cmp_tie_tail(av, a, b);
        if !matches!(pc, Ordering::Equal) {
            pc
        } else {
            a.id.cmp(&b.id)
        }
    });
    for i in 0..n {
        ids[i] = NodeId { raw: ties[i].id };
    }
}

/// The `--paths-only` / `-0` rows in order, capped by `--top`: four bytes of node id per row
/// rather than a 44-byte `ReportRow` copy, which is most of what an unbounded listing cost.
pub fn collect_path_ids(t: &Tree, opts: ReportOpts, limit: Option<usize>) -> Vec<NodeId> {
    if opt_zero(limit) {
        return Vec::new();
    }
    if !t.is_dir(ROOT_ID) {
        return if path_row_ok(t, ROOT_ID, opts, 0) {
            vec![ROOT_ID]
        } else {
            Vec::new()
        };
    }
    let mut ids = Vec::with_capacity(t.nodes.len());
    let has_md = opts.max_depth.is_some();
    for i in 1..t.nodes.len() {
        let id = NodeId { raw: i as u32 };
        let nd = t.nodes[i];
        if nd.flags.has(FLAG_DELETED) || !matches!(nd.flags.exclude(), ExcludeKind::None) {
            continue;
        }
        let sz: usize = if opts.apparent { nd.asize } else { nd.dsize };
        if !size_ok(sz, opts) {
            continue;
        }
        if has_md && !depth_ok(depth_of(t, id), opts.max_depth) {
            continue;
        }
        ids.push(id);
    }
    sort_path_ids_ordered(t, &mut ids, opts.apparent, opts.sort);
    ids.truncate(opt_min(limit, ids.len()));
    ids
}

pub fn render_paths(t: &Tree, opts: ReportOpts, out: &mut Vec<u8>) {
    let ids = collect_path_ids(t, opts, opts.top);
    let sep: u8 = if opts.nul_delim { 0 } else { 10 };
    for i in 0..ids.len() {
        t.push_path_into(ids[i], out);
        out.push(sep);
    }
}

/// `--paths-only` / `-0` written as each row is reached from the sorted ids: only one path is
/// ever assembled, so an unbounded listing never holds its own output.
pub fn render_paths_stream(
    t: &Tree,
    opts: ReportOpts,
    ob: &mut StdoutWriter,
) -> Result<(), sys::IoError> {
    let ids = collect_path_ids(t, opts, opts.top);
    let sep: u8 = if opts.nul_delim { 0 } else { 10 };
    let mut pfx = Vec::with_capacity(t.root_path.len() + 2);
    t.push_root_raw_into(&mut pfx);
    push_path_sep_if_needed(&mut pfx);
    let pv = &pfx[..];
    let nodes = &t.nodes[..];
    let nb = &t.names.bytes[..];
    let psep = dir_trail_sep(os::target_os());
    let mut stack: [u32; 64] = [0; 64];
    let mut batch = Vec::with_capacity(66048);
    for i in 0..ids.len() {
        let id = ids[i];
        if id == ROOT_ID {
            t.push_root_raw_into(&mut batch);
        } else {
            batch.extend_from_slice(pv);
            push_rel_path_fast(t, nodes, nb, psep, id, &mut stack, &mut batch);
        }
        batch.push(sep);
        if batch.len() >= 65536 {
            ob.write_bytes(&batch[..])?;
            batch.clear();
        }
    }
    if !batch.is_empty() {
        ob.write_bytes(&batch[..])?;
    }
    Ok(())
}

pub fn render_json(t: &Tree, opts: ReportOpts, out: &mut Vec<u8>) {
    render_json_src(t, opts, out);
}

pub fn render_human_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Vec<u8>) {
    render_human_src(rep, opts, out);
}

pub fn render_paths_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Vec<u8>) {
    render_paths_src(rep, opts, out);
}

pub fn render_json_summary(rep: &SummaryReport, opts: ReportOpts, out: &mut Vec<u8>) {
    render_json_src(rep, opts, out);
}

/// Full-subtree total and newest modification time returned by `render_du_tree_ext` so
/// multi-operand `-c` lines aggregate the whole forest even under `-S` or `-s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuTreeTotals {
    pub total: usize,
    pub max_mtime: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuExtFrame {
    pub id: NodeId,
    pub next: usize,
    pub depth: usize,
}

#[inline]
pub fn is_du_live_node(n: Node) -> bool {
    !n.flags.has(FLAG_DELETED) && matches!(n.flags.exclude(), ExcludeKind::None)
}

#[inline]
pub fn is_du_inode_owner(t: &Tree, id: NodeId, n: Node) -> bool {
    if !is_du_live_node(n) {
        return false;
    }
    if matches!(n.flags.kind(), EntryKind::Dir) || !n.flags.has(FLAG_HARDLINK) {
        return true;
    }
    t.hl.recs[n.aux as usize].first_node == id
}

pub fn push_du_metric(out: &mut Vec<u8>, val: usize, opts: ReportOpts) {
    if opts.inodes {
        match opts.block {
            BlockUnit::Human => {
                push_du_human(out, val, opts.si);
            }
            _ => {
                push_u64(out, val);
            }
        }
    } else {
        push_du_size(out, val, opts.block, opts.si);
    }
}

pub fn push_du_ext_line(out: &mut Vec<u8>, val: usize, mtime: i64, label: &[u8], opts: ReportOpts) {
    push_du_metric(out, val, opts);
    out.push(9);
    if opts.show_time {
        push_du_time(out, mtime);
        out.push(9);
    }
    out.extend_from_slice(label);
    out.push(10);
}

/// Best available `mtime` (seconds since epoch) for `id`: full signed `i64` `DirMeta.mtime` for
/// directories and single-file roots (kept in `dirs[0]`), `u32`-clamped seconds (1970..2106) in
/// `n.aux` for ordinary files, and a fallback `lstat`/`stat` for the canonical credited name of a
/// hardlinked file (whose `aux` stores its `HardlinkId`). Non-owner hardlink names return `.None`
/// to match GNU `du --time`.
pub fn node_du_mtime(t: &Tree, id: NodeId, n: Node, pbuf: &mut Vec<u8>) -> Option<i64> {
    if matches!(n.flags.kind(), EntryKind::Dir) {
        return Some(t.dirs[n.aux as usize].mtime);
    }
    if id == ROOT_ID && !t.dirs.is_empty() {
        return Some(t.dirs[0].mtime);
    }
    if n.flags.has(FLAG_HARDLINK) {
        if t.hl.recs[n.aux as usize].first_node != id {
            return None;
        }
        pbuf.clear();
        t.push_path_into(id, pbuf);
        return match lstat_via_parent_bytes_follow(&pbuf[..], t.deref) {
            Ok(st) => Some(sys::stat_mtime_sec(&st)),
            Err(_) => None,
        };
    }
    Some(n.aux as i64)
}

/// `du`-compatible renderer supporting `-S`/`--separate-dirs`, `--inodes`, and `--time` (alone or
/// combined) in a single O(N) post-order traversal. Matches GNU `du 9.4`: `-S` excludes child
/// directories from each row's value and mtime, while `total` always reports the full subtree.
pub fn render_du_tree_ext(
    t: &Tree,
    opts: ReportOpts,
    with_total: bool,
    out: &mut Vec<u8>,
) -> DuTreeTotals {
    let mut pbuf = Vec::with_capacity(t.root_path.len() + 64);
    if !t.is_dir(ROOT_ID) {
        let rn = t.nodes[0];
        let live = is_du_live_node(rn);
        let val: usize = if opts.inodes {
            if live { 1 } else { 0 }
        } else {
            t.du_bytes(opts.apparent)
        };
        let mt: Option<i64> = if opts.show_time && live {
            node_du_mtime(t, ROOT_ID, rn, &mut pbuf)
        } else {
            None
        };
        if size_ok(val, opts) {
            pbuf.clear();
            t.push_path_into(ROOT_ID, &mut pbuf);
            push_du_ext_line(out, val, mt.unwrap_or(0), &pbuf[..], opts);
        }
        if with_total {
            push_du_ext_line(out, val, mt.unwrap_or(0), b"total", opts);
        }
        return DuTreeTotals {
            total: val,
            max_mtime: mt,
        };
    }
    if t.dirs.is_empty() || !is_du_live_node(t.nodes[0]) {
        let mt: Option<i64> = if opts.show_time && !t.dirs.is_empty() {
            Some(t.dirs[0].mtime)
        } else {
            None
        };
        if size_ok(0, opts) {
            pbuf.clear();
            t.push_path_into(ROOT_ID, &mut pbuf);
            push_du_ext_line(out, 0, mt.unwrap_or(0), &pbuf[..], opts);
        }
        if with_total {
            push_du_ext_line(out, 0, mt.unwrap_or(0), b"total", opts);
        }
        return DuTreeTotals {
            total: 0,
            max_mtime: mt,
        };
    }
    let nd = t.dirs.len();
    let mut sub_inodes = if opts.inodes { vec![0; nd] } else { Vec::new() };
    let mut sub_mt = if opts.show_time {
        vec![0; nd]
    } else {
        Vec::new()
    };
    let mut sub_has_mt = if opts.show_time {
        vec![false; nd]
    } else {
        Vec::new()
    };
    let mut frames: Vec<DuExtFrame> = vec![DuExtFrame {
        id: ROOT_ID,
        next: 0,
        depth: 0,
    }];
    while !frames.is_empty() {
        let fi = frames.len() - 1;
        let cur = frames[fi].id;
        let depth = frames[fi].depth;
        let ni = cur.raw as usize;
        let di = t.nodes[ni].aux as usize;
        let dm = t.dirs[di];
        let cs = dm.child_start as usize;
        let cl = dm.child_len as usize;
        let next = frames[fi].next;
        if next < cl {
            frames[fi].next = next + 1;
            let cid = t.children[cs + next];
            let cn = t.nodes[cid.raw as usize];
            if is_du_live_node(cn) && matches!(cn.flags.kind(), EntryKind::Dir) {
                frames.push(DuExtFrame {
                    id: cid,
                    next: 0,
                    depth: depth + 1,
                });
            }
            continue;
        }
        let _ = match frames.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        let mut own_val: usize = if opts.inodes {
            1
        } else if opts.separate_dirs {
            if opts.apparent {
                dm.own_asize
            } else {
                dm.own_dsize
            }
        } else {
            0
        };
        let mut tot_inodes = own_val;
        let mut own_mt = dm.mtime;
        let mut tot_mt = dm.mtime;
        if opts.inodes || opts.separate_dirs || opts.show_time {
            for i in cs..(cs + cl) {
                let cid = t.children[i];
                let cn = t.nodes[cid.raw as usize];
                if !is_du_live_node(cn) {
                    continue;
                }
                if matches!(cn.flags.kind(), EntryKind::Dir) {
                    let cdi = cn.aux as usize;
                    if opts.inodes {
                        tot_inodes = add_sat(tot_inodes, sub_inodes[cdi]);
                    }
                    if opts.show_time && sub_has_mt[cdi] && sub_mt[cdi] > tot_mt {
                        tot_mt = sub_mt[cdi];
                    }
                } else {
                    if opts.inodes {
                        if is_du_inode_owner(t, cid, cn) {
                            own_val = add_sat(own_val, 1);
                            tot_inodes = add_sat(tot_inodes, 1);
                        }
                    } else if opts.separate_dirs {
                        own_val = add_sat(own_val, if opts.apparent { cn.asize } else { cn.dsize });
                    }
                    if opts.show_time
                        && let Some(cmt) = node_du_mtime(t, cid, cn, &mut pbuf)
                    {
                        if cmt > own_mt {
                            own_mt = cmt;
                        }
                        if cmt > tot_mt {
                            tot_mt = cmt;
                        }
                    }
                }
            }
        }
        if opts.inodes {
            sub_inodes[di] = tot_inodes;
        }
        if opts.show_time {
            sub_mt[di] = tot_mt;
            sub_has_mt[di] = true;
        }
        let emit = if opts.summarize {
            cur == ROOT_ID
        } else {
            cur == ROOT_ID || depth_ok(depth, opts.max_depth)
        };
        if !emit {
            continue;
        }
        let n = t.nodes[ni];
        let shown_val: usize = if opts.inodes {
            if opts.separate_dirs {
                own_val
            } else {
                tot_inodes
            }
        } else if opts.separate_dirs {
            own_val
        } else if opts.apparent {
            n.asize
        } else {
            n.dsize
        };
        if !size_ok(shown_val, opts) {
            continue;
        }
        let shown_mt: i64 = if opts.show_time {
            if opts.separate_dirs { own_mt } else { tot_mt }
        } else {
            0
        };
        pbuf.clear();
        t.push_path_into(cur, &mut pbuf);
        push_du_ext_line(out, shown_val, shown_mt, &pbuf[..], opts);
    }
    let tree_total: usize = if opts.inodes {
        sub_inodes[0]
    } else {
        t.du_bytes(opts.apparent)
    };
    let tree_mt: Option<i64> = if opts.show_time && sub_has_mt[0] {
        Some(sub_mt[0])
    } else {
        None
    };
    if with_total {
        push_du_ext_line(out, tree_total, tree_mt.unwrap_or(0), b"total", opts);
    }
    DuTreeTotals {
        total: tree_total,
        max_mtime: tree_mt,
    }
}

pub fn render_forest_du_ext(f: &Forest, opts: ReportOpts, out: &mut Vec<u8>) {
    let mut grand: usize = 0;
    let mut has_mt = false;
    let mut grand_mt: i64 = 0;
    for i in 0..f.trees.len() {
        let r = render_du_tree_ext(&f.trees[i], opts, false, out);
        grand = add_sat(grand, r.total);
        if let Some(mt) = r.max_mtime
            && (!has_mt || mt > grand_mt)
        {
            has_mt = true;
            grand_mt = mt;
        }
    }
    if opts.total {
        push_du_ext_line(
            out,
            grand,
            if has_mt { grand_mt } else { 0 },
            b"total",
            opts,
        );
    }
}
