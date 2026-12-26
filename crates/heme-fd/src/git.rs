//! Finds the repository around a directory and reads its index.

pub(crate) mod index;

use crate::{paths, sys};
use heme_walk::os::{open_path, stat_fd};
use heme_walk::{FileKind, join_path_bytes, normalize_raw_path};
use index::{Error, Hash, Index, MAX_INDEX_BYTES, Options, compare_dir_prefix, parse_with};
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};

/// The largest `.git` or `commondir` file.
pub(crate) const MAX_POINTER_BYTES: u64 = 64 * 1024;

/// Why nothing can be listed: a call failed, or the repository cannot be used.
#[derive(Debug)]
pub(crate) enum Refusal {
    Io(io::Error),
    Git(Error),
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Refusal::Io(error)
    }
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Refusal::Git(error)
    }
}

/// A repository, seen from one of its directories.
#[derive(Debug)]
pub(crate) struct Repo {
    pub(crate) root: Vec<u8>,
    /// Where the index is: `.git`, or the directory of a linked worktree.
    pub(crate) git_dir: Vec<u8>,
    /// What the linked worktrees of a repository share. It only has to exist.
    #[cfg_attr(not(test), expect(dead_code, reason = "checked by the tests"))]
    pub(crate) common_dir: Vec<u8>,
    /// The directory below the root, ending in a separator, or empty.
    pub(crate) prefix: Vec<u8>,
}

fn error(code: i32) -> io::Error {
    io::Error::from_raw_os_error(code)
}

/// Reads a regular file of at most `max` bytes. A FIFO without a writer does not block it.
fn read_bounded(path: &[u8], max: u64) -> io::Result<Vec<u8>> {
    let fd = open_path(path, libc::O_NONBLOCK)?;
    let st = stat_fd(&fd)?;
    match st.kind() {
        FileKind::File if st.len() <= max => {}
        FileKind::Dir => return Err(error(libc::EISDIR)),
        _ => return Err(error(libc::EINVAL)),
    }
    let mut data = Vec::with_capacity(st.len() as usize + 1);
    io::Read::read_to_end(&mut std::fs::File::from(fd), &mut data)?;
    Ok(data)
}

/// The path of a directory without links, spelled as the file system spells it.
fn canonical(path: &[u8]) -> io::Result<Vec<u8>> {
    let path = std::fs::canonicalize(OsStr::from_bytes(path))?;
    Ok(path.into_os_string().into_vec())
}

/// Finds the repository that holds the directory `start`.
pub(crate) fn resolve(start: &[u8]) -> Result<Repo, Refusal> {
    let start = canonical(start)?;
    let mut dir = start.clone();
    loop {
        if let Some((git_dir, common_dir)) = git_dirs_of(&dir)? {
            return Ok(Repo {
                git_dir,
                common_dir,
                prefix: prefix_below(&dir, &start),
                root: dir,
            });
        }
        if dir == b"/" {
            return Err(Error::NotARepo.into());
        }
        let up = memchr::memrchr(b'/', &dir).unwrap_or(0);
        dir.truncate(up.max(1));
    }
}

/// `Repo::git_dir` and `Repo::common_dir`.
type GitDirs = (Vec<u8>, Vec<u8>);

/// The git directory of the worktree `dir` and the one it shares, or `None` when `dir` has no
/// `.git`. An error is not taken for a missing one, which would find a repository further up.
fn git_dirs_of(dir: &[u8]) -> Result<Option<GitDirs>, Refusal> {
    let dot_git = join_path_bytes(dir, b".git");
    let kind = match sys::stat_path(&dot_git, false) {
        Ok(st) => st.kind(),
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) => {
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };
    // A relative `commondir` starts at `anchor`, which is the target of a link.
    let (git_dir, anchor) = match kind {
        FileKind::Dir => (dot_git.clone(), dot_git),
        FileKind::Symlink => {
            let target = resolve_git_dir(&dot_git)?;
            (dot_git, target)
        }
        FileKind::File => {
            let target = resolve_git_dir(&read_gitfile(dir, &dot_git)?)?;
            (target.clone(), target)
        }
        FileKind::Other => return Err(Error::BadGitFile.into()),
    };
    let common_dir = read_commondir(&anchor)?.unwrap_or_else(|| git_dir.clone());
    Ok(Some((git_dir, common_dir)))
}

/// `start` below `root`, ending in a separator, or empty.
pub(crate) fn prefix_below(root: &[u8], start: &[u8]) -> Vec<u8> {
    match &normalize_raw_path(&paths::relative(root, start))[..] {
        b"." | b"" => Vec::new(),
        relative => paths::with_slash(relative),
    }
}

/// Follows `path` to an existing directory.
fn resolve_git_dir(path: &[u8]) -> Result<Vec<u8>, Error> {
    let is_dir =
        |path: &[u8]| sys::stat_path(path, true).is_ok_and(|st| st.kind() == FileKind::Dir);
    // The system reads the path as it is written, so that nothing missing before a `..` passes.
    if !is_dir(path) {
        return Err(Error::BadGitFile);
    }
    let target = paths::resolve(path).map_err(|_| Error::BadGitFile)?;
    if is_dir(&target) {
        Ok(target)
    } else {
        Err(Error::BadGitFile)
    }
}

/// The one line of a `.git` or `commondir` file. Only line breaks at its end are dropped.
fn read_pointer_line(path: &[u8]) -> Result<Vec<u8>, Refusal> {
    let data = match read_bounded(path, MAX_POINTER_BYTES) {
        // Too large, or not a regular file.
        Err(e) if e.raw_os_error() == Some(libc::EINVAL) => return Err(Error::BadGitFile.into()),
        data => data?,
    };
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

/// What the file `.git` of a linked worktree points to, seen from `root`.
pub(crate) fn read_gitfile(root: &[u8], path: &[u8]) -> Result<Vec<u8>, Refusal> {
    let line = read_pointer_line(path)?;
    match line.strip_prefix(b"gitdir: ") {
        None | Some(b"") => Err(Error::BadGitFile.into()),
        Some(target) => Ok(join_path_bytes(root, target)),
    }
}

/// The shared directory that a linked worktree names.
fn read_commondir(git_dir: &[u8]) -> Result<Option<Vec<u8>>, Refusal> {
    let line = match read_pointer_line(&join_path_bytes(git_dir, b"commondir")) {
        Err(Refusal::Io(e)) if e.raw_os_error() == Some(libc::ENOENT) => return Ok(None),
        line => line?,
    };
    Ok(Some(resolve_git_dir(&join_path_bytes(git_dir, &line))?))
}

/// Reads the index in `git_dir`. A repository where nothing was staged has none.
pub(crate) fn read_index(git_dir: &[u8], options: Options) -> Result<Index, Refusal> {
    match read_bounded(&join_path_bytes(git_dir, b"index"), MAX_INDEX_BYTES) {
        Err(e) if e.raw_os_error() == Some(libc::ENOENT) => {
            Ok(Index::empty(options.object.unwrap_or(Hash::Sha1)))
        }
        data => Ok(parse_with(data?, options)?),
    }
}

/// Finds the repository around `start` and reads its index.
pub(crate) fn open_with(start: &[u8], options: Options) -> Result<(Repo, Index), Refusal> {
    let mut repo = resolve(start)?;
    let index = read_index(&repo.git_dir, options)?;
    if cfg!(target_os = "macos")
        && !repo.prefix.is_empty()
        && let Some(aligned) = align_prefix(&repo, &index)
    {
        repo.prefix = aligned;
    }
    Ok((repo, index))
}

/// Whether every segment of `relative` below `root` is a directory and not a link to one.
pub(crate) fn is_real_dir_below(root: &[u8], relative: &[u8]) -> bool {
    let mut path = root.to_vec();
    relative.split(|&b| b == b'/').all(|segment| {
        path = join_path_bytes(&path, segment);
        !matches!(segment, b"" | b"." | b"..")
            && sys::stat_path(&path, false).is_ok_and(|st| st.kind() == FileKind::Dir)
    })
}

/// The spelling of `repo.prefix` in the index, when that is another one. The case of a name can
/// differ from the disk's on macOS, and so can its Unicode form, because Git composes names. A
/// candidate of the index counts when it is the same directory.
fn align_prefix(repo: &Repo, index: &Index) -> Option<Vec<u8>> {
    let base = repo.prefix.strip_suffix(b"/")?;
    let is_listed = if index.sorted {
        !index.dir_range(base).is_empty()
    } else {
        let mut paths = index.entries.iter().map(|entry| index.path(entry));
        paths.any(|path| compare_dir_prefix(path, base).is_eq())
    };
    if is_listed {
        return None;
    }
    let depth = memchr::memchr_iter(b'/', &repo.prefix).count();
    let target = canonical(&join_path_bytes(&repo.root, base)).ok()?;
    let mut seen = std::collections::HashSet::new();
    let mut last: &[u8] = b"";
    for entry in &index.entries {
        let path = index.path(entry);
        let Some(slash) = memchr::memchr_iter(b'/', path).nth(depth - 1) else {
            continue;
        };
        let candidate = &path[..=slash];
        let near = if repo.prefix.is_ascii() {
            candidate.eq_ignore_ascii_case(&repo.prefix)
        } else {
            !candidate.is_ascii()
        };
        if !near || candidate == last || !index.sorted && !seen.insert(candidate) {
            continue;
        }
        last = candidate;
        let dir = &candidate[..slash];
        if is_real_dir_below(&repo.root, dir)
            && canonical(&join_path_bytes(&repo.root, dir)).is_ok_and(|path| path == target)
        {
            return Some(candidate.to_vec());
        }
    }
    None
}
