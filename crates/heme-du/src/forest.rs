//! Multi-operand `bdu dir1 dir2`: one `Tree` per root, scanned in command order with a shared
//! hardlink/seen-directory set, plus the du-line renderer used by -s/-c/-k/-m/-b/-B/--total.
use crate::*;

#[derive(Debug)]
pub struct Forest {
    pub trees: Vec<Tree>,
    /// Operands whose root could not be opened. Each is already reported on stderr; the count
    /// makes the run exit 1 while every other operand still scans and prints, as GNU `du` does.
    pub failed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuFrame {
    pub id: NodeId,
    pub next: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumDuFrame {
    pub ticket: u32,
    pub next: u32,
    pub prev_len: u32,
}

pub const DU_NO_CHILD: u32 = 0xFFFF_FFFF;

pub fn du_unit(block: BlockUnit) -> usize {
    match block {
        BlockUnit::Bytes => 1,
        BlockUnit::KiB => 1024,
        BlockUnit::MiB => 1_048_576,
        BlockUnit::Human => 1,
        BlockUnit::Blocks { size } => size,
    }
}

/// One `du` size field: block counts for `-b/-k/-m/-B`, `du -h`'s compact `4.0K` for `-h`.
pub fn push_du_size(out: &mut Vec<u8>, bytes: usize, block: BlockUnit, si: bool) {
    match block {
        BlockUnit::Human => {
            push_du_human(out, bytes, si);
        }
        _ => {
            push_u64(out, du_qty(bytes, du_unit(block)));
        }
    }
}

/// Bytes to whole `du` blocks, rounding up like GNU `du` (`-b` and `-B1` print exact bytes, and
/// an empty entry is `0` blocks, never one).
pub fn du_qty(bytes: usize, unit: usize) -> usize {
    if unit <= 1 {
        return bytes;
    }
    let rem = bytes % unit;
    if rem == 0 {
        bytes / unit
    } else {
        bytes / unit + 1
    }
}

impl Tree {
    pub fn du_bytes(&self, apparent: bool) -> usize {
        let n = self.nodes[0];
        if apparent { n.asize } else { n.dsize }
    }
}

/// `du`-compatible lines for a `Tree`: every directory (or just the root under `-s`), children
/// before parents, quantized to the requested block unit and filtered by `-t`.
pub fn render_du_tree(t: &Tree, opts: ReportOpts, with_total: bool, out: &mut Vec<u8>) {
    let mut pbuf = Vec::with_capacity(t.root_path.len() + 64);
    if !t.is_dir(ROOT_ID) {
        let sz = t.du_bytes(opts.apparent);
        if size_ok(sz, opts) {
            pbuf.clear();
            t.push_path_into(ROOT_ID, &mut pbuf);
            push_du_size(out, sz, opts.block, opts.si);
            out.push(9);
            out.extend_from_slice(&pbuf[..]);
            out.push(10);
        }
        if with_total {
            push_du_size(out, sz, opts.block, opts.si);
            out.extend_from_slice(b"\ttotal\n");
        }
        return;
    }
    if opts.summarize {
        let sz = t.du_bytes(opts.apparent);
        if size_ok(sz, opts) {
            pbuf.clear();
            t.push_path_into(ROOT_ID, &mut pbuf);
            push_du_size(out, sz, opts.block, opts.si);
            out.push(9);
            out.extend_from_slice(&pbuf[..]);
            out.push(10);
        }
    } else {
        // Children-before-parent, siblings in directory (readdir) order: the same traversal
        // order GNU du prints, so `bdu -c` reads like `du -c` on the same tree.
        let mut frames: Vec<DuFrame> = vec![DuFrame {
            id: ROOT_ID,
            next: 0,
        }];
        while !frames.is_empty() {
            let fi = frames.len() - 1;
            let cur = frames[fi].id;
            let dm = t.dirs[t.nodes[cur.raw as usize].aux as usize];
            let cs = dm.child_start as usize;
            let next = frames[fi].next;
            if next < dm.child_len as usize {
                frames[fi].next = next + 1;
                let cid = t.children[cs + next];
                let cn = t.nodes[cid.raw as usize];
                if !cn.flags.has(FLAG_DELETED)
                    && matches!(cn.flags.exclude(), ExcludeKind::None)
                    && matches!(cn.flags.kind(), EntryKind::Dir)
                {
                    frames.push(DuFrame { id: cid, next: 0 });
                }
                continue;
            }
            let _ = match frames.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            let n = t.nodes[cur.raw as usize];
            let sz: usize = if opts.apparent { n.asize } else { n.dsize };
            if !size_ok(sz, opts) {
                continue;
            }
            if cur != ROOT_ID && !depth_ok(depth_of(t, cur), opts.max_depth) {
                continue;
            }
            pbuf.clear();
            t.push_path_into(cur, &mut pbuf);
            push_du_size(out, sz, opts.block, opts.si);
            out.push(9);
            out.extend_from_slice(&pbuf[..]);
            out.push(10);
        }
    }
    if with_total {
        push_du_size(out, t.du_bytes(opts.apparent), opts.block, opts.si);
        out.extend_from_slice(b"\ttotal\n");
    }
}

/// `du`-compatible lines for a streaming `SummaryReport` (same facts, no arena).
pub fn render_du_summary(
    rep: &SummaryReport,
    opts: ReportOpts,
    with_total: bool,
    out: &mut Vec<u8>,
) {
    let mut pbuf = Vec::with_capacity(rep.root_path.len() + 64);
    let root_sz: usize = if opts.apparent {
        rep.root_asize
    } else {
        rep.root_dsize
    };
    if !rep.root_is_dir || opts.summarize || rep.dirs.is_empty() {
        if size_ok(root_sz, opts) {
            pbuf.clear();
            push_sum_dir_path(rep, 0, &mut pbuf);
            push_du_size(out, root_sz, opts.block, opts.si);
            out.push(9);
            out.extend_from_slice(&pbuf[..]);
            out.push(10);
        }
    } else {
        let nd = rep.dirs.len();
        let mut first = vec![DU_NO_CHILD; nd];
        let mut last = vec![DU_NO_CHILD; nd];
        let mut nexts = vec![DU_NO_CHILD; nd];
        for tk in 1..nd {
            let d = rep.dirs[tk];
            if !d.present {
                continue;
            }
            let p = d.parent_ticket as usize;
            if p >= nd {
                continue;
            }
            if last[p] == DU_NO_CHILD {
                first[p] = tk as u32;
            } else {
                nexts[last[p] as usize] = tk as u32;
            }
            last[p] = tk as u32;
        }
        push_sum_dir_path(rep, 0, &mut pbuf);
        let mut frames: Vec<SumDuFrame> = vec![SumDuFrame {
            ticket: 0,
            next: first[0],
            prev_len: 0,
        }];
        while !frames.is_empty() {
            let fi = frames.len() - 1;
            let f = frames[fi];
            if f.next != DU_NO_CHILD {
                frames[fi].next = nexts[f.next as usize];
                let ct = f.next as usize;
                let saved = pbuf.len() as u32;
                let cd = rep.dirs[ct];
                push_path_sep_if_needed(&mut pbuf);
                rep.names.push_into(cd.name_off, cd.name_len, &mut pbuf);
                frames.push(SumDuFrame {
                    ticket: f.next,
                    next: first[ct],
                    prev_len: saved,
                });
                continue;
            }
            let _ = match frames.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            let tk = f.ticket as usize;
            if tk < nd {
                let d = rep.dirs[tk];
                if d.present && (tk == 0 || depth_ok(d.depth as usize, opts.max_depth)) {
                    let sz: usize = if opts.apparent { d.asize } else { d.dsize };
                    if size_ok(sz, opts) {
                        push_du_size(out, sz, opts.block, opts.si);
                        out.push(9);
                        out.extend_from_slice(&pbuf[..]);
                        out.push(10);
                    }
                }
            }
            pbuf.truncate(f.prev_len as usize);
        }
    }
    if with_total {
        push_du_size(out, root_sz, opts.block, opts.si);
        out.extend_from_slice(b"\ttotal\n");
    }
}

pub fn seen_with_pending_has(seen: &[HlKey], pending: &HashSet<HlKey>, key: HlKey) -> bool {
    pending.contains(&key) || seen_hl_has(seen, key)
}

pub fn seen_with_pending_take(seen: &[HlKey], pending: &mut HashSet<HlKey>, key: HlKey) -> bool {
    if pending.contains(&key) || seen_hl_has(seen, key) {
        return true;
    }
    let _ = pending.insert(key);
    false
}

pub fn flush_pending_hl(seen: &mut Vec<HlKey>, pending: &mut HashSet<HlKey>) {
    if pending.is_empty() {
        return;
    }
    let mut keys = Vec::with_capacity(pending.len());
    keys.extend(pending.iter().copied());
    keys.sort_by(|a, b| cmp_hl_key(*a, *b));
    seen_inodes_merge(seen, &keys[..]);
    pending.clear();
}

/// Scans every operand in command order. A root whose directory inode was already walked (e.g.
/// `bdu . sub`) is skipped whole, and hardlinked inodes already credited by an earlier root are
/// revoked here, so totals never count one file twice.
pub fn scan_forest(raw_paths: &[Vec<u8>], scan: &ScanOpts) -> Result<Forest, sys::IoError> {
    let mut trees: Vec<Tree> = Vec::new();
    let mut failed: usize = 0;
    let mut seen_dirs: Vec<HlKey> = Vec::new();
    // One inode set for the whole run: cross-root hardlinks and file operands share it, so a
    // file operand and a hardlink to it inside a later directory are the same inode.
    let mut seen_hl: Vec<HlKey> = Vec::new();
    let mut pending_hl = HashSet::new();
    // GNU `du` counts each inode once across ALL operands, not only hardlinked ones. The tracked
    // set makes `bdu -sc d d/f` pay for `d/f` inside `d` and print nothing for the duplicate file
    // operand; it is recorded only for a multi-operand run, so a single root keeps the fast path.
    let track = raw_paths.len() > 1 && !scan.count_links;
    let mut seen_inodes: Vec<HlKey> = Vec::new();
    let mut pending_inodes = HashSet::new();
    for k in 0..raw_paths.len() {
        let raw = &raw_paths[k][..];
        // `-l` counts every name again, so an operand already walked inside an earlier one must
        // still be scanned: only the default inode-deduplicating mode skips the whole root.
        if k > 0 && !scan.count_links {
            let (dev, ino, kind) = probe_root_ident(raw, scan.deref || scan.deref_args);
            if ino != 0 {
                if matches!(kind, EntryKind::Dir) {
                    if seen_hl_has(&seen_dirs[..], HlKey { dev, ino }) {
                        continue;
                    }
                } else if seen_with_pending_has(
                    &seen_inodes[..],
                    &pending_inodes,
                    HlKey { dev, ino },
                ) {
                    continue;
                }
            }
        }
        let mut sopts = scan.clone_opts();
        sopts.track_inodes = track;
        let (mut tree, sc) = scan_tree_bytes_with_progress(raw, sopts);
        // One operand that cannot be opened is that operand's failure, not the run's: report it
        // the way `du` reports an unreadable operand and keep scanning the rest, so
        // `bdu -s dir nope` still prints dir and exits 1 instead of losing both.
        if sc.root_errno != 0 {
            let lbl = human_sanitize_str(&bytes_to_str_lossy(&raw_paths[k], 0, raw.len()));
            sys::Stdio::eprintln(&format!(
                "hdu: cannot access '{lbl}': {}",
                os::Errno {
                    code: sc.root_errno
                }
                .message()
            ));
            if !sc.root_open_only {
                failed += 1;
                continue;
            }
            // Already printed above; clear so callers emitting `tree.diag_errors` do not duplicate it.
            tree.diag_errors.clear();
        }
        tree.finalize_hardlinks();
        if !scan.count_links {
            // A file operand names the inode itself, and it has no directory-entry record: enter
            // its identity into both cross-root sets before a later operand is scanned.
            if track && !tree.is_dir(ROOT_ID) && tree.root_ino != 0 {
                let root_key = HlKey {
                    dev: tree.devs[0],
                    ino: tree.root_ino,
                };
                let _ = seen_with_pending_take(&seen_hl[..], &mut pending_hl, root_key);
                let _ = seen_with_pending_take(&seen_inodes[..], &mut pending_inodes, root_key);
            }
            // A file operand names the inode itself: GNU `du` prints the first such operand and
            // skips later ones (`bdu f f`, `bdu a/x b/y`, `bdu a/x b`). With inode tracking on,
            // the pre-scan probe above already skipped a duplicate; a single-root run has none.
            if !track
                && !tree.is_dir(ROOT_ID)
                && tree.root_ino != 0
                && seen_with_pending_take(
                    &seen_hl[..],
                    &mut pending_hl,
                    HlKey {
                        dev: tree.devs[0],
                        ino: tree.root_ino,
                    },
                )
            {
                continue;
            }
            if !tree.hl.recs.is_empty() {
                flush_pending_hl(&mut seen_hl, &mut pending_hl);
                tree.dedupe_against_roots(&mut seen_hl);
            }
            if track && !tree.inodes.is_empty() {
                flush_pending_hl(&mut seen_inodes, &mut pending_inodes);
                tree.dedupe_tracked_inodes(&mut seen_inodes);
            }
        }
        tree.revoke_seen_dirs(&seen_dirs);
        tree.merge_dir_identities(&mut seen_dirs);
        trees.push(tree);
    }
    Ok(Forest { trees, failed })
}

impl Forest {
    pub fn total_bytes(&self, apparent: bool) -> usize {
        let mut total: usize = 0;
        for i in 0..self.trees.len() {
            total = add_sat(total, self.trees[i].du_bytes(apparent));
        }
        total
    }
}

pub fn render_forest_human(f: &Forest, opts: ReportOpts, out: &mut Vec<u8>) {
    for i in 0..f.trees.len() {
        if i > 0 {
            out.push(10);
        }
        render_human(&f.trees[i], opts, out);
    }
}

/// Whether `t` is a directory operand whose non-excluded entries were all removed by deduplication.
pub fn dir_emptied_by_dedupe(t: &Tree) -> bool {
    if !t.is_dir(ROOT_ID) {
        return false;
    }
    let mut removed = false;
    for i in 1..t.nodes.len() {
        let flags = t.nodes[i].flags;
        if !matches!(flags.exclude(), ExcludeKind::None) {
            continue;
        }
        if flags.has(FLAG_DELETED) {
            removed = true;
        } else {
            return false;
        }
    }
    removed
}

pub fn render_forest_paths(f: &Forest, opts: ReportOpts, out: &mut Vec<u8>) {
    if opt_zero(opts.top) {
        return;
    }
    let sep: u8 = if opts.nul_delim { 0 } else { 10 };
    for i in 0..f.trees.len() {
        let before = out.len();
        render_paths(&f.trees[i], opts, out);
        // A directory whose only content was a cross-operand duplicate still names an operand
        // when its root passes the same filter and row limit (GNU du -a does the same).
        if out.len() == before
            && dir_emptied_by_dedupe(&f.trees[i])
            && path_row_ok(&f.trees[i], ROOT_ID, opts, 0)
        {
            f.trees[i].push_path_into(ROOT_ID, out);
            out.push(sep);
        }
    }
}

pub fn render_forest_json(f: &Forest, opts: ReportOpts, out: &mut Vec<u8>) {
    let mut tmp = Vec::with_capacity(4096);
    out.extend_from_slice(b"{\"total_bytes\":");
    push_u64(out, f.total_bytes(opts.apparent));
    out.extend_from_slice(b",\"roots\":[");
    for i in 0..f.trees.len() {
        if i > 0 {
            out.push(44);
        }
        tmp.clear();
        render_json(&f.trees[i], opts, &mut tmp);
        if !tmp.is_empty() && tmp[tmp.len() - 1] == 10 {
            tmp.truncate(tmp.len() - 1);
        }
        out.extend_from_slice(&tmp[..]);
    }
    out.extend_from_slice(b"]}\n");
}

pub fn render_forest_du(f: &Forest, opts: ReportOpts, out: &mut Vec<u8>) {
    for i in 0..f.trees.len() {
        render_du_tree(&f.trees[i], opts, false, out);
    }
    if opts.total {
        push_du_size(out, f.total_bytes(opts.apparent), opts.block, opts.si);
        out.extend_from_slice(b"\ttotal\n");
    }
}
