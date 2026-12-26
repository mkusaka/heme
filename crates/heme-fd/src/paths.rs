//! Lexical path helpers.
use heme_walk::normalize_raw_path;
use std::io;
use std::os::unix::ffi::OsStringExt;

pub fn cwd() -> io::Result<Vec<u8>> {
    Ok(std::env::current_dir()?.into_os_string().into_vec())
}

/// [`heme_walk::resolve_path`] with a standard error.
pub fn resolve(path: &[u8]) -> io::Result<Vec<u8>> {
    Ok(heme_walk::resolve_path(path)?)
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
    let (base, path) = (normalize_raw_path(base), normalize_raw_path(path));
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
}
