//! Interoperable `ncdu` JSON export v1 streaming writer and zero-DOM iterative importer.
use crate::*;

pub const NCDU_MAX_DEPTH: usize = 4096;

/// The largest `-f` export bdu reads. A real ncdu export of a whole disk is far smaller, and an
/// unbounded device or pipe (`/dev/zero`, `yes |`) must fail at a known point rather than grow
/// memory until the allocator traps.
pub const NCDU_MAX_IMPORT_BYTES: usize = 268_435_456;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NcduError {
    pub msg: String,
    pub at: usize,
}

pub fn exclude_label(e: ExcludeKind) -> String {
    match e {
        ExcludeKind::None => String::new(),
        ExcludeKind::Pattern => "pattern".to_string(),
        ExcludeKind::OtherFs => "otherfs".to_string(),
        ExcludeKind::KernFs => "kernfs".to_string(),
        ExcludeKind::Firmlink => "frmlink".to_string(),
        ExcludeKind::CacheTag => "cache".to_string(),
        ExcludeKind::Cycle => "cycle".to_string(),
    }
}

pub fn parse_exclude_label(s: &str) -> ExcludeKind {
    if s == "pattern" {
        ExcludeKind::Pattern
    } else if s == "otherfs" {
        ExcludeKind::OtherFs
    } else if s == "kernfs" {
        ExcludeKind::KernFs
    } else if s == "frmlink" {
        ExcludeKind::Firmlink
    } else if s == "cache" {
        ExcludeKind::CacheTag
    } else if s == "cycle" {
        ExcludeKind::Cycle
    } else {
        ExcludeKind::None
    }
}

pub fn push_entry_obj(t: &Tree, id: NodeId, out: &mut Vec<u8>) {
    push_entry_obj_named(t, id, None, out);
}

/// One ncdu entry object. `name_override` names the entry when the tree's own name is the whole
/// scanned path (a single-file root), whose export needs the bare basename; both forms carry the
/// exact bytes, never a lossy `str` rendering.
pub fn push_entry_obj_named(t: &Tree, id: NodeId, name_override: Option<&[u8]>, out: &mut Vec<u8>) {
    let n = t.nodes[id.raw as usize];
    let kind = n.flags.kind();
    out.extend_from_slice(b"{\"name\":");
    match name_override {
        Some(name) => {
            push_json_raw_bytes(out, name);
        }
        None => {
            t.names.push_json_raw_into(n.name_off, n.name_len, out);
        }
    }
    let (asize, dsize, mtime) = if matches!(kind, EntryKind::Dir) {
        let dm = t.dirs[n.aux as usize];
        (dm.own_asize, dm.own_dsize, dm.mtime)
    } else if n.flags.has(FLAG_HARDLINK) {
        // ncdu v1 gives every name of a hardlinked inode its real size and dedups by `ino` on
        // import. Writing the zeroed non-owner size would lose the bytes whenever a non-owner
        // happens to be serialized before the credited path.
        let rec = t.hl.recs[n.aux as usize];
        (rec.asize, rec.dsize, 0)
    } else {
        (n.asize, n.dsize, n.aux as i64)
    };
    if asize > 0 {
        push_kv_u64(out, "asize", asize);
    }
    if dsize > 0 {
        push_kv_u64(out, "dsize", dsize);
    }
    if mtime > 0 {
        push_kv_u64(out, "mtime", mtime as usize);
    }
    if matches!(kind, EntryKind::Dir) {
        let dev = t.devs[t.dirs[n.aux as usize].dev_idx as usize];
        if id == ROOT_ID || dev != 0 {
            push_kv_u64(out, "dev", dev);
        }
    } else {
        if !matches!(kind, EntryKind::File) {
            out.extend_from_slice(b",\"notreg\":true");
        }
        if matches!(kind, EntryKind::Symlink) {
            out.extend_from_slice(b",\"symlink\":true");
        }
        if n.flags.has(FLAG_HARDLINK) {
            let rec = t.hl.recs[n.aux as usize];
            push_kv_u64(out, "ino", rec.ino);
            out.extend_from_slice(b",\"hlnkc\":true");
            let nl: u32 = if rec.nlink > 1 { rec.nlink } else { rec.seen };
            if nl > 1 {
                push_kv_u64(out, "nlink", nl as usize);
            }
        }
    }
    if n.flags.has(FLAG_READ_ERR) {
        out.extend_from_slice(b",\"read_error\":true");
    }
    let excl = n.flags.exclude();
    if !matches!(excl, ExcludeKind::None) {
        push_kv_str(out, "excluded", &exclude_label(excl));
    }
    out.push(125);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportFrame {
    pub next_child: usize,
    pub end_child: usize,
}

#[derive(Debug)]
pub struct ExportCursor {
    pub stack: Vec<ExportFrame>,
    pub done: bool,
}

impl ExportCursor {
    pub fn start(tree: &Tree, timestamp: i64, out: &mut Vec<u8>) -> ExportCursor {
        // The export states this build's own version, the same single source `--version` prints.
        out.extend_from_slice(
            format!("[1,0,{{\"progname\":\"hdu\",\"progver\":\"{VERSION_TRIPLE}\",\"timestamp\":")
                .as_bytes(),
        );
        push_i64(out, timestamp);
        out.extend_from_slice(b"},");
        if !tree.is_dir(ROOT_ID) {
            // ncdu v1 requires the top-level entry (`[3]`) to be a directory array; a bare file
            // object is rejected with "Top-level item must be a directory." Wrap the file in its
            // parent directory so `ncdu -f` and `bdu -f` both accept a single-file export.
            // Split the root's own bytes, never its lossy rendering: the wrapper directory and the
            // leaf both keep the exact bytes the filesystem holds.
            let mut raw = Vec::with_capacity(tree.root_path.len() + 8);
            tree.push_root_raw_into(&mut raw);
            let root = &raw[..];
            let (leaf_start, leaf_end, parent_end) = single_root_bounds(root);
            let leaf = if leaf_end > leaf_start {
                &root[leaf_start..leaf_end]
            } else {
                root
            };
            out.push(91);
            out.extend_from_slice(b"{\"name\":");
            if parent_end == 0 {
                out.extend_from_slice(b"\".\"");
            } else {
                push_json_raw_bytes(out, &root[..parent_end]);
            }
            out.push(125);
            out.push(44);
            push_entry_obj_named(tree, ROOT_ID, Some(leaf), out);
            out.extend_from_slice(b"]]\n");
            return ExportCursor {
                stack: Vec::new(),
                done: true,
            };
        }
        let rdm = tree.dirs[0];
        let rs = rdm.child_start as usize;
        out.push(91);
        push_entry_obj(tree, ROOT_ID, out);
        ExportCursor {
            stack: vec![ExportFrame {
                next_child: rs,
                end_child: rs + rdm.child_len as usize,
            }],
            done: false,
        }
    }
}

pub fn fill_export_chunk(
    cur: &mut ExportCursor,
    tree: &Tree,
    out: &mut Vec<u8>,
    limit_bytes: usize,
) -> bool {
    while !cur.done {
        if limit_bytes > 0 && out.len() >= limit_bytes {
            return true;
        }
        if cur.stack.is_empty() {
            out.extend_from_slice(b"]\n");
            cur.done = true;
            return !out.is_empty();
        }
        let top_i = cur.stack.len() - 1;
        let next = cur.stack[top_i].next_child;
        if next >= cur.stack[top_i].end_child {
            out.push(93);
            let _ = match cur.stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            continue;
        }
        cur.stack[top_i].next_child = next + 1;
        let cid = tree.children[next];
        if tree.is_deleted(cid) {
            continue;
        }
        out.push(44);
        if tree.is_dir(cid) {
            let dm = tree.dirs[tree.nodes[cid.raw as usize].aux as usize];
            let cs = dm.child_start as usize;
            out.push(91);
            push_entry_obj(tree, cid, out);
            cur.stack.push(ExportFrame {
                next_child: cs,
                end_child: cs + dm.child_len as usize,
            });
        } else {
            push_entry_obj(tree, cid, out);
        }
    }
    !out.is_empty()
}

pub fn export_ncdu_to_os(tree: &Tree, timestamp: i64, path: &OsPath) -> Result<(), sys::IoError> {
    let mut chunk = Vec::with_capacity(STDOUT_BUFFER_BYTES + 1024);
    let mut cur = ExportCursor::start(tree, timestamp, &mut chunk);
    if path.is_dash() {
        while !cur.done || !chunk.is_empty() {
            let _ = fill_export_chunk(&mut cur, tree, &mut chunk, STDOUT_BUFFER_BYTES);
            if !chunk.is_empty() {
                write_stdout_bytes(&chunk)?;
                chunk.clear();
            }
        }
        return Ok(());
    }
    let fd = sys::Fs::open(path, sys::OpenHow::Truncate)?;

    while !cur.done || !chunk.is_empty() {
        let _ = fill_export_chunk(&mut cur, tree, &mut chunk, STDOUT_BUFFER_BYTES);
        if !chunk.is_empty() {
            sys::Fs::write_all(&fd, &chunk[..])?;
            chunk.clear();
        }
    }
    Ok(())
}

pub fn j_expect(d: &[u8], at: &mut usize, want: u8) -> Result<(), json::Bad> {
    *at = json::skip_ws(d, *at);
    if *at >= d.len() || d[*at] != want {
        return Err(json::Bad {
            at: *at,
            expected: "unexpected token",
        });
    }
    *at += 1;
    Ok(())
}

pub fn j_mtime(d: &[u8], at: &mut usize) -> Result<i64, json::Bad> {
    let s = json::skip_ws(d, *at);
    if s < d.len() && d[s] == 45 {
        json::get_i64(d, at)
    } else {
        let v = json::get_u64(d, at)?;
        if v > 0x7FFF_FFFF_FFFF_FFFF {
            Ok(0x7FFF_FFFF_FFFF_FFFF)
        } else {
            Ok(v as i64)
        }
    }
}

#[derive(Debug)]
pub struct ParsedMeta {
    /// Raw name bytes: an ncdu export names an entry by the exact bytes the filesystem holds, and
    /// one of them need not be UTF-8. Only `str` renderings escape or replace them.
    pub name: Vec<u8>,
    pub asize: usize,
    pub dsize: usize,
    pub mtime: i64,
    pub dev: usize,
    pub has_dev: bool,
    pub ino: usize,
    pub nlink: u32,
    pub hlnkc: bool,
    pub notreg: bool,
    pub is_symlink: bool,
    pub read_err: bool,
    pub excl: ExcludeKind,
}

pub fn validate_entry_name(name: &[u8], at: usize) -> Result<(), json::Bad> {
    if name.is_empty() {
        return Err(json::Bad {
            at,
            expected: "non-empty entry name",
        });
    }
    for i in 0..name.len() {
        if name[i] == 0 {
            return Err(json::Bad {
                at,
                expected: "entry name without NUL byte",
            });
        }
    }
    Ok(())
}

pub fn meta_leaf_kind(m: &ParsedMeta) -> EntryKind {
    if m.is_symlink {
        EntryKind::Symlink
    } else if m.notreg {
        EntryKind::Other
    } else {
        EntryKind::File
    }
}

/// The tree an export's root names: the raw bytes ride in `root_raw` and in the root node's
/// own name (so `--paths-only`, `-o` and `--json` all write them exactly) while `root_path` is
/// their UTF-8 rendering, so every `str` layer — the header, `--json`'s `"root"` — stays valid
/// UTF-8 even when the export's root name is not.
pub fn tree_for_root(name: &[u8], dev: usize, dsize: usize, asize: usize, mtime: i64) -> Tree {
    let n = name.len();
    let display = bytes_to_str_lossy(name, 0, n);
    let mut t = Tree::new(&display, &display, dev, dsize, asize, mtime);
    t.set_root_raw(name);
    t
}

/// Byte bounds of a single-file root's own name: `(leaf_start, leaf_end, parent_end)`. The
/// parent is `root[0..parent_end]`, where nothing means `"."`.
pub fn single_root_bounds(root: &[u8]) -> (usize, usize, usize) {
    let mut end = root.len();
    while end > 0 && root[end - 1] == b'/' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && root[start - 1] != b'/' {
        start -= 1;
    }
    if start == 0 {
        return (start, end, 0);
    }
    let mut parent_end = start - 1;
    while parent_end > 0 && root[parent_end - 1] == b'/' {
        parent_end -= 1;
    }
    (start, end, parent_end.max(1))
}

pub fn parse_meta_obj(d: &[u8], at: &mut usize) -> Result<ParsedMeta, json::Bad> {
    j_expect(d, at, 123)?;
    let mut m = ParsedMeta {
        name: Vec::new(),
        asize: 0,
        dsize: 0,
        mtime: 0,
        dev: 0,
        has_dev: false,
        ino: 0,
        nlink: 1,
        hlnkc: false,
        notreg: false,
        is_symlink: false,
        read_err: false,
        excl: ExcludeKind::None,
    };
    *at = json::skip_ws(d, *at);
    if *at < d.len() && d[*at] == 125 {
        *at += 1;
        validate_entry_name(&m.name, *at)?;
        return Ok(m);
    }
    loop {
        let key = json::get_str(d, at)?;
        j_expect(d, at, 58)?;
        // A name is raw bytes in an ncdu export (2.9 writes a non-UTF-8 name as it is), so the
        // byte-preserving decoder is the one that can read every export; display layers escape
        // or replace the bytes they cannot show.
        if key == "name" {
            m.name = json::get_str_bytes(d, at)?;
        } else if key == "asize" {
            m.asize = json::get_u64(d, at)?;
        } else if key == "dsize" {
            m.dsize = json::get_u64(d, at)?;
        } else if key == "mtime" {
            m.mtime = j_mtime(d, at)?;
        } else if key == "dev" {
            m.dev = json::get_u64(d, at)?;
            m.has_dev = true;
        } else if key == "ino" {
            m.ino = json::get_u64(d, at)?;
        } else if key == "nlink" {
            m.nlink = clamp_nlink_u32(json::get_u64(d, at)?);
        } else if key == "hlnkc" {
            m.hlnkc = json::get_bool(d, at)?;
        } else if key == "notreg" {
            m.notreg = json::get_bool(d, at)?;
        } else if key == "symlink" {
            m.is_symlink = json::get_bool(d, at)?;
        } else if key == "mode" {
            if (json::get_u64(d, at)? & 0xF000) == 0xA000 {
                m.is_symlink = true;
            }
        } else if key == "read_error" {
            m.read_err = json::get_bool(d, at)?;
        } else if key == "excluded" {
            m.excl = parse_exclude_label(&json::get_str(d, at)?);
        } else {
            json::skip_value(d, at)?;
        }
        *at = json::skip_ws(d, *at);
        if *at < d.len() && d[*at] == 125 {
            *at += 1;
            break;
        }
        j_expect(d, at, 44)?;
    }
    validate_entry_name(&m.name, *at)?;
    Ok(m)
}

#[derive(Debug)]
pub struct ImportFrame {
    pub dir_node: NodeId,
    pub dev: usize,
    pub sum_d: usize,
    pub sum_a: usize,
    pub sum_items: usize,
    pub excluded: bool,
    pub kids: Vec<NodeId>,
}

pub fn add_imported_leaf(
    tree: &mut Tree,
    parent_id: NodeId,
    parent_dev: usize,
    fm: &ParsedMeta,
) -> (NodeId, usize, usize, usize) {
    let (noff, nlen) = tree.names.push_bytes(&fm.name[..]);
    let is_excl = !matches!(fm.excl, ExcludeKind::None);
    let kind = meta_leaf_kind(fm);
    let is_hl = !is_excl && (fm.hlnkc || fm.nlink > 1) && fm.ino != 0;
    let ef =
        (if fm.read_err { FLAG_READ_ERR } else { 0 }) | (if is_hl { FLAG_HARDLINK } else { 0 });
    let cid = NodeId {
        raw: tree.nodes.len() as u32,
    };
    let od: usize = if is_excl { 0 } else { fm.dsize };
    let oa: usize = if is_excl { 0 } else { fm.asize };
    tree.nodes.push(Node {
        dsize: od,
        asize: oa,
        parent: parent_id,
        aux: clamp_mtime_u32(fm.mtime),
        name_off: noff,
        name_len: nlen,
        flags: pack_flags(kind, fm.excl, ef),
    });
    if fm.read_err {
        tree.error_count += 1;
    }
    if is_excl {
        tree.excluded_count += 1;
        return (cid, 0, 0, 0);
    }
    match kind {
        EntryKind::File => {
            tree.file_count += 1;
        }
        EntryKind::Symlink => {
            tree.symlink_count += 1;
        }
        EntryKind::Dir | EntryKind::Other => {}
    }
    if is_hl {
        let dev_idx = tree.intern_dev(if fm.has_dev { fm.dev } else { parent_dev });
        let rid = tree.hl.get_or_insert(
            dev_idx,
            fm.ino,
            if fm.nlink > 1 { fm.nlink } else { 2 },
            od,
            oa,
        );
        tree.nodes[cid.raw as usize].aux = rid.raw;
        if !credit_hardlink_batched(tree, rid, cid, parent_id) {
            return (cid, 0, 0, 1);
        }
    }
    (cid, od, oa, 1)
}

pub fn import_ncdu(data: &[u8]) -> Result<Tree, NcduError> {
    Ok(match import_ncdu_inner(data) {
        Ok(v) => v,
        Err(json::Bad { at, expected, .. }) => {
            return Err(NcduError {
                msg: expected.to_string(),
                at,
            });
        }
    })
}

pub fn import_ncdu_inner(data: &[u8]) -> Result<Tree, json::Bad> {
    let mut at: usize = 0;
    j_expect(data, &mut at, 91)?;
    if json::get_u64(data, &mut at)? != 1 {
        return Err(json::Bad {
            at,
            expected: "unsupported ncdu version",
        });
    }
    j_expect(data, &mut at, 44)?;
    let _ = json::get_u64(data, &mut at)?;
    j_expect(data, &mut at, 44)?;
    at = json::skip_ws(data, at);
    if at >= data.len() || data[at] != 123 {
        return Err(json::Bad {
            at,
            expected: "ncdu metadata object",
        });
    }
    json::skip_value(data, &mut at)?;
    j_expect(data, &mut at, 44)?;
    at = json::skip_ws(data, at);
    if at >= data.len() {
        return Err(json::Bad {
            at,
            expected: "unexpected eof",
        });
    }
    if data[at] == 123 {
        let rm = parse_meta_obj(data, &mut at)?;
        let is_excl = !matches!(rm.excl, ExcludeKind::None);
        let rk = meta_leaf_kind(&rm);
        let mut t = tree_for_root(
            &rm.name,
            rm.dev,
            if is_excl { 0 } else { rm.dsize },
            if is_excl { 0 } else { rm.asize },
            rm.mtime,
        );
        t.nodes[0].flags = pack_flags(rk, rm.excl, if rm.read_err { FLAG_READ_ERR } else { 0 });
        t.dir_count = 0;
        if rm.read_err {
            t.error_count = 1;
        }
        if is_excl {
            t.excluded_count = 1;
        } else if matches!(rk, EntryKind::File) {
            t.file_count = 1;
        } else if matches!(rk, EntryKind::Symlink) {
            t.symlink_count = 1;
        }
        j_expect(data, &mut at, 93)?;
        at = json::skip_ws(data, at);
        if at != data.len() {
            return Err(json::Bad {
                at,
                expected: "end of input",
            });
        }
        return Ok(t);
    }
    j_expect(data, &mut at, 91)?;
    let root_m = parse_meta_obj(data, &mut at)?;
    let root_excl = !matches!(root_m.excl, ExcludeKind::None);
    let mut tree = tree_for_root(
        &root_m.name,
        root_m.dev,
        if root_excl { 0 } else { root_m.dsize },
        if root_excl { 0 } else { root_m.asize },
        root_m.mtime,
    );
    tree.nodes[0].flags = pack_flags(
        EntryKind::Dir,
        root_m.excl,
        if root_m.read_err { FLAG_READ_ERR } else { 0 },
    );
    if root_m.read_err {
        tree.error_count = 1;
    }
    if root_excl {
        tree.excluded_count = 1;
        tree.dirs[0].scan_state = SCAN_DONE;
    }
    let mut stack: Vec<ImportFrame> = vec![ImportFrame {
        dir_node: ROOT_ID,
        dev: root_m.dev,
        sum_d: 0,
        sum_a: 0,
        sum_items: 0,
        excluded: root_excl,
        kids: Vec::new(),
    }];
    while !stack.is_empty() {
        at = json::skip_ws(data, at);
        if at < data.len() && data[at] == 93 {
            at += 1;
            let fr = match stack.pop() {
                Some(v) => v,
                None => {
                    break;
                }
            };
            if !fr.excluded {
                let cs = tree.children.len() as u32;
                tree.children.reserve(fr.kids.len());
                for i in 0..fr.kids.len() {
                    tree.children.push(fr.kids[i]);
                }
                let ni = fr.dir_node.raw as usize;
                let di = tree.nodes[ni].aux as usize;
                tree.dirs[di].child_start = cs;
                tree.dirs[di].child_len = fr.kids.len() as u32;
                tree.dirs[di].scan_state = SCAN_DONE;
                if fr.sum_items > 0 || fr.sum_d > 0 || fr.sum_a > 0 {
                    tree.nodes[ni].dsize = add_sat(tree.nodes[ni].dsize, fr.sum_d);
                    tree.nodes[ni].asize = add_sat(tree.nodes[ni].asize, fr.sum_a);
                    tree.dirs[di].items = add_sat(tree.dirs[di].items, fr.sum_items);
                    if !stack.is_empty() {
                        let pi = stack.len() - 1;
                        stack[pi].sum_d = add_sat(stack[pi].sum_d, fr.sum_d);
                        stack[pi].sum_a = add_sat(stack[pi].sum_a, fr.sum_a);
                        stack[pi].sum_items = add_sat(stack[pi].sum_items, fr.sum_items);
                    }
                }
            }
            continue;
        }
        j_expect(data, &mut at, 44)?;
        at = json::skip_ws(data, at);
        if at >= data.len() {
            return Err(json::Bad {
                at,
                expected: "unexpected eof",
            });
        }
        let ti = stack.len() - 1;
        let parent_id = stack[ti].dir_node;
        let parent_dev = stack[ti].dev;
        let parent_excl = stack[ti].excluded;
        if data[at] == 91 {
            if stack.len() >= NCDU_MAX_DEPTH {
                return Err(json::Bad {
                    at,
                    expected: "ncdu directory nesting exceeds 4096 levels",
                });
            }
            at += 1;
            let dm = parse_meta_obj(data, &mut at)?;
            if parent_excl {
                stack.push(ImportFrame {
                    dir_node: ROOT_ID,
                    dev: parent_dev,
                    sum_d: 0,
                    sum_a: 0,
                    sum_items: 0,
                    excluded: true,
                    kids: Vec::new(),
                });
                continue;
            }
            let dev: usize = if dm.has_dev { dm.dev } else { parent_dev };
            let (noff, nlen) = tree.names.push_bytes(&dm.name[..]);
            let is_excl = !matches!(dm.excl, ExcludeKind::None);
            let cid = NodeId {
                raw: tree.nodes.len() as u32,
            };
            let didx = tree.dirs.len() as u32;
            let od: usize = if is_excl { 0 } else { dm.dsize };
            let oa: usize = if is_excl { 0 } else { dm.asize };
            tree.nodes.push(Node {
                dsize: od,
                asize: oa,
                parent: parent_id,
                aux: didx,
                name_off: noff,
                name_len: nlen,
                flags: pack_flags(
                    EntryKind::Dir,
                    dm.excl,
                    if dm.read_err { FLAG_READ_ERR } else { 0 },
                ),
            });
            let dev_idx = tree.intern_dev(dev);
            tree.dirs.push(DirMeta {
                node: cid,
                child_start: 0,
                child_len: 0,
                hl_stamp: 0,
                items: 0,
                mtime: dm.mtime,
                own_dsize: od,
                own_asize: oa,
                dev_idx,
                scan_state: if is_excl { SCAN_DONE } else { SCAN_SCANNING },
                ino: 0,
            });
            stack[ti].kids.push(cid);
            if dm.read_err {
                tree.error_count += 1;
            }
            if is_excl {
                tree.excluded_count += 1;
            } else {
                tree.dir_count += 1;
                stack[ti].sum_d = add_sat(stack[ti].sum_d, od);
                stack[ti].sum_a = add_sat(stack[ti].sum_a, oa);
                stack[ti].sum_items += 1;
            }
            stack.push(ImportFrame {
                dir_node: cid,
                dev,
                sum_d: 0,
                sum_a: 0,
                sum_items: 0,
                excluded: is_excl,
                kids: Vec::new(),
            });
        } else {
            let fm = parse_meta_obj(data, &mut at)?;
            if parent_excl {
                continue;
            }
            let (cid, dd, da, di_cnt) = add_imported_leaf(&mut tree, parent_id, parent_dev, &fm);
            stack[ti].kids.push(cid);
            stack[ti].sum_d = add_sat(stack[ti].sum_d, dd);
            stack[ti].sum_a = add_sat(stack[ti].sum_a, da);
            stack[ti].sum_items += di_cnt;
        }
    }
    j_expect(data, &mut at, 93)?;
    at = json::skip_ws(data, at);
    if at != data.len() {
        return Err(json::Bad {
            at,
            expected: "end of input",
        });
    }
    tree.finalize_hardlinks();
    Ok(tree)
}
