//! The part of Blood's `std.path` that bgrep uses. Heme does not run on Windows, but the functions
//! that format paths take the flavor as an argument, and their tests cover both.
use std::os::unix::ffi::OsStrExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFlavor {
    Posix,
    Windows,
}
pub fn host_flavor() -> PathFlavor {
    PathFlavor::Posix
}
fn is_win_sep(c: u8) -> bool {
    c == b'/' || c == b'\\'
}
pub fn is_sep_in(flavor: PathFlavor, c: u8) -> bool {
    match flavor {
        PathFlavor::Posix => c == b'/',
        PathFlavor::Windows => is_win_sep(c),
    }
}
pub fn is_abs_in(flavor: PathFlavor, p: &str) -> bool {
    match flavor {
        PathFlavor::Posix => p.starts_with('/'),
        PathFlavor::Windows => parse_win_prefix(p.as_bytes()).has_root,
    }
}

/// How a Windows path starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinPrefixKind {
    /// `foo`
    Relative,
    /// `\foo`
    Rooted,
    /// `C:foo`
    DriveRel,
    /// `C:\foo`
    DriveAbs,
    /// `\\server\share`
    Unc,
    /// `\\?\C:\foo`
    VerbatimDrive,
    /// `\\?\UNC\server\share`
    VerbatimUnc,
    /// Every other `\\?\` path.
    Verbatim,
    /// `\\.\name`
    Device,
}

/// The start of a Windows path: `prefix_end` bytes name the volume and `root_end` include the
/// separator after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinPrefix {
    pub kind: WinPrefixKind,
    pub prefix_end: usize,
    pub root_end: usize,
    /// The drive letter in upper case, or 0.
    pub drive: u8,
    pub has_root: bool,
}

/// Whether `/` is part of a name in paths of this kind.
pub fn win_kind_seps_literal(kind: WinPrefixKind) -> bool {
    use WinPrefixKind::{Verbatim, VerbatimDrive, VerbatimUnc};
    matches!(kind, VerbatimDrive | VerbatimUnc | Verbatim)
}

fn until_sep(b: &[u8], from: usize, verbatim: bool) -> usize {
    let end = |c: &u8| *c == b'\\' || !verbatim && *c == b'/';
    b[from..].iter().position(end).map_or(b.len(), |i| from + i)
}

pub fn parse_win_prefix(b: &[u8]) -> WinPrefix {
    use WinPrefixKind as K;
    let n = b.len();
    let prefix = |kind, prefix_end, root_end, drive| WinPrefix {
        kind,
        prefix_end,
        root_end,
        drive,
        has_root: !matches!(kind, K::Relative | K::DriveRel),
    };
    let one_more = |end: usize| if end < n { end + 1 } else { end };
    let unc = |start: usize, kind, verbatim| {
        let server = until_sep(b, start, verbatim);
        if server == start || server == n {
            return prefix(kind, server, server, 0);
        }
        let share = until_sep(b, server + 1, verbatim);
        if share > server + 1 {
            return prefix(kind, share, one_more(share), 0);
        }
        prefix(kind, server, server + 1, 0)
    };
    let drive_at = |i: usize| n > i + 1 && b[i + 1] == b':' && b[i].is_ascii_alphabetic();
    let unc_label = n >= 7 && b[4..7].eq_ignore_ascii_case(b"UNC");
    if n == 0 || !is_win_sep(b[0]) {
        if !drive_at(0) {
            return prefix(K::Relative, 0, 0, 0);
        }
        let drive = b[0].to_ascii_uppercase();
        if n >= 3 && is_win_sep(b[2]) {
            return prefix(K::DriveAbs, 2, 3, drive);
        }
        return prefix(K::DriveRel, 2, 2, drive);
    }
    if n < 3 || !is_win_sep(b[1]) {
        return prefix(K::Rooted, 0, 1, 0);
    }
    if b.starts_with(br"\\?\") {
        if n > 5 && drive_at(4) && (n == 6 || b[6] == b'\\') {
            let drive = b[4].to_ascii_uppercase();
            return prefix(K::VerbatimDrive, 6, if n > 6 { 7 } else { 6 }, drive);
        }
        if n >= 8 && unc_label && b[7] == b'\\' {
            return unc(8, K::VerbatimUnc, true);
        }
        let end = until_sep(b, 4, true);
        return prefix(K::Verbatim, end, one_more(end), 0);
    }
    if b[2] == b'.' || b[2] == b'?' {
        if n == 3 {
            return prefix(K::Device, 3, 3, 0);
        }
        if is_win_sep(b[3]) {
            let end = until_sep(b, 4, false);
            if end == 4 {
                return prefix(K::Device, 4, 4, 0);
            }
            if end == 7 && unc_label && n > 7 {
                return unc(8, K::Device, false);
            }
            return prefix(K::Device, end, one_more(end), 0);
        }
    }
    if !is_win_sep(b[2]) {
        return unc(2, K::Unc, false);
    }
    prefix(K::Rooted, 0, 1, 0)
}
pub fn join(base: &str, child: &str) -> String {
    join_in(PathFlavor::Posix, base, child)
}
/// Joins with the rules of POSIX. bgrep only joins in the flavor of its host.
pub fn join_in(_flavor: PathFlavor, base: &str, child: &str) -> String {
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

/// The directory that holds `p`: not found for an empty path and for a root.
pub fn parent_in(flavor: PathFlavor, p: &str) -> Result<String, crate::NotFound> {
    let b = p.as_bytes();
    let (floor, verbatim) = match flavor {
        PathFlavor::Posix => (usize::from(p.starts_with('/')), false),
        PathFlavor::Windows => {
            let w = parse_win_prefix(b);
            (w.root_end, win_kind_seps_literal(w.kind))
        }
    };
    let sep = |c: u8| is_sep_in(flavor, c) && !(verbatim && c == b'/');
    let trim = |mut end: usize| {
        while end > floor && sep(b[end - 1]) {
            end -= 1;
        }
        end
    };
    let end = trim(b.len());
    if end <= floor {
        return Err(crate::NotFound);
    }
    let leaf = b[floor..end].iter().rposition(|c| sep(*c));
    Ok(p[..leaf.map_or(floor, |i| trim(floor + i))].to_string())
}
/// `p` without `.`, `..` and repeated separators, as text only.
pub fn normalize_in(_flavor: PathFlavor, p: &str) -> String {
    let abs = p.starts_with('/');
    let mut out: Vec<&str> = vec![];
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." if out.last().is_some_and(|l| *l != "..") => {
                out.pop();
            }
            ".." if abs => {}
            _ => out.push(part),
        }
    }
    let joined = out.join("/");
    match (abs, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_string(),
        _ => joined,
    }
}

/// A path as the bytes the system has.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct OsPath(Vec<u8>);

impl OsPath {
    pub fn from_bytes(b: &[u8]) -> OsPath {
        OsPath(b.to_vec())
    }
    pub fn from_str(s: &str) -> OsPath {
        OsPath(s.as_bytes().to_vec())
    }
    pub fn view_of(&self) -> &[u8] {
        &self.0
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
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
    pub fn std_path(&self) -> &std::path::Path {
        std::ffi::OsStr::from_bytes(&self.0).as_ref()
    }
}
