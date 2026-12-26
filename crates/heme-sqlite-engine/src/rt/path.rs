//! Path splitting. Only POSIX separators are ported.

/// Which separators a path uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFlavor {
    Posix,
}

pub fn host_flavor() -> PathFlavor {
    PathFlavor::Posix
}

pub fn is_sep_in(_flavor: PathFlavor, b: u8) -> bool {
    b == b'/'
}

pub fn is_root_in(_flavor: PathFlavor, path: &str) -> bool {
    !path.is_empty() && path.bytes().all(|b| b == b'/')
}

/// The directory part, or `None` for a bare name.
pub fn parent_view_in(_flavor: PathFlavor, path: &str) -> Option<&str> {
    super::fs::parent(path)
}

/// The last component, or `None` when it is empty, `.` or `..`.
pub fn file_name_view_in(_flavor: PathFlavor, path: &str) -> Option<&str> {
    let name = path.trim_end_matches('/').rsplit('/').next()?;
    (!matches!(name, "" | "." | "..")).then_some(name)
}
