//! Joining and normalizing path bytes, finding ancestors, and sorting directory entries.

use super::{RawAncestor, RawDirItem};
use crate::os::{Errno, FileKind, stat_path};
use std::cmp::Ordering;
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};

/// Joins two paths with one separator when it is needed. An absolute `name` replaces `dir`.
pub fn join_path_bytes(dir: &[u8], name: &[u8]) -> Vec<u8> {
    if dir.is_empty() || name.first() == Some(&b'/') {
        return name.to_vec();
    }
    let sep: &[u8] = if dir.ends_with(b"/") || name.is_empty() {
        b""
    } else {
        b"/"
    };
    [dir, sep, name].concat()
}

/// The last component of `path`, without trailing separators.
pub fn leaf_of_bytes(path: &[u8]) -> &[u8] {
    let mut end = path.len();
    while end > 1 && path[end - 1] == b'/' {
        end -= 1;
    }
    match memchr::memrchr(b'/', &path[..end]) {
        Some(slash) if slash + 1 < end => &path[slash + 1..end],
        _ => &path[..end],
    }
}

/// `raw` as text for a message.
pub(crate) fn lossy_path_bytes(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).into_owned()
}

/// Drops repeated separators and `.`, and resolves `..`, without asking the system.
pub fn normalize_raw_path(raw: &[u8]) -> Vec<u8> {
    let abs = raw.first() == Some(&b'/');
    let mut segs: Vec<&[u8]> = Vec::new();
    for seg in raw.split(|&b| b == b'/') {
        match seg {
            b"" | b"." => {}
            b".." => match segs.last() {
                Some(&last) if last != b".." => {
                    segs.pop();
                }
                _ if abs => {}
                _ => segs.push(seg),
            },
            _ => segs.push(seg),
        }
    }
    let mut out = Vec::with_capacity(raw.len() + 1);
    if abs {
        out.push(b'/');
    }
    for (k, seg) in segs.iter().enumerate() {
        if k > 0 {
            out.push(b'/');
        }
        out.extend_from_slice(seg);
    }
    if out.is_empty() {
        out.push(b'.');
    }
    out
}

/// The directories above `canon`, the nearest first and without the root, each with the path from
/// it to `canon`.
pub(crate) fn collect_ancestors_bytes(canon: &[u8]) -> Vec<RawAncestor> {
    let trim = |mut end: usize| {
        while end > 1 && canon[end - 1] == b'/' {
            end -= 1;
        }
        end
    };
    let mut out = Vec::new();
    let end = trim(canon.len());
    let mut dir_end = end;
    while let Some(slash) = memchr::memrchr(b'/', &canon[..dir_end]) {
        let leaf = slash + 1;
        // The file system root itself holds no rules here, as in Blood.
        let parent = trim(slash);
        if parent == 0 || (parent == 1 && canon[0] == b'/') {
            break;
        }
        out.push(RawAncestor {
            dir: canon[..parent].to_vec(),
            prefix: collapse_slashes(&canon[leaf..end]),
        });
        dir_end = parent;
    }
    out
}

fn collapse_slashes(path: &[u8]) -> Vec<u8> {
    let mut out = path.to_vec();
    out.dedup_by(|b, a| *a == b'/' && *b == b'/');
    out
}

/// The first eight bytes of a name, compared before the rest, and the item it belongs to.
#[derive(Clone, Copy)]
pub(crate) struct SortKey {
    pub(crate) prefix: u64,
    pub(crate) idx: u32,
}

#[inline]
pub(crate) fn prefix_be8(name: &[u8]) -> u64 {
    if let Some(head) = name.first_chunk() {
        return u64::from_be_bytes(*head);
    }
    let mut head = [0; 8];
    head[..name.len()].copy_from_slice(name);
    u64::from_be_bytes(head)
}

/// What the keys of one listing refer to.
#[derive(Clone, Copy)]
pub(crate) struct KeyOrder<'a> {
    pub(crate) slab: &'a [u8],
    pub(crate) items: &'a [RawDirItem],
}

impl KeyOrder<'_> {
    #[inline]
    pub(crate) fn lt(&self, a: SortKey, b: SortKey) -> bool {
        a.prefix < b.prefix || (a.prefix == b.prefix && self.tail_lt(a, b))
    }

    /// Orders two names with the same first eight bytes, and equal names by position.
    fn tail_lt(&self, a: SortKey, b: SortKey) -> bool {
        let a_name = self.items[a.idx as usize].name(self.slab);
        let b_name = self.items[b.idx as usize].name(self.slab);
        if a_name.len() > 8 && b_name.len() > 8 {
            match a_name[8..].cmp(&b_name[8..]) {
                Ordering::Equal => {}
                order => return order.is_lt(),
            }
        }
        (a_name.len(), a.idx) < (b_name.len(), b.idx)
    }

    /// Quicksort with the median of three, and insertion sort for at most 20 keys. Returns `false`
    /// when `depth` splits were not enough.
    pub(crate) fn quicksort(&self, mut keys: &mut [SortKey], mut depth: u32) -> bool {
        while keys.len() > 20 {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            let (mid, last) = (keys.len() / 2, keys.len() - 1);
            for (a, b) in [(0, mid), (0, last), (mid, last)] {
                if self.lt(keys[b], keys[a]) {
                    keys.swap(a, b);
                }
            }
            let pivot = keys[mid];
            let (mut i, mut j) = (0, last);
            loop {
                while self.lt(keys[i], pivot) {
                    i += 1;
                }
                while self.lt(pivot, keys[j]) {
                    j -= 1;
                }
                if i >= j {
                    break;
                }
                keys.swap(i, j);
                i += 1;
                j -= 1;
            }
            let (low, high) = keys.split_at_mut(j + 1);
            // The shorter part takes the recursion, which bounds the stack.
            let (short, long) = if low.len() < high.len() {
                (low, high)
            } else {
                (high, low)
            };
            if !self.quicksort(short, depth) {
                return false;
            }
            keys = long;
        }
        for i in 1..keys.len() {
            let cur = keys[i];
            let mut j = i;
            while j > 0 && self.lt(cur, keys[j - 1]) {
                keys[j] = keys[j - 1];
                j -= 1;
            }
            keys[j] = cur;
        }
        true
    }

    pub(crate) fn sift_down(&self, keys: &mut [SortKey], start: usize) {
        let mut root = start;
        loop {
            let child = root * 2 + 1;
            if child >= keys.len() {
                return;
            }
            let big = if child + 1 < keys.len() && self.lt(keys[child], keys[child + 1]) {
                child + 1
            } else {
                child
            };
            if !self.lt(keys[root], keys[big]) {
                return;
            }
            keys.swap(root, big);
            root = big;
        }
    }

    pub(crate) fn heapsort(&self, keys: &mut [SortKey]) {
        for start in (0..keys.len() / 2).rev() {
            self.sift_down(keys, start);
        }
        for end in (1..keys.len()).rev() {
            keys.swap(0, end);
            self.sift_down(&mut keys[..end], 0);
        }
    }
}

/// Sorts `items` by their names in `slab`. Only keys of sixteen bytes move, not whole items.
pub(crate) fn sort_raw_items(slab: &[u8], items: &mut Vec<RawDirItem>) {
    if items.len() <= 16 {
        for i in 1..items.len() {
            let cur = items[i];
            let name = cur.name(slab);
            let mut j = i;
            while j > 0 && name < items[j - 1].name(slab) {
                items[j] = items[j - 1];
                j -= 1;
            }
            items[j] = cur;
        }
        return;
    }
    let mut keys: Vec<SortKey> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| SortKey {
            prefix: prefix_be8(item.name(slab)),
            idx: idx as u32,
        })
        .collect();
    let order = KeyOrder { slab, items };
    if !order.quicksort(&mut keys, 128) {
        order.heapsort(&mut keys);
    }
    *items = keys.iter().map(|key| items[key.idx as usize]).collect();
}

fn working_dir() -> Result<Vec<u8>, Errno> {
    let dir =
        std::env::current_dir().map_err(|e| Errno(e.raw_os_error().unwrap_or(libc::ENOENT)))?;
    Ok(dir.into_os_string().into_vec())
}

/// `path` as an absolute path without links, `.` and `..`. Missing names at the end are kept, and
/// existing ones keep the case they were written in, which `realpath(3)` changes on macOS.
pub fn resolve_path(path: &[u8]) -> Result<Vec<u8>, Errno> {
    if path.is_empty() {
        return Err(Errno(libc::ENOENT));
    }
    if path.contains(&0) {
        return Err(Errno(libc::EINVAL));
    }
    let mut out = if path[0] == b'/' {
        Vec::new()
    } else {
        working_dir()?
    };
    let split =
        |p: &[u8]| -> Vec<Vec<u8>> { p.split(|b| *b == b'/').rev().map(<[u8]>::to_vec).collect() };
    let mut todo = split(path);
    let mut need_dir = path.ends_with(b"/") || path.ends_with(b"/.");
    let mut links = 0;
    while let Some(segment) = todo.pop() {
        match &segment[..] {
            b"" | b"." => continue,
            b".." => {
                out.truncate(memchr::memrchr(b'/', &out).unwrap_or(0));
                continue;
            }
            _ => {}
        }
        let parent = out.len();
        out.push(b'/');
        out.extend_from_slice(&segment);
        let more = todo.iter().rev().find(|s| !matches!(&s[..], b"" | b"."));
        let up_next = more.is_some_and(|s| s == b"..");
        match stat_path(&out, false) {
            Err(Errno(libc::ENOENT)) if !up_next => {}
            Err(errno) => return Err(errno),
            Ok(st) if st.kind() == FileKind::Symlink => {
                links += 1;
                if links > 40 {
                    return Err(Errno(libc::ELOOP));
                }
                let target = std::fs::read_link(OsStr::from_bytes(&out))
                    .map_err(|e| Errno(e.raw_os_error().unwrap_or(libc::EINVAL)))?;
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
                if must && st.kind() != FileKind::Dir {
                    return Err(Errno(libc::ENOTDIR));
                }
            }
        }
    }
    if out.is_empty() {
        out.push(b'/');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_follows_links_and_keeps_missing_tails_and_the_case() {
        let dir = tempfile::tempdir().unwrap();
        let top = resolve_path(dir.path().as_os_str().as_bytes()).unwrap();
        std::fs::create_dir(dir.path().join("real")).unwrap();
        std::os::unix::fs::symlink("real", dir.path().join("link")).unwrap();
        let at = |s: &str| [&top[..], s.as_bytes()].concat();
        assert_eq!(resolve_path(&at("/link/x/y")).unwrap(), at("/real/x/y"));
        assert_eq!(resolve_path(&at("/REAL")).unwrap(), at("/REAL"));
        assert_eq!(resolve_path(&at("/gone/../x")), Err(Errno(libc::ENOENT)));
    }
}
