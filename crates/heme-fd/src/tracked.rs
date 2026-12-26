//! `--tracked`: the file set comes from Git's index, so no directory is listed.
use crate::cli::Options;
use crate::glob;
use crate::ignore::{join, normalize_path};
use crate::out::FLUSH_AT;
use crate::paths;
use crate::sys::{self, Kind};
use crate::walk::{Search, ext_matches};
use std::io;

const MAX_INDEX: u64 = 256 * 1024 * 1024;
const MAX_POINTER: u64 = 64 * 1024;
const MAX_PATH: usize = 4096;
const SKIP_WORKTREE: u16 = 0x4000;
const INTENT_TO_ADD: u16 = 0x2000;
const KIND_MASK: u32 = 0xf000;
const DIRECTORY: u32 = 0x4000;
const LINK: u32 = 0xa000;
const GITLINK: u32 = 0xe000;

#[derive(Debug, PartialEq, Clone)]
enum Error {
    TooShort(usize),
    BadMagic,
    Version(u32),
    Truncated(usize),
    BadEntry(usize),
    BadPath(usize),
    BadExtension(usize),
    BadChecksum(usize),
    Extension(u32),
    NotARepo,
    BadGitFile,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::TooShort(at) => write!(f, "the git index ends early (at byte {at})"),
            Error::BadMagic => f.write_str("the git index is not a DIRC index"),
            Error::Version(v) => {
                write!(
                    f,
                    "the git index version {v} is not supported (2 through 4)"
                )
            }
            Error::Truncated(at) => write!(f, "the git index is truncated (at byte {at})"),
            Error::BadEntry(at) => {
                write!(f, "the git index holds a malformed entry (at byte {at})")
            }
            Error::BadPath(at) => write!(f, "the git index holds a malformed path (at byte {at})"),
            Error::BadExtension(at) => {
                write!(
                    f,
                    "the git index holds a malformed extension (at byte {at})"
                )
            }
            Error::BadChecksum(at) => {
                write!(f, "the git index checksum does not match (at byte {at})")
            }
            Error::Extension(code) => write!(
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

/// One tracked path and the mode the index recorded for it.
struct Entry {
    path: Vec<u8>,
    mode: u32,
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes(b[at..at + 2].try_into().expect("two bytes"))
}

#[derive(Clone, Copy)]
enum Hash {
    Sha1,
    Sha256,
}

impl Hash {
    fn len(self) -> usize {
        match self {
            Hash::Sha1 => 20,
            Hash::Sha256 => 32,
        }
    }

    /// Where the trailing checksum first differs from the bytes before it.
    fn mismatch(self, b: &[u8]) -> Option<usize> {
        let at = b.len() - self.len();
        let got = match self {
            Hash::Sha1 => <sha1::Sha1 as sha1::Digest>::digest(&b[..at]).to_vec(),
            Hash::Sha256 => <sha2::Sha256 as sha2::Digest>::digest(&b[..at]).to_vec(),
        };
        got.iter()
            .zip(&b[at..])
            .position(|(x, y)| x != y)
            .map(|i| at + i)
    }
}

/// Tries the SHA-1 layout, then SHA-256, and reports the refusal that got further.
fn parse_index(b: &[u8]) -> Result<Vec<Entry>, Error> {
    if b.len() < 12 {
        return Err(Error::TooShort(b.len()));
    }
    if &b[..4] != b"DIRC" {
        return Err(Error::BadMagic);
    }
    let version = be32(b, 4);
    if !(2..=4).contains(&version) {
        return Err(Error::Version(version));
    }
    let short = match parse_layout(b, version, Hash::Sha1) {
        Err(e) if !matches!(e, Error::TooShort(_)) => e,
        r => return r,
    };
    let long = match parse_layout(b, version, Hash::Sha256) {
        Err(e) => e,
        ok => return ok,
    };
    let intact = |h: Hash, e: &Error| match e {
        Error::Extension(_) => true,
        Error::BadChecksum(_) | Error::TooShort(_) => false,
        _ => b.len() >= 12 + h.len() && h.mismatch(b).is_none(),
    };
    let rank = |e: &Error| match e {
        Error::Extension(_) => 4,
        Error::BadChecksum(_) => 3,
        Error::BadExtension(_) => 2,
        Error::BadEntry(_) | Error::BadPath(_) => 1,
        _ => 0,
    };
    let (a, c) = (intact(Hash::Sha1, &short), intact(Hash::Sha256, &long));
    let pick_long = if a == c {
        rank(&long) > rank(&short)
    } else {
        c
    };
    Err(if pick_long { long } else { short })
}

fn parse_layout(b: &[u8], version: u32, hash: Hash) -> Result<Vec<Entry>, Error> {
    // Ten 32-bit stat fields, the object name, and the flags.
    let header = 42 + hash.len();
    if b.len() < 12 + hash.len() {
        return Err(Error::TooShort(b.len()));
    }
    let limit = b.len() - hash.len();
    let count = be32(b, 8) as usize;
    if count.saturating_mul(header + 1) > limit - 12 {
        return Err(Error::Truncated(12));
    }
    let mut out: Vec<Entry> = vec![];
    let (mut pos, mut sparse, mut split) = (12, None, None);
    let mut prev: Vec<u8> = vec![];
    for _ in 0..count {
        let start = pos;
        if header > limit - pos {
            return Err(Error::Truncated(pos));
        }
        let mode = be32(b, pos + 24);
        let flags = be16(b, pos + header - 2);
        pos += header;
        let mut extended = 0;
        if flags & 0x4000 != 0 {
            if version < 3 {
                return Err(Error::BadEntry(start));
            }
            if limit - pos < 2 {
                return Err(Error::Truncated(pos));
            }
            extended = be16(b, pos);
            if extended & !(SKIP_WORKTREE | INTENT_TO_ADD) != 0 {
                return Err(Error::BadEntry(start));
            }
            pos += 2;
        }
        let mut path = vec![];
        if version == 4 {
            let at = pos;
            let strip = varint(b, &mut pos, limit).filter(|s| *s <= prev.len());
            let strip = strip.ok_or(Error::BadPath(at))?;
            path.extend_from_slice(&prev[..prev.len() - strip]);
        }
        let end = memchr::memchr(0, &b[pos..limit]).ok_or(Error::Truncated(pos))?;
        path.extend_from_slice(&b[pos..pos + end]);
        pos += end + 1;
        let hint = usize::from(flags & 0xfff);
        if path.len() > MAX_PATH || hint != path.len().min(0xfff) {
            return Err(Error::BadPath(start));
        }
        if version < 4 {
            // Entries are padded to a multiple of eight bytes.
            pos = start + (pos - start).next_multiple_of(8);
            if pos > limit {
                return Err(Error::Truncated(start));
            }
        }
        if path.is_empty() {
            split.get_or_insert(start);
        } else if mode & KIND_MASK == DIRECTORY {
            let dir = path.strip_suffix(b"/").filter(|p| is_safe(p));
            if mode != DIRECTORY || extended & SKIP_WORKTREE == 0 || dir.is_none() {
                return Err(Error::BadPath(start));
            }
            sparse.get_or_insert(start);
        } else if !is_safe(&path) {
            return Err(Error::BadPath(start));
        }
        prev.clone_from(&path);
        out.push(Entry { path, mode });
    }
    let bad = Error::BadExtension(pos);
    let (mut refused, mut has_sparse, mut has_split) = (None, false, false);
    while pos < limit {
        if limit - pos < 8 || be32(b, pos + 4) as usize > limit - pos - 8 {
            return Err(bad);
        }
        let code = be32(b, pos);
        // An uppercase first letter marks an extension readers may skip.
        if !b[pos].is_ascii_uppercase() {
            refused.get_or_insert(code);
            has_sparse |= &b[pos..pos + 4] == b"sdir";
            has_split |= &b[pos..pos + 4] == b"link";
        }
        pos += 8 + be32(b, pos + 4) as usize;
    }
    if let Some(at) = hash.mismatch(b) {
        return Err(Error::BadChecksum(at));
    }
    let sparse = sparse.filter(|_| !has_sparse);
    let split = split.filter(|_| !has_split);
    if let Some(at) = sparse.into_iter().chain(split).min() {
        return Err(Error::BadPath(at));
    }
    match refused {
        Some(code) => Err(Error::Extension(code)),
        None => Ok(out),
    }
}

/// Git's offset encoding for how much of the previous path to drop.
fn varint(b: &[u8], pos: &mut usize, limit: usize) -> Option<usize> {
    let mut next = || {
        let byte = *b[..limit].get(*pos)?;
        *pos += 1;
        Some(byte)
    };
    let mut byte = next()?;
    let mut value = usize::from(byte & 0x7f);
    while byte & 0x80 != 0 {
        if value > MAX_PATH {
            return None;
        }
        byte = next()?;
        value = (value + 1) << 7 | usize::from(byte & 0x7f);
    }
    (value <= MAX_PATH).then_some(value)
}

/// Whether a tracked path can only name something inside the worktree.
fn is_safe(p: &[u8]) -> bool {
    let drive = p.len() >= 2 && p[1] == b':' && p[0].is_ascii_alphabetic();
    !drive
        && !p.contains(&b'\\')
        && p.split(|b| *b == b'/')
            .all(|s| !matches!(s, b"" | b"." | b".." | b".git"))
}

enum Refusal {
    Io(io::Error),
    Index(Error),
}

impl From<io::Error> for Refusal {
    fn from(e: io::Error) -> Self {
        Refusal::Io(e)
    }
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Index(e)
    }
}

fn read_regular(path: &[u8], max: u64) -> io::Result<Vec<u8>> {
    let err = io::Error::from_raw_os_error;
    let flags = libc::O_RDONLY | libc::O_NONBLOCK;
    let fd = sys::open_at(libc::AT_FDCWD, &sys::cstring(path)?, flags)?;
    let st = sys::stat_fd(&fd)?;
    match sys::kind_of(&st) {
        Kind::File if sys::size_of(&st) <= max => {}
        Kind::Dir => return Err(err(libc::EISDIR)),
        _ => return Err(err(libc::EINVAL)),
    }
    let mut data = vec![];
    io::Read::read_to_end(&mut std::fs::File::from(fd), &mut data)?;
    Ok(data)
}

/// The single line of a `.git` or `commondir` pointer file.
fn read_pointer(path: &[u8]) -> Result<Vec<u8>, Refusal> {
    let data = read_regular(path, MAX_POINTER).map_err(|e| match e.raw_os_error() {
        Some(libc::EINVAL) => Refusal::Index(Error::BadGitFile),
        _ => Refusal::Io(e),
    })?;
    let mut line = &data[..];
    while let [head @ .., b'\n' | b'\r'] = line {
        line = head;
    }
    let bad = line.is_empty()
        || line.iter().any(|b| matches!(b, 0 | b'\n' | b'\r'))
        || std::str::from_utf8(line).is_err();
    if bad {
        return Err(Error::BadGitFile.into());
    }
    Ok(line.to_vec())
}

fn git_dir(path: &[u8]) -> Result<Vec<u8>, Error> {
    let is_dir = |p: &[u8]| sys::stat_path(p, true).is_ok_and(|s| sys::kind_of(&s) == Kind::Dir);
    let target = paths::resolve(path).map_err(|_| Error::BadGitFile)?;
    if is_dir(path) && is_dir(&target) {
        Ok(target)
    } else {
        Err(Error::BadGitFile)
    }
}

/// The repository around `start`: its worktree root and git directory.
fn discover(start: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Refusal> {
    let mut dir = start.to_vec();
    loop {
        let dot = join(&dir, b".git");
        let kind = match sys::stat_path(&dot, false) {
            Ok(st) => Some(sys::kind_of(&st)),
            Err(e) if matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) => None,
            Err(e) => return Err(e.into()),
        };
        let git = match kind {
            Some(Kind::Dir) => dot,
            Some(Kind::Link) => {
                git_dir(&dot)?;
                dot
            }
            Some(Kind::File) => {
                let line = read_pointer(&dot)?;
                let target = line.strip_prefix(b"gitdir: ").filter(|t| !t.is_empty());
                git_dir(&join(&dir, target.ok_or(Error::BadGitFile)?))?
            }
            Some(Kind::Other) => return Err(Error::BadGitFile.into()),
            None => {
                if dir == b"/" {
                    return Err(Error::NotARepo.into());
                }
                let up = memchr::memrchr(b'/', &dir).unwrap_or(0);
                dir.truncate(up.max(1));
                continue;
            }
        };
        // A linked worktree's shared directory has to exist too.
        match read_pointer(&join(&git, b"commondir")) {
            Ok(common) => {
                git_dir(&join(&git, &common))?;
            }
            Err(Refusal::Io(e)) if e.raw_os_error() == Some(libc::ENOENT) => {}
            Err(e) => return Err(e),
        }
        return Ok((dir, git));
    }
}

/// The directory's name as the filesystem itself spells it, so it lines up with the index on a
/// case-insensitive volume.
fn canonical(path: &[u8]) -> io::Result<Vec<u8>> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let p = std::fs::canonicalize(std::ffi::OsStr::from_bytes(path))?;
    Ok(p.into_os_string().into_vec())
}

fn same_file(a: &[u8], b: &[u8]) -> bool {
    let id = |p| sys::stat_path(p, false).map(|s| sys::dev_ino(&s)).ok();
    id(a).is_some() && id(a) == id(b)
}

/// The index's own spelling of `prefix`, which can differ from the disk's in case or in Unicode
/// normalization on macOS.
fn align(root: &[u8], prefix: Vec<u8>, entries: &[Entry]) -> Vec<u8> {
    if !cfg!(target_os = "macos")
        || prefix.is_empty()
        || entries.iter().any(|e| e.path.starts_with(&prefix))
    {
        return prefix;
    }
    let depth = prefix.iter().filter(|b| **b == b'/').count();
    let here = join(root, &prefix[..prefix.len() - 1]);
    let mut last: &[u8] = b"";
    for e in entries {
        let Some(cut) = memchr::memchr_iter(b'/', &e.path).nth(depth - 1) else {
            continue;
        };
        let cand = &e.path[..=cut];
        let near = if prefix.is_ascii() {
            cand.eq_ignore_ascii_case(&prefix)
        } else {
            !cand.is_ascii()
        };
        if near && cand != last && same_file(&join(root, &cand[..cut]), &here) {
            return cand.to_vec();
        }
        last = cand;
    }
    prefix
}

/// The tracked entries under `root`, their paths relative to it.
fn list(root: &[u8]) -> Result<Vec<Entry>, Refusal> {
    let start = canonical(root)?;
    let (top, git) = discover(&start)?;
    let data = match read_regular(&join(&git, b"index"), MAX_INDEX) {
        Ok(d) => d,
        // A repository that never staged anything has no index.
        Err(e) if e.raw_os_error() == Some(libc::ENOENT) => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut entries = parse_index(&data)?;
    let mut prefix = paths::with_slash(&normalize_path(&paths::relative(&top, &start)));
    if prefix == b"./" {
        prefix.clear();
    }
    let prefix = align(&top, prefix, &entries);
    entries.retain_mut(|e| match e.path.strip_prefix(&prefix[..]) {
        Some(rest) if !rest.is_empty() => {
            e.path = rest.to_vec();
            true
        }
        _ => false,
    });
    Ok(entries)
}

/// Whether `-E` shuts out `rel` or one of the directories above it.
fn excluded(o: &Options, rel: &[u8], dir: bool) -> bool {
    let leaf = |p: &[u8]| memchr::memrchr(b'/', p).map_or(0, |i| i + 1);
    !o.excludes.is_empty()
        && memchr::memchr_iter(b'/', rel)
            .map(|cut| (&rel[..cut], true))
            .chain([(rel, dir)])
            .any(|(p, d)| glob::excluded(&o.excludes, p, &p[leaf(p)..], d))
}

/// What the whole `--tracked` run did.
pub struct Outcome {
    /// At least one root had an index to read.
    pub searched: bool,
    pub found: bool,
    pub closed: bool,
    pub captured: Vec<u8>,
}

pub fn run(search: &Search, roots: &[Vec<u8>]) -> io::Result<Outcome> {
    let mut out = Outcome {
        searched: false,
        found: false,
        closed: false,
        captured: vec![],
    };
    for root in roots {
        let shown = String::from_utf8_lossy(root);
        if std::str::from_utf8(root).is_err() {
            eprintln!("hfd: {shown}: not valid UTF-8 (--tracked reads a directory path as text)");
            continue;
        }
        match sys::stat_path(root, true) {
            Err(e) => {
                eprintln!("hfd: {shown}: {}", sys::message(&e));
                continue;
            }
            Ok(st) if sys::kind_of(&st) != Kind::Dir => {
                eprintln!(
                    "hfd: {shown}: not a directory (--tracked lists the files under a directory)"
                );
                continue;
            }
            Ok(_) => {}
        }
        match list(root) {
            Ok(entries) => {
                out.searched = true;
                if !list_root(search, root, &entries, &mut out)? {
                    break;
                }
            }
            Err(Refusal::Io(e)) => eprintln!("hfd: {shown}: {}", sys::message(&e)),
            Err(Refusal::Index(e)) => eprintln!("hfd: {shown}: {e}"),
        }
    }
    if !search.capture && !out.closed {
        out.closed = !sys::write_stdout(&std::mem::take(&mut out.captured))?;
    }
    Ok(out)
}

/// Prints one root's results; `false` once nothing more should be printed.
fn list_root(s: &Search, root: &[u8], entries: &[Entry], out: &mut Outcome) -> io::Result<bool> {
    let o = s.opts;
    let base = paths::with_slash(root);
    let shown = s.shown_prefix(root);
    let mut left = o.max_results;
    for e in entries {
        let rel = &e.path[..];
        let segs = || rel.split(|b| *b == b'/');
        let depth = segs().count() as u64;
        if depth < o.min_depth || o.max_depth.is_some_and(|m| depth > m) {
            continue;
        }
        if !o.hidden && segs().any(|p| p.starts_with(b".")) {
            continue;
        }
        let leaf = segs().next_back().unwrap_or(rel);
        let kind = match e.mode & KIND_MASK {
            GITLINK => Kind::Dir,
            LINK => Kind::Link,
            _ => Kind::File,
        };
        let is_dir = kind == Kind::Dir;
        if excluded(o, rel, is_dir) || !s.kind_ok(kind, o.follow) || !ext_matches(&o.exts, leaf) {
            continue;
        }
        let joined = [&base[..], rel].concat();
        let mut body = [&shown[..], rel].concat();
        if shown.is_empty() && body.starts_with(b"-") {
            body.splice(..0, *b"./");
        }
        let span = if o.full_path && !s.pat.is_any() {
            let subject = paths::absolute(&s.cwd, &joined);
            s.pat
                .find(&subject)
                .map(|m| Search::map_span(m, subject.len(), &body))
        } else {
            let at = body.len() - leaf.len();
            s.pat
                .find(leaf)
                .map(|m| if m.1 > m.0 { (at + m.0, at + m.1) } else { m })
        };
        let Some(span) = span else { continue };
        let cpath = sys::cstring(&joined)?;
        let meta = sys::Meta::default();
        if !s
            .probe(libc::AT_FDCWD, &cpath, kind, meta, o.follow)
            .unwrap_or(false)
        {
            continue;
        }
        out.found = true;
        if o.quiet {
            return Ok(false);
        }
        s.style.record(&mut out.captured, b"", &body, span, is_dir);
        if !s.capture && out.captured.len() >= FLUSH_AT {
            let full = std::mem::take(&mut out.captured);
            out.closed = !sys::write_stdout(&full)?;
            if out.closed {
                return Ok(false);
            }
        }
        if left == 1 {
            return Ok(false);
        }
        left = left.saturating_sub(1);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(version: u32, paths: &[&str], hash: Hash) -> Vec<u8> {
        let mut b = [
            b"DIRC",
            &version.to_be_bytes()[..],
            &(paths.len() as u32).to_be_bytes(),
        ]
        .concat();
        for p in paths {
            let start = b.len();
            b.extend([0; 24]);
            b.extend(0o100_644u32.to_be_bytes());
            b.extend(vec![0; 12 + hash.len()]);
            b.extend((p.len() as u16).to_be_bytes());
            b.extend_from_slice(p.as_bytes());
            let len = (b.len() - start) / 8 * 8 + 8;
            b.resize(start + len, 0);
        }
        match hash {
            Hash::Sha1 => b.extend(<sha1::Sha1 as sha1::Digest>::digest(&b).to_vec()),
            Hash::Sha256 => b.extend(<sha2::Sha256 as sha2::Digest>::digest(&b).to_vec()),
        }
        b
    }

    #[test]
    fn both_object_formats_decode() {
        for h in [Hash::Sha1, Hash::Sha256] {
            let e = parse_index(&index(2, &["a", "b/c"], h)).unwrap();
            assert_eq!(
                e.iter().map(|e| &e.path[..]).collect::<Vec<_>>(),
                [&b"a"[..], b"b/c"]
            );
        }
    }

    #[test]
    fn unsafe_paths_and_bad_checksums_are_refused() {
        for p in ["../x", "/x", "a//b", ".git/config", "C:x", "a\\b"] {
            let e = parse_index(&index(2, &[p], Hash::Sha1)).err();
            assert_eq!(e, Some(Error::BadPath(12)), "{p}");
        }
        let mut b = index(2, &["a"], Hash::Sha1);
        *b.last_mut().unwrap() ^= 1;
        assert_eq!(parse_index(&b).err(), Some(Error::BadChecksum(b.len() - 1)));
    }

    #[test]
    fn corrupt_indexes_never_panic() {
        let good = index(3, &["a", "dir/file", "dir/other"], Hash::Sha1);
        for cut in 0..good.len() {
            assert!(parse_index(&good[..cut]).is_err());
        }
        for version in [2, 3, 4] {
            for at in 8..good.len() {
                for bit in 0..8 {
                    let mut bad = good.clone();
                    bad[7] = version;
                    bad[at] ^= 1 << bit;
                    let _ = parse_index(&bad);
                }
            }
        }
    }
}
