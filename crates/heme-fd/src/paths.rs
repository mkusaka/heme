//! Lexical path helpers and symlink resolution that keeps the caller's own spelling.
use crate::sys::{self, Kind};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};

pub fn cwd() -> io::Result<Vec<u8>> {
    Ok(std::env::current_dir()?.into_os_string().into_vec())
}

/// Expands symlinks and folds `.` and `..`. Missing trailing components are kept, and existing
/// ones keep the case they were written in, which `realpath(3)` does not do on macOS.
pub fn resolve(path: &[u8]) -> io::Result<Vec<u8>> {
    let err = io::Error::from_raw_os_error;
    if path.is_empty() {
        return Err(err(libc::ENOENT));
    }
    if path.contains(&0) {
        return Err(err(libc::EINVAL));
    }
    let mut out = if path[0] == b'/' { vec![] } else { cwd()? };
    let split =
        |p: &[u8]| -> Vec<Vec<u8>> { p.split(|b| *b == b'/').rev().map(<[u8]>::to_vec).collect() };
    let mut todo = split(path);
    let mut need_dir = path.ends_with(b"/") || path.ends_with(b"/.");
    let mut links = 0;
    while let Some(seg) = todo.pop() {
        match &seg[..] {
            b"" | b"." => continue,
            b".." => {
                out.truncate(memchr::memrchr(b'/', &out).unwrap_or(0));
                continue;
            }
            _ => {}
        }
        let parent = out.len();
        out.push(b'/');
        out.extend_from_slice(&seg);
        let more = todo.iter().rev().find(|s| !matches!(&s[..], b"" | b"."));
        let up_next = more.is_some_and(|s| s == b"..");
        match sys::stat_path(&out, false) {
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) && !up_next => {}
            Err(e) => return Err(e),
            Ok(st) if sys::kind_of(&st) == Kind::Link => {
                links += 1;
                if links > 40 {
                    return Err(err(libc::ELOOP));
                }
                let target = std::fs::read_link(std::ffi::OsStr::from_bytes(&out))?;
                let target = target.as_os_str().as_bytes();
                need_dir |= more.is_none() && target.ends_with(b"/");
                out.truncate(if target.first() == Some(&b'/') {
                    0
                } else {
                    parent
                });
                todo.extend(split(target));
            }
            Ok(st) => {
                let must = up_next || need_dir && more.is_none();
                if must && sys::kind_of(&st) != Kind::Dir {
                    return Err(err(libc::ENOTDIR));
                }
            }
        }
    }
    if out.is_empty() {
        out.push(b'/');
    }
    Ok(out)
}

pub fn has_dot_slash(p: &[u8]) -> bool {
    p.starts_with(b"./")
}

/// Drops a leading `./`, unless the result would start with `-` and read as a flag.
pub fn strip_dot_slash(p: &[u8]) -> &[u8] {
    match p {
        [b'.', b'/', b'-', ..] => p,
        [b'.', b'/', rest @ ..] => rest,
        _ => p,
    }
}

pub fn with_slash(p: &[u8]) -> Vec<u8> {
    let mut v = p.to_vec();
    if !v.is_empty() && !v.ends_with(b"/") {
        v.push(b'/');
    }
    v
}

/// `path` made absolute against `cwd`, dropping only a leading `./`.
pub fn absolute(cwd: &[u8], path: &[u8]) -> Vec<u8> {
    if path.first() == Some(&b'/') {
        return path.to_vec();
    }
    let tail = path.strip_prefix(b"./").unwrap_or(path);
    if tail.is_empty() || tail == b"." {
        return cwd.to_vec();
    }
    [&with_slash(cwd)[..], tail].concat()
}

/// The path from `base` to `path`, both absolute, folded lexically.
pub fn relative(base: &[u8], path: &[u8]) -> Vec<u8> {
    let norm = |p| crate::ignore::normalize_path(p);
    let (base, path) = (norm(base), norm(path));
    let segs = |p: &[u8]| -> Vec<Vec<u8>> {
        p.split(|b| *b == b'/')
            .filter(|s| !s.is_empty())
            .map(<[u8]>::to_vec)
            .collect()
    };
    let (b, p) = (segs(&base), segs(&path));
    let same = b.iter().zip(&p).take_while(|(x, y)| x == y).count();
    let mut out: Vec<Vec<u8>> = vec![b"..".to_vec(); b.len() - same];
    out.extend_from_slice(&p[same..]);
    if out.is_empty() {
        b".".to_vec()
    } else {
        out.join(&b'/')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_keeps_inner_dots_and_drops_a_leading_one() {
        assert_eq!(absolute(b"/w", b"./a/../b"), b"/w/a/../b");
        assert_eq!(absolute(b"/w", b"./"), b"/w");
        assert_eq!(absolute(b"/", b"x"), b"/x");
    }

    #[test]
    fn relative_climbs_and_descends() {
        assert_eq!(relative(b"/a/b", b"/a/c/d"), b"../c/d");
        assert_eq!(relative(b"/a", b"/a/"), b".");
    }

    #[test]
    fn resolve_follows_links_and_keeps_missing_tails() {
        let dir = tempfile::tempdir().unwrap();
        let top = resolve(dir.path().as_os_str().as_bytes()).unwrap();
        std::fs::create_dir(dir.path().join("real")).unwrap();
        std::os::unix::fs::symlink("real", dir.path().join("link")).unwrap();
        let at = |s: &str| [&top[..], s.as_bytes()].concat();
        assert_eq!(resolve(&at("/link/x/y")).unwrap(), at("/real/x/y"));
        assert_eq!(
            resolve(&at("/gone/../x")).unwrap_err().raw_os_error(),
            Some(libc::ENOENT)
        );
    }
}
