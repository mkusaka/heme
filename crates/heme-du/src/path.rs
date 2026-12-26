//! The part of Blood's `std.path` that bdu uses. Heme does not run on Windows, so only the POSIX
//! rules exist.
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// A path as the bytes the system has.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OsPath(Vec<u8>);

impl OsPath {
    pub fn from_bytes(b: &[u8]) -> OsPath {
        OsPath(b.to_vec())
    }
    #[cfg(test)]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn is_dash(&self) -> bool {
        self.0 == b"-"
    }
    /// The path as text. A byte that is not UTF-8 stays readable as `\xff`.
    pub fn display_safe(&self) -> String {
        let mut out = String::with_capacity(self.0.len());
        for part in self.0.utf8_chunks() {
            out.push_str(part.valid());
            for b in part.invalid() {
                out += &format!("\\x{b:02x}");
            }
        }
        out
    }
}
impl From<&str> for OsPath {
    fn from(s: &str) -> OsPath {
        OsPath::from_bytes(s.as_bytes())
    }
}
impl AsRef<Path> for OsPath {
    fn as_ref(&self) -> &Path {
        OsStr::from_bytes(&self.0).as_ref()
    }
}

/// Joins with one separator between, unless `child` is absolute.
pub fn join(base: &str, child: &str) -> String {
    if child.starts_with('/') || base.is_empty() {
        child.to_string()
    } else if child.is_empty() {
        base.to_string()
    } else if base.ends_with('/') {
        format!("{base}{child}")
    } else {
        format!("{base}/{child}")
    }
}

/// Whether `p` is nothing but separators.
pub fn is_root(p: &str) -> bool {
    !p.is_empty() && p.bytes().all(|b| b == b'/')
}

/// `p` without `.`, repeated separators and `name/..`.
pub fn normalize(p: &str) -> String {
    let absolute = p.starts_with('/');
    let mut kept: Vec<&str> = vec![];
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." if kept.last().is_some_and(|last| *last != "..") => {
                kept.pop();
            }
            ".." if absolute => {}
            _ => kept.push(part),
        }
    }
    let rest = kept.join("/");
    match (absolute, rest.is_empty()) {
        (true, _) => format!("/{rest}"),
        (false, true) => ".".to_string(),
        (false, false) => rest,
    }
}

/// The directory and the name of a normalized path. `None` for a root and for a path that ends
/// with a dot name.
pub fn split_leaf(p: &str) -> Option<(&str, &str)> {
    let (parent, leaf) = p.rsplit_once('/').unwrap_or((".", p));
    if matches!(leaf, "" | "." | "..") {
        return None;
    }
    Some((if parent.is_empty() { "/" } else { parent }, leaf))
}
