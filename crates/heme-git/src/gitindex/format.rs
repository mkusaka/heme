//! `pkg/gitindex/format.blood`.
use super::*;

/// The index versions this reader accepts. A buffer declaring anything outside 2..=4 (a v5, or a
/// pre-2 index) is refused rather than guessed at.
pub const MIN_VERSION: u32 = 2;

pub const MAX_VERSION: u32 = 4;

/// The longest tracked path this reader accepts, the `PATH_MAX` every host can hold.
pub const MAX_PATH: u64 = 4096;

/// `flags` bit 14: a version 3+ entry carries a second 16-bit flags word.
pub const FLAG_EXTENDED: u16 = 0x4000;

/// The 2-bit conflict stage, bits 12-13 of `flags`.
pub const FLAG_STAGE_SHIFT: u16 = 12;

/// The 12-bit name-length hint, saturated at `0xFFF` for a longer path.
pub const FLAG_NAME_MASK: u16 = 0x0FFF;

pub const NAME_SATURATED: u64 = 0x0FFF;

/// Extended bit 14: the worktree copy is deliberately absent (sparse checkout).
pub const EXT_SKIP_WORKTREE: u16 = 0x4000;

/// Extended bit 13: added with `git add -N`, so no blob exists yet.
pub const EXT_INTENT_TO_ADD: u16 = 0x2000;

/// `S_IFGITLINK`: the entry names a submodule commit, not a file in this worktree.
pub const MODE_GITLINK: u32 = 0xE000;

/// Why an index buffer or a repository location cannot be used. Parsing is fail-closed: each of
/// these is returned, never a trap and never a silently short list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The buffer is smaller than its header and trailing checksum require.
    TooShort(u64),
    /// The first four bytes are not `DIRC`.
    BadMagic,
    /// The declared on-disk version is outside 2..=4.
    UnsupportedVersion(u32),
    /// A record, path or extension ran past the buffer's end.
    Truncated(u64),
    /// A record's fields contradict its version's layout (an extended bit in v2, or a reserved
    /// extended flag bit in v3+). Padding bytes are skipped unchecked, as git does.
    BadEntry(u64),
    /// A path is empty, longer than [[MAX_PATH]], or contradicts its length hint.
    BadPath(u64),
    /// The extension area does not decompose into `(signature, size)` blocks up to the checksum.
    BadExtension(u64),
    /// The trailing hash does not match the bytes before it.
    BadChecksum(u64),
    /// The index needs a mandatory extension this reader does not implement (a split index or a
    /// sparse-directory index), so listing it would silently lose entries. `code` is the 4-byte
    /// signature read big-endian.
    UnsupportedExtension(u32),
    /// No ancestor of the start directory holds a `.git`.
    NotARepo,
    /// A `.git` file or a `commondir` file does not hold a usable path.
    BadGitFile,
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::TooShort(v0) => write!(f, "Error.TooShort {{ at: {} }}", v0),
            Error::BadMagic => f.write_str("Error.BadMagic"),
            Error::UnsupportedVersion(v0) => {
                write!(f, "Error.UnsupportedVersion {{ version: {} }}", v0)
            }
            Error::Truncated(v0) => write!(f, "Error.Truncated {{ at: {} }}", v0),
            Error::BadEntry(v0) => write!(f, "Error.BadEntry {{ at: {} }}", v0),
            Error::BadPath(v0) => write!(f, "Error.BadPath {{ at: {} }}", v0),
            Error::BadExtension(v0) => write!(f, "Error.BadExtension {{ at: {} }}", v0),
            Error::BadChecksum(v0) => write!(f, "Error.BadChecksum {{ at: {} }}", v0),
            Error::UnsupportedExtension(v0) => {
                write!(f, "Error.UnsupportedExtension {{ code: {} }}", v0)
            }
            Error::NotARepo => f.write_str("Error.NotARepo"),
            Error::BadGitFile => f.write_str("Error.BadGitFile"),
        }
    }
}

/// Which conflict stages a read keeps. The index holds up to three stages for an unmerged path;
/// [[StagePolicy.Stage0]] (the default) drops those copies, so a conflict contributes no tracked
/// path until it is resolved, while [[StagePolicy.All]] keeps them, which is what
/// `git ls-files` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StagePolicy {
    Stage0,
    All,
}
rt::shown_piece!(StagePolicy);
impl std::fmt::Display for StagePolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StagePolicy::Stage0 => f.write_str("StagePolicy.Stage0"),
            StagePolicy::All => f.write_str("StagePolicy.All"),
        }
    }
}

/// Per-read knobs: which stages and entry flags survive, which hash layout the buffer uses, and
/// whether to retain per-entry OIDs and sub-second mtimes (disabled by default so path-only
/// consumers such as `bfd --tracked` pay zero extra allocation or copy cost).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub stages: StagePolicy,
    /// Keep `git add -N` entries, which name a path with no blob yet (`git ls-files` does).
    pub include_intent_to_add: bool,
    /// Keep `--skip-worktree` entries, whose file may be absent from the worktree.
    pub include_skip_worktree: bool,
    /// [[git.ObjectFormat.Auto]] tries a SHA-1 buffer first and a SHA-256 one second, so both
    /// object formats read without consulting the repository config.
    pub object: crate::git::ObjectFormat,
    /// Also capture each kept entry's raw OID bytes and `mtime_ns` into parallel slabs on [[Index]].
    pub include_oids: bool,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Options {{ stages: {}, include_intent_to_add: {}, include_skip_worktree: {}, object: {}, include_oids: {} }}",
            self.stages,
            self.include_intent_to_add,
            self.include_skip_worktree,
            rt::Shown(&self.object),
            self.include_oids
        )
    }
}

impl Options {
    pub fn default() -> Options {
        Options {
            stages: StagePolicy::Stage0,
            include_intent_to_add: true,
            include_skip_worktree: true,
            object: crate::git::ObjectFormat::Auto,
            include_oids: false,
        }
    }
}

impl Options {
    /// Every entry, conflicts included: the view `git ls-files` prints.
    pub fn all() -> Options {
        Options {
            stages: StagePolicy::All,
            include_intent_to_add: true,
            include_skip_worktree: true,
            object: crate::git::ObjectFormat::Auto,
            include_oids: false,
        }
    }
}

impl Options {
    /// Stage-0 entries with OIDs and `mtime_ns` retained (for tree-to-index and worktree diffs).
    pub fn with_oids() -> Options {
        Options {
            include_oids: true,
            stages: StagePolicy::Stage0,
            include_intent_to_add: true,
            include_skip_worktree: true,
            object: crate::git::ObjectFormat::Auto,
        }
    }
}

impl Options {
    /// Every entry including conflicts, with OIDs and `mtime_ns` retained (for `git.status`).
    pub fn all_with_oids() -> Options {
        Options {
            stages: StagePolicy::All,
            include_oids: true,
            include_intent_to_add: true,
            include_skip_worktree: true,
            object: crate::git::ObjectFormat::Auto,
        }
    }
}

impl Options {
    /// Whether `e` survives these options' stage and flag filters.
    pub fn keeps(self, e: Entry) -> bool {
        if matches!(self.stages, StagePolicy::Stage0) && !e.stage0() {
            return false;
        }
        if !self.include_intent_to_add && e.intent_to_add() {
            return false;
        }
        if !self.include_skip_worktree && e.skip_worktree() {
            return false;
        }
        true
    }
}

/// One decoded index entry; its path is `index.paths[path_off .. path_off + path_len]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub(crate) path_off: u32,
    pub(crate) path_len: u32,
    pub mode: u32,
    pub mtime_s: u32,
    pub size: u32,
    pub flags: u16,
    pub extended: u16,
    pub stage: u8,
}
rt::shown_piece!(Entry);
impl std::fmt::Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Entry {{ path_off: {}, path_len: {}, mode: {}, mtime_s: {}, size: {}, flags: {}, extended: {}, stage: {} }}",
            self.path_off,
            self.path_len,
            self.mode,
            self.mtime_s,
            self.size,
            self.flags,
            self.extended,
            self.stage
        )
    }
}

impl Entry {
    pub fn stage0(self) -> bool {
        self.stage == 0
    }
}

impl Entry {
    pub fn skip_worktree(self) -> bool {
        (self.extended & EXT_SKIP_WORKTREE) != 0
    }
}

impl Entry {
    pub fn intent_to_add(self) -> bool {
        (self.extended & EXT_INTENT_TO_ADD) != 0
    }
}

impl Entry {
    /// The entry's path, borrowed from the index's path slab.
    pub fn path(self, ix: &Index) -> &[u8] {
        let slab = &ix.paths[..];
        let off: u64 = self.path_off as u64;
        &slab[off as usize..(off + self.path_len as u64) as usize]
    }
}

/// One decoded node from Git's optional `TREE` cache-tree index extension.
#[derive(Clone, Debug)]
pub struct CacheTreeEntry {
    /// Repo-relative directory path (`""` for the repository root, `"pkg/git"` for a subdir).
    pub path: Str,
    /// Valid covered stage-0 entry count (`>= 0`), or `-1` when invalidated.
    pub entry_count: i32,
    /// Cached tree object ID (meaningful only when `entry_count >= 0`).
    pub oid: crate::git::Oid,
}

/// Decoded `TREE` cache-tree extension decoded on demand via [[Index.cache_tree]].
#[derive(Clone, Debug)]
pub struct CacheTree {
    pub(crate) nodes: Vec<CacheTreeEntry>,
}

impl CacheTree {
    pub fn empty() -> CacheTree {
        CacheTree { nodes: Vec::new() }
    }
}

impl CacheTree {
    /// Returns `(entry_count, tree_oid)` for the root directory when present and valid (`entry_count >= 0`).
    pub fn root(&self) -> Option<(u32, crate::git::Oid)> {
        if self.nodes.is_empty() {
            return None;
        }
        if self.nodes[0].path.is_empty() && self.nodes[0].entry_count >= 0 {
            return Some((self.nodes[0].entry_count as u32, self.nodes[0].oid));
        }
        None
    }
}

impl CacheTree {
    /// Looks up a valid (`entry_count >= 0`) `TREE` cache-tree entry for `dir_path` (`""` for root,
    /// `"pkg/git"` for a subdirectory without trailing slash).
    pub fn find(&self, dir_path: &[u8]) -> Option<(u32, crate::git::Oid)> {
        let n: u64 = self.nodes.len() as u64;
        if n == 0 {
            return None;
        }
        if dir_path.is_empty() {
            return self.root();
        }
        let mut lo: u64 = 0;
        let mut hi: u64 = n;
        while lo < hi {
            let mid: u64 = lo + ((hi - lo) >> 1u64);
            match rt::bytes::cmp(self.nodes[mid as usize].path.as_bytes(), dir_path) {
                Ordering::Less => {
                    lo = mid + 1;
                }
                Ordering::Greater => {
                    hi = mid;
                }
                Ordering::Equal => {
                    if self.nodes[mid as usize].entry_count >= 0 {
                        return Some((
                            self.nodes[mid as usize].entry_count as u32,
                            self.nodes[mid as usize].oid,
                        ));
                    }
                    return None;
                }
            }
        }
        None
    }
}

/// A decoded index: entry metadata in index order plus the one path slab they index into, and
/// optional parallel OID, `mtime_ns`, and raw `TREE` cache-tree bytes when parsed with
/// `Options { include_oids: true }`.
#[derive(Clone, Debug)]
pub struct Index {
    /// The version the buffer declared; `0` only for [[Index.empty]] (no index file on disk).
    pub version: u32,
    /// How many entries the file declared, before the options dropped any.
    pub declared: u32,
    /// The hash layout the buffer decoded with — never [[git.ObjectFormat.Auto]].
    pub object: crate::git::ObjectFormat,
    pub(crate) sorted: bool,
    pub(crate) has_conflicts: bool,
    pub(crate) has_intent_to_add: bool,
    pub(crate) has_gitlinks: bool,
    pub(crate) entries: Vec<Entry>,
    pub(crate) paths: Vec<u8>,
    pub(crate) oids: Vec<u8>,
    pub(crate) stat_meta: Vec<StatMeta>,
    pub(crate) tree_ext: Vec<u8>,
}

impl Index {
    /// The index of a repository whose `git init` has not staged anything: no entries, version `0`.
    pub fn empty() -> Index {
        Index {
            version: 0,
            declared: 0,
            object: crate::git::ObjectFormat::Sha1,
            sorted: true,
            has_conflicts: false,
            has_intent_to_add: false,
            has_gitlinks: false,
            entries: Vec::new(),
            paths: Vec::new(),
            oids: Vec::new(),
            stat_meta: Vec::new(),
            tree_ext: Vec::new(),
        }
    }
}

impl Index {
    pub fn len(&self) -> u64 {
        self.entries.len() as u64
    }
}

impl Index {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Index {
    pub fn is_sorted(&self) -> bool {
        self.sorted
    }
}

impl Index {
    pub fn has_conflicts(&self) -> bool {
        self.has_conflicts
    }
}

impl Index {
    pub fn has_intent_to_add(&self) -> bool {
        self.has_intent_to_add
    }
}

impl Index {
    pub fn has_gitlinks(&self) -> bool {
        self.has_gitlinks
    }
}

impl Index {
    /// Decodes Git's optional `TREE` cache-tree extension on demand (returns an empty [[CacheTree]]
    /// if absent, parsed without `include_oids`, or malformed). Keeping decoding on demand ensures
    /// path-only consumers such as `bfd --tracked` never pull cache-tree or `git.Oid` code into
    /// their binaries.
    pub fn cache_tree(&self) -> CacheTree {
        if self.tree_ext.is_empty() {
            return CacheTree::empty();
        }
        CacheTree {
            nodes: parse_cache_tree(&self.tree_ext, self.object),
        }
    }
}

impl Index {
    /// The raw path slab backing all entries and [[Listed]] slices.
    #[inline(always)]
    pub fn path_slab(&self) -> &[u8] {
        &self.paths
    }
}

impl Index {
    /// The entry at `i`, or `None` outside the list.
    pub fn entry(&self, i: u64) -> Option<Entry> {
        if i >= self.entries.len() as u64 {
            return None;
        }
        Some(self.entries[i as usize])
    }
}

impl Index {
    /// The object ID of entry `i`, or `None` when out of bounds or parsed without `include_oids`.
    pub fn entry_oid(&self, i: u64) -> Option<crate::git::Oid> {
        if i >= self.entries.len() as u64 {
            return None;
        }
        let w: u64 = self.object.hash_len();
        let off: u64 = i * w;
        if off + w > self.oids.len() as u64 {
            return None;
        }
        let raw = &(&self.oids)[off as usize..(off + w) as usize];
        crate::git::Oid::try_from_bytes(self.object, raw)
    }
}

impl Index {
    /// The nanosecond fraction of `mtime` for entry `i`, or `None` when unavailable.
    pub fn entry_mtime_ns(&self, i: u64) -> Option<u32> {
        if i >= self.stat_meta.len() as u64 {
            return None;
        }
        Some(self.stat_meta[i as usize].mtime_ns)
    }
}

/// Extra per-entry stat fields retained alongside OIDs when `include_oids` is enabled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatMeta {
    pub(crate) mtime_ns: u32,
    pub(crate) ctime_s: u32,
    pub(crate) ctime_ns: u32,
    pub(crate) ino: u32,
}

/// Whether entry `i`'s cached `mtime_ns`, `ino`, and (on POSIX) `ctime` match `st`.
/// Returns `false` when `i` is out of bounds. Missing metadata (parsed without `include_oids`)
/// and unavailable zero sentinels (`ino == 0`, `ctime == (0, 0)`, or `st.changed.ns == 0`) are
/// skipped so callers fall back to hashing only on an observed mismatch; negative or
/// `> u32.MAX`-second `st.changed` returns `false` conservatively.
/// Package-internal; not public API.
pub fn index_stat_matches(ix: &Index, i: u64, st: Stat) -> bool {
    if i >= ix.entries.len() as u64 {
        return false;
    }
    if i >= ix.stat_meta.len() as u64 {
        return true;
    }
    let m: StatMeta = ix.stat_meta[i as usize];
    if st.modified.ns < 0 {
        return false;
    }
    let st_ns: i64 = st.modified.ns % 1_000_000_000;
    if m.mtime_ns as i64 != st_ns {
        return false;
    }
    if m.ino != 0 && st.inode != 0 {
        let st_ino: u32 = (st.inode & 0xFFFF_FFFF) as u32;
        if st_ino != m.ino {
            return false;
        }
    }
    let has_cached_ctime: bool = m.ctime_s != 0 || m.ctime_ns != 0;
    if has_cached_ctime && st.changed.ns != 0 {
        if st.changed.ns < 0 {
            return false;
        }
        let st_cs: i64 = st.changed.ns / 1_000_000_000;
        if st_cs > u32::MAX as i64 {
            return false;
        }
        let st_cns: i64 = st.changed.ns % 1_000_000_000;
        if st_cs != m.ctime_s as i64 || st_cns != m.ctime_ns as i64 {
            return false;
        }
    }
    true
}

impl Index {
    /// Finds the first entry index whose path equals `path`, using binary search when sorted.
    pub fn find(&self, path: &[u8]) -> Option<u64> {
        let entries = &self.entries[..];
        let slab = &self.paths[..];
        let n: u64 = entries.len() as u64;
        if n == 0 {
            return None;
        }
        if self.sorted {
            let mut lo: u64 = 0;
            let mut hi: u64 = n;
            while lo < hi {
                let mid: u64 = lo + ((hi - lo) >> 1u64);
                let e: Entry = entries[mid as usize];
                let off: u64 = e.path_off as u64;
                let ep = &slab[off as usize..(off + e.path_len as u64) as usize];
                match rt::bytes::cmp(ep, path) {
                    Ordering::Less => {
                        lo = mid + 1;
                    }
                    Ordering::Equal | Ordering::Greater => {
                        hi = mid;
                    }
                }
            }
            if lo < n {
                let e: Entry = entries[lo as usize];
                let off: u64 = e.path_off as u64;
                if rt::bytes::eq(
                    &slab[off as usize..(off + e.path_len as u64) as usize],
                    path,
                ) {
                    return Some(lo);
                }
            }
            return None;
        }
        for i in 0u64..n {
            let e: Entry = entries[i as usize];
            let off: u64 = e.path_off as u64;
            if rt::bytes::eq(
                &slab[off as usize..(off + e.path_len as u64) as usize],
                path,
            ) {
                return Some(i);
            }
        }
        None
    }
}

impl Index {
    /// Whether any entry in `ix` resides under directory `dir` (without trailing slash).
    pub fn has_dir_prefix(&self, dir: &[u8]) -> bool {
        let entries = &self.entries[..];
        let n: u64 = entries.len() as u64;
        if n == 0 || dir.is_empty() {
            return false;
        }
        let slab = &self.paths[..];
        if self.sorted {
            let lo: u64 = find_dir_prefix_lo(entries, slab, dir);
            return lo < n && cmp_dir_prefix(slab, entries[lo as usize], dir) == 0;
        }
        for i in 0u64..n {
            if cmp_dir_prefix(slab, entries[i as usize], dir) == 0 {
                return true;
            }
        }
        false
    }
}

/// One tracked path selected for listing: the entry it came from and the `[off, len)` its path
/// occupies in [[Index.paths]], with the caller's directory prefix already stripped.
#[derive(Clone, Copy, Debug)]
pub struct Listed {
    pub(crate) entry: Entry,
    pub(crate) off: u32,
    pub(crate) len: u32,
}

impl Listed {
    /// The listed path, relative to the prefix the list was built with.
    pub fn path(self, ix: &Index) -> &[u8] {
        let slab = &ix.paths[..];
        let off: u64 = self.off as u64;
        &slab[off as usize..(off + self.len as u64) as usize]
    }
}

impl Listed {
    /// The listed path borrowed directly from a pre-fetched `ix.path_slab()`.
    #[inline(always)]
    pub fn path_in(self, slab: &[u8]) -> &[u8] {
        let off: u64 = self.off as u64;
        &slab[off as usize..(off + self.len as u64) as usize]
    }
}

impl Listed {
    /// The entry's POSIX file mode word.
    #[inline(always)]
    pub fn mode(self) -> u32 {
        self.entry.mode
    }
}

impl Listed {
    /// The underlying index entry.
    #[inline(always)]
    pub fn entry(self) -> Entry {
        self.entry
    }
}
