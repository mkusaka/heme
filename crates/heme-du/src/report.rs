//! Every non-interactive view of a tree: ranked lists, `--tree`, `--json`, paths, and `du` lines.
use crate::fmt::*;
use crate::sys::Kind;
use crate::tree::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{self, Write};

/// Which entries a view lists.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    pub apparent: bool,
    pub min: u64,
    pub max: Option<u64>,
    pub depth: Option<u64>,
}

impl Filter {
    pub fn size_ok(&self, size: u64) -> bool {
        size >= self.min && self.max.is_none_or(|m| size <= m)
    }
    pub fn depth_ok(&self, depth: u64) -> bool {
        self.depth.is_none_or(|d| depth <= d)
    }
    pub fn accepts(&self, size: u64, depth: u64) -> bool {
        self.size_ok(size) && self.depth_ok(depth)
    }
}

/// Unit of the `du` size column.
#[derive(Clone, Copy, PartialEq)]
pub enum Block {
    Human,
    Bytes(u64),
}

pub struct View {
    pub top: Option<usize>,
    pub filter: Filter,
    pub by_ext: bool,
    pub flat: bool,
    pub tree: bool,
    pub nul: bool,
    pub si: bool,
    pub ms: u64,
    pub sort: Sort,
    pub summarize: bool,
    pub total: bool,
    pub block: Block,
    pub separate: bool,
    pub inodes: bool,
    pub time: bool,
    /// Follow the row rules of Blood's streaming summary, which it uses for bounded views:
    /// entries that could not be statted are not rows, and equal files are ordered by parent.
    pub summary: bool,
}

/// Bytes and file counts per extension.
#[derive(Default)]
pub struct Exts(HashMap<Box<[u8]>, (u64, u64)>);

impl Exts {
    /// Counts a file under its extension, ignoring numeric suffixes such as `.log.1`.
    pub fn add(&mut self, name: &[u8], size: u64) {
        let mut end = name.len();
        let mut dot;
        loop {
            dot = name[..end].iter().rposition(|b| *b == b'.').unwrap_or(0);
            if dot == 0 || !name[dot + 1..end].iter().all(u8::is_ascii_digit) || dot + 1 == end {
                break;
            }
            end = dot;
        }
        if dot == 0 || dot + 1 == end {
            return self.bump(b"(no ext)", size, 1);
        }
        let ext = &name[dot..end];
        if ext.len() <= 256 && ext.iter().all(|b| b.is_ascii() && !b.is_ascii_uppercase()) {
            return self.bump(ext, size, 1);
        }
        let mut s = vec![];
        put_lossy(&mut s, ext);
        s.truncate(clamp_utf8(&s, 256));
        s.make_ascii_lowercase();
        self.bump(&s, size, 1);
    }

    fn bump(&mut self, ext: &[u8], size: u64, count: u64) {
        if let Some(e) = self.0.get_mut(ext) {
            e.0 = e.0.saturating_add(size);
            e.1 += count;
        } else {
            self.0.insert(ext.into(), (size, count));
        }
    }

    pub fn merge(&mut self, other: &Exts) {
        for (k, v) in &other.0 {
            self.bump(k, v.0, v.1);
        }
    }

    fn sorted(&self) -> Vec<(&[u8], u64, u64)> {
        let mut v: Vec<_> = self.0.iter().map(|(k, v)| (&k[..], v.0, v.1)).collect();
        v.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        v
    }
}

fn basename(path: &[u8]) -> &[u8] {
    let end = path.iter().rposition(|b| *b != b'/').map_or(0, |i| i + 1);
    let start = path[..end].iter().rposition(|b| *b == b'/');
    &path[start.map_or(0, |i| i + 1)..end]
}

fn prefix(b: &[u8]) -> u64 {
    let mut p = [0; 8];
    let n = b.len().min(8);
    p[..n].copy_from_slice(&b[..n]);
    u64::from_be_bytes(p)
}

/// What decides between rows with the same rank and name.
#[derive(Clone, Copy, PartialEq)]
enum Tie {
    Path,
    ParentPath,
}

struct Report<'a> {
    t: &'a Tree,
    v: &'a View,
}

impl Report<'_> {
    fn size(&self, id: Id) -> u64 {
        self.t.size(id, self.v.filter.apparent)
    }

    fn total(&self) -> u64 {
        self.size(ROOT)
    }

    fn accepts(&self, id: Id) -> bool {
        let f = &self.v.filter;
        self.t.node(id).flags.live()
            && f.size_ok(self.size(id))
            && (f.depth.is_none() || f.depth_ok(self.t.depth(id)))
            && !(self.v.summary && self.t.node(id).flags.has(STAT_ERR))
    }

    /// Whether `id` is an extra name of an inode that another row already shows.
    fn is_extra_name(&self, id: Id) -> bool {
        let n = self.t.node(id);
        n.flags.has(HARDLINK) && self.t.links[n.aux as usize].owner != id
    }

    fn rank(&self, id: Id) -> u64 {
        match self.v.sort {
            Sort::Count => self.t.items(id),
            _ => self.size(id),
        }
    }

    fn cmp(&self, a: Id, b: Id) -> Ordering {
        let path = || self.t.path(a).cmp(&self.t.path(b));
        let name = || self.t.name(a).cmp(self.t.name(b));
        if self.v.sort == Sort::Name {
            return path().then(a.cmp(&b));
        }
        self.rank(b)
            .cmp(&self.rank(a))
            .then_with(name)
            .then_with(path)
            .then(a.cmp(&b))
    }

    /// Sorts rows for display and keeps the first `limit`.
    fn order(&self, ids: &mut Vec<Id>, limit: Option<usize>, tie: Tie) {
        let t = self.t;
        let limit = limit.unwrap_or(ids.len());
        if self.v.sort == Sort::Name {
            sort_by_path(t, ids, Tie::Path);
            return ids.truncate(limit);
        }
        if limit == 0 {
            return ids.clear();
        }
        if limit < ids.len() / 2 {
            // Rows below the last visible rank cannot appear.
            let mut ranks: Vec<u64> = ids.iter().map(|i| self.rank(*i)).collect();
            let floor = *ranks.select_nth_unstable_by(limit - 1, |a, b| b.cmp(a)).1;
            ids.retain(|i| self.rank(*i) >= floor);
        }
        let mut keys: Vec<(u64, u64, Id)> = ids
            .iter()
            .map(|&i| (u64::MAX - self.rank(i), prefix(t.name(i)), i))
            .collect();
        keys.sort_unstable_by(|a, b| {
            (a.0, a.1)
                .cmp(&(b.0, b.1))
                .then_with(|| t.name(a.2).cmp(t.name(b.2)))
        });
        for (id, k) in ids.iter_mut().zip(&keys) {
            *id = k.2;
        }
        // Rows equal in rank and name are common (`mod.rs`), so build each path only once.
        let mut from = 0;
        while from < ids.len().min(limit) {
            let same =
                |i: &Id| self.rank(*i) == self.rank(ids[from]) && t.name(*i) == t.name(ids[from]);
            let n = ids[from..].iter().take_while(|i| same(i)).count();
            if n > 1 {
                sort_by_path(t, &mut ids[from..from + n], tie);
            }
            from += n;
        }
        ids.truncate(limit);
    }

    fn all_ids(&self) -> std::ops::Range<Id> {
        1..self.t.nodes.len() as Id
    }

    /// Rows for directories and for files. Unless `exact`, a directory whose only content is
    /// another directory is folded into that child.
    fn rows(&self, limit: Option<usize>, exact: bool, extra_names: bool) -> (Vec<Id>, Vec<Id>) {
        let t = self.t;
        if limit == Some(0) {
            return (vec![], vec![]);
        }
        if !t.is_dir(ROOT) {
            let root = if self.accepts(ROOT) {
                vec![ROOT]
            } else {
                vec![]
            };
            return (vec![], root);
        }
        let (mut dirs, mut files, mut extra) = (vec![], vec![], vec![]);
        for id in self.all_ids() {
            if t.is_dir(id) {
                if self.accepts(id)
                    && (exact || t.only_child_dir(id).is_none_or(|c| !self.accepts(c)))
                {
                    dirs.push(id);
                }
            } else if self.is_extra_name(id) {
                if extra_names && self.accepts(id) {
                    extra.push(id);
                }
            } else if self.accepts(id) {
                files.push(id);
            }
        }
        self.order(&mut dirs, limit, Tie::Path);
        if self.v.summary && self.v.sort == Sort::Size {
            self.order(&mut files, limit, Tie::ParentPath);
            if !extra.is_empty() {
                self.order(&mut extra, limit, Tie::ParentPath);
                files.append(&mut extra);
                self.order(&mut files, limit, Tie::Path);
            }
        } else {
            files.append(&mut extra);
            self.order(&mut files, limit, Tie::Path);
        }
        (dirs, files)
    }

    fn merge(&self, a: &[Id], b: &[Id], limit: Option<usize>) -> Vec<Id> {
        let cap = limit.unwrap_or(usize::MAX).min(a.len() + b.len());
        let (mut i, mut j, mut out) = (0, 0, Vec::with_capacity(cap));
        while out.len() < cap {
            if i < a.len() && (j == b.len() || self.cmp(a[i], b[j]) == Ordering::Less) {
                out.push(a[i]);
                i += 1;
            } else {
                out.push(b[j]);
                j += 1;
            }
        }
        out
    }

    /// How many rows the view would have without `--top`.
    fn row_count(&self) -> u64 {
        if !self.t.is_dir(ROOT) {
            return self.accepts(ROOT) as u64;
        }
        let ids = self.all_ids();
        let n = ids.filter(|i| self.accepts(*i) && !self.is_extra_name(*i));
        n.count() as u64 + self.t.hidden_rows
    }

    fn exts(&self) -> Exts {
        let t = self.t;
        let mut e = Exts::default();
        e.merge(&t.hidden_exts);
        for id in 0..t.nodes.len() as Id {
            let f = t.node(id).flags;
            if t.is_dir(id)
                || !f.live()
                || self.is_extra_name(id)
                || (self.v.summary && f.has(STAT_ERR))
            {
                continue;
            }
            let name = t.name(id);
            e.add(
                if id == ROOT { basename(name) } else { name },
                self.size(id),
            );
        }
        e
    }

    fn header(&self, out: &mut Vec<u8>) {
        let (n, c, si) = (self.t.node(ROOT), &self.t.count, self.v.si);
        out.extend_from_slice(b"hdu: ");
        put_human_root(out, &self.t.root);
        out.extend_from_slice(b"  total=");
        let (first, label, second) = if self.v.filter.apparent {
            (n.asize, " (apparent; disk=", n.dsize)
        } else {
            (n.dsize, " (disk; apparent=", n.asize)
        };
        put_size(out, first, si);
        out.extend_from_slice(label.as_bytes());
        put_size(out, second, si);
        let _ = write!(out, ")  files={}", c.files);
        if c.symlinks > 0 {
            let _ = write!(out, " symlinks={}", c.symlinks);
        }
        let _ = writeln!(
            out,
            " dirs={} errors={} scan={}ms",
            c.dirs, c.errors, self.v.ms
        );
    }

    /// Size, share, and bar, which start every human row.
    fn put_gauge(&self, out: &mut Vec<u8>, size: u64) {
        let total = self.total();
        let _ = write!(out, "{:>10}  ", size_string(size, self.v.si));
        put_pct(out, size, total);
        out.extend_from_slice(b"  [");
        put_bar(out, scale_ratio(size, total, 1000, false), 12);
        out.extend_from_slice(b"]  ");
    }

    fn section(&self, out: &mut Vec<u8>, title: &str, ids: &[Id]) {
        if ids.is_empty() {
            return;
        }
        let _ = writeln!(out, "\n{title}:");
        let mut path = vec![];
        for &id in ids {
            self.put_gauge(out, self.size(id));
            path.clear();
            self.t.put_path(id, &mut path);
            put_human(out, &path);
            if self.t.is_dir(id) {
                let _ = write!(out, "/ ({})", self.t.items(id));
            }
            out.push(b'\n');
        }
    }

    fn put_exts(&self, out: &mut Vec<u8>, limit: usize) {
        if limit == 0 {
            return;
        }
        out.extend_from_slice(b"\nBy extension:\n");
        let exts = self.exts();
        let rows = exts.sorted().into_iter();
        for (ext, bytes, count) in rows.filter(|e| self.v.filter.size_ok(e.1)).take(limit) {
            let _ = write!(out, "{:>10}  ", size_string(bytes, self.v.si));
            put_pct(out, bytes, self.total());
            let _ = write!(out, "  {count:>7}  ");
            put_human(out, ext);
            out.push(b'\n');
        }
    }

    fn human(&self, out: &mut Vec<u8>) {
        let v = self.v;
        self.header(out);
        let limit = v.top.unwrap_or(20);
        let f = &v.filter;
        if v.by_ext && !v.flat && v.top.is_none() && (f.depth, f.min, f.max) == (None, 0, None) {
            return self.put_exts(out, limit);
        }
        let exact = v.flat || f.depth.is_some();
        let (dirs, files) = self.rows(Some(limit), exact, v.flat);
        if v.flat {
            self.section(out, "Top entries", &self.merge(&dirs, &files, Some(limit)));
        } else {
            let is_link = |i: &Id| self.t.node(*i).flags.kind() == Kind::Symlink;
            let (links, files): (Vec<Id>, Vec<Id>) = files.into_iter().partition(is_link);
            self.section(out, "Largest directories", &dirs);
            self.section(out, "Largest files", &files);
            self.section(out, "Largest symlinks", &links);
        }
        if v.by_ext {
            self.put_exts(out, limit);
        }
    }

    fn json_rows(&self, out: &mut Vec<u8>, key: &str, ids: &[Id]) {
        let _ = write!(out, ",\"{key}\":[");
        for (i, &id) in ids.iter().enumerate() {
            let n = self.t.node(id);
            if i > 0 {
                out.push(b',');
            }
            let path = self.t.path(id);
            let name = self.t.name(id);
            out.extend_from_slice(b"{\"path\":");
            put_json(out, &path);
            put_raw_hex(out, "path_raw_hex", &path);
            out.extend_from_slice(b",\"name\":");
            put_json(out, name);
            put_raw_hex(out, "name_raw_hex", name);
            let kind = match n.flags.kind() {
                Kind::File => "file",
                Kind::Dir => "dir",
                Kind::Symlink => "symlink",
                Kind::Other => "other",
            };
            let size = self.size(id);
            let pct = scale_ratio(size, self.total(), 10_000, true);
            let _ = write!(
                out,
                ",\"kind\":\"{kind}\",\"bytes\":{size},\"disk_bytes\":{},\"apparent_bytes\":{},\
                 \"share_pct\":{}.{:02},\"items\":{},\"depth\":{}}}",
                n.dsize,
                n.asize,
                pct / 100,
                pct % 100,
                self.t.items(id),
                self.t.depth(id)
            );
        }
        out.push(b']');
    }

    fn json(&self, out: &mut Vec<u8>) {
        let (t, v) = (self.t, self.v);
        let limit = v.top.or(if v.tree { None } else { Some(20) });
        let (dirs, files) = self.rows(limit, true, false);
        let entries = self.merge(&dirs, &files, limit);
        let n = t.node(ROOT);
        out.extend_from_slice(b"{\"root\":");
        put_json(out, &t.root);
        put_raw_hex(out, "root_raw_hex", &t.root);
        let _ = write!(
            out,
            ",\"total_bytes\":{},\"disk_bytes\":{},\"apparent_bytes\":{},\"file_count\":{},\
             \"symlink_count\":{},\"dir_count\":{},\"error_count\":{},\"scan_ms\":{}",
            self.total(),
            n.dsize,
            n.asize,
            t.count.files,
            t.count.symlinks,
            t.count.dirs,
            t.count.errors,
            v.ms
        );
        self.json_rows(out, "top_dirs", &dirs);
        self.json_rows(out, "top_files", &files);
        self.json_rows(out, "entries", &entries);
        let all = self.row_count();
        let _ = write!(out, ",\"total_entries\":{all}");
        if all > entries.len() as u64 {
            out.extend_from_slice(b",\"truncated\":true");
        }
        if v.by_ext {
            out.extend_from_slice(b",\"by_ext\":[");
            let exts = self.exts();
            let rows = exts.sorted().into_iter().filter(|e| v.filter.size_ok(e.1));
            for (i, (ext, bytes, count)) in rows.take(limit.unwrap_or(usize::MAX)).enumerate() {
                out.extend_from_slice(if i > 0 { b",{\"ext\":" } else { b"{\"ext\":" });
                put_json(out, ext);
                let _ = write!(out, ",\"bytes\":{bytes},\"count\":{count}}}");
            }
            out.push(b']');
        }
        out.extend_from_slice(b"}\n");
    }

    fn tree_lines(&self, w: &mut dyn Write) -> io::Result<()> {
        let (t, v) = (self.t, self.v);
        let mut out = vec![];
        self.header(&mut out);
        out.push(b'\n');
        let key = if v.filter.apparent {
            Sort::Apparent
        } else {
            Sort::Size
        };
        let mut stack = vec![(ROOT, 0)];
        let mut shown = 0;
        // Neighbours often have equal sizes, so the last gauge is reused.
        let mut gauge = (u64::MAX, vec![]);
        while let Some((id, depth)) = stack.pop() {
            if v.top.is_some_and(|m| shown >= m) {
                break;
            }
            let size = self.size(id);
            if t.node(id).flags.has(DELETED) || (depth > 0 && !v.filter.size_ok(size)) {
                continue;
            }
            shown += 1;
            if gauge.0 != size || gauge.1.is_empty() {
                gauge = (size, vec![]);
                self.put_gauge(&mut gauge.1, size);
            }
            out.extend_from_slice(&gauge.1);
            out.resize(out.len() + depth * 2, b' ');
            if depth == 0 {
                put_human_root(&mut out, &t.root);
            } else {
                put_human(&mut out, t.name(id));
                if t.is_dir(id) {
                    out.push(b'/');
                }
            }
            out.push(b'\n');
            if t.is_dir(id) && v.filter.depth_ok(depth as u64 + 1) {
                let live = |k: &Id| t.node(*k).flags.excl() == Excl::None;
                let mut kids: Vec<Id> = t.kids(id).iter().copied().filter(live).collect();
                t.sort_kids(&mut kids, key, true, false);
                stack.extend(kids.into_iter().rev().map(|k| (k, depth + 1)));
            }
            if out.len() >= 1 << 16 {
                w.write_all(&out)?;
                out.clear();
            }
        }
        if v.by_ext {
            self.put_exts(&mut out, v.top.unwrap_or(20));
        }
        w.write_all(&out)
    }

    fn paths(&self, w: &mut dyn Write) -> io::Result<usize> {
        let (dirs, files) = self.rows(self.v.top, true, true);
        let ids = if self.v.summary {
            self.merge(&dirs, &files, self.v.top)
        } else {
            let mut all = [dirs, files].concat();
            self.order(&mut all, self.v.top, Tie::Path);
            all
        };
        let mut out = vec![];
        for &id in &ids {
            self.t.put_path(id, &mut out);
            out.push(self.end());
            if out.len() >= 1 << 16 {
                w.write_all(&out)?;
                out.clear();
            }
        }
        w.write_all(&out)?;
        Ok(ids.len())
    }

    fn end(&self) -> u8 {
        if self.v.nul { 0 } else { b'\n' }
    }

    fn du_line(&self, out: &mut Vec<u8>, value: u64, mtime: i64, label: &[u8]) {
        match self.v.block {
            Block::Human => put_du_human(out, value, self.v.si),
            Block::Bytes(_) if self.v.inodes => put_u64(out, value),
            Block::Bytes(unit) => put_u64(out, value.div_ceil(unit)),
        }
        out.push(b'\t');
        if self.v.time {
            put_time(out, mtime);
            out.push(b'\t');
        }
        out.extend_from_slice(label);
        out.push(b'\n');
    }

    /// `du` lines, children before their parents and siblings in directory order.
    /// Returns the root's full value and newest time for the grand total.
    fn du(&self, out: &mut Vec<u8>) -> (u64, i64) {
        let (t, v) = (self.t, self.v);
        let mut path = vec![];
        if !t.is_dir(ROOT) || !t.node(ROOT).flags.live() {
            let live = t.node(ROOT).flags.live();
            let value = if v.inodes { live as u64 } else { self.total() };
            let mtime = t.dirs[0].mtime;
            if v.filter.size_ok(value) {
                self.du_line(out, value, mtime, &t.root);
            }
            return (value, mtime);
        }
        // One accumulator per open directory: (id, next child, depth, own, subtree) where the
        // last two are (value, newest mtime).
        struct Frame {
            id: Id,
            next: usize,
            depth: u64,
            own: (u64, i64),
            all: (u64, i64),
            path_len: usize,
        }
        let open = |id: Id, depth, path_len| {
            let d = t.dir(id);
            let own = if v.inodes {
                1
            } else if v.filter.apparent {
                d.own_asize
            } else {
                d.own_dsize
            };
            Frame {
                id,
                next: 0,
                depth,
                own: (own, d.mtime),
                all: (own, d.mtime),
                path_len,
            }
        };
        path.extend_from_slice(&t.root);
        let mut stack = vec![open(ROOT, 0, 0)];
        let need_files = v.inodes || v.separate || v.time;
        while let Some(f) = stack.last_mut() {
            if let Some(&kid) = t.kids(f.id).get(f.next) {
                f.next += 1;
                let n = t.node(kid);
                if !n.flags.live() {
                    continue;
                }
                if t.is_dir(kid) {
                    let (depth, len) = (f.depth + 1, path.len());
                    if path.last() != Some(&b'/') {
                        path.push(b'/');
                    }
                    path.extend_from_slice(t.name(kid));
                    stack.push(open(kid, depth, len));
                } else if need_files {
                    let extra = self.is_extra_name(kid);
                    let value = if v.inodes {
                        !extra as u64
                    } else {
                        self.size(kid)
                    };
                    // Extra names do not carry a time either, as in GNU du.
                    let mtime = match n.flags.has(HARDLINK) {
                        true if extra => i64::MIN,
                        true => t.links[n.aux as usize].mtime,
                        false => n.aux as i64,
                    };
                    for acc in [&mut f.own, &mut f.all] {
                        acc.0 = acc.0.saturating_add(value);
                        acc.1 = acc.1.max(mtime);
                    }
                }
                continue;
            }
            let Some(f) = stack.pop() else { break };
            let (mut value, mtime) = if v.separate { f.own } else { f.all };
            if !v.inodes && !v.separate {
                value = self.size(f.id);
            }
            let shown = f.id == ROOT || (!v.summarize && v.filter.depth_ok(f.depth));
            if shown && v.filter.size_ok(value) {
                self.du_line(out, value, mtime, &path);
            }
            path.truncate(f.path_len);
            let Some(up) = stack.last_mut() else {
                let total = if v.inodes { f.all.0 } else { self.total() };
                return (total, f.all.1);
            };
            up.all.0 = up.all.0.saturating_add(f.all.0);
            up.all.1 = up.all.1.max(f.all.1);
        }
        (self.total(), 0)
    }
}

/// The root is shown through its lossy form, so invalid bytes and escapes cannot combine.
fn put_human_root(out: &mut Vec<u8>, root: &[u8]) {
    let mut s = vec![];
    put_lossy(&mut s, root);
    put_human(out, &s);
}

fn sort_by_path(t: &Tree, ids: &mut [Id], tie: Tie) {
    let mut paths = vec![];
    let mut keys: Vec<(u64, usize, usize, Id)> = Vec::with_capacity(ids.len());
    for &id in ids.iter() {
        let from = paths.len();
        t.put_rel(
            if tie == Tie::Path {
                id
            } else {
                t.node(id).parent
            },
            &mut paths,
        );
        keys.push((prefix(&paths[from..]), from, paths.len(), id));
    }
    keys.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| paths[a.1..a.2].cmp(&paths[b.1..b.2]))
            .then(a.3.cmp(&b.3))
    });
    for (id, k) in ids.iter_mut().zip(keys) {
        *id = k.3;
    }
}

pub fn human(t: &Tree, v: &View, w: &mut dyn Write) -> io::Result<()> {
    let r = Report { t, v };
    if v.tree {
        return r.tree_lines(w);
    }
    let mut out = vec![];
    r.human(&mut out);
    w.write_all(&out)
}

pub fn paths(t: &Tree, v: &View, w: &mut dyn Write) -> io::Result<()> {
    Report { t, v }.paths(w).map(drop)
}

pub fn json(t: &Tree, v: &View, out: &mut Vec<u8>) {
    Report { t, v }.json(out);
}

/// The document `--json` prints when the root cannot be read.
pub fn json_error(root: &[u8], message: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(b"{\"root\":");
    put_json(out, root);
    out.extend_from_slice(b",\"error\":");
    put_json(out, message.as_bytes());
    out.extend_from_slice(
        b",\"total_bytes\":0,\"disk_bytes\":0,\"apparent_bytes\":0,\"file_count\":0,\
          \"symlink_count\":0,\"dir_count\":0,\"error_count\":1,\"scan_ms\":0,\"top_dirs\":[],\
          \"top_files\":[],\"entries\":[],\"total_entries\":0}\n",
    );
}

/// `du` lines for every operand, then the optional grand total.
pub fn du(trees: &[Tree], v: &View, out: &mut Vec<u8>) {
    let (mut total, mut newest) = (0u64, None);
    for t in trees {
        let (n, m) = Report { t, v }.du(out);
        total = total.saturating_add(n);
        newest = newest.max(Some(m));
    }
    if v.total {
        // The total line reads nothing from the tree, only the formatting options.
        let t = Tree::new(b"", 0, 0, 0, 0, 0);
        Report { t: &t, v }.du_line(out, total, newest.unwrap_or(0), b"total");
    }
}

/// `--paths-only` over several operands. A directory whose only content was already listed by
/// an earlier operand still prints its own name.
pub fn forest_paths(trees: &[Tree], v: &View, w: &mut dyn Write) -> io::Result<()> {
    if v.top == Some(0) {
        return Ok(());
    }
    for t in trees {
        let r = Report { t, v };
        let printed = r.paths(w)?;
        let gone = |n: &&Node| n.flags.excl() == Excl::None;
        let mut rest = t.nodes[1..].iter().filter(gone).peekable();
        if printed == 0
            && t.is_dir(ROOT)
            && rest.peek().is_some()
            && rest.all(|n| n.flags.has(DELETED))
            && r.accepts(ROOT)
        {
            w.write_all(&t.root)?;
            w.write_all(&[r.end()])?;
        }
    }
    Ok(())
}

pub fn forest_json(trees: &[Tree], v: &View, out: &mut Vec<u8>) {
    let sum = trees
        .iter()
        .map(|t| Report { t, v }.total())
        .fold(0u64, u64::saturating_add);
    let _ = write!(out, "{{\"total_bytes\":{sum},\"roots\":[");
    for (i, t) in trees.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        json(t, v, out);
        out.pop();
    }
    out.extend_from_slice(b"]}\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_ignore_numeric_suffixes() {
        let mut e = Exts::default();
        for n in [
            "a.LOG",
            "b.log.1.22",
            ".bashrc",
            "x.",
            "7.1",
            "c",
            ".hid.txt",
        ] {
            e.add(n.as_bytes(), 1);
        }
        assert_eq!(
            e.sorted(),
            [
                (&b"(no ext)"[..], 4, 4),
                (&b".log"[..], 2, 2),
                (&b".txt"[..], 1, 1)
            ]
        );
    }
}
