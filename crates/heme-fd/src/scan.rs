//! The scan of one directory, which both engines share. Most directories fit one read and have no
//! filter that needs more than names: their entries go from the kernel's records straight to the
//! output, without a copy in between. The others go through a list of names.

use crate::out::{Output, Sink};
use crate::pattern::PathDirMode;
use crate::walk::{
    Diag, EntryGate, ProbeOutcome, Search, Target, WANT_DIR, WANT_EMPTY, WANT_EXEC, WANT_FILE,
    WANT_LINK, WANT_SPECIAL, child_crosses_mount, depth_le, depth_lt, kind_bit, probe_entry,
    span_in_printed, text,
};
use heme_walk::os::cstr_in;
use heme_walk::{
    BulkMeta, DirCursor, DirFd, DirIgnore, DirMeta, EntryKind, EntryScratch, Errno, FileKind,
    MAX_DEPTH, RawDirItem, RawListConfig, RootIgnore, hidden_allowed, list_dir_raw,
    resolve_dirent_kind,
};
use std::sync::Mutex;

/// The buffer of one directory read.
const DENT_CHUNK: usize = 32_768;
/// The same for a root, which is often the largest directory.
const ROOT_DENT_CHUNK: usize = 131_072;
/// A buffer above this is given back after the directory that needed it.
const RETAIN_CAP: usize = 131_072;

/// The buffers of one thread.
#[derive(Default)]
pub(crate) struct Scratch {
    dent: Vec<u8>,
    /// The second read of a directory, which is empty for most.
    dent_more: Vec<u8>,
    names: Vec<u8>,
    items: Vec<RawDirItem>,
    kept: Vec<RawDirItem>,
    entry: EntryScratch,
    path: Vec<u8>,
    probe: Vec<u8>,
}

impl Scratch {
    pub(crate) fn shrink(&mut self) {
        for buf in [
            &mut self.dent,
            &mut self.dent_more,
            &mut self.names,
            &mut self.path,
        ] {
            if buf.capacity() > RETAIN_CAP {
                *buf = Vec::new();
            }
        }
        for items in [&mut self.items, &mut self.kept] {
            if items.capacity() > 4096 {
                *items = Vec::new();
            }
        }
    }
}

/// The directory that is scanned.
pub(crate) struct DirView<'d> {
    pub(crate) dir: &'d DirFd,
    /// How deep it is below its root, which is at 0.
    pub(crate) depth: usize,
    /// What its entries are printed behind, ending with a separator.
    pub(crate) disp: &'d [u8],
    /// Its path below the root.
    pub(crate) rel: &'d [u8],
    /// Its path as it was opened, for messages.
    pub(crate) full: &'d [u8],
    /// Its absolute path with a separator, which `-p` matches. Empty without `-p`.
    pub(crate) abs_dir: &'d mut Vec<u8>,
    /// Set with `-L`.
    pub(crate) guard: Option<LoopGuard<'d>>,
}

impl DirView<'_> {
    fn child_path(&self, leaf: &[u8]) -> String {
        text(&heme_walk::join_path_bytes(self.full, leaf))
    }
}

pub(crate) type DevIno = (u64, u64);

/// The chains of open directories, for the loops that `-L` can enter. Id 0 is the root's own chain
/// and `n` the entry `n - 1`.
#[derive(Default)]
pub(crate) struct Ancestors(Mutex<Vec<Vec<DevIno>>>);

/// The chain of the directory that is scanned.
#[derive(Clone, Copy)]
pub(crate) struct LoopGuard<'d> {
    pub(crate) chains: &'d Ancestors,
    pub(crate) root: &'d [DevIno],
    pub(crate) id: u32,
}

/// What identifies the open directory `dir`.
pub(crate) fn dir_id(dir: &DirFd) -> Option<DevIno> {
    dir.fstat().ok().map(|st| (st.dev(), st.ino()))
}

impl LoopGuard<'_> {
    fn with_chain<T>(
        &self,
        id: u32,
        f: impl FnOnce(&[DevIno]) -> (Option<Vec<DevIno>>, T),
    ) -> (u32, T) {
        let mut table = self
            .chains
            .0
            .lock()
            .expect("no thread panics with the lock");
        let (new, out) = match id {
            0 => f(self.root),
            id => f(&table[id as usize - 1]),
        };
        let mut new_id = id;
        if let Some(chain) = new {
            table.push(chain);
            new_id = table.len() as u32;
        }
        (new_id, out)
    }

    /// The chain of the child `id`, or `None` when it is one of its own ancestors.
    fn enter(&self, id: DevIno, want_chain: bool) -> Option<u32> {
        let (chain, is_loop) = self.with_chain(self.id, |chain| {
            if chain.contains(&id) {
                return (None, true);
            }
            let extend = || [chain, &[id]].concat();
            (want_chain.then(extend), false)
        });
        (!is_loop).then_some(chain)
    }

    /// Checks the directory `dir` itself once it is open, because the link may have changed since
    /// it was read. Returns its chain, or `None` when it is an ancestor of itself.
    pub(crate) fn verify_opened(&self, parent_id: u32, dir: &DirFd) -> Option<u32> {
        self.verify_id(parent_id, dir_id(dir))
    }

    /// [`Self::verify_opened`] of the directory `own`. One that could not be identified is refused.
    pub(crate) fn verify_id(&self, parent_id: u32, own: Option<DevIno>) -> Option<u32> {
        let own = own?;
        let (_, is_loop) = self.with_chain(parent_id, |chain| (None, chain.contains(&own)));
        if is_loop {
            return None;
        }
        if self.id != 0 {
            let (_, same) = self.with_chain(self.id, |chain| (None, chain.last() == Some(&own)));
            if same {
                return Some(self.id);
            }
        }
        let (id, ()) = self.with_chain(parent_id, |chain| (Some([chain, &[own]].concat()), ()));
        Some(id)
    }
}

/// The rules in force in one directory.
#[derive(Clone, Copy)]
pub(crate) struct Rules<'r> {
    pub(crate) root: &'r RootIgnore,
    pub(crate) dig: &'r DirIgnore,
}

impl Rules<'_> {
    pub(crate) fn any(&self) -> bool {
        self.root.has_any_rules() || self.dig.has_rules()
    }

    /// Whether the rules, and `-H`, keep an entry.
    #[inline]
    fn keep(
        &self,
        rel: &[u8],
        leaf: &[u8],
        is_dir: bool,
        show_hidden: bool,
        scratch: &mut EntryScratch,
    ) -> bool {
        scratch.reset();
        let kind = if is_dir {
            EntryKind::Dir
        } else {
            EntryKind::File
        };
        let verdict = self.root.entry_verdict(self.dig, rel, leaf, kind, scratch);
        let hidden = leaf[0] == b'.' && !show_hidden && !hidden_allowed(false, verdict);
        !hidden && verdict != Some(true)
    }
}

/// How the entries of one directory are treated, whatever they are.
#[derive(Clone, Copy)]
struct DirPlan {
    entry_depth: usize,
    /// Whether subdirectories are entered.
    descend: bool,
    /// Whether entries are printed.
    emit: bool,
}

impl DirPlan {
    fn new(s: &Search<'_>, depth: usize) -> DirPlan {
        let entry_depth = depth + 1;
        let at = entry_depth as u64;
        DirPlan {
            entry_depth,
            descend: depth_lt(at, s.opts.max_depth),
            emit: at >= s.opts.min_depth && depth_le(at, s.opts.max_depth),
        }
    }
}

/// The settings of the loop over kernel records.
#[derive(Clone, Copy)]
struct DentPlan {
    show_hidden: bool,
    descend: bool,
    emit: bool,
    color: bool,
    /// The kinds that are printed, or 0 for all.
    kinds: u16,
    /// Whether an entry must be asked for its metadata.
    stat: bool,
    path_mode: Option<PathDirMode>,
}

/// The settings of the loop over kernel records for this directory, or `None` when the search
/// needs the general loop.
fn dent_plan(
    s: &Search<'_>,
    sink: &Sink<'_>,
    plan: DirPlan,
    view: &DirView<'_>,
) -> Option<DentPlan> {
    let opts = s.opts;
    let general = !sink.is_batchable()
        || opts.follow
        || opts.one_file_system
        || opts.prune
        || !opts.ignore_contain.is_empty()
        || plan.entry_depth >= MAX_DEPTH
        || s.mask & (WANT_EXEC | WANT_SPECIAL) != 0
        // `-t e` alone also asks directories, and its errors are reported by the general loop.
        || (s.mask & WANT_EMPTY != 0 && (s.mask != WANT_EMPTY | WANT_FILE || opts.show_errors))
        // One listing of macOS answers the metadata of all entries.
        || (s.want_meta && s.meta_in_listing)
        || (sink.style.color && s.pat.on_path);
    if general {
        return None;
    }
    let mut emit = plan.emit;
    let mut kinds = s.mask & !WANT_EMPTY;
    if !opts.meta.sizes.is_empty() {
        let sizable = WANT_FILE | WANT_LINK;
        kinds = if kinds == 0 { sizable } else { kinds & sizable };
        emit &= kinds != 0;
    }
    let mut path_mode = None;
    if s.pat.on_path && emit {
        path_mode = Some(s.pat.path_dir_mode(view.abs_dir));
        emit = path_mode != Some(PathDirMode::None);
    }
    Some(DentPlan {
        show_hidden: opts.hidden,
        descend: plan.descend,
        emit,
        color: sink.style.color,
        kinds,
        stat: s.want_meta,
        path_mode,
    })
}

/// What is needed besides the directory to print its entries.
pub(crate) struct Printer<'p, 's, O> {
    pub(crate) search: &'p Search<'p>,
    pub(crate) scratch: &'p mut Scratch,
    pub(crate) sink: &'p mut Sink<'s>,
    pub(crate) out: &'p mut O,
    pub(crate) diags: &'p mut Vec<Diag>,
}

/// What `Printer::load` has read of a directory.
pub(crate) enum Loaded {
    /// The directory has no entries.
    Empty,
    /// All records are in the one buffer.
    Records(DirCursor, bool),
    /// The names are in the list.
    List,
}

impl<O: Output> Printer<'_, '_, O> {
    /// Whether a file can never be printed here, so that listing it is of no use.
    fn drops_files(&self, plan: DirPlan) -> bool {
        let mask = self.search.mask;
        !plan.emit || (mask != 0 && mask & (WANT_FILE | WANT_EXEC | WANT_EMPTY) == 0)
    }

    /// Whether the pattern can already be asked while names are listed.
    fn can_match_early(&self) -> bool {
        let pat = self.search.pat;
        !pat.is_empty() && !pat.on_path && !self.sink.style.color
    }

    /// Reads the directory before anything is printed, because an ignore file in it can come last.
    pub(crate) fn load(
        &mut self,
        view: &DirView<'_>,
        sorted: bool,
    ) -> Result<(Loaded, DirMeta), Errno> {
        let s = self.search;
        let plan = DirPlan::new(s, view.depth);
        let drop_files = self.drops_files(plan);
        let early = self.can_match_early();
        let keep_file =
            |leaf: &[u8]| !drop_files && s.ext.matches(leaf) && (!early || s.pat.is_match(leaf));
        if !sorted && dent_plan(s, self.sink, plan, view).is_some() {
            return self.load_records(view, keep_file);
        }
        let cfg = RawListConfig {
            scan_ignore_dots: !s.opts.no_ignore,
            sort_entries: sorted,
            // A `!` in an `--ignore-file` can still show a hidden entry.
            drop_hidden: s.no_rules() && !s.opts.hidden,
            nul_terminate: true,
            filter_files: true,
            follow: s.opts.follow,
            want_meta: s.want_meta,
            ..RawListConfig::default()
        };
        let Scratch {
            dent, names, items, ..
        } = &mut *self.scratch;
        let dots = list_dir_raw(view.dir, cfg, keep_file, dent, names, items)?;
        Ok((Loaded::List, dots))
    }

    /// Keeps the records of a directory that fits one read. A larger one becomes a list.
    fn load_records(
        &mut self,
        view: &DirView<'_>,
        mut keep_file: impl FnMut(&[u8]) -> bool,
    ) -> Result<(Loaded, DirMeta), Errno> {
        let mut dots = DirMeta::default();
        let scan_dots = !self.search.opts.no_ignore;
        let Scratch {
            dent,
            dent_more,
            names,
            items,
            ..
        } = &mut *self.scratch;
        let chunk = if view.depth == 0 {
            ROOT_DENT_CHUNK
        } else {
            DENT_CHUNK
        };
        let mut first = DirCursor::new();
        if !first.read_chunk(view.dir, dent, chunk)? {
            return Ok((Loaded::Empty, dots));
        }
        let mut any = false;
        let mut has_dir = false;
        while let Some(ent) = first.next_in_chunk(dent)? {
            any = true;
            has_dir |= matches!(ent.dtype, libc::DT_DIR | libc::DT_UNKNOWN);
            if scan_dots && dent[ent.name_off] == b'.' {
                let leaf = &dent[ent.name_off..][..ent.name_len];
                dots.record(leaf, || resolve_dirent_kind(view.dir, dent, &ent));
            }
        }
        if first.is_last_chunk() {
            let loaded = if any {
                Loaded::Records(first, has_dir)
            } else {
                Loaded::Empty
            };
            return Ok((loaded, dots));
        }
        let mut rest = first.clone();
        let mut more = rest.read_chunk(view.dir, dent_more, 4096)?;
        if !more {
            let loaded = if any {
                Loaded::Records(first, has_dir)
            } else {
                Loaded::Empty
            };
            return Ok((loaded, dots));
        }
        names.clear();
        items.clear();
        let mut add = |cursor: &mut DirCursor, dent: &[u8], dots: Option<&mut DirMeta>| {
            let mut dots = dots;
            while let Some(ent) = cursor.next_in_chunk(dent)? {
                let leaf = &dent[ent.name_off..][..ent.name_len];
                let kind = resolve_dirent_kind(view.dir, dent, &ent);
                if let Some(dots) = &mut dots
                    && scan_dots
                    && leaf[0] == b'.'
                {
                    dots.record(leaf, || kind);
                }
                if kind == FileKind::File && !keep_file(leaf) {
                    continue;
                }
                let too_big = |_| Errno(libc::ENOMEM);
                items.push(RawDirItem {
                    off: u32::try_from(names.len()).map_err(too_big)?,
                    len: leaf.len() as u32,
                    kind,
                    ino: ent.ino,
                    meta: BulkMeta::none(),
                });
                names.extend_from_slice(leaf);
                names.push(0);
            }
            Ok::<(), Errno>(())
        };
        first.rewind_chunk();
        add(&mut first, dent, None)?;
        while more {
            add(&mut rest, dent_more, Some(&mut dots))?;
            more = rest.read_chunk(view.dir, dent_more, DENT_CHUNK)?;
        }
        Ok((Loaded::List, dots))
    }

    /// Prints a loaded directory, and calls `child` for each subdirectory to enter, with its chain.
    pub(crate) fn print(
        &mut self,
        view: &mut DirView<'_>,
        loaded: Loaded,
        rules: Rules<'_>,
        mut child: impl FnMut(&[u8], u32),
    ) -> Result<(), Errno> {
        let s = self.search;
        let mut plan = DirPlan::new(s, view.depth);
        match loaded {
            Loaded::Empty => Ok(()),
            Loaded::Records(mut cursor, has_dir) => {
                plan.descend &= has_dir;
                let Some(dents) = dent_plan(s, self.sink, plan, view) else {
                    return Ok(());
                };
                if !has_dir && (!dents.emit || dents.kinds == WANT_DIR) {
                    return Ok(());
                }
                cursor.rewind_chunk();
                let dent = std::mem::take(&mut self.scratch.dent);
                let rules = rules.any().then_some(rules);
                let result = self.write_records(view, dents, rules, cursor, &dent, &mut child);
                self.scratch.dent = dent;
                result
            }
            Loaded::List => {
                self.print_list(view, plan, rules, child);
                Ok(())
            }
        }
    }

    /// Reads and prints a directory where no ignore rule can apply.
    pub(crate) fn stream(
        &mut self,
        view: &mut DirView<'_>,
        mut child: impl FnMut(&[u8], u32),
    ) -> Result<(), Errno> {
        let s = self.search;
        let plan = DirPlan::new(s, view.depth);
        if let Some(dents) = dent_plan(s, self.sink, plan, view) {
            let mut cursor = DirCursor::new();
            let mut dent = std::mem::take(&mut self.scratch.dent);
            let mut result = Ok(());
            loop {
                match cursor.read_chunk(view.dir, &mut dent, DENT_CHUNK) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(errno) => {
                        result = Err(errno);
                        break;
                    }
                }
                let chunk = cursor.clone();
                result = self.write_records(view, dents, None, chunk, &dent, &mut child);
                if result.is_err() || self.out.stopped(self.sink) {
                    break;
                }
            }
            self.scratch.dent = dent;
            return result;
        }
        if s.want_meta {
            // One bulk listing per directory costs less than one call per entry.
            let empty = RootIgnore::empty();
            let dig = DirIgnore::root(false);
            let (loaded, _) = self.load(view, false)?;
            let rules = Rules {
                root: &empty,
                dig: &dig,
            };
            return self.print(view, loaded, rules, child);
        }
        let parent_dev = self.parent_dev(view);
        let mut cursor = DirCursor::new();
        let mut dent = std::mem::take(&mut self.scratch.dent);
        let result = (|| {
            while cursor.read_chunk(view.dir, &mut dent, DENT_CHUNK)? {
                while let Some(ent) = cursor.next_in_chunk(&dent)? {
                    if self.out.stopped(self.sink) {
                        return Ok(());
                    }
                    let leaf = &dent[ent.name_off..][..ent.name_len];
                    if !s.opts.hidden && leaf[0] == b'.' {
                        continue;
                    }
                    let mut kind = resolve_dirent_kind(view.dir, &dent, &ent);
                    if s.opts.follow
                        && kind == FileKind::Symlink
                        && let Ok(st) = view
                            .dir
                            .fstatat(cstr_in(&dent, ent.name_off, ent.name_len)?, true)
                    {
                        kind = st.kind();
                    }
                    let is_dir = kind == FileKind::Dir;
                    if s.excluded(view.rel, leaf, is_dir, &mut self.scratch.entry) {
                        continue;
                    }
                    let item = Entry {
                        names: &dent,
                        off: ent.name_off,
                        len: ent.name_len,
                        kind,
                        meta: BulkMeta::none(),
                    };
                    self.visit(view, plan, item, parent_dev, &mut child);
                }
            }
            Ok(())
        })();
        self.scratch.dent = dent;
        result
    }

    /// The loop over kernel records.
    fn write_records(
        &mut self,
        view: &mut DirView<'_>,
        plan: DentPlan,
        rules: Option<Rules<'_>>,
        mut cursor: DirCursor,
        dent: &[u8],
        child: &mut impl FnMut(&[u8], u32),
    ) -> Result<(), Errno> {
        let s = self.search;
        let DirView {
            dir, rel, abs_dir, ..
        } = view;
        let entry_scratch = &mut self.scratch.entry;
        let probe = &mut self.scratch.probe;
        let excludes = s.excl.is_active();
        let mut batch = self.sink.batch(view.disp);
        while let Some(ent) = cursor.next_in_chunk(dent)? {
            let leaf = &dent[ent.name_off..][..ent.name_len];
            if leaf[0] == b'.' && !plan.show_hidden && rules.is_none() {
                continue;
            }
            let kind = resolve_dirent_kind(dir, dent, &ent);
            let is_dir = kind == FileKind::Dir;
            let wanted = plan.emit && (plan.kinds == 0 || plan.kinds & kind_bit(kind) != 0);
            if !(wanted || is_dir && plan.descend) {
                continue;
            }
            let kept = |scratch: &mut EntryScratch| {
                !(excludes && s.excluded(rel, leaf, is_dir, scratch))
                    && rules.is_none_or(|rules| {
                        rules.keep(rel, leaf, is_dir, plan.show_hidden, scratch)
                    })
            };
            // A directory that is ignored is not entered either, so it is asked first. A file is
            // asked last, because most do not match the pattern.
            if is_dir && !kept(entry_scratch) {
                continue;
            }
            if wanted && s.ext.matches(leaf) {
                let span = match plan.path_mode {
                    Some(mode) => s.pat.matches_in_dir(mode, abs_dir, leaf).then_some((0, 0)),
                    None if plan.color => s.pat.span(leaf),
                    None => s.pat.is_match(leaf).then_some((0, 0)),
                };
                if let Some(span) = span
                    && (is_dir || kept(entry_scratch))
                    && (!plan.stat || {
                        let name = cstr_in(dent, ent.name_off, ent.name_len)?;
                        passes_probe(s, Target::In(dir, name), kind, leaf, probe)
                    })
                    && !batch.push(self.out, leaf, span, is_dir)
                {
                    return Ok(());
                }
            }
            if is_dir && plan.descend {
                child(leaf, 0);
            }
        }
        Ok(())
    }

    fn parent_dev(&self, view: &DirView<'_>) -> Option<u64> {
        self.search
            .opts
            .one_file_system
            .then(|| heme_walk::dir_dev(view.dir))
            .flatten()
    }

    fn print_list(
        &mut self,
        view: &mut DirView<'_>,
        plan: DirPlan,
        rules: Rules<'_>,
        mut child: impl FnMut(&[u8], u32),
    ) {
        if !plan.emit && !plan.descend {
            return;
        }
        let s = self.search;
        let names = std::mem::take(&mut self.scratch.names);
        let mut items = std::mem::take(&mut self.scratch.items);
        let any_rules = rules.any();
        if s.excl.is_active() || any_rules {
            let Scratch { entry, kept, .. } = &mut *self.scratch;
            kept.clear();
            kept.extend(items.iter().copied().filter(|item| {
                let leaf = item.name(&names);
                let is_dir = item.kind == FileKind::Dir;
                if !any_rules && leaf[0] == b'.' && !s.opts.hidden {
                    return false;
                }
                !s.excluded(view.rel, leaf, is_dir, entry)
                    && (!any_rules || rules.keep(view.rel, leaf, is_dir, s.opts.hidden, entry))
            }));
            std::mem::swap(&mut items, kept);
        } else if !s.opts.hidden {
            items.retain(|item| item.name(&names)[0] != b'.');
        }
        let simple =
            !s.want_meta && !s.pat.on_path && dent_plan(s, self.sink, plan, view).is_some();
        if simple {
            self.write_list(view.disp, plan, &names, &items, &mut child);
        } else {
            let parent_dev = self.parent_dev(view);
            for item in &items {
                if self.out.stopped(self.sink) {
                    break;
                }
                let entry = Entry {
                    names: &names,
                    off: item.off as usize,
                    len: item.len as usize,
                    kind: item.kind,
                    meta: item.meta,
                };
                self.visit(view, plan, entry, parent_dev, &mut child);
            }
        }
        self.scratch.names = names;
        self.scratch.items = items;
    }

    /// The loop over listed names that need no other filter.
    fn write_list(
        &mut self,
        disp: &[u8],
        plan: DirPlan,
        names: &[u8],
        items: &[RawDirItem],
        child: &mut impl FnMut(&[u8], u32),
    ) {
        let s = self.search;
        let color = self.sink.style.color;
        // `load` has already matched the files.
        let early = self.can_match_early();
        let mut batch = self.sink.batch(disp);
        for item in items {
            let leaf = item.name(names);
            let is_dir = item.kind == FileKind::Dir;
            if plan.emit && (s.mask == 0 || s.mask & kind_bit(item.kind) != 0) {
                let listed = item.kind == FileKind::File;
                let span = if !listed && !s.ext.matches(leaf) {
                    None
                } else if color {
                    s.pat.span(leaf)
                } else if (listed && early) || s.pat.is_match(leaf) {
                    Some((0, 0))
                } else {
                    None
                };
                if let Some(span) = span
                    && !batch.push(self.out, leaf, span, is_dir)
                {
                    return;
                }
            }
            if is_dir && plan.descend {
                child(leaf, 0);
            }
        }
    }

    /// One entry of the general loop: every filter, then `child` for a directory to enter.
    fn visit(
        &mut self,
        view: &mut DirView<'_>,
        plan: DirPlan,
        entry: Entry<'_>,
        parent_dev: Option<u64>,
        child: &mut impl FnMut(&[u8], u32),
    ) {
        let s = self.search;
        let is_dir = entry.kind == FileKind::Dir;
        let leaf = entry.leaf();
        if is_dir && s.child_contains_marker(view.dir, leaf) {
            return;
        }
        let deep = plan.entry_depth >= MAX_DEPTH;
        let mut chain = 0;
        if is_dir && let Some(guard) = &view.guard {
            chain = guard.id;
            let st = entry.cstr().and_then(|name| view.dir.fstatat(name, true));
            if let Ok(st) = st {
                match guard.enter((st.dev(), st.ino()), plan.descend && !deep) {
                    Some(id) => chain = id,
                    None => {
                        self.diags.push(Diag::Loop(view.child_path(leaf)));
                        return;
                    }
                }
            }
        }
        let will_descend = is_dir && plan.descend && !deep;
        if is_dir && plan.descend && deep {
            self.diags.push(Diag::DepthCap(view.child_path(leaf)));
        }
        let emitted = plan.emit && self.consider(view, entry, will_descend);
        if !will_descend || (s.opts.prune && emitted) {
            return;
        }
        let crosses = parent_dev.is_some_and(|dev| {
            let Entry {
                names, off, len, ..
            } = entry;
            child_crosses_mount(view.dir, names, off, len, s.opts.follow, dev)
        });
        if !crosses {
            child(leaf, chain);
        }
    }

    /// Prints one entry when it passes every filter, and returns whether it did.
    fn consider(&mut self, view: &mut DirView<'_>, entry: Entry<'_>, will_descend: bool) -> bool {
        let s = self.search;
        let leaf = entry.leaf();
        let gate = s.gate(entry.kind, leaf);
        if gate == EntryGate::Drop {
            return false;
        }
        let dash: &[u8] = if view.disp.is_empty() && leaf[0] == b'-' {
            b"./"
        } else {
            b""
        };
        let on_path = s.pat.on_path && !s.pat.is_empty();
        let span = if on_path {
            let len = view.abs_dir.len();
            view.abs_dir.extend_from_slice(leaf);
            let subject = view.abs_dir.len();
            let span = s.pat.span(view.abs_dir);
            view.abs_dir.truncate(len);
            let body = &mut self.scratch.path;
            body.clear();
            for part in [dash, view.disp, leaf] {
                body.extend_from_slice(part);
            }
            span.map(|span| span_in_printed(span, subject, body))
        } else {
            s.pat.span(leaf)
        };
        let Some(span) = span else {
            return false;
        };
        if let EntryGate::Probe(needs) = gate {
            let Ok(name) = entry.cstr() else {
                return false;
            };
            let target = Target::In(view.dir, name);
            let buf = &mut self.scratch.probe;
            let follow = s.opts.follow;
            match probe_entry(target, needs, entry.kind, follow, entry.meta, s.opts, buf) {
                ProbeOutcome::Pass => {}
                ProbeOutcome::Reject => return false,
                ProbeOutcome::ReadErr => {
                    // A directory that is entered reports the error itself.
                    if !will_descend {
                        self.diags.push(Diag::ReadErr(view.child_path(leaf)));
                    }
                    return false;
                }
            }
        }
        let is_dir = entry.kind == FileKind::Dir;
        let (prefix, body) = if on_path {
            (&b""[..], self.scratch.path.as_slice())
        } else if dash.is_empty() {
            (view.disp, leaf)
        } else {
            (dash, leaf)
        };
        self.out.emit(self.sink, prefix, body, span, is_dir);
        if self.sink.is_due() {
            self.out.flush(self.sink);
        }
        true
    }
}

/// One entry of the general loop. A NUL follows its name in `names`.
#[derive(Clone, Copy)]
struct Entry<'e> {
    names: &'e [u8],
    off: usize,
    len: usize,
    kind: FileKind,
    meta: BulkMeta,
}

impl<'e> Entry<'e> {
    #[inline]
    fn leaf(&self) -> &'e [u8] {
        &self.names[self.off..][..self.len]
    }

    fn cstr(&self) -> Result<&'e std::ffi::CStr, Errno> {
        cstr_in(self.names, self.off, self.len)
    }
}

/// The metadata filters for an entry of the loop over kernel records.
fn passes_probe(
    s: &Search<'_>,
    target: Target<'_>,
    kind: FileKind,
    leaf: &[u8],
    buf: &mut Vec<u8>,
) -> bool {
    match s.gate(kind, leaf) {
        EntryGate::Drop => false,
        EntryGate::Emit => true,
        EntryGate::Probe(needs) => {
            let meta = BulkMeta::none();
            probe_entry(target, needs, kind, false, meta, s.opts, buf) == ProbeOutcome::Pass
        }
    }
}
