//! Reads the index of a Git repository: versions 2 to 4, with SHA-1 or SHA-256 object names.
//!
//! The entry count of the header is never trusted beyond what the buffer can hold, every read is
//! bounded, and what follows the entries must divide into whole extensions up to the checksum.

/// The largest index that is read.
pub(crate) const MAX_INDEX_BYTES: u64 = 256 * 1024 * 1024;
/// The most bytes that the paths of a version 4 index may unfold to.
pub(crate) const MAX_PATH_SLAB_BYTES: usize = MAX_INDEX_BYTES as usize;
/// The longest path, `PATH_MAX`.
const MAX_PATH: usize = 4096;

/// A second word of flags follows.
pub(crate) const FLAG_EXTENDED: u16 = 0x4000;
/// Where the two bits of the merge stage are.
pub(crate) const FLAG_STAGE_SHIFT: u16 = 12;
/// The length of the path. All bits are set for a length that does not fit.
pub(crate) const FLAG_NAME_MASK: u16 = 0x0fff;
const NAME_SATURATED: usize = 0x0fff;

/// The file is absent on purpose, by a sparse checkout.
pub(crate) const EXT_SKIP_WORKTREE: u16 = 0x4000;
/// Added with `git add -N`: there is no object yet.
pub(crate) const EXT_INTENT_TO_ADD: u16 = 0x2000;

const MODE_KIND_MASK: u32 = 0xf000;
/// The exact mode of a sparse directory.
pub(crate) const MODE_DIR: u32 = 0x4000;
const MODE_LINK: u32 = 0xa000;
/// A submodule: a commit, and a directory in the worktree.
pub(crate) const MODE_GITLINK: u32 = 0xe000;

/// The extensions that allow sparse directories and empty paths of a split index.
const EXT_SDIR: &[u8; 4] = b"sdir";
const EXT_LINK: &[u8; 4] = b"link";

/// Why an index or a repository cannot be used. The numbers are byte offsets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Error {
    TooShort(usize),
    BadMagic,
    UnsupportedVersion(u32),
    Truncated(usize),
    BadEntry(usize),
    BadPath(usize),
    BadExtension(usize),
    BadChecksum(usize),
    /// An extension that must not be skipped, because entries would be missing without it.
    UnsupportedExtension(u32),
    NotARepo,
    /// A `.git` or `commondir` file names no usable directory.
    BadGitFile,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::TooShort(at) => write!(f, "the git index ends early (at byte {at})"),
            Error::BadMagic => f.write_str("the git index is not a DIRC index"),
            Error::UnsupportedVersion(version) => write!(
                f,
                "the git index version {version} is not supported (2 through 4)"
            ),
            Error::Truncated(at) => write!(f, "the git index is truncated (at byte {at})"),
            Error::BadEntry(at) => {
                write!(f, "the git index holds a malformed entry (at byte {at})")
            }
            Error::BadPath(at) => write!(f, "the git index holds a malformed path (at byte {at})"),
            Error::BadExtension(at) => write!(
                f,
                "the git index holds a malformed extension (at byte {at})"
            ),
            Error::BadChecksum(at) => {
                write!(f, "the git index checksum does not match (at byte {at})")
            }
            Error::UnsupportedExtension(code) => write!(
                f,
                "the git index needs a split or sparse-directory extension (signature {code})"
            ),
            Error::NotARepo => {
                f.write_str("not a git repository (no .git directory found above it)")
            }
            Error::BadGitFile => f.write_str("the .git file holds no usable git directory"),
        }
    }
}

/// The hash of the object names and of the checksum.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hash {
    Sha1,
    Sha256,
}

impl Hash {
    pub(crate) fn len(self) -> usize {
        match self {
            Hash::Sha1 => 20,
            Hash::Sha256 => 32,
        }
    }

    /// Ten words of file metadata, the object name and the flags.
    fn entry_header(self) -> usize {
        42 + self.len()
    }

    pub(crate) fn digest(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Hash::Sha1 => <sha1::Sha1 as sha1::Digest>::digest(bytes).to_vec(),
            Hash::Sha256 => <sha2::Sha256 as sha2::Digest>::digest(bytes).to_vec(),
        }
    }

    /// The first byte of the checksum at the end of `bytes` that is wrong.
    fn checksum_mismatch(self, bytes: &[u8]) -> Option<usize> {
        let at = bytes.len() - self.len();
        let got = self.digest(&bytes[..at]);
        let differs = got.iter().zip(&bytes[at..]).position(|(a, b)| a != b);
        differs.map(|i| at + i)
    }
}

/// What a read keeps. `--tracked` keeps everything, as `git ls-files` does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    /// Drop the copies of a path with a merge conflict.
    pub(crate) only_merged: bool,
    pub(crate) include_intent_to_add: bool,
    pub(crate) include_skip_worktree: bool,
    /// `None` tries SHA-1 and then SHA-256.
    pub(crate) object: Option<Hash>,
}

impl Options {
    pub(crate) fn all() -> Options {
        Options {
            only_merged: false,
            include_intent_to_add: true,
            include_skip_worktree: true,
            object: None,
        }
    }

    fn keeps(self, flags: u16, extended: u16) -> bool {
        !(self.only_merged && stage_of(flags) != 0
            || !self.include_intent_to_add && extended & EXT_INTENT_TO_ADD != 0
            || !self.include_skip_worktree && extended & EXT_SKIP_WORKTREE != 0)
    }
}

/// 0, or which copy of a path with a merge conflict this is.
fn stage_of(flags: u16) -> u16 {
    flags >> FLAG_STAGE_SHIFT & 3
}

/// One tracked path. The path itself is a part of [`Index::paths`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Entry {
    path_off: u32,
    path_len: u32,
    pub(crate) mode: u32,
    pub(crate) mtime_s: u32,
    pub(crate) size: u32,
    pub(crate) flags: u16,
    pub(crate) extended: u16,
}

/// The type of file that a mode names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryType {
    File,
    Link,
    Submodule,
}

/// A decoded index.
#[derive(Debug)]
pub(crate) struct Index {
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) version: u32,
    /// The entries that the file declares, before the options dropped any.
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) declared: u32,
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) object: Hash,
    /// Whether the paths are in the order of their bytes, which Git keeps.
    pub(crate) sorted: bool,
    pub(crate) entries: Vec<Entry>,
    /// Where the paths are: in the file itself, or unfolded from version 4.
    pub(crate) paths: Vec<u8>,
}

/// A path to list, relative to the directory that was asked for.
#[derive(Clone, Copy)]
pub(crate) struct Listed<'i> {
    pub(crate) path: &'i [u8],
    pub(crate) entry: &'i Entry,
}

impl Listed<'_> {
    pub(crate) fn kind(&self) -> EntryType {
        match self.entry.mode & MODE_KIND_MASK {
            MODE_GITLINK => EntryType::Submodule,
            MODE_LINK => EntryType::Link,
            _ => EntryType::File,
        }
    }
}

impl Index {
    /// The index of a repository where nothing was ever staged.
    pub(crate) fn empty(object: Hash) -> Index {
        Index {
            version: 0,
            declared: 0,
            object,
            sorted: true,
            entries: Vec::new(),
            paths: Vec::new(),
        }
    }

    pub(crate) fn path(&self, entry: &Entry) -> &[u8] {
        let from = entry.path_off as usize;
        &self.paths[from..from + entry.path_len as usize]
    }

    /// The entries below the directory `prefix`, with or without its last separator, in the order
    /// of the index. An empty prefix is the whole repository.
    pub(crate) fn list(
        &self,
        prefix: &[u8],
        options: Options,
    ) -> impl Iterator<Item = Listed<'_>> + use<'_> {
        let base = prefix.strip_suffix(b"/").unwrap_or(prefix).to_vec();
        let (range, strip) = if prefix.is_empty() {
            (0..self.entries.len(), 0)
        } else if self.sorted {
            (self.dir_range(&base), base.len() + 1)
        } else {
            (0..self.entries.len(), base.len() + 1)
        };
        // A sorted index has found exactly the right entries.
        let check = !self.sorted && strip > 0;
        self.entries[range].iter().filter_map(move |entry| {
            let path = self.path(entry);
            let below = !check || compare_dir_prefix(path, &base).is_eq();
            (below && options.keeps(entry.flags, entry.extended)).then(|| Listed {
                path: &path[strip..],
                entry,
            })
        })
    }

    /// The entries below the directory `base` of a sorted index.
    pub(crate) fn dir_range(&self, base: &[u8]) -> std::ops::Range<usize> {
        let compare = |entry: &Entry| compare_dir_prefix(self.path(entry), base);
        let from = self.entries.partition_point(|e| compare(e).is_lt());
        let to = self.entries.partition_point(|e| compare(e).is_le());
        from..to
    }
}

/// Where `path` is relative to the paths below the directory `base`: equal when it is one of them.
pub(crate) fn compare_dir_prefix(path: &[u8], base: &[u8]) -> std::cmp::Ordering {
    let common = path.len().min(base.len());
    let order = path[..common].cmp(&base[..common]);
    if order.is_ne() {
        return order;
    }
    match path[common..] {
        [] => std::cmp::Ordering::Less,
        // The directory itself comes before what is in it.
        [b'/'] => std::cmp::Ordering::Less,
        [byte, ..] => byte.cmp(&b'/'),
    }
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_be_bytes(word)
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from(bytes[at]) << 8 | u16::from(bytes[at + 1])
}

/// Decodes an index.
pub(crate) fn parse_with(bytes: Vec<u8>, options: Options) -> Result<Index, Error> {
    if bytes.len() < 12 {
        return Err(Error::TooShort(bytes.len()));
    }
    if &bytes[..4] != b"DIRC" {
        return Err(Error::BadMagic);
    }
    let version = be32(&bytes, 4);
    if !(2..=4).contains(&version) {
        return Err(Error::UnsupportedVersion(version));
    }
    let decoded = match options.object {
        Some(hash) => parse_layout(&bytes, options, hash, version),
        None => parse_either(&bytes, options, version),
    };
    let mut index = decoded?;
    if version < 4 && !index.entries.is_empty() {
        // The file holds these paths whole, so nothing is copied.
        index.paths = bytes;
    }
    Ok(index)
}

/// Tries SHA-1 and then SHA-256. When both refuse, the better diagnosis is the one whose checksum
/// is right, and then the one that got further.
fn parse_either(bytes: &[u8], options: Options, version: u32) -> Result<Index, Error> {
    let short = match parse_layout(bytes, options, Hash::Sha1, version) {
        Err(error) if !matches!(error, Error::TooShort(_)) => error,
        done => return done,
    };
    let long = match parse_layout(bytes, options, Hash::Sha256, version) {
        Err(error) => error,
        done => return done,
    };
    let intact = |hash: Hash, error: Error| match error {
        Error::UnsupportedExtension(_) => true,
        Error::BadChecksum(_) | Error::TooShort(_) => false,
        _ => bytes.len() >= 12 + hash.len() && hash.checksum_mismatch(bytes).is_none(),
    };
    let rank = |error: Error| match error {
        Error::UnsupportedExtension(_) => 4,
        Error::BadChecksum(_) => 3,
        Error::BadExtension(_) => 2,
        Error::BadEntry(_) | Error::BadPath(_) => 1,
        _ => 0,
    };
    let (short_ok, long_ok) = (intact(Hash::Sha1, short), intact(Hash::Sha256, long));
    let take_long = if short_ok == long_ok {
        rank(long) > rank(short)
    } else {
        long_ok
    };
    Err(if take_long { long } else { short })
}

/// How a path passed its checks. The last two need an extension, which comes after all entries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PathKind {
    Normal,
    SparseDir,
    /// The empty path of a split index.
    SplitReplace,
}

/// The fixed part of an entry.
struct Header {
    flags: u16,
    extended: u16,
    mode: u32,
    /// Where the path starts.
    path_at: usize,
}

fn read_header(
    bytes: &[u8],
    at: usize,
    limit: usize,
    len: usize,
    version: u32,
) -> Result<Header, Error> {
    if len > limit - at {
        return Err(Error::Truncated(at));
    }
    let mut header = Header {
        flags: be16(bytes, at + len - 2),
        extended: 0,
        mode: be32(bytes, at + 24),
        path_at: at + len,
    };
    if header.flags & FLAG_EXTENDED != 0 {
        if version < 3 {
            return Err(Error::BadEntry(at));
        }
        if limit - header.path_at < 2 {
            return Err(Error::Truncated(header.path_at));
        }
        header.extended = be16(bytes, header.path_at);
        if header.extended & !(EXT_SKIP_WORKTREE | EXT_INTENT_TO_ADD) != 0 {
            return Err(Error::BadEntry(at));
        }
        header.path_at += 2;
    }
    Ok(header)
}

impl Header {
    fn entry(&self, bytes: &[u8], at: usize, path_off: usize, path_len: usize) -> Entry {
        Entry {
            path_off: path_off as u32,
            path_len: path_len as u32,
            mode: self.mode,
            mtime_s: be32(bytes, at + 8),
            size: be32(bytes, at + 36),
            flags: self.flags,
            extended: self.extended,
        }
    }

    /// The length that the flags give a path which starts with `kept` known bytes. The NUL is
    /// looked up there first, and searched for only when it is elsewhere.
    fn suffix_len(
        &self,
        bytes: &[u8],
        from: usize,
        limit: usize,
        kept: usize,
    ) -> Result<usize, Error> {
        let hint = usize::from(self.flags & FLAG_NAME_MASK);
        if let Some(len) = hint.checked_sub(kept)
            && hint < NAME_SATURATED
            && len < limit - from
            && bytes[from + len] == 0
        {
            // An earlier NUL makes the path unsafe, which is the same error.
            return Ok(len);
        }
        memchr::memchr(0, &bytes[from..limit]).ok_or(Error::Truncated(from))
    }
}

/// The entries of one layout, while they are read.
struct Decoded {
    entries: Vec<Entry>,
    /// The unfolded paths of version 4.
    slab: Vec<u8>,
    sorted: bool,
    /// The first entry that needs each extension.
    sparse: Option<usize>,
    split: Option<usize>,
    /// Where the extensions start.
    end: usize,
}

fn parse_layout(bytes: &[u8], options: Options, hash: Hash, version: u32) -> Result<Index, Error> {
    let header_len = hash.entry_header();
    if bytes.len() < 12 + hash.len() {
        return Err(Error::TooShort(bytes.len()));
    }
    let limit = bytes.len() - hash.len();
    let declared = be32(bytes, 8);
    // The smallest entry is a header, one byte of path and its NUL.
    if u64::from(declared) * (header_len as u64 + 1) > (limit - 12) as u64 {
        return Err(Error::Truncated(12));
    }
    let mut decoded = Decoded {
        entries: Vec::new(),
        slab: Vec::new(),
        sorted: true,
        sparse: None,
        split: None,
        end: 12,
    };
    let result = if version == 4 {
        read_folded(bytes, limit, declared, header_len, options, &mut decoded)
    } else {
        read_plain(
            bytes,
            limit,
            version,
            declared,
            header_len,
            options,
            &mut decoded,
        )
    };
    result?;
    let extensions = scan_extensions(&bytes[..limit], decoded.end)?;
    if let Some(at) = hash.checksum_mismatch(bytes) {
        return Err(Error::BadChecksum(at));
    }
    let sparse = decoded.sparse.filter(|_| !extensions.has_sdir);
    let split = decoded.split.filter(|_| !extensions.has_link);
    if let Some(at) = sparse.into_iter().chain(split).min() {
        return Err(Error::BadPath(at));
    }
    if let Some(code) = extensions.refused {
        return Err(Error::UnsupportedExtension(code));
    }
    Ok(Index {
        version,
        declared,
        object: hash,
        sorted: decoded.sorted,
        entries: decoded.entries,
        paths: decoded.slab,
    })
}

impl Decoded {
    fn note(&mut self, kind: PathKind, at: usize) {
        match kind {
            PathKind::Normal => {}
            PathKind::SparseDir => _ = self.sparse.get_or_insert(at),
            PathKind::SplitReplace => _ = self.split.get_or_insert(at),
        }
    }

    /// Reserves room once the first entry has proven that the layout is right.
    fn reserve(&mut self, declared: u32) {
        if self.entries.capacity() == 0 {
            self.entries.reserve((declared as usize).min(65_536));
        }
    }
}

/// Versions 2 and 3: whole paths, and entries padded to eight bytes.
fn read_plain(
    bytes: &[u8],
    limit: usize,
    version: u32,
    declared: u32,
    header_len: usize,
    options: Options,
    out: &mut Decoded,
) -> Result<(), Error> {
    let mut at = 12;
    let mut previous: &[u8] = b"";
    for _ in 0..declared {
        let header = read_header(bytes, at, limit, header_len, version)?;
        let from = header.path_at;
        let len = header.suffix_len(bytes, from, limit, 0)?;
        let path = &bytes[from..from + len];
        check_path(0, len, header.flags, at)?;
        let kind = check_path_kind(path, 0, &header, at)?;
        let padded = (from - at + len + 8) & !7;
        if padded > limit - at {
            return Err(Error::Truncated(at));
        }
        out.note(kind, at);
        out.sorted = out.sorted && previous <= path;
        previous = path;
        if options.keeps(header.flags, header.extended) {
            out.reserve(declared);
            out.entries.push(header.entry(bytes, at, from, len));
        }
        at += padded;
    }
    out.end = at;
    Ok(())
}

/// Version 4: each path gives the bytes to drop from the end of the previous one and what follows.
fn read_folded(
    bytes: &[u8],
    limit: usize,
    declared: u32,
    header_len: usize,
    options: Options,
    out: &mut Decoded,
) -> Result<(), Error> {
    let mut at = 12;
    // The previous path is at the end of the slab, unless the options dropped its entry.
    let mut dropped: Vec<u8> = Vec::new();
    let (mut previous_len, mut in_slab) = (0, true);
    for _ in 0..declared {
        let header = read_header(bytes, at, limit, header_len, 4)?;
        let strip_at = header.path_at;
        let (strip, from) = read_varint(&bytes[..limit], strip_at)
            .filter(|&(strip, _)| strip <= previous_len)
            .ok_or(Error::BadPath(strip_at))?;
        let kept = previous_len - strip;
        let suffix_len = header.suffix_len(bytes, from, limit, kept)?;
        let suffix = &bytes[from..from + suffix_len];
        let len = kept + suffix_len;
        let keep = options.keeps(header.flags, header.extended);
        let used = out.slab.len();
        check_path(if keep { used } else { 0 }, len, header.flags, at)?;
        let next_was = {
            let previous = if in_slab {
                &out.slab[used - previous_len..]
            } else {
                &dropped[..]
            };
            // Git drops no byte that it would add again, so an order cannot be told here.
            if strip > 0 && suffix.first().is_none_or(|&first| previous[kept] >= first) {
                out.sorted = false;
            }
            used - if in_slab { previous_len } else { 0 }
        };
        let path = if keep {
            if in_slab {
                out.slab.extend_from_within(next_was..next_was + kept);
            } else {
                out.slab.extend_from_slice(&dropped[..kept]);
            }
            out.slab.extend_from_slice(suffix);
            &out.slab[used..]
        } else {
            if in_slab {
                dropped.clear();
                dropped.extend_from_slice(&out.slab[next_was..next_was + kept]);
            } else {
                dropped.truncate(kept);
            }
            dropped.extend_from_slice(suffix);
            &dropped[..]
        };
        let kind = check_path_kind(path, kept, &header, at)?;
        out.note(kind, at);
        if keep {
            out.reserve(declared);
            out.entries.push(header.entry(bytes, at, used, len));
        }
        (previous_len, in_slab) = (len, keep);
        at = from + suffix_len + 1;
    }
    out.end = at;
    Ok(())
}

/// Git's variable-length number at `at`, and where it ends.
fn read_varint(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut at = at;
    let mut byte = *bytes.get(at)?;
    let mut value = usize::from(byte & 0x7f);
    while byte & 0x80 != 0 {
        // No path is that long, so what follows cannot matter.
        if value > MAX_PATH {
            return None;
        }
        at += 1;
        byte = *bytes.get(at)?;
        value = (value + 1) << 7 | usize::from(byte & 0x7f);
    }
    (value <= MAX_PATH).then_some((value, at + 1))
}

/// Refuses a path that is too long, that does not fit in `slab_len` used bytes, or whose length is
/// not the one in the flags.
pub(crate) fn check_path(slab_len: usize, len: usize, flags: u16, at: usize) -> Result<(), Error> {
    let fits = slab_len <= MAX_PATH_SLAB_BYTES && len <= MAX_PATH_SLAB_BYTES - slab_len;
    let hint = usize::from(flags & FLAG_NAME_MASK);
    if len > MAX_PATH || !fits || hint != len.min(NAME_SATURATED) {
        return Err(Error::BadPath(at));
    }
    Ok(())
}

/// Accepts a path that stays in the worktree, a sparse directory with its last separator, or an
/// empty path. The first `kept` bytes come from a path that was checked before.
fn check_path_kind(
    path: &[u8],
    kept: usize,
    header: &Header,
    at: usize,
) -> Result<PathKind, Error> {
    if path.is_empty() {
        return Ok(PathKind::SplitReplace);
    }
    let (body, kind) = if header.mode & MODE_KIND_MASK == MODE_DIR {
        let dir = path
            .strip_suffix(b"/")
            .filter(|_| header.mode == MODE_DIR && header.extended & EXT_SKIP_WORKTREE != 0);
        (dir.ok_or(Error::BadPath(at))?, PathKind::SparseDir)
    } else {
        (path, PathKind::Normal)
    };
    let kept = kept.min(body.len());
    let segment = after_last_slash(&body[..kept]);
    if is_safe_from(body, segment, kept) {
        Ok(kind)
    } else {
        Err(Error::BadPath(at))
    }
}

/// Where the last segment of `path` starts.
pub(crate) fn after_last_slash(path: &[u8]) -> usize {
    memchr::memrchr(b'/', path).map_or(0, |at| at + 1)
}

/// Whether a path can only name something in the worktree, on every system: it is relative, has no
/// drive, backslash or NUL, and no segment is empty, `.`, `..` or `.git`.
#[cfg(test)]
pub(crate) fn is_safe(path: &[u8]) -> bool {
    is_safe_from(path, 0, 0)
}

/// [`is_safe`] for a path that was found safe before `kept`, where the segment at `segment` is.
fn is_safe_from(path: &[u8], segment: usize, kept: usize) -> bool {
    if kept <= 1 && path.len() >= 2 && path[1] == b':' && path[0].is_ascii_alphabetic() {
        return false;
    }
    let mut start = segment;
    for (i, &byte) in path.iter().enumerate().skip(kept) {
        // Few bytes are below the slash or are a backslash.
        if byte > b'/' && byte != b'\\' {
            continue;
        }
        match byte {
            0 | b'\\' => return false,
            b'/' => {
                if is_bad_segment(&path[start..i]) {
                    return false;
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    !is_bad_segment(&path[start..])
}

#[inline(always)]
fn is_bad_segment(segment: &[u8]) -> bool {
    match segment.first() {
        None => true,
        Some(b'.') => matches!(segment, b"." | b".." | b".git"),
        Some(_) => false,
    }
}

/// What follows the entries.
#[derive(Default)]
struct Extensions {
    /// The first one that may not be skipped.
    refused: Option<u32>,
    has_sdir: bool,
    has_link: bool,
}

/// Walks the extensions from `from` to the end of `bytes`, which has no checksum any more. Only a
/// signature that starts with an uppercase letter may be skipped, and even after another one all
/// of them must be whole.
fn scan_extensions(bytes: &[u8], from: usize) -> Result<Extensions, Error> {
    let mut found = Extensions::default();
    let mut at = from;
    while at < bytes.len() {
        let left = bytes.len() - at;
        if left < 8 || be32(bytes, at + 4) as usize > left - 8 {
            return Err(Error::BadExtension(from));
        }
        let signature = &bytes[at..at + 4];
        if !signature[0].is_ascii_uppercase() {
            found.refused.get_or_insert(be32(bytes, at));
            found.has_sdir |= signature == EXT_SDIR;
            found.has_link |= signature == EXT_LINK;
        }
        at += 8 + be32(bytes, at + 4) as usize;
    }
    Ok(found)
}
