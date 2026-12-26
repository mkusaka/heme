//! What both engines share: how `hfd`'s flags become the settings of the walk, which entries they
//! admit, and how a path is printed.

use crate::cli::{Options, Want, When};
use crate::pair::{alpha_mask, eq_folded_lower, fold_word_mask, load_u32};
use crate::paths;
use crate::pattern::{Edge, Pattern, Span};
use crate::sys;
use heme_walk::os::{cstr_in, stat_path, with_cstr};
use heme_walk::{
    BulkMeta, DirCursor, DirFd, DirMeta, EntryKind, EntryScratch, Errno, FileKind, GitIgnorePolicy,
    Glob, IgnoreOptions, RootIgnore, ToolIgnore, build_root_ignore_with_tool_options,
    exclude_verdict_entry,
};
use std::ffi::CStr;
use std::os::fd::AsRawFd;

pub(crate) const WANT_FILE: u16 = 1;
pub(crate) const WANT_DIR: u16 = 2;
pub(crate) const WANT_LINK: u16 = 4;
pub(crate) const WANT_EMPTY: u16 = 8;
pub(crate) const WANT_EXEC: u16 = 16;
/// The special files, which only a mode tells apart.
pub(crate) const WANT_SOCKET: u16 = 32;
pub(crate) const WANT_PIPE: u16 = 64;
pub(crate) const WANT_BLOCK: u16 = 128;
pub(crate) const WANT_CHAR: u16 = 256;
pub(crate) const WANT_SPECIAL: u16 = WANT_SOCKET | WANT_PIPE | WANT_BLOCK | WANT_CHAR;

const EMPTY_DIR_CHUNK: usize = 4096;

pub(crate) fn build_want_mask(wants: &[Want]) -> u16 {
    wants.iter().fold(0, |mask, want| {
        mask | match want {
            Want::File => WANT_FILE,
            Want::Dir => WANT_DIR,
            Want::Link => WANT_LINK,
            Want::Empty => WANT_EMPTY,
            Want::Exec => WANT_EXEC,
            Want::Socket => WANT_SOCKET,
            Want::Pipe => WANT_PIPE,
            Want::Block => WANT_BLOCK,
            Want::Char => WANT_CHAR,
        }
    })
}

/// Everything a search reads and never changes.
pub(crate) struct Search<'a> {
    pub(crate) opts: &'a Options,
    pub(crate) pat: &'a Pattern,
    pub(crate) style: &'a crate::out::Style,
    /// Collects the records for `-x` instead of printing them.
    pub(crate) capture: bool,
    /// The current directory. Only `-a` and `-p` need it.
    pub(crate) cwd: Vec<u8>,
    /// The contents of each `--ignore-file`.
    pub(crate) custom_ignores: Vec<Vec<u8>>,
    pub(crate) global_ignore: Option<Vec<u8>>,
    pub(crate) mask: u16,
    pub(crate) ext: ExtFilter,
    pub(crate) excl: ExcludeFilter,
    /// Whether a filter reads metadata, which one bulk listing of macOS answers for a directory.
    pub(crate) want_meta: bool,
    /// Whether the system answers that in the listing.
    pub(crate) meta_in_listing: bool,
    pub(crate) keep_cwd_prefix: bool,
}

impl<'a> Search<'a> {
    pub(crate) fn new(
        opts: &'a Options,
        pat: &'a Pattern,
        style: &'a crate::out::Style,
        cwd: Vec<u8>,
        custom_ignores: Vec<Vec<u8>>,
    ) -> Search<'a> {
        let mask = build_want_mask(&opts.wants);
        // `-I` and `--no-ignore-vcs` read no global gitignore.
        let reads_global = !opts.no_ignore && opts.ignore_vcs;
        Search {
            opts,
            pat,
            style,
            capture: !opts.exec.is_empty(),
            cwd,
            custom_ignores,
            global_ignore: reads_global
                .then(|| heme_walk::resolve_global_ignore_vars(sys::env_var))
                .flatten(),
            mask,
            ext: ExtFilter::new(&opts.exts),
            excl: ExcludeFilter::new(&opts.excludes),
            want_meta: wants_bulk_meta(mask, opts),
            meta_in_listing: cfg!(target_os = "macos"),
            keep_cwd_prefix: keeps_cwd_prefix(opts),
        }
    }

    /// Whether no rule of any file can apply, so that entries can be printed while the directory
    /// is still read.
    pub(crate) fn no_rules(&self) -> bool {
        self.opts.no_ignore && self.custom_ignores.is_empty()
    }

    /// What the records of `raw_root` start with. With `-C` its base is cut off, and with `-a` the
    /// path is absolute.
    pub(crate) fn shown_prefix(&self, raw_root: &[u8]) -> Vec<u8> {
        let slashed = paths::with_slash(raw_root);
        if self.opts.absolute {
            return paths::with_slash(&paths::absolute(&self.cwd, &slashed));
        }
        let shown = if self.keep_cwd_prefix {
            slashed
        } else {
            paths::strip_dot_slash(&slashed).to_vec()
        };
        let Some(base) = &self.opts.base else {
            return shown;
        };
        match shown.strip_prefix(&paths::with_slash(base)[..]) {
            // `fd -C d '' .` prints `./one.txt`, and `fd -C d ''` prints `one.txt`.
            Some(b"") if self.keep_cwd_prefix => b"./".to_vec(),
            Some(rest) => rest.to_vec(),
            None => shown,
        }
    }

    /// Where the rules of `--ignore-file` are anchored for `raw_root`: its path below the base of
    /// the search, or empty when it is that base or outside it.
    fn ignore_anchor(&self, raw_root: &[u8]) -> Vec<u8> {
        ignore_anchor(self.opts.base.as_deref().unwrap_or(&self.cwd), raw_root)
    }

    /// The rules of one root: the files that the flags allow, then those of `--ignore-file`.
    pub(crate) fn root_ignore(
        &self,
        raw_root: &[u8],
        dir: &DirFd,
        dots: &DirMeta,
        errors: &mut Vec<String>,
    ) -> RootIgnore {
        let mut rules = build_root_ignore_with_tool_options(
            raw_root,
            dir,
            dots,
            ignore_policy(self.opts),
            self.global_ignore.as_deref(),
            ToolIgnore::FdIgnore,
            &ignore_options(self.opts),
            errors,
        );
        if !self.custom_ignores.is_empty() {
            let anchor = self.ignore_anchor(raw_root);
            for data in &self.custom_ignores {
                rules.add_custom_ignore_bytes(&anchor, data);
            }
        }
        rules
    }

    /// Decides on an entry from its kind and name alone.
    #[inline]
    pub(crate) fn gate(&self, kind: FileKind, leaf: &[u8]) -> EntryGate {
        filter_entry(self.mask, kind, leaf, self.opts, &self.ext)
    }

    #[inline]
    pub(crate) fn excluded(
        &self,
        parent_rel: &[u8],
        leaf: &[u8],
        is_dir: bool,
        scratch: &mut EntryScratch,
    ) -> bool {
        self.excl
            .excludes(&self.opts.excludes, parent_rel, leaf, is_dir, scratch)
    }

    /// Whether `dir`, or its child named by `prefix`, holds an `--ignore-contain` entry.
    pub(crate) fn contains_marker(&self, dir: &DirFd, prefix: &[u8]) -> bool {
        self.opts.ignore_contain.iter().any(|name| {
            // A name that cannot be looked up counts as missing.
            !name.is_empty()
                && with_cstr(&[prefix, name.as_bytes()].concat(), |path| {
                    dir.fstatat(path, false)
                })
                .is_ok()
        })
    }

    pub(crate) fn child_contains_marker(&self, dir: &DirFd, leaf: &[u8]) -> bool {
        !self.opts.ignore_contain.is_empty() && self.contains_marker(dir, &[leaf, b"/"].concat())
    }
}

/// When git's ignore files apply. `.ignore` and `.fdignore` are not among them.
pub(crate) fn ignore_policy(opts: &Options) -> GitIgnorePolicy {
    if opts.no_ignore || !opts.ignore_vcs {
        GitIgnorePolicy::Never
    } else if opts.require_git {
        GitIgnorePolicy::RepoOnly
    } else {
        GitIgnorePolicy::Always
    }
}

pub(crate) fn ignore_options(opts: &Options) -> IgnoreOptions {
    IgnoreOptions {
        no_ignore_dot: opts.no_ignore,
        no_ignore_global: opts.no_ignore,
        no_ignore_exclude: opts.no_ignore,
        no_ignore_parent: !opts.ignore_parent,
        ..IgnoreOptions::default()
    }
}

/// `raw_root` relative to `anchor`, without a leading `./` and trailing separators.
pub(crate) fn ignore_anchor(anchor: &[u8], raw_root: &[u8]) -> Vec<u8> {
    let mut root = raw_root;
    while let Some(rest) = root.strip_prefix(b"./") {
        root = rest;
        while let Some(rest) = root.strip_prefix(b"/") {
            root = rest;
        }
    }
    while root.len() > 1 && root.ends_with(b"/") {
        root = &root[..root.len() - 1];
    }
    let rel = if root.starts_with(b"/") {
        if !anchor.starts_with(b"/") {
            return Vec::new();
        }
        paths::relative(anchor, root)
    } else {
        root.to_vec()
    };
    if matches!(&rel[..], b"." | b"..") || rel.starts_with(b"../") {
        Vec::new()
    } else {
        rel
    }
}

/// Whether a relative result keeps its `./`: `fd` prints it for a root of the command line, with
/// `-0`, and in the paths it hands to a command.
pub(crate) fn keeps_cwd_prefix(opts: &Options) -> bool {
    match opts.strip {
        When::Auto => opts.roots_given || opts.print0 || !opts.exec.is_empty(),
        When::Always => false,
        When::Never => true,
    }
}

/// Maps a match in the absolute `subject_len` bytes onto the printed `body`. The two share their
/// end; a match that starts before it highlights nothing.
pub(crate) fn span_in_printed(span: Span, subject_len: usize, body: &[u8]) -> Span {
    let skip = if paths::has_dot_slash(body) { 2 } else { 0 };
    match subject_len.checked_sub(body.len() - skip) {
        Some(before) if span.0 >= before => (
            span.0 - before + skip,
            (span.1 - before + skip).min(body.len()),
        ),
        _ => (0, 0),
    }
}

/// Whether a filter reads the metadata of entries. Without one, no entry costs a call.
pub(crate) fn wants_bulk_meta(mask: u16, opts: &Options) -> bool {
    let meta = &opts.meta;
    mask & (WANT_EMPTY | WANT_EXEC | WANT_SPECIAL) != 0
        || !meta.sizes.is_empty()
        || meta.timed()
        || meta.owner.is_some()
}

/// What an entry still has to satisfy once its kind and name did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct EntryProbe {
    pub(crate) empty: bool,
    pub(crate) exec: bool,
    pub(crate) size: bool,
    pub(crate) time: bool,
    pub(crate) owner: bool,
    /// The special files that its mode may name. 0 when the kind has decided.
    pub(crate) special: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryGate {
    Drop,
    Probe(EntryProbe),
    Emit,
}

/// Applies `-t`, `-e` and the need for metadata, as `fd` does. The kinds of `-t` add up, while
/// `-t x` and `-t e` are conditions on all of them. Alone, `-t x` admits files and `-t e` files and
/// directories.
#[inline]
pub(crate) fn filter_entry(
    mask: u16,
    kind: FileKind,
    leaf: &[u8],
    opts: &Options,
    ext: &ExtFilter,
) -> EntryGate {
    let mut kinds = mask & !(WANT_EMPTY | WANT_EXEC);
    let empty = mask & WANT_EMPTY != 0;
    let exec = mask & WANT_EXEC != 0;
    if exec {
        kinds |= WANT_FILE;
    }
    if empty && kinds & (WANT_FILE | WANT_DIR) == 0 {
        kinds |= WANT_FILE | WANT_DIR;
    }
    let size = !opts.meta.sizes.is_empty();
    // `fd` sizes files only, but asks through a link first.
    let sizable = kind == FileKind::File || (kind == FileKind::Symlink && !opts.follow);
    if (size && !sizable) || !ext.matches(leaf) {
        return EntryGate::Drop;
    }
    let special = if kind == FileKind::Other {
        kinds & WANT_SPECIAL
    } else {
        0
    };
    if kinds != 0 && kinds & kind_bit(kind) == 0 && special == 0 {
        return EntryGate::Drop;
    }
    let probe = EntryProbe {
        empty,
        exec,
        size,
        time: opts.meta.timed(),
        owner: opts.meta.owner.is_some(),
        special,
    };
    if probe == EntryProbe::default() {
        EntryGate::Emit
    } else {
        EntryGate::Probe(probe)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ProbeOutcome {
    Pass,
    Reject,
    /// `-t e` could not read the entry.
    ReadErr,
}

/// Where a probed entry is: a name in an open directory, or a path.
#[derive(Clone, Copy)]
pub(crate) enum Target<'a> {
    In(&'a DirFd, &'a CStr),
    Path(&'a [u8]),
}

impl Target<'_> {
    fn stat(self, follow: bool) -> Result<heme_walk::Stat, Errno> {
        match self {
            Target::In(dir, leaf) => dir.fstatat(leaf, follow),
            Target::Path(path) => stat_path(path, follow),
        }
    }

    fn open_dir(self, follow: bool) -> Result<DirFd, Errno> {
        match self {
            Target::In(dir, leaf) => dir.open_dir_at(leaf, follow),
            Target::Path(path) => DirFd::open_path_bytes(path, follow),
        }
    }

    fn can_execute(self) -> bool {
        match self {
            Target::In(dir, leaf) => sys::can_execute(dir.as_raw_fd(), leaf),
            Target::Path(path) => {
                with_cstr(path, |path| Ok(sys::can_execute(libc::AT_FDCWD, path))) == Ok(true)
            }
        }
    }

    fn is_empty(self, kind: FileKind, follow: bool, buf: &mut Vec<u8>) -> Result<bool, Errno> {
        match kind {
            FileKind::Dir => {
                let dir = self.open_dir(follow)?;
                let first = DirCursor::new().next(&dir, buf, EMPTY_DIR_CHUNK)?;
                Ok(first.is_none())
            }
            FileKind::File => Ok(self.stat(follow)?.is_empty()),
            FileKind::Symlink | FileKind::Other => Ok(false),
        }
    }
}

/// Asks the metadata of an entry what `needs` wants to know. `meta` holds what a bulk listing has
/// already answered.
pub(crate) fn probe_entry(
    target: Target<'_>,
    needs: EntryProbe,
    kind: FileKind,
    follow: bool,
    meta: BulkMeta,
    opts: &Options,
    buf: &mut Vec<u8>,
) -> ProbeOutcome {
    use ProbeOutcome::{Pass, ReadErr, Reject};
    if needs.empty {
        let empty = if meta.present && kind == FileKind::File {
            Ok(meta.size == 0)
        } else {
            target.is_empty(kind, follow, buf)
        };
        match empty {
            Ok(true) => {}
            Ok(false) => return Reject,
            Err(_) => return ReadErr,
        }
    }
    // This follows a link, so a broken one is never executable.
    if needs.exec && !target.can_execute() {
        return Reject;
    }
    if !(needs.size || needs.time || needs.owner || needs.special != 0) {
        return Pass;
    }
    let filter = &opts.meta;
    // `fd` asks whether the target is a file and then measures the link itself.
    let link = needs.size && kind == FileKind::Symlink && !follow;
    let mode = if meta.present && !needs.owner && !link {
        if !filter.size_ok(meta.size) || !filter.time_ok(meta.mtime_ns) {
            return Reject;
        }
        u32::from(meta.mode)
    } else {
        let Ok(st) = target.stat(follow) else {
            return Reject;
        };
        if !filter.stat_ok(&st) {
            return Reject;
        }
        if link
            && !target
                .stat(true)
                .is_ok_and(|st| st.kind() == FileKind::File)
        {
            return Reject;
        }
        st.mode()
    };
    if needs.special == 0 || needs.special & special_bit(mode) != 0 {
        Pass
    } else {
        Reject
    }
}

/// The special file that a mode names, as a `WANT_` bit.
pub(crate) fn special_bit(mode: u32) -> u16 {
    match mode & 0o170_000 {
        0o140_000 => WANT_SOCKET,
        0o010_000 => WANT_PIPE,
        0o060_000 => WANT_BLOCK,
        0o020_000 => WANT_CHAR,
        _ => 0,
    }
}

#[inline(always)]
pub(crate) fn kind_bit(kind: FileKind) -> u16 {
    match kind {
        FileKind::File => WANT_FILE,
        FileKind::Dir => WANT_DIR,
        FileKind::Symlink => WANT_LINK,
        FileKind::Other => 0,
    }
}

/// The extensions of `-e`, lowercase, with what rejects most names at once. An extension may hold
/// dots (`tar.gz`), and a name needs something before it.
#[derive(Default)]
pub(crate) struct ExtFilter {
    /// One extension: its last byte and that byte's folding mask are compared first.
    single: Option<Single>,
    many: Vec<Box<[u8]>>,
    /// The length of the shortest matching name, and the last bytes that one can have.
    many_min_len: usize,
    many_last: [u64; 4],
}

struct Single {
    /// The extension with its dot.
    dotted: Box<[u8]>,
    last: u8,
    last_mask: u8,
    /// The first four bytes of `dotted` and their masks, when it has four.
    word: u32,
    word_mask: u32,
}

impl ExtFilter {
    pub(crate) fn new(exts: &[Vec<u8>]) -> ExtFilter {
        let mut filter = ExtFilter::default();
        match exts {
            [] => {}
            [ext] => {
                let dotted = [b".", &ext.to_ascii_lowercase()[..]].concat();
                let last = dotted[dotted.len() - 1];
                let long = dotted.len() >= 4;
                filter.single = Some(Single {
                    last,
                    last_mask: alpha_mask(last),
                    word: if long { load_u32(&dotted, 0) } else { 0 },
                    word_mask: if long { fold_word_mask(&dotted, 0) } else { 0 },
                    dotted: dotted.into(),
                });
            }
            _ => {
                filter.many_min_len = usize::MAX;
                for ext in exts {
                    let ext = ext.to_ascii_lowercase();
                    filter.many_min_len = filter.many_min_len.min(ext.len() + 2);
                    let last = ext.last().copied().unwrap_or(b'.');
                    filter.many_last[usize::from(last >> 6)] |= 1 << (last & 63);
                    filter.many.push(ext.into());
                }
            }
        }
        filter
    }

    #[inline(always)]
    pub(crate) fn matches(&self, leaf: &[u8]) -> bool {
        if let Some(single) = &self.single {
            return single.matches(leaf);
        }
        self.many.is_empty() || self.matches_many(leaf)
    }

    fn matches_many(&self, leaf: &[u8]) -> bool {
        if leaf.len() < self.many_min_len {
            return false;
        }
        let last = leaf[leaf.len() - 1].to_ascii_lowercase();
        if self.many_last[usize::from(last >> 6)] >> (last & 63) & 1 == 0 || leaf == b".." {
            return false;
        }
        self.many.iter().any(|ext| {
            let Some(dot) = leaf.len().checked_sub(ext.len() + 1).filter(|&dot| dot > 0) else {
                return false;
            };
            leaf[dot] == b'.' && eq_folded_lower(&leaf[dot + 1..], ext)
        })
    }
}

impl Single {
    #[inline(always)]
    fn matches(&self, leaf: &[u8]) -> bool {
        let len = self.dotted.len();
        // The name must have a byte before the dot.
        if leaf.len() <= len || leaf[leaf.len() - 1] | self.last_mask != self.last {
            return false;
        }
        let tail = &leaf[leaf.len() - len..];
        if len < 4 {
            return tail[0] == b'.' && eq_folded_lower(tail, &self.dotted) && leaf != b"..";
        }
        load_u32(tail, 0) | self.word_mask == self.word
            && (len == 4 || eq_folded_lower(&tail[4..len - 1], &self.dotted[4..len - 1]))
    }
}

/// An `-E` glob that only looks at one end of a name, or at all of it.
pub(crate) enum SimpleExcl {
    Suffix(Edge),
    Prefix(Edge),
    Exact(Box<[u8]>),
    Any,
}

/// The `-E` globs, compiled when all of them are simple.
pub(crate) enum ExcludeFilter {
    None,
    Simple(Vec<(SimpleExcl, bool)>),
    /// Matched as written.
    General,
}

impl SimpleExcl {
    /// `None` when `glob` needs the general matcher.
    fn parse(glob: &Glob) -> Option<SimpleExcl> {
        let pat = glob.pattern.as_slice();
        if glob.negated
            || glob.anchored
            || glob.case_insensitive
            || pat.iter().any(|b| b"?[]{}\\/".contains(b))
        {
            return None;
        }
        let mut lits = pat.split(|&b| b == b'*').filter(|lit| !lit.is_empty());
        let Some(lit) = lits.next() else {
            return Some(SimpleExcl::Any);
        };
        match (pat[0] == b'*', pat[pat.len() - 1] == b'*') {
            _ if lits.next().is_some() => None,
            (true, true) => None,
            (true, false) => Some(SimpleExcl::Suffix(Edge::suffix(lit, false))),
            (false, true) => Some(SimpleExcl::Prefix(Edge::prefix(lit, false))),
            (false, false) => Some(SimpleExcl::Exact(lit.into())),
        }
    }
}

impl ExcludeFilter {
    pub(crate) fn new(globs: &[Glob]) -> ExcludeFilter {
        let globs = globs.iter().filter(|glob| !glob.pattern.is_empty());
        let rules: Option<Vec<_>> = globs
            .map(|glob| SimpleExcl::parse(glob).map(|rule| (rule, glob.dir_only)))
            .collect();
        match rules {
            None => ExcludeFilter::General,
            Some(rules) if rules.is_empty() => ExcludeFilter::None,
            Some(rules) => ExcludeFilter::Simple(rules),
        }
    }

    #[inline(always)]
    pub(crate) fn is_active(&self) -> bool {
        !matches!(self, ExcludeFilter::None)
    }

    #[inline(always)]
    pub(crate) fn excludes(
        &self,
        globs: &[Glob],
        parent_rel: &[u8],
        leaf: &[u8],
        is_dir: bool,
        scratch: &mut EntryScratch,
    ) -> bool {
        match self {
            ExcludeFilter::None => false,
            ExcludeFilter::Simple(rules) => rules.iter().any(|(rule, dir_only)| {
                (is_dir || !dir_only)
                    && match rule {
                        SimpleExcl::Suffix(edge) => edge.ends(leaf),
                        SimpleExcl::Prefix(edge) => edge.starts(leaf),
                        SimpleExcl::Exact(lit) => leaf == &lit[..],
                        SimpleExcl::Any => true,
                    }
            }),
            ExcludeFilter::General => {
                let kind = if is_dir {
                    EntryKind::Dir
                } else {
                    EntryKind::File
                };
                scratch.reset();
                exclude_verdict_entry(globs, parent_rel, leaf, kind, scratch) == Some(true)
            }
        }
    }
}

#[inline]
pub(crate) fn depth_le(depth: u64, max_depth: Option<u64>) -> bool {
    max_depth.is_none_or(|max| depth <= max)
}

#[inline]
pub(crate) fn depth_lt(depth: u64, max_depth: Option<u64>) -> bool {
    max_depth.is_none_or(|max| depth < max)
}

/// Whether `--one-file-system` stops at the child `name` of `dir`: it is on another device. One
/// that cannot be read is not stopped here, so that opening it reports the error.
pub(crate) fn child_crosses_mount(
    dir: &DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    follow: bool,
    parent_dev: u64,
) -> bool {
    cstr_in(names, off, len)
        .and_then(|name| dir.fstatat(name, follow))
        .is_ok_and(|st| st.dev() != parent_dev)
}

/// A file or link named as a root, printed when the filters accept it.
pub(crate) fn consider_file_root(
    s: &Search<'_>,
    raw_root: &[u8],
    kind: FileKind,
    diags: &mut Vec<Diag>,
    mut emit: impl FnMut(&[u8], Span, bool),
) {
    // An explicit --min-depth above 0 leaves the roots out.
    if s.opts.min_depth_given && s.opts.min_depth > 0 {
        return;
    }
    let leaf = heme_walk::leaf_of_bytes(raw_root);
    let gate = s.gate(kind, leaf);
    if gate == EntryGate::Drop {
        return;
    }
    let body = if s.opts.absolute {
        paths::absolute(&s.cwd, raw_root)
    } else if s.keep_cwd_prefix {
        raw_root.to_vec()
    } else {
        paths::strip_dot_slash(raw_root).to_vec()
    };
    let span = if s.pat.on_path && !s.pat.is_empty() {
        let subject = paths::absolute(&s.cwd, raw_root);
        let span = s.pat.span(&subject);
        span.map(|span| span_in_printed(span, subject.len(), &body))
    } else {
        s.pat.span_in(&body, leaf)
    };
    let Some(span) = span else {
        return;
    };
    if let EntryGate::Probe(needs) = gate {
        let target = Target::Path(raw_root);
        let none = BulkMeta::none();
        match probe_entry(target, needs, kind, true, none, s.opts, &mut Vec::new()) {
            ProbeOutcome::Pass => {}
            ProbeOutcome::Reject => return,
            ProbeOutcome::ReadErr => {
                diags.push(Diag::ReadErr(text(raw_root)));
                return;
            }
        }
    }
    emit(&body, span, kind == FileKind::Dir);
}

/// What `--show-errors` reports, in the order it happened.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Diag {
    ReadErr(String),
    DepthCap(String),
    /// With `-L`, a link to a directory that it is in. It is neither printed nor entered.
    Loop(String),
}

impl std::fmt::Display for Diag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Diag::ReadErr(path) => write!(f, "{path} could not be read"),
            Diag::DepthCap(path) => write!(
                f,
                "{path}: maximum search depth ({}) exceeded",
                heme_walk::MAX_DEPTH
            ),
            Diag::Loop(path) => {
                write!(f, "File system loop found: {path} points to an ancestor")
            }
        }
    }
}

pub(crate) fn text(path: &[u8]) -> String {
    String::from_utf8_lossy(path).into_owned()
}

/// A directory to search, which checking it has already opened.
pub(crate) struct SearchRoot {
    pub(crate) path: Vec<u8>,
    pub(crate) dir: Option<DirFd>,
}

/// A finished search.
#[derive(Default)]
pub(crate) struct Outcome {
    pub(crate) found: bool,
    /// The number of records.
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) count: u64,
    /// The reader of standard output has gone away.
    pub(crate) closed: bool,
    pub(crate) captured: Vec<u8>,
    pub(crate) diags: Vec<Diag>,
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) workers: usize,
    /// Rules of directories that were never given back. 0 unless there is a leak.
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) dig_live: usize,
}
