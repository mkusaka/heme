//! Translated from `std.path`.
#[cfg(test)]
pub use crate::made::path_os_path_tests as os_path_tests;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path/posix.blood
/// The owned final component without trailing slashes, or `NotFound` for an empty path,
/// a root, or a final `.` or `..`.
#[inline]
pub fn file_name(p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::leaf_bounds_posix(pb) {
        Some((start, end)) => {
            if rt::path::is_dot_leaf_bytes(pb, start, end) {
                return Err(NotFound {});
            }
            Ok(rt::path::path_raw_str(&pb[start as usize..end as usize]))
        }
        None => Err(NotFound {}),
    }
}

// std/path.blood
/// Owned final component of `p` under `flavor`, or `NotFound` when empty, root, `.`, or `..`.
#[inline]
pub fn file_name_in(flavor: PathFlavor, p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::leaf_bounds_bytes(pb, flavor) {
        Some((start, end)) => {
            if rt::path::is_dot_leaf_bytes(pb, start, end) {
                return Err(NotFound {});
            }
            Ok(rt::path::path_raw_str(&pb[start as usize..end as usize]))
        }
        None => Err(NotFound {}),
    }
}

// std/path/posix.blood
/// Zero-copy view of [[std.path.file_name]], or `None` where it fails `NotFound`.
#[inline]
pub fn file_name_view(p: &str) -> Option<&str> {
    let pb = p.as_bytes();
    let (start, end): (u64, u64) = rt::path::leaf_bounds_posix(pb)?;
    if rt::path::is_dot_leaf_bytes(pb, start, end) {
        None
    } else {
        Some(&p[start as usize..end as usize])
    }
}

// std/path.blood
/// Native path flavor of the current compilation target (`Windows` on Win32, `Posix` elsewhere).
#[inline]
pub fn host_flavor() -> PathFlavor {
    { PathFlavor::Posix }
}

// std/path.blood
/// Whether `p` is an absolute/rooted path under `flavor`. On Windows, drive-absolute (`C:\...`,
/// `C:/...`), UNC (`\\server\share`, `//server/share`), verbatim (`\\?\...`), device (`\\.\...`),
/// and rooted (`\...`, `/...`) paths are true; drive-relative (`C:foo`) and relative paths are false.
#[inline]
pub fn is_abs_in(flavor: PathFlavor, p: &str) -> bool {
    rt::path::is_abs_bytes(p.as_bytes(), flavor)
}

// std/path.blood
/// Whether `p` is a root directory under `flavor` (never safe to remove as a child directory).
#[inline]
pub fn is_root_in(flavor: PathFlavor, p: &str) -> bool {
    rt::path::is_root_bytes(p.as_bytes(), flavor)
}

// std/path.blood
/// Whether byte `c` is a path separator under `flavor`.
#[inline]
pub fn is_sep_in(flavor: PathFlavor, c: u8) -> bool {
    rt::path::is_sep_mode(flavor, false, c)
}

// std/path/posix.blood
/// Joins `base` and `child` with `'/'`. An empty `child` keeps `base`; an empty `base` or an
/// absolute `child` returns `child`.
pub fn join(base: &str, child: &str) -> Str {
    let cb = child.as_bytes();
    let cl: u64 = cb.len() as u64;
    if cl == 0 {
        return rt::owned(&base);
    }
    let bb = base.as_bytes();
    let bl: u64 = bb.len() as u64;
    if bl == 0 || cb[0] == 47 {
        return rt::owned(&child);
    }
    if bb[(bl - 1) as usize] == 47 {
        return rt::str_concat(base, child);
    }
    let total: u64 = bl + cl + 1;
    if total <= 23 {
        return rt::path::join_small_sep(bb, 47, cb, total);
    }
    let mut out: Str = Str::with_capacity(total as usize);
    out.push_str(base);
    out.push_str("/");
    out.push_str(child);
    out
}

// std/path.blood
/// Joins `base` and `child` under `flavor`. On POSIX matches [[std.path.join]]; on Windows a
/// child carrying a drive/UNC/verbatim/device prefix replaces `base`, a rooted child (`\foo`,
/// `/foo`) keeps `base`'s volume prefix if any, `"C:"` joins without an extra separator (`"C:foo"`),
/// and relative children join with `'\\'` when `base` does not already end in a separator.
pub fn join_in(flavor: PathFlavor, base: &str, child: &str) -> Str {
    match flavor {
        PathFlavor::Posix => rt::path::join(base, child),
        PathFlavor::Windows => {
            let cb = child.as_bytes();
            if cb.is_empty() {
                return rt::owned(&base);
            }
            let bb = base.as_bytes();
            if bb.is_empty() {
                return rt::owned(&child);
            }
            let cw: WinPrefix = rt::path::parse_win_prefix_fast(cb);
            if rt::path::win_has_prefix(cw.kind) {
                return rt::owned(&child);
            }
            let bw: WinPrefix = rt::path::parse_win_prefix_fast(bb);
            if matches!(cw.kind, WinPrefixKind::Rooted) {
                if rt::path::win_has_prefix(bw.kind) {
                    // A verbatim prefix only splits on `'\\'`, so the child's leading `'/'` root
                    // becomes `'\\'`: `\\?\C:` + `/foo` is `\\?\C:\foo`, never `\\?\C:/foo`.
                    // A verbatim prefix only splits on `'\\'`, so the child's leading `'/'` root
                    // becomes `'\\'`: `\\?\C:` + `/foo` is `\\?\C:\foo`, never `\\?\C:/foo`.
                    if rt::path::win_kind_seps_literal(bw.kind) && cb[0] == 47 {
                        let total: u64 = bw.prefix_end + cb.len() as u64;
                        if total <= 23 {
                            return rt::path::join_small_sep(
                                &bb[..bw.prefix_end as usize],
                                92,
                                &cb[1..cb.len()],
                                total,
                            );
                        }
                        let mut out: Str = Str::with_capacity(total as usize);
                        out.push_str(&base[..bw.prefix_end as usize]);
                        out.push_str("\\");
                        out.push_str(&child[1..cb.len()]);
                        return out;
                    }
                    return rt::str_concat(&base[..bw.prefix_end as usize], child);
                }
                return rt::owned(&child);
            }
            if (matches!(bw.kind, WinPrefixKind::DriveRel) && bb.len() == 2)
                || rt::path::win_kind_is_sep(bw.kind, bb[bb.len() - 1])
            {
                return rt::str_concat(base, child);
            }
            let total: u64 = bb.len() as u64 + 1 + cb.len() as u64;
            if total <= 23 {
                return rt::path::join_small_sep(bb, 92, cb, total);
            }
            let mut out: Str = Str::with_capacity(total as usize);
            out.push_str(base);
            out.push_str("\\");
            out.push_str(child);
            out
        }
    }
}

// std/path.blood
/// Lexically normalizes POSIX path `p`: collapses repeated `'/'`, drops `.` and trailing slashes,
/// and folds `..` against the preceding component (`"/a/b/../c/"` -> `"/a/c"`, `""` -> `"."`).
/// Matches the POSIX base operations in `std/path/posix.blood`; use [[std.path.normalize_in]] with
/// [[std.path.host_flavor]] for native Windows path normalization.
pub fn normalize(p: &str) -> Str {
    rt::path::normalize_in(PathFlavor::Posix, p)
}

// std/path.blood
/// Lexically normalizes `p` under `flavor`.
pub fn normalize_in(flavor: PathFlavor, p: &str) -> Str {
    match flavor {
        PathFlavor::Posix => {
            if rt::path::is_clean_mode(p.as_bytes(), true) {
                rt::owned(&p)
            } else {
                rt::path::normalize_dirty(p)
            }
        }
        PathFlavor::Windows => rt::path::normalize_win_str(p),
    }
}

// std/path/posix.blood
/// The owned parent (`"/a/b"` -> `"/a"`, `"/a"` -> `"/"`, `"a"` -> `""`),
/// or `NotFound` for an empty path or a root. `.` and `..` give `""`.
#[inline]
pub fn parent(p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::parent_bounds_posix(pb) {
        Some((lo, hi)) => Ok(rt::path::path_raw_str(&pb[lo as usize..hi as usize])),
        None => Err(NotFound {}),
    }
}

// std/path.blood
/// Owned parent directory of `p` under `flavor`, or `NotFound` when empty or at a root.
#[inline]
pub fn parent_in(flavor: PathFlavor, p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::parent_bounds_bytes(pb, flavor) {
        Some((lo, hi)) => Ok(rt::path::path_raw_str(&pb[lo as usize..hi as usize])),
        None => Err(NotFound {}),
    }
}

// std/path.blood
/// Parses any leading Windows volume/UNC/verbatim/device/root prefix from raw path bytes `b`.
/// Zero heap allocations; works identically on UTF-8 `str` and raw `OsPath` bytes.
pub fn parse_win_prefix(b: &[u8]) -> WinPrefix {
    rt::path::parse_win_prefix_fast(b)
}

// std/path.blood
/// Relative POSIX path from directory `base` to `path` (`relative("/repo", "/repo/src/a.blood")`
/// is `"src/a.blood"`, `relative("/repo/sub", "/repo/src/a.blood")` is `"../src/a.blood"`, equal
/// paths give `"."`). For two relative paths, returns `""` when normalized `base` has more
/// leading `..` components than normalized `path` (e.g. `relative("../b", "c/d")`).
/// Matches the POSIX base operations in `std/path/posix.blood`; use
/// [[std.path.relative_in]] with [[std.path.host_flavor]] for native Windows relative paths.
pub fn relative(base: &str, path: &str) -> Str {
    rt::path::relative_in(PathFlavor::Posix, base, path)
}

// std/path.blood
/// Relative path from directory `base` to `path` under `flavor`. For two relative paths with
/// matching prefixes, returns `""` if normalized `base` has more leading `..` components than
/// normalized `path`: descending again would require a directory name neither path supplies.
/// On Windows, drive letters compare ASCII case-insensitively and differing drives return the
/// normalized target path.
pub fn relative_in(flavor: PathFlavor, base: &str, path: &str) -> Str {
    match flavor {
        PathFlavor::Posix => {
            let bb = base.as_bytes();
            let pb = path.as_bytes();
            let base_abs: bool = !bb.is_empty() && bb[0] == 47;
            let path_abs: bool = !pb.is_empty() && pb[0] == 47;
            if base_abs && path_abs {
                match rt::path::try_relative_clean_from(bb, pb, 1, 47, false) {
                    Some(res) => res,
                    None => rt::path::relative_same_dirty(base, path, true),
                }
            } else if !base_abs && !path_abs {
                if !bb.is_empty() && !pb.is_empty() && bb[0] != 46 && pb[0] != 46 {
                    match rt::path::try_relative_clean_from(bb, pb, 0, 47, false) {
                        Some(res) => res,
                        None => rt::path::relative_same_dirty(base, path, false),
                    }
                } else if rt::bytes::eq(bb, pb) {
                    Str::lit(".")
                } else if rt::path::is_clean_mode(bb, false) && rt::path::is_clean_mode(pb, true) {
                    rt::path::relative_clean_pair(base, path)
                } else {
                    // Fold bases with leading `..` so we can count how many the target shares.
                    // Fold bases with leading `..` so we can count how many the target shares.
                    rt::path::relative_same_dirty(base, path, false)
                }
            } else if !base_abs && path_abs {
                if pb.len() == 1 || rt::path::is_clean_from(pb, 1) {
                    rt::owned(&path)
                } else {
                    rt::path::normalize_dirty(path)
                }
            } else {
                if pb.is_empty() || (pb.len() == 1 && pb[0] == 46) {
                    return Str::lit(".");
                }
                if rt::path::is_clean_mode(pb, false) {
                    return rt::owned(&path);
                }
                rt::path::relative_abs_rel_dirty(base, path)
            }
        }
        PathFlavor::Windows => rt::path::relative_win(base, path),
    }
}

// std/path.blood
/// Resolves `path` against the current filesystem (`std.sys.Fs.resolve`), following symbolic links
/// and folding `.` and `..`.
pub fn resolve(path: &str) -> Result<Str, IoError> {
    rt::sys::fs::resolve(path)
}

// std/path.blood
/// The resolved path once [[std.path.resolve_next]] has returned `None`.
pub fn resolve_finish(w: &ResolveWalk) -> Str {
    rt::path::walk_join(w)
}

// std/path.blood
/// Starts a symlink-aware walk of `path` anchored at `base` under `flavor` (ignoring `base` when
/// `base` is empty or `path` is absolute/prefixed).
pub fn resolve_start_in(flavor: PathFlavor, base: &str, path: &str) -> ResolveWalk {
    let mut queue: Vec<Str> = Vec::new();
    match flavor {
        PathFlavor::Posix => {
            let use_base: bool = !base.is_empty() && !rt::path::is_abs(path);
            let abs: bool = if use_base {
                rt::path::is_abs(base)
            } else {
                rt::path::is_abs(path)
            };
            rt::path::push_parts_rev_from(&mut queue, path, 0, PathFlavor::Posix, false);
            if use_base {
                rt::path::push_parts_rev_from(&mut queue, base, 0, PathFlavor::Posix, false);
            }
            rt::path::new_resolve_walk(PathFlavor::Posix, abs, Str::new(), false, queue)
        }
        PathFlavor::Windows => {
            let pp: WinPrefix = rt::path::parse_win_prefix(path.as_bytes());
            if rt::path::win_has_prefix(pp.kind) {
                rt::path::push_parts_rev_from(
                    &mut queue,
                    path,
                    pp.root_end,
                    PathFlavor::Windows,
                    rt::path::win_kind_seps_literal(pp.kind),
                );
                return rt::path::new_resolve_walk(
                    PathFlavor::Windows,
                    pp.has_root,
                    rt::path::win_prefix_str(path, pp),
                    pp.root_end > pp.prefix_end,
                    queue,
                );
            }
            if matches!(pp.kind, WinPrefixKind::Rooted) {
                rt::path::push_parts_rev_from(
                    &mut queue,
                    path,
                    pp.root_end,
                    PathFlavor::Windows,
                    false,
                );
                if !base.is_empty() {
                    let bp: WinPrefix = rt::path::parse_win_prefix(base.as_bytes());
                    if rt::path::win_has_prefix(bp.kind) {
                        return rt::path::new_resolve_walk(
                            PathFlavor::Windows,
                            true,
                            rt::path::win_prefix_str(base, bp),
                            true,
                            queue,
                        );
                    }
                }
                return rt::path::new_resolve_walk(
                    PathFlavor::Windows,
                    true,
                    Str::new(),
                    true,
                    queue,
                );
            }
            rt::path::push_parts_rev_from(&mut queue, path, 0, PathFlavor::Windows, false);
            if !base.is_empty() {
                let bp: WinPrefix = rt::path::parse_win_prefix(base.as_bytes());
                rt::path::push_parts_rev_from(
                    &mut queue,
                    base,
                    bp.root_end,
                    PathFlavor::Windows,
                    rt::path::win_kind_seps_literal(bp.kind),
                );
                return rt::path::new_resolve_walk(
                    PathFlavor::Windows,
                    bp.has_root,
                    rt::path::win_prefix_str(base, bp),
                    bp.root_end > bp.prefix_end,
                    queue,
                );
            }
            rt::path::new_resolve_walk(PathFlavor::Windows, false, Str::new(), false, queue)
        }
    }
}

// std/path.blood
/// Whether a path of `kind` is left exactly as written: verbatim (`\\?\`) and device (`\\.\`)
/// paths are never long-path prefixed, and `normalize_in` does not fold their `.` or `..`.
/// Separator rules are `win_kind_seps_literal`'s, not this.
#[inline]
pub fn win_kind_is_verbatim(kind: WinPrefixKind) -> bool {
    match kind {
        WinPrefixKind::VerbatimDrive
        | WinPrefixKind::VerbatimUnc
        | WinPrefixKind::Verbatim
        | WinPrefixKind::Device => true,
        WinPrefixKind::Relative
        | WinPrefixKind::Rooted
        | WinPrefixKind::DriveRel
        | WinPrefixKind::DriveAbs
        | WinPrefixKind::Unc => false,
    }
}

// std/path.blood
/// Whether `'/'` is a literal name byte (only `'\\'` separates) in a path of `kind`. Only the
/// verbatim `\\?\` kinds: Win32 converts `'/'` to `'\\'` in device (`\\.\`, `//./`) paths
/// like any other non-verbatim path.
#[inline]
pub fn win_kind_seps_literal(kind: WinPrefixKind) -> bool {
    match kind {
        WinPrefixKind::VerbatimDrive | WinPrefixKind::VerbatimUnc | WinPrefixKind::Verbatim => true,
        WinPrefixKind::Relative
        | WinPrefixKind::Rooted
        | WinPrefixKind::DriveRel
        | WinPrefixKind::DriveAbs
        | WinPrefixKind::Unc
        | WinPrefixKind::Device => false,
    }
}

// std/path/posix.blood
/// Whether `p` is one of [[std.path.ROOTS]].
#[inline]
pub fn is_root(p: &str) -> bool {
    rt::path::is_root_bytes(p.as_bytes(), PathFlavor::Posix)
}

// std/path.blood
/// Advances `w` past `.` and `..` components to the next candidate path whose final component
/// should be tested for a symbolic link, or `None` when the walk is complete.
pub fn resolve_next(w: &mut ResolveWalk) -> Option<Str> {
    loop {
        let seg: Str = match w.queue.pop().ok_or(NotFound {}) {
            Ok(v) => v,
            Err(NotFound {}) => break None,
        };
        if seg.is_empty() || seg == "." {
            continue;
        } else if seg == ".." {
            let rlen: u64 = w.resolved.len() as u64;
            if rlen > 0 && w.resolved[(rlen - 1) as usize] != ".." {
                w.resolved.truncate((rlen - 1) as usize);
            } else if !w.abs {
                w.resolved.push(Str::lit(".."));
            }
            continue;
        } else {
            w.resolved.push(seg);
            break Some(rt::path::walk_join(w));
        }
    }
}

// std/path.blood
/// Zero-copy view of `p`'s parent directory under `flavor`, or `None` when empty or at a root.
#[inline]
pub fn parent_view_in(flavor: PathFlavor, p: &str) -> Option<&str> {
    let (lo, hi): (u64, u64) = rt::path::parent_bounds_bytes(p.as_bytes(), flavor)?;
    Some(&p[lo as usize..hi as usize])
}

// std/path/posix.blood
/// Byte length after stripping all trailing slashes, including the root slash.
#[inline]
pub fn trim_slashes(p: &str) -> u64 {
    rt::path::trim_seps_floor(p.as_bytes(), 0, p.len() as u64, PathFlavor::Posix, false)
}

// std/path/os_path.blood
pub(crate) fn push_hex_escape_byte(out: &mut Str, b: u8) {
    let hex: Str = Str::lit("0123456789abcdef");
    let hi: u64 = (b >> 4u8) as u64;
    let lo: u64 = (b & 15) as u64;
    out.push_str("\\x");
    rt::text::push_byte(out, hex.as_bytes()[hi as usize] & 127);
    rt::text::push_byte(out, hex.as_bytes()[lo as usize] & 127);
}

// std/path/os_path.blood
/// Steps `safe` backward over at most one partial UTF-8 sequence starting at or after `floor`.
#[inline]
pub(crate) fn utf8_rewind_safe(b: &[u8], floor: u64, at: u64) -> u64 {
    let mut safe: u64 = at;
    let mut steps: u64 = 0;
    while safe > floor && steps < 3 && (b[safe.wrapping_sub(1) as usize] & 192) == 128 {
        safe = safe.wrapping_sub(1);
        steps = steps.wrapping_add(1);
    }
    if safe > floor && b[safe.wrapping_sub(1) as usize] >= 192 {
        safe = safe.wrapping_sub(1);
    }
    safe
}

// std/path.blood
/// Whether `b[start..end]` is `"."` or `".."`.
#[inline]
pub(crate) fn is_dot_leaf_bytes(b: &[u8], start: u64, end: u64) -> bool {
    let n: u64 = end.wrapping_sub(start);
    (n == 1 && b[start as usize] == 46)
        || (n == 2 && b[start as usize] == 46 && b[start.wrapping_add(1) as usize] == 46)
}

// std/path.blood
/// Byte range `(start, end)` of `b`'s final component after stripping trailing separators under
/// `flavor`, or `None` when `b` is empty or consists solely of a root/prefix.
#[inline]
pub(crate) fn leaf_bounds_bytes(b: &[u8], flavor: PathFlavor) -> Option<(u64, u64)> {
    match flavor {
        PathFlavor::Posix => rt::path::leaf_bounds_posix(b),
        PathFlavor::Windows => rt::path::leaf_bounds_win(b),
    }
}

// std/path/os_path.blood
/// Joins `a`, optional `sep` byte, and `b` into one unzeroed `OsPath` without repeated reserve checks.
#[inline]
pub(crate) fn os_join_bytes(a: &[u8], sep: u8, has_sep: bool, b: &[u8]) -> OsPath {
    let al: u64 = a.len() as u64;
    let bl: u64 = b.len() as u64;
    let total: u64 = al + bl + (if has_sep { 1 } else { 0 });
    let mut out: Vec<u8> = Vec::new();
    if total > 0 {
        rt::path::path_grow_u8(&mut out, 0, total);
        if al > 0 {
            rt::bytes::buf_copy(&mut out, 0, a, 0, al);
        }
        if has_sep {
            out[al as usize] = sep;
        }
        if bl > 0 {
            rt::bytes::buf_copy(&mut out, al + (if has_sep { 1 } else { 0 }), b, 0, bl);
        }
        out.truncate(total as usize);
    }
    OsPath { raw: out }
}

// std/path/os_path.blood
#[inline]
pub(crate) fn plan_os_join(base: &[u8], flavor: PathFlavor, seg: &[u8]) -> OsJoinPlan {
    assert!(!seg.is_empty());
    match flavor {
        PathFlavor::Posix => {
            if base.is_empty() || seg[0] == 47 {
                return OsJoinPlan {
                    keep_base: 0,
                    sep: 47,
                    has_sep: false,
                    seg_start: 0,
                };
            }
            OsJoinPlan {
                keep_base: base.len() as u64,
                sep: 47,
                has_sep: base[base.len() - 1] != 47,
                seg_start: 0,
            }
        }
        PathFlavor::Windows => {
            if base.is_empty() {
                return OsJoinPlan {
                    keep_base: 0,
                    sep: 92,
                    has_sep: false,
                    seg_start: 0,
                };
            }
            let cw: WinPrefix = rt::path::parse_win_prefix_fast(seg);
            if rt::path::win_has_prefix(cw.kind) {
                return OsJoinPlan {
                    keep_base: 0,
                    sep: 92,
                    has_sep: false,
                    seg_start: 0,
                };
            }
            if matches!(cw.kind, WinPrefixKind::Rooted) {
                let bw: WinPrefix = rt::path::parse_win_prefix_fast(base);
                if rt::path::win_has_prefix(bw.kind) {
                    // A verbatim prefix only splits on `'\\'`, so the child's leading `'/'` root
                    // becomes `'\\'`: `\\?\C:` + `/foo` is `\\?\C:\foo`, never `\\?\C:/foo`.
                    // A verbatim prefix only splits on `'\\'`, so the child's leading `'/'` root
                    // becomes `'\\'`: `\\?\C:` + `/foo` is `\\?\C:\foo`, never `\\?\C:/foo`.
                    if rt::path::win_kind_seps_literal(bw.kind) && seg[0] == 47 {
                        return OsJoinPlan {
                            keep_base: bw.prefix_end,
                            sep: 92,
                            has_sep: true,
                            seg_start: 1,
                        };
                    }
                    return OsJoinPlan {
                        keep_base: bw.prefix_end,
                        sep: 92,
                        has_sep: false,
                        seg_start: 0,
                    };
                }
                return OsJoinPlan {
                    keep_base: 0,
                    sep: 92,
                    has_sep: false,
                    seg_start: 0,
                };
            }
            let last: u8 = base[base.len() - 1];
            let need_sep: bool = if last == 92 {
                false
            } else if last == 47 {
                rt::path::win_kind_seps_literal(rt::path::parse_win_prefix_fast(base).kind)
            } else {
                !(base.len() == 2 && base[1] == 58 && rt::path::is_ascii_alpha(base[0]))
            };
            OsJoinPlan {
                keep_base: base.len() as u64,
                sep: 92,
                has_sep: need_sep,
                seg_start: 0,
            }
        }
    }
}

// std/path.blood
/// Byte range `(0, p_end)` of `b`'s parent directory under `flavor`, or `None` when `b` is empty
/// or already at a root/prefix (`"/"`, `"C:\\"`, `"C:"`, `"\\\\server\\share"`, `"\\\\?\\C:\\"`).
#[inline]
pub(crate) fn parent_bounds_bytes(b: &[u8], flavor: PathFlavor) -> Option<(u64, u64)> {
    match flavor {
        PathFlavor::Posix => rt::path::parent_bounds_posix(b),
        PathFlavor::Windows => rt::path::parent_bounds_win(b),
    }
}

// std/path.blood
#[inline]
pub(crate) fn leaf_bounds_posix(b: &[u8]) -> Option<(u64, u64)> {
    let end: u64 = rt::path::trim_seps_floor(b, 0, b.len() as u64, PathFlavor::Posix, false);
    if end == 0 {
        return None;
    }
    let sep: u64 = rt::path::rfind_byte_range(b, 0, end, 47);
    Some((if sep == end { 0 } else { sep.wrapping_add(1) }, end))
}

// std/path.blood
/// Whether raw bytes `b` name an absolute/rooted path under `flavor`.
#[inline]
pub(crate) fn is_abs_bytes(b: &[u8], flavor: PathFlavor) -> bool {
    match flavor {
        PathFlavor::Posix => !b.is_empty() && b[0] == 47,
        PathFlavor::Windows => rt::path::parse_win_prefix_fast(b).has_root,
    }
}

// std/path.blood
/// Whether raw bytes `b` name a root directory (`"/"`, `"."` on POSIX; plus `"\\"`, `"C:\\"`,
/// `"C:/"`, `"\\\\server\\share"`, `"\\\\?\\C:\\"`, `"\\\\?\\UNC\\s\\sh"`, `"\\\\.\\dev"` on Windows).
pub(crate) fn is_root_bytes(b: &[u8], flavor: PathFlavor) -> bool {
    if b.len() == 1 && b[0] == 46 {
        return true;
    }
    match flavor {
        PathFlavor::Posix => b.len() == 1 && b[0] == 47,
        PathFlavor::Windows => {
            let wp: WinPrefix = rt::path::parse_win_prefix_fast(b);
            if !wp.has_root {
                return false;
            }
            let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
            rt::path::trim_seps_floor(b, wp.root_end, b.len() as u64, PathFlavor::Windows, verb)
                == wp.root_end
        }
    }
}

// std/path.blood
/// Single separator predicate across flavor and Win32 verbatim mode (`'\\'` only when verbatim).
#[inline]
pub(crate) fn is_sep_mode(flavor: PathFlavor, verbatim: bool, c: u8) -> bool {
    match flavor {
        PathFlavor::Posix => c == 47,
        PathFlavor::Windows => {
            if verbatim {
                c == 92
            } else {
                rt::path::is_win_sep(c)
            }
        }
    }
}

// std/path.blood
/// Joins valid UTF-8 `a`, ASCII `sep`, and valid UTF-8 `b` (`total = a.len + b.len + 1 <= 23`)
/// directly into an inline SSO `str` with zero heap allocation or UTF-8 re-scan.
pub(crate) fn join_small_sep(a: &[u8], sep: u8, b: &[u8], total: u64) -> Str {
    let mut tmp: [u8; 24] = [0u8; 24];
    rt::path::copy_small_into(&mut tmp[..24], 0, a);
    tmp[a.len()] = sep;
    rt::path::copy_small_into(&mut tmp[..24], (a.len() as u64).wrapping_add(1), b);
    rt::path::path_raw_str(&tmp[..total as usize])
}

// std/path.blood
#[inline]
pub(crate) fn parse_win_prefix_fast(b: &[u8]) -> WinPrefix {
    let n: u64 = b.len() as u64;
    if n == 0 {
        return rt::path::win_pfx(WinPrefixKind::Relative, 0, 0, 0, false);
    }
    let c0: u8 = b[0];
    if rt::path::is_win_sep(c0) {
        if n >= 3 && rt::path::is_win_sep(b[1]) {
            return rt::path::parse_win_prefix_double(b);
        }
        return rt::path::win_pfx(WinPrefixKind::Rooted, 0, 1, 0, true);
    }
    if n >= 2 && b[1] == 58 && rt::path::is_ascii_alpha(c0) {
        let drv: u8 = rt::path::ascii_upper(c0);
        if n >= 3 && rt::path::is_win_sep(b[2]) {
            return rt::path::win_pfx(WinPrefixKind::DriveAbs, 2, 3, drv, true);
        }
        return rt::path::win_pfx(WinPrefixKind::DriveRel, 2, 2, drv, false);
    }
    rt::path::win_pfx(WinPrefixKind::Relative, 0, 0, 0, false)
}

// std/path.blood
#[inline]
pub(crate) fn win_has_prefix(kind: WinPrefixKind) -> bool {
    match kind {
        WinPrefixKind::Relative | WinPrefixKind::Rooted => false,
        WinPrefixKind::DriveRel
        | WinPrefixKind::DriveAbs
        | WinPrefixKind::Unc
        | WinPrefixKind::VerbatimDrive
        | WinPrefixKind::VerbatimUnc
        | WinPrefixKind::Verbatim
        | WinPrefixKind::Device => true,
    }
}

// std/path.blood
#[inline]
pub(crate) fn win_kind_is_sep(kind: WinPrefixKind, c: u8) -> bool {
    rt::path::is_sep_mode(
        PathFlavor::Windows,
        rt::path::win_kind_seps_literal(kind),
        c,
    )
}

// std/path.blood
/// Whether `b` is already normalized (no empty segments, no `.` except `"."`, no trailing slash,
/// and no `..` except leading relative `..` when `allow_leading_dotdot` is true).
pub(crate) fn is_clean_mode(b: &[u8], allow_leading_dotdot: bool) -> bool {
    let n: u64 = b.len() as u64;
    if n == 0 {
        return false;
    }
    if n == 1 {
        return true;
    }
    if b[n.wrapping_sub(1) as usize] == 47 {
        return false;
    }
    let start: u64 = if b[0] == 47 {
        1
    } else if allow_leading_dotdot && b[0] == 46 {
        let s: u64 = rt::path::skip_lead_dotdot_sep(b, 0, 47);
        if s == n {
            return true;
        }
        s
    } else {
        0
    };
    if n.wrapping_sub(start) >= 16 {
        rt::path::is_clean_sep_simd(b, start, 47, false)
    } else {
        rt::path::is_clean_short(b, start, 47, false)
    }
}

// std/path.blood
/// Cold path for POSIX `std.path.normalize`, kept out of line so clean paths take zero `Folded` stack.
pub(crate) fn normalize_dirty(p: &str) -> Str {
    let pb = p.as_bytes();
    let n: u64 = pb.len() as u64;
    if n == 0 {
        return Str::lit(".");
    }
    let abs: bool = pb[0] == 47;
    if pb[n.wrapping_sub(1) as usize] == 47 {
        let trimmed: u64 = rt::path::trim_seps_floor(pb, 0, n, PathFlavor::Posix, false);
        if trimmed == 0 {
            return Str::lit("/");
        }
        if rt::path::is_clean_mode(&pb[..trimmed as usize], true) {
            return rt::path::path_raw_str(&pb[..trimmed as usize]);
        }
    }
    let mut f: Folded = rt::path::new_folded();
    rt::path::fold_into(&mut f, pb, abs);
    rt::path::join_folded(abs, p, &f, 0, f.leading_dots)
}

// std/path.blood
/// Lexically normalizes `p` under Windows path rules. Win32 verbatim paths (`\\?\...`) are
/// returned verbatim without folding `.`, `..`, or `/`; non-verbatim paths preserve drive/UNC/
/// device prefixes, clamp `..` at rooted prefixes (`C:\a\..` -> `C:\`), keep `"C:"` as `"C:"`,
/// and normalize separators to `'\\'`. Relative paths that fold away return static `"."`.
pub(crate) fn normalize_win_str(p: &str) -> Str {
    let pb = p.as_bytes();
    if pb.is_empty() {
        return Str::lit(".");
    }
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(pb);
    if rt::path::win_kind_is_verbatim(wp.kind) || rt::path::is_clean_win(pb, wp) {
        return rt::owned(&p);
    }
    rt::path::normalize_win_dirty(pb, wp)
}

// std/path.blood
#[inline]
pub(crate) fn parent_bounds_posix(b: &[u8]) -> Option<(u64, u64)> {
    let (start, _end): (u64, u64) = rt::path::leaf_bounds_posix(b)?;
    if start == 0 {
        Some((0, 0))
    } else {
        let p_end: u64 =
            rt::path::trim_seps_floor(b, 0, start.wrapping_sub(1), PathFlavor::Posix, false);
        Some((0, if p_end == 0 { 1 } else { p_end }))
    }
}

// std/path.blood
#[inline]
pub(crate) fn is_clean_from(b: &[u8], start: u64) -> bool {
    rt::path::is_clean_sep_from(b, start, 47, false)
}

// std/path.blood
/// Cold folded fallback for `relative` when `base` is absolute and `path` is relative and dirty.
pub(crate) fn relative_abs_rel_dirty(base: &str, path: &str) -> Str {
    let mut t: Folded = rt::path::new_folded();
    rt::path::fold_into(&mut t, path.as_bytes(), false);
    if t.leading_dots == 0 {
        return rt::path::join_folded(false, path, &t, 0, 0);
    }
    let mut b: Folded = rt::path::new_folded();
    rt::path::fold_into(&mut b, base.as_bytes(), true);
    let kept: u64 = if b.count > t.leading_dots {
        b.count.wrapping_sub(t.leading_dots)
    } else {
        0
    };
    let mut j: u64 = 0;
    while kept.wrapping_add(j) < b.count
        && j < t.count
        && rt::path::segs_eq(base, &b, kept.wrapping_add(j), path, &t, j)
    {
        j = j.wrapping_add(1);
    }
    rt::path::join_folded(
        false,
        path,
        &t,
        j,
        b.count.wrapping_sub(kept.wrapping_add(j)),
    )
}

// std/path.blood
/// Single-pass relative path when `base` and `path` are distinct relative paths, already clean
/// (`.` is allowed on either side, leading `..` only on the target).
pub(crate) fn relative_clean_pair(base: &str, path: &str) -> Str {
    let bb = base.as_bytes();
    let pb = path.as_bytes();
    let bn: u64 = bb.len() as u64;
    let pn: u64 = pb.len() as u64;
    if bn == 1 && bb[0] == 46 {
        return rt::owned(&path);
    }
    if pn == 1 && pb[0] == 46 {
        return rt::path::repeat_dot_dot_sep(
            rt::path::count_sep_from(bb, 0, 47).wrapping_add(1),
            47,
        );
    }
    let min_len: u64 = if bn < pn { bn } else { pn };
    let k: u64 = rt::bytes::common_prefix_len(&bb[..min_len as usize], &pb[..min_len as usize]);
    if k == bn && pb[k as usize] == 47 {
        return rt::path::path_raw_str(&pb[k.wrapping_add(1) as usize..pn as usize]);
    }
    if k == pn && bb[k as usize] == 47 {
        return rt::path::repeat_dot_dot_sep(rt::path::count_sep_from(bb, k, 47), 47);
    }
    let split: u64 = if k > 0 && bb[k.wrapping_sub(1) as usize] == 47 {
        k
    } else if k > 0 {
        let s: u64 = rt::path::rfind_byte_range(bb, 0, k, 47);
        if s == k { 0 } else { s.wrapping_add(1) }
    } else {
        0
    };
    rt::path::prepend_dot_dot_sep(
        rt::path::count_sep_from(bb, split, 47).wrapping_add(1),
        &pb[split as usize..pn as usize],
        47,
    )
}

// std/path.blood
/// Cold folded fallback for `relative` when `base` and `path` share absoluteness.
pub(crate) fn relative_same_dirty(base: &str, path: &str, both_abs: bool) -> Str {
    let mut b: Folded = rt::path::new_folded();
    let mut t: Folded = rt::path::new_folded();
    rt::path::fold_into(&mut b, base.as_bytes(), both_abs);
    rt::path::fold_into(&mut t, path.as_bytes(), both_abs);
    if b.leading_dots > t.leading_dots {
        Str::new()
    } else if t.leading_dots > b.leading_dots {
        rt::path::join_folded(
            false,
            path,
            &t,
            0,
            b.count
                .wrapping_add(t.leading_dots.wrapping_sub(b.leading_dots)),
        )
    } else {
        let mut j: u64 = 0;
        while j < b.count && j < t.count && rt::path::segs_eq(base, &b, j, path, &t, j) {
            j = j.wrapping_add(1);
        }
        rt::path::join_folded(false, path, &t, j, b.count.wrapping_sub(j))
    }
}

// std/path.blood
pub(crate) fn relative_win(base: &str, path: &str) -> Str {
    let bb = base.as_bytes();
    let pb = path.as_bytes();
    if rt::bytes::eq(bb, pb) {
        return Str::lit(".");
    }
    let bp: WinPrefix = rt::path::parse_win_prefix_fast(bb);
    let pp: WinPrefix = rt::path::parse_win_prefix_fast(pb);
    if (!bp.has_root && pp.has_root)
        || (bp.has_root && !pp.has_root && !matches!(pp.kind, WinPrefixKind::Relative))
    {
        return rt::path::normalize_win_str(path);
    }
    if bp.has_root && !pp.has_root {
        if pb.is_empty() || (pb.len() == 1 && pb[0] == 46) {
            return Str::lit(".");
        }
        if rt::path::is_clean_sep_from(pb, 0, 92, true) {
            return rt::owned(&path);
        }
        return rt::path::relative_win_dirty(base, bp, path, pp);
    }
    if !rt::path::win_prefixes_match(bb, bp, pb, pp) {
        return rt::path::normalize_win_str(path);
    }
    if bp.has_root && bp.root_end == pp.root_end && !rt::path::win_kind_seps_literal(bp.kind) {
        if let Some(res) = rt::path::try_relative_clean_from(bb, pb, bp.root_end, 92, true) {
            return res;
        }
    } else if !bp.has_root
        && bp.root_end == pp.root_end
        && bb.len() as u64 > bp.root_end
        && pb.len() as u64 > pp.root_end
        && bb[bp.root_end as usize] != 46
        && pb[pp.root_end as usize] != 46
    {
        if let Some(res) = rt::path::try_relative_clean_from(bb, pb, bp.root_end, 92, true) {
            return res;
        }
    }
    rt::path::relative_win_dirty(base, bp, path, pp)
}

// std/path.blood
/// Fast relative path for two non-empty, same-root paths starting at `k0` (sharing `bb[0..k0]`),
/// checking cleanliness only once on the shared prefix. Returns `.None` if either tail is dirty.
#[inline]
pub(crate) fn try_relative_clean_from(
    bb: &[u8],
    pb: &[u8],
    k0: u64,
    sep: u8,
    forbid_slash: bool,
) -> Option<Str> {
    let bn: u64 = bb.len() as u64;
    let pn: u64 = pb.len() as u64;
    let min_len: u64 = if bn < pn { bn } else { pn };
    let k: u64 = if k0 < min_len {
        k0.wrapping_add(rt::bytes::common_prefix_len(
            &bb[k0 as usize..min_len as usize],
            &pb[k0 as usize..min_len as usize],
        ))
    } else {
        k0
    };
    if k == bn && k == pn {
        return Some(Str::lit("."));
    }
    if bn == k0 {
        return if rt::path::is_clean_sep_from(pb, k0, sep, forbid_slash) {
            Some(rt::path::path_raw_str(&pb[k0 as usize..pn as usize]))
        } else {
            None
        };
    }
    if pn == k0 {
        return if rt::path::is_clean_sep_from(bb, k0, sep, forbid_slash) {
            Some(rt::path::repeat_dot_dot_sep(
                rt::path::count_sep_from(bb, k0, sep).wrapping_add(1),
                sep,
            ))
        } else {
            None
        };
    }
    if !rt::path::is_clean_sep_from(bb, k0, sep, forbid_slash) {
        return None;
    }
    if k == bn && pb[k as usize] == sep {
        return if rt::path::is_clean_sep_from(pb, k.wrapping_add(1), sep, forbid_slash) {
            Some(rt::path::path_raw_str(
                &pb[k.wrapping_add(1) as usize..pn as usize],
            ))
        } else {
            None
        };
    }
    if k == pn && bb[k as usize] == sep {
        return Some(rt::path::repeat_dot_dot_sep(
            rt::path::count_sep_from(bb, k, sep),
            sep,
        ));
    }
    let split: u64 = if k > k0 && bb[k.wrapping_sub(1) as usize] == sep {
        k
    } else if k > k0 {
        let s: u64 = rt::path::rfind_byte_range(bb, k0, k, sep);
        if s == k { k0 } else { s.wrapping_add(1) }
    } else {
        k0
    };
    if !rt::path::is_clean_sep_from(pb, split, sep, forbid_slash) {
        return None;
    }
    Some(rt::path::prepend_dot_dot_sep(
        rt::path::count_sep_from(bb, split, sep).wrapping_add(1),
        &pb[split as usize..pn as usize],
        sep,
    ))
}

// std/path.blood
pub(crate) fn walk_join(w: &ResolveWalk) -> Str {
    match w.flavor {
        PathFlavor::Posix => rt::path::join_parts(w.abs, &w.resolved),
        PathFlavor::Windows => {
            rt::path::join_parts_win(&w.prefix, w.abs, w.prefix_has_sep, &w.resolved)
        }
    }
}

// std/path/posix.blood
/// Whether `p` starts with `'/'`.
#[inline]
pub fn is_abs(p: &str) -> bool {
    let b = p.as_bytes();
    !b.is_empty() && b[0] == 47
}

// std/path.blood
pub(crate) fn new_resolve_walk(
    flavor: PathFlavor,
    abs: bool,
    prefix: Str,
    prefix_has_sep: bool,
    queue: Vec<Str>,
) -> ResolveWalk {
    ResolveWalk {
        flavor,
        abs,
        prefix,
        prefix_has_sep,
        resolved: Vec::new(),
        queue,
        hops: 0,
    }
}

// std/path.blood
/// Pushes each non-empty, non-`.` component of `p[from..p.len]` onto `out` in reverse order, so
/// popping `out` yields components left to right.
pub(crate) fn push_parts_rev_from(
    out: &mut Vec<Str>,
    p: &str,
    from: u64,
    flavor: PathFlavor,
    verbatim: bool,
) {
    {
        let mut end: u64 = p.len() as u64;
        loop {
            if end <= from {
                break;
            }
            let lo: u64 = {
                let mut i: u64 = end;
                loop {
                    if i <= from
                        || rt::path::is_sep_mode(
                            flavor,
                            verbatim,
                            p.as_bytes()[i.wrapping_sub(1) as usize],
                        )
                    {
                        break i;
                    } else {
                        {
                            i = i.wrapping_sub(1);
                            continue;
                        };
                    }
                }
            };
            if lo < end && !rt::path::seg_is_dot(p, lo, end) {
                out.push(Str::from(&p[lo as usize..end as usize]));
            }
            if lo <= from {
                break;
            } else {
                {
                    end = lo.wrapping_sub(1);
                    continue;
                };
            }
        }
    }
}

// std/path.blood
/// Owned normalized prefix `p[0..wp.prefix_end]` (with `'/'` -> `'\\'` unless verbatim or a
/// non-verbatim `?` device prefix such as `//?/` / `\\?/`, which normalizing to `\\?\`
/// would silently promote from `Device` to `Verbatim`).
pub(crate) fn win_prefix_str(p: &str, wp: WinPrefix) -> Str {
    if wp.prefix_end == 0 {
        return Str::new();
    }
    let keep_slashes: bool = rt::path::win_kind_seps_literal(wp.kind)
        || (matches!(wp.kind, WinPrefixKind::Device)
            && wp.prefix_end >= 3
            && p.as_bytes()[2] == 63);
    let mut out: Str = Str::with_capacity(wp.prefix_end as usize);
    rt::path::push_win_prefix_str(&mut out, p, wp.prefix_end, keep_slashes);
    out
}

// std/path.blood
/// Whether `p` carries any Windows volume prefix (drive, UNC, verbatim, or device).
#[inline]
pub fn has_win_prefix(p: &str) -> bool {
    rt::path::win_has_prefix(rt::path::parse_win_prefix_fast(p.as_bytes()).kind)
}

// std/path.blood
/// Zero-copy view of `p`'s final component under `flavor`, or `None` when empty, root, `.`, or `..`.
#[inline]
pub fn file_name_view_in(flavor: PathFlavor, p: &str) -> Option<&str> {
    let pb = p.as_bytes();
    let (start, end): (u64, u64) = rt::path::leaf_bounds_bytes(pb, flavor)?;
    if rt::path::is_dot_leaf_bytes(pb, start, end) {
        None
    } else {
        Some(&p[start as usize..end as usize])
    }
}

// std/path.blood
/// Trims trailing separators from directory path `p` under `flavor` while preserving roots
/// (`"C:\\Temp\\"` -> `"C:\\Temp"`, `"C:\\\\"` -> `"C:\\"`, `"///"` -> `"/"`, `""` -> `""`).
pub fn trim_dir_in(flavor: PathFlavor, p: &str) -> Str {
    let pb = p.as_bytes();
    if pb.is_empty() {
        return Str::new();
    }
    match flavor {
        PathFlavor::Posix => {
            let end: u64 =
                rt::path::trim_seps_floor(pb, 0, pb.len() as u64, PathFlavor::Posix, false);
            if end == 0 {
                Str::lit("/")
            } else if end == pb.len() as u64 {
                rt::owned(&p)
            } else {
                rt::path::path_raw_str(&pb[..end as usize])
            }
        }
        PathFlavor::Windows => {
            let wp: WinPrefix = rt::path::parse_win_prefix_fast(pb);
            let end: u64 = rt::path::win_trim_end(pb, wp);
            if end == pb.len() as u64 {
                rt::owned(&p)
            } else {
                rt::path::path_raw_str(&pb[..end as usize])
            }
        }
    }
}

// std/path.blood
/// Records that the candidate just returned by [[std.path.resolve_next]] is a symbolic link to
/// `target`, rewinding that component and prepending `target`'s components to the walk. Fails
/// `ELOOP` past [[std.path.MAX_SYMLINKS]] expansions.
pub fn resolve_link(w: &mut ResolveWalk, target: &str, raw_path: &str) -> Result<(), IoError> {
    if w.hops >= rt::path::MAX_SYMLINKS {
        return Err(rt::sys::io_of(libc::ELOOP, raw_path));
    }
    w.hops = w.hops + 1;
    match w.flavor {
        PathFlavor::Posix => {
            if rt::path::is_abs(target) {
                w.abs = true;
                w.resolved.clear();
            } else {
                let len: u64 = w.resolved.len() as u64;
                if len > 0 {
                    w.resolved.truncate((len - 1) as usize);
                }
            }
            rt::path::push_parts_rev_from(&mut w.queue, target, 0, PathFlavor::Posix, false);
            Ok(())
        }
        PathFlavor::Windows => {
            let tp: WinPrefix = rt::path::parse_win_prefix(target.as_bytes());
            if rt::path::win_has_prefix(tp.kind) {
                w.prefix = rt::path::win_prefix_str(target, tp);
                w.abs = tp.has_root;
                w.prefix_has_sep = tp.root_end > tp.prefix_end;
                w.resolved.clear();
                rt::path::push_parts_rev_from(
                    &mut w.queue,
                    target,
                    tp.root_end,
                    PathFlavor::Windows,
                    rt::path::win_kind_seps_literal(tp.kind),
                );
                Ok(())
            } else if matches!(tp.kind, WinPrefixKind::Rooted) {
                w.abs = true;
                w.prefix_has_sep = true;
                w.resolved.clear();
                rt::path::push_parts_rev_from(
                    &mut w.queue,
                    target,
                    tp.root_end,
                    PathFlavor::Windows,
                    false,
                );
                Ok(())
            } else {
                let len: u64 = w.resolved.len() as u64;
                if len > 0 {
                    w.resolved.truncate((len - 1) as usize);
                }
                rt::path::push_parts_rev_from(&mut w.queue, target, 0, PathFlavor::Windows, false);
                Ok(())
            }
        }
    }
}

// std/path.blood
/// Windows temp directory environment variable lookup order (`TEMP`, `TMP`, `TMPDIR`).
pub const WIN_TEMP_VARS: [&str; 3] = ["TEMP", "TMP", "TMPDIR"];

// std/path.blood
/// Whether `p` is a fully-qualified Windows path independent of the current drive and working
/// directory: drive-absolute (`C:\...`, `C:/...`), UNC with non-empty server and share
/// (`\\srv\share`, `//srv/share/...`), verbatim (`\\?\C:\...`, `\\?\UNC\srv\share`,
/// `\\?\Volume{...}`), or device (`\\.\...`, including DOS device UNC `\\.\UNC\srv\share`,
/// `//./UNC/...`, `\\?/UNC/...`, `//?/UNC/...`). Rejects bare rooted paths (`\foo`, `/foo`),
/// drive-relative paths (`C:foo`, `C:`), relative paths, and incomplete UNC, verbatim, or device
/// prefixes (`\\srv`, `\\?\`, `\\?\UNC`, `\\?\C:`, `\\.`, `\\.\UNC`, `\\.\UNC\srv`).
pub fn is_fully_qualified_win(p: &str) -> bool {
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(p.as_bytes());
    match wp.kind {
        WinPrefixKind::DriveAbs => true,
        WinPrefixKind::Unc
        | WinPrefixKind::VerbatimDrive
        | WinPrefixKind::VerbatimUnc
        | WinPrefixKind::Verbatim
        | WinPrefixKind::Device => rt::path::win_prefix_is_complete(p.as_bytes(), wp),
        WinPrefixKind::Relative | WinPrefixKind::Rooted | WinPrefixKind::DriveRel => false,
    }
}

// std/path.blood
/// Normalizes a raw env temp directory string under `flavor`: empty falls back to `"/tmp"`,
/// trailing separators are trimmed, and roots (`"/"`, `"\\"`, `"C:\\"`, `"C:/"`, `"\\\\srv\\sh\\"`,
/// `"\\\\?\\C:\\"`) are preserved intact.
pub fn temp_base_of_in(flavor: PathFlavor, from_env: &str) -> Str {
    if from_env.is_empty() {
        Str::lit("/tmp")
    } else {
        rt::path::trim_dir_in(flavor, from_env)
    }
}

// std/path.blood
#[inline(always)]
pub(crate) fn trim_seps_floor(
    b: &[u8],
    floor: u64,
    end: u64,
    flavor: PathFlavor,
    verbatim: bool,
) -> u64 {
    if end <= floor || !rt::path::is_sep_mode(flavor, verbatim, b[end.wrapping_sub(1) as usize]) {
        return end;
    }
    let mut k: u64 = end.wrapping_sub(1);
    if k <= floor || !rt::path::is_sep_mode(flavor, verbatim, b[k.wrapping_sub(1) as usize]) {
        return k;
    }
    if k.wrapping_sub(floor) < 32 {
        k = k.wrapping_sub(1);
        while k > floor && rt::path::is_sep_mode(flavor, verbatim, b[k.wrapping_sub(1) as usize]) {
            k = k.wrapping_sub(1);
        }
        return k;
    }
    match flavor {
        PathFlavor::Posix => rt::path::trim_seps_slow(b, floor, k, 47, false),
        PathFlavor::Windows => rt::path::trim_seps_slow(b, floor, k, 92, !verbatim),
    }
}

// std/path.blood
pub(crate) fn leaf_bounds_win(b: &[u8]) -> Option<(u64, u64)> {
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(b);
    let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
    let end: u64 =
        rt::path::trim_seps_floor(b, wp.root_end, b.len() as u64, PathFlavor::Windows, verb);
    if end <= wp.root_end {
        return None;
    }
    let sep: u64 = if verb {
        rt::path::rfind_byte_range(b, wp.root_end, end, 92)
    } else {
        rt::path::rfind_win_sep_range(b, wp.root_end, end)
    };
    Some((
        if sep == end {
            wp.root_end
        } else {
            sep.wrapping_add(1)
        },
        end,
    ))
}

// std/path.blood
#[inline]
pub(crate) fn is_ascii_alpha(c: u8) -> bool {
    (c | 32).wrapping_sub(97) < 26
}

// std/path.blood
pub(crate) fn parent_bounds_win(b: &[u8]) -> Option<(u64, u64)> {
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(b);
    let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
    let end: u64 =
        rt::path::trim_seps_floor(b, wp.root_end, b.len() as u64, PathFlavor::Windows, verb);
    if end <= wp.root_end {
        return None;
    }
    let sep: u64 = if verb {
        rt::path::rfind_byte_range(b, wp.root_end, end, 92)
    } else {
        rt::path::rfind_win_sep_range(b, wp.root_end, end)
    };
    if sep < end {
        Some((
            0,
            rt::path::trim_seps_floor(b, wp.root_end, sep, PathFlavor::Windows, verb),
        ))
    } else {
        Some((0, wp.root_end))
    }
}

// std/path.blood
/// Last index of `c` in `b[floor..end]`, or `end` when absent (inline 32/16/8-byte tail probe).
#[inline]
pub(crate) fn rfind_byte_range(b: &[u8], floor: u64, end: u64, c: u8) -> u64 {
    let rem: u64 = end.wrapping_sub(floor);
    if rem >= 32 {
        let m: u32 = U8x32::load(b, end.wrapping_sub(32) as usize)
            .eq(U8x32::splat(c))
            .bitmask();
        if m != 0 {
            return end
                .wrapping_sub(1)
                .wrapping_sub(m.leading_zeros() as u32 as u64);
        }
        if rem == 32 {
            return end;
        }
        return match rt::bytes::rfind_byte(&b[floor as usize..end.wrapping_sub(32) as usize], c) {
            Some(off) => floor.wrapping_add(off),
            None => end,
        };
    }
    if rem >= 16 {
        let v: U8x16 = U8x16::splat(c);
        let m1: u32 = U8x16::load(b, end.wrapping_sub(16) as usize)
            .eq(v)
            .bitmask();
        if m1 != 0 {
            return end
                .wrapping_add(15)
                .wrapping_sub(m1.leading_zeros() as u32 as u64);
        }
        if rem > 16 {
            let m0: u32 = U8x16::load(b, floor as usize).eq(v).bitmask();
            if m0 != 0 {
                return floor
                    .wrapping_add(31)
                    .wrapping_sub(m0.leading_zeros() as u32 as u64);
            }
        }
        return end;
    }
    if rem >= 8 {
        let m1: u64 = rt::path::eq_byte_mask_u64(load_u64_le(b, end.wrapping_sub(8)), c);
        if m1 != 0 {
            return end
                .wrapping_sub(1)
                .wrapping_sub((m1.leading_zeros() as u64 >> 3u64));
        }
        if rem > 8 {
            let m0: u64 = rt::path::eq_byte_mask_u64(load_u64_le(b, floor), c);
            if m0 != 0 {
                return floor
                    .wrapping_add(7)
                    .wrapping_sub((m0.leading_zeros() as u64 >> 3u64));
            }
        }
        return end;
    }
    let mut k: u64 = end;
    while k > floor {
        k = k.wrapping_sub(1);
        if b[k as usize] == c {
            return k;
        }
    }
    end
}

// std/path.blood
#[inline]
pub(crate) fn is_win_sep(c: u8) -> bool {
    c == 47 || c == 92
}

// std/path.blood
/// Inline overlapping-word copy for short byte ranges (`src.len <= 24`, `at + src.len <= dst.len`).
#[inline(always)]
pub(crate) fn copy_small_into(dst: &mut [u8], at: u64, src: &[u8]) {
    let n: u64 = src.len() as u64;
    if n >= 8 {
        store_u64_le(dst, at, load_u64_le(src, 0));
        if n > 16 {
            store_u64_le(dst, at.wrapping_add(8), load_u64_le(src, 8));
        }
        if n > 8 {
            store_u64_le(
                dst,
                at.wrapping_add(n).wrapping_sub(8),
                load_u64_le(src, n.wrapping_sub(8)),
            );
        }
    } else if n >= 4 {
        store_u32_le(dst, at, load_u32_le(src, 0));
        store_u32_le(
            dst,
            at.wrapping_add(n).wrapping_sub(4),
            load_u32_le(src, n.wrapping_sub(4)),
        );
    } else {
        for i in 0u64..n {
            dst[at.wrapping_add(i) as usize] = src[i as usize];
        }
    }
}

// std/path.blood
#[inline]
pub(crate) fn ascii_upper(c: u8) -> u8 {
    if c >= 97 && c <= 122 {
        c.wrapping_sub(32)
    } else {
        c
    }
}

// std/path.blood
/// Cold branch of [[parse_win_prefix_fast]] for double-separator prefixes (`\\?\`, `\\.\`, UNC).
pub(crate) fn parse_win_prefix_double(b: &[u8]) -> WinPrefix {
    let n: u64 = b.len() as u64;
    // 1. Verbatim `\\?\...` (strictly backslashes per Win32 rules).
    // 1. Verbatim `\\?\...` (strictly backslashes per Win32 rules).
    if n >= 4 && b[0] == 92 && b[1] == 92 && b[2] == 63 && b[3] == 92 {
        if n == 4 {
            return rt::path::win_pfx(WinPrefixKind::Verbatim, 4, 4, 0, true);
        }
        if n >= 6 && b[5] == 58 && rt::path::is_ascii_alpha(b[4]) && (n == 6 || b[6] == 92) {
            return rt::path::win_pfx(
                WinPrefixKind::VerbatimDrive,
                6,
                if n > 6 { 7 } else { 6 },
                rt::path::ascii_upper(b[4]),
                true,
            );
        }
        if n >= 8 && rt::path::is_unc_label_at_4(b) && b[7] == 92 {
            return rt::path::parse_win_unc_at(b, 8, WinPrefixKind::VerbatimUnc, true);
        }
        let dev_end: u64 = rt::path::scan_until_sep(b, 4, true);
        return rt::path::win_pfx(
            WinPrefixKind::Verbatim,
            dev_end,
            if dev_end < n {
                dev_end.wrapping_add(1)
            } else {
                dev_end
            },
            0,
            true,
        );
    }
    let c2: u8 = b[2];
    // 2. Device namespace `\\.\...`, `//./...`, non-verbatim `\\?/...` / `//?/...`, and bare forms.
    // 2. Device namespace `\\.\...`, `//./...`, non-verbatim `\\?/...` / `//?/...`, and bare forms.
    if c2 == 46 || c2 == 63 {
        if n == 3 {
            return rt::path::win_pfx(WinPrefixKind::Device, 3, 3, 0, true);
        }
        if rt::path::is_win_sep(b[3]) {
            let dev_end: u64 = rt::path::scan_until_sep(b, 4, false);
            if dev_end == 4 {
                return rt::path::win_pfx(WinPrefixKind::Device, 4, 4, 0, true);
            }
            if dev_end == 7 && rt::path::is_unc_label_at_4(b) {
                if n == 7 {
                    return rt::path::win_pfx(WinPrefixKind::Device, 7, 7, 0, true);
                }
                return rt::path::parse_win_unc_at(b, 8, WinPrefixKind::Device, false);
            }
            return rt::path::win_pfx(
                WinPrefixKind::Device,
                dev_end,
                if dev_end < n {
                    dev_end.wrapping_add(1)
                } else {
                    dev_end
                },
                0,
                true,
            );
        }
    }
    // 3. UNC `\\server\share` or `//server/share` (3+ leading seps are plain Rooted, not UNC).
    // 3. UNC `\\server\share` or `//server/share` (3+ leading seps are plain Rooted, not UNC).
    if !rt::path::is_win_sep(c2) {
        return rt::path::parse_win_unc_at(b, 2, WinPrefixKind::Unc, false);
    }
    rt::path::win_pfx(WinPrefixKind::Rooted, 0, 1, 0, true)
}

// std/path.blood
#[inline]
pub(crate) fn win_pfx(
    kind: WinPrefixKind,
    prefix_end: u64,
    root_end: u64,
    drive: u8,
    has_root: bool,
) -> WinPrefix {
    WinPrefix {
        kind,
        prefix_end,
        root_end,
        drive,
        has_root,
    }
}

// std/path.blood
/// Out-of-line SIMD cleanliness scan for `b.len - start >= 16` (`b[b.len - 1] != sep`).
pub(crate) fn is_clean_sep_simd(b: &[u8], start: u64, sep: u8, forbid_slash: bool) -> bool {
    let n: u64 = b.len() as u64;
    if n.wrapping_sub(start) >= 32 {
        let vs: U8x32 = U8x32::splat(sep);
        let vd: U8x32 = U8x32::splat(46);
        let vf: U8x32 = U8x32::splat(47);
        let mut i: u64 = start;
        let mut prev: u32 = 1;
        while n.wrapping_sub(i) >= 32 {
            let v: U8x32 = U8x32::load(b, i as usize);
            if forbid_slash && v.eq(vf).any() {
                return false;
            }
            let sl: u32 = v.eq(vs).bitmask();
            if !rt::path::check_clean_hits32(b, i, sl, v.eq(vd).bitmask(), prev, sep) {
                return false;
            }
            prev = sl >> 31u32;
            i = i.wrapping_add(32);
        }
        if i < n {
            let off: u64 = n.wrapping_sub(32);
            let v: U8x32 = U8x32::load(b, off as usize);
            if forbid_slash && v.eq(vf).any() {
                return false;
            }
            let oprev: u32 = if off == start || b[off.wrapping_sub(1) as usize] == sep {
                1
            } else {
                0
            };
            if !rt::path::check_clean_hits32(
                b,
                off,
                v.eq(vs).bitmask(),
                v.eq(vd).bitmask(),
                oprev,
                sep,
            ) {
                return false;
            }
        }
        return true;
    }
    let vs: U8x16 = U8x16::splat(sep);
    let vd: U8x16 = U8x16::splat(46);
    let vf: U8x16 = U8x16::splat(47);
    let v0: U8x16 = U8x16::load(b, start as usize);
    if forbid_slash && v0.eq(vf).any() {
        return false;
    }
    if !rt::path::check_clean_hits32(b, start, v0.eq(vs).bitmask(), v0.eq(vd).bitmask(), 1, sep) {
        return false;
    }
    if n.wrapping_sub(start) > 16 {
        let off: u64 = n.wrapping_sub(16);
        let v1: U8x16 = U8x16::load(b, off as usize);
        if forbid_slash && v1.eq(vf).any() {
            return false;
        }
        let oprev: u32 = if b[off.wrapping_sub(1) as usize] == sep {
            1
        } else {
            0
        };
        if !rt::path::check_clean_hits32(
            b,
            off,
            v1.eq(vs).bitmask(),
            v1.eq(vd).bitmask(),
            oprev,
            sep,
        ) {
            return false;
        }
    }
    true
}

// std/path.blood
/// Shared inline cleanliness check for `1 <= b.len - start < 16` (`b[b.len - 1] != sep`).
#[inline(always)]
pub(crate) fn is_clean_short(b: &[u8], start: u64, sep: u8, forbid_slash: bool) -> bool {
    let n: u64 = b.len() as u64;
    let rem: u64 = n.wrapping_sub(start);
    if rem >= 8 {
        if !rt::path::check_clean_hits64(b, start, load_u64_le(b, start), 0x80, sep, forbid_slash) {
            return false;
        }
        if rem == 8 {
            return true;
        }
        let off: u64 = n.wrapping_sub(8);
        return rt::path::check_clean_hits64(
            b,
            off,
            load_u64_le(b, off),
            if b[off.wrapping_sub(1) as usize] == sep {
                0x80
            } else {
                0
            },
            sep,
            forbid_slash,
        );
    }
    let mut i: u64 = start;
    while i < n {
        let c: u8 = b[i as usize];
        if c == sep || (forbid_slash && c == 47) || (c == 46 && rt::path::is_dot_at(b, i, sep)) {
            return false;
        }
        i = i.wrapping_add(1);
        while i < n && b[i as usize] != sep {
            if forbid_slash && b[i as usize] == 47 {
                return false;
            }
            i = i.wrapping_add(1);
        }
        if i == n {
            return true;
        }
        i = i.wrapping_add(1);
    }
    false
}

// std/path.blood
/// Advances past leading `..` + `sep` segments starting at `from`; returns `b.len` when the
/// remainder is solely one or more `..` components with no trailing separator.
#[inline]
pub(crate) fn skip_lead_dotdot_sep(b: &[u8], from: u64, sep: u8) -> u64 {
    let n: u64 = b.len() as u64;
    let mut i: u64 = from;
    while i.wrapping_add(2) <= n && b[i as usize] == 46 && b[i.wrapping_add(1) as usize] == 46 {
        if i.wrapping_add(2) == n {
            return n;
        }
        if b[i.wrapping_add(2) as usize] == sep && i.wrapping_add(3) < n {
            i = i.wrapping_add(3);
        } else {
            return i;
        }
    }
    i
}

// std/path.blood
pub(crate) fn fold_into(out: &mut Folded, b: &[u8], abs: bool) {
    rt::path::fold_sep_into(out, b, 0, abs, 47, false);
}

// std/path.blood
/// Joins kept components `f[from..f.count]` of `p` after `dots` literal `..` components, as an
/// absolute (`abs`) or relative POSIX path (`"/"` when absolute and empty, `"."` when relative
/// and empty). Short outputs (`<= 23` B) pack inline via SSO; longer outputs write once into an
/// unzeroed `buf<u8>`.
pub(crate) fn join_folded(abs: bool, p: &str, f: &Folded, from: u64, dots: u64) -> Str {
    let rem: u64 = f.count.wrapping_sub(from);
    let total_segs: u64 = dots.wrapping_add(rem);
    if total_segs == 0 {
        return if abs { Str::lit("/") } else { Str::lit(".") };
    }
    if rem == 0 && !abs {
        return rt::path::repeat_dot_dot_sep(dots, 47);
    }
    let seg_bytes: u64 = if from == 0 {
        f.bytes
    } else {
        let mut s: u64 = 0;
        for k in from..f.count {
            s = s.wrapping_add(rt::path::folded_hi(f, k).wrapping_sub(rt::path::folded_lo(f, k)));
        }
        s
    };
    let pb = p.as_bytes();
    if rem > 0 {
        let span_lo: u64 = rt::path::folded_lo(f, from);
        let span_hi: u64 = rt::path::folded_hi(f, f.count.wrapping_sub(1));
        if span_hi.wrapping_sub(span_lo) == seg_bytes.wrapping_add(rem.wrapping_sub(1)) {
            if dots == 0 {
                return rt::path::path_raw_str(
                    &pb[(if abs {
                        span_lo.wrapping_sub(1)
                    } else {
                        span_lo
                    }) as usize..span_hi as usize],
                );
            }
            if !abs {
                return rt::path::prepend_dot_dot_sep(
                    dots,
                    &pb[span_lo as usize..span_hi as usize],
                    47,
                );
            }
        }
    }
    let seps: u64 = if abs {
        total_segs
    } else {
        total_segs.wrapping_sub(1)
    };
    let total: u64 = dots
        .wrapping_mul(2)
        .wrapping_add(seg_bytes)
        .wrapping_add(seps);
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::path::write_folded_runs(&mut tmp[..24], 0, abs, pb, f, from, dots, 47, true);
        return rt::path::path_raw_str(&tmp[..total as usize]);
    }
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    rt::path::write_folded_runs(
        &mut out[..total as usize],
        0,
        abs,
        pb,
        f,
        from,
        dots,
        47,
        true,
    );
    rt::path::path_buf_into_str(out, total)
}

// std/path.blood
#[inline]
pub(crate) fn new_folded() -> Folded {
    Folded {
        inline: [0u64; 32],
        spill: Vec::new(),
        count: 0,
        bytes: 0,
        leading_dots: 0,
    }
}

// std/path.blood
/// Whether non-empty, non-verbatim Windows path `b` (with parsed prefix `wp`) is already normalized.
pub(crate) fn is_clean_win(b: &[u8], wp: WinPrefix) -> bool {
    if matches!(wp.kind, WinPrefixKind::Unc)
        && rt::bytes::find_byte(b, 0, wp.prefix_end, 47) < wp.prefix_end
    {
        return false;
    }
    if wp.has_root && wp.root_end > wp.prefix_end && b[wp.prefix_end as usize] != 92 {
        return false;
    }
    let n: u64 = b.len() as u64;
    if wp.root_end == n {
        return true;
    }
    if wp.has_root {
        rt::path::is_clean_sep_from(b, wp.root_end, 92, true)
    } else if matches!(wp.kind, WinPrefixKind::Relative) && n == 1 {
        true
    } else if b[wp.root_end as usize] == 46 {
        let s: u64 = rt::path::skip_lead_dotdot_sep(b, wp.root_end, 92);
        s == n || rt::path::is_clean_sep_from(b, s, 92, true)
    } else {
        rt::path::is_clean_sep_from(b, wp.root_end, 92, true)
    }
}

// std/path.blood
/// Cold path for Windows `normalize_win_str`, kept out of line so clean paths take zero `Folded` stack.
pub(crate) fn normalize_win_dirty(pb: &[u8], wp: WinPrefix) -> Str {
    if pb.len() as u64 > wp.root_end && pb[(pb.len() as u64).wrapping_sub(1) as usize] == 92 {
        let trimmed: u64 =
            rt::path::trim_seps_floor(pb, wp.root_end, pb.len() as u64, PathFlavor::Windows, false);
        if trimmed > 0 && rt::path::is_clean_win(&pb[..trimmed as usize], wp) {
            return rt::path::path_raw_str(&pb[..trimmed as usize]);
        }
    }
    let mut f: Folded = rt::path::new_folded();
    rt::path::fold_win_into(&mut f, pb, wp.root_end, wp.has_root, false);
    let (total, total_segs, trailing_root) = rt::path::win_folded_len(wp, &f);
    if total_segs == 0 && matches!(wp.kind, WinPrefixKind::Relative) {
        return Str::lit(".");
    }
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::path::write_win_folded(&mut tmp[..24], pb, wp, &f, total_segs, trailing_root);
        return rt::path::path_raw_str(&tmp[..total as usize]);
    }
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    rt::path::write_win_folded(
        &mut out[..total as usize],
        pb,
        wp,
        &f,
        total_segs,
        trailing_root,
    );
    rt::path::path_buf_into_str(out, total)
}

// std/path.blood
/// Whether `b[start..b.len]` contains only non-empty, non-`.`, non-`..` components separated by
/// single `sep` bytes with no trailing `sep` (and no `'/'` anywhere when `forbid_slash` is true).
pub(crate) fn is_clean_sep_from(b: &[u8], start: u64, sep: u8, forbid_slash: bool) -> bool {
    let n: u64 = b.len() as u64;
    if start >= n || b[n.wrapping_sub(1) as usize] == sep {
        return false;
    }
    if n.wrapping_sub(start) >= 16 {
        rt::path::is_clean_sep_simd(b, start, sep, forbid_slash)
    } else {
        rt::path::is_clean_short(b, start, sep, forbid_slash)
    }
}

// std/path.blood
/// Whether component `bi` of `base` (`bf`) equals component `pi` of `path` (`pf`).
#[inline]
pub(crate) fn segs_eq(base: &str, bf: &Folded, bi: u64, path: &str, pf: &Folded, pi: u64) -> bool {
    let blo: u64 = rt::path::folded_lo(bf, bi);
    let bhi: u64 = rt::path::folded_hi(bf, bi);
    let plo: u64 = rt::path::folded_lo(pf, pi);
    let phi: u64 = rt::path::folded_hi(pf, pi);
    bhi.wrapping_sub(blo) == phi.wrapping_sub(plo)
        && &base[blo as usize..bhi as usize] == &path[plo as usize..phi as usize]
}

// std/path.blood
/// Counts `sep` bytes in `b[from..b.len]`.
#[inline]
pub(crate) fn count_sep_from(b: &[u8], from: u64, sep: u8) -> u64 {
    if from >= b.len() as u64 {
        return 0;
    }
    rt::bytes::count_byte(&b[from as usize..b.len()], sep)
}

// std/path.blood
/// Returns `dots` `".."` components followed by `sep` and `tail` (`dots >= 1`, valid UTF-8 `tail`).
pub(crate) fn prepend_dot_dot_sep(dots: u64, tail: &[u8], sep: u8) -> Str {
    let prefix_len: u64 = dots.wrapping_mul(3).wrapping_sub(1);
    let total: u64 = prefix_len.wrapping_add(1).wrapping_add(tail.len() as u64);
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let pos: u64 = rt::path::write_dots_at(&mut tmp[..24], 0, dots, sep, false);
        tmp[pos as usize] = sep;
        rt::path::copy_small_into(&mut tmp[..24], pos.wrapping_add(1), tail);
        return rt::path::path_raw_str(&tmp[..total as usize]);
    }
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    let _ = rt::path::write_dots_at(&mut out[..prefix_len as usize], 0, dots, sep, false);
    out[prefix_len as usize] = sep;
    rt::bytes::buf_copy(
        &mut out,
        prefix_len.wrapping_add(1),
        tail,
        0,
        tail.len() as u64,
    );
    rt::path::path_buf_into_str(out, total)
}

// std/path.blood
/// Returns `dots` relative `".."` components joined by `sep` (`dots >= 1`).
pub(crate) fn repeat_dot_dot_sep(dots: u64, sep: u8) -> Str {
    if dots == 1 {
        return Str::lit("..");
    }
    if sep == 47 {
        if dots == 2 {
            return Str::lit("../..");
        }
        if dots == 3 {
            return Str::lit("../../..");
        }
    } else {
        if dots == 2 {
            return Str::lit("..\\..");
        }
        if dots == 3 {
            return Str::lit("..\\..\\..");
        }
    }
    let total: u64 = dots.wrapping_mul(3).wrapping_sub(1);
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let _ = rt::path::write_dots_at(&mut tmp[..24], 0, dots, sep, false);
        return rt::path::path_raw_str(&tmp[..total as usize]);
    }
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    let _ = rt::path::write_dots_at(&mut out[..total as usize], 0, dots, sep, false);
    rt::path::path_buf_into_str(out, total)
}

// std/path.blood
/// Windows relative path from `base` to `path`. Compares drive letters and UNC/verbatim/device
/// prefixes ASCII case-insensitively; when `base` and `path` live on differing drives or
/// incompatible prefixes (e.g. `C:\a` and `D:\b`), returns `normalize_win_str(path)`.
pub(crate) fn relative_win_dirty(base: &str, bp: WinPrefix, path: &str, pp: WinPrefix) -> Str {
    if bp.has_root && !pp.has_root {
        let mut t: Folded = rt::path::new_folded();
        rt::path::fold_win_into(&mut t, path.as_bytes(), 0, false, false);
        if t.leading_dots == 0 {
            return rt::path::join_folded_win_rel(path, &t, 0, 0);
        }
        let mut b: Folded = rt::path::new_folded();
        rt::path::fold_win_into(
            &mut b,
            base.as_bytes(),
            bp.root_end,
            true,
            rt::path::win_kind_seps_literal(bp.kind),
        );
        let kept: u64 = if b.count > t.leading_dots {
            b.count.wrapping_sub(t.leading_dots)
        } else {
            0
        };
        let mut j: u64 = 0;
        while kept.wrapping_add(j) < b.count
            && j < t.count
            && rt::path::segs_eq(base, &b, kept.wrapping_add(j), path, &t, j)
        {
            j = j.wrapping_add(1);
        }
        return rt::path::join_folded_win_rel(
            path,
            &t,
            j,
            b.count.wrapping_sub(kept.wrapping_add(j)),
        );
    }
    let mut b: Folded = rt::path::new_folded();
    let mut t: Folded = rt::path::new_folded();
    rt::path::fold_win_into(
        &mut b,
        base.as_bytes(),
        bp.root_end,
        bp.has_root,
        rt::path::win_kind_seps_literal(bp.kind),
    );
    rt::path::fold_win_into(
        &mut t,
        path.as_bytes(),
        pp.root_end,
        pp.has_root,
        rt::path::win_kind_seps_literal(pp.kind),
    );
    if b.leading_dots > t.leading_dots {
        Str::new()
    } else if t.leading_dots > b.leading_dots {
        rt::path::join_folded_win_rel(
            path,
            &t,
            0,
            b.count
                .wrapping_add(t.leading_dots.wrapping_sub(b.leading_dots)),
        )
    } else {
        let mut j: u64 = 0;
        while j < b.count && j < t.count && rt::path::segs_eq(base, &b, j, path, &t, j) {
            j = j.wrapping_add(1);
        }
        rt::path::join_folded_win_rel(path, &t, j, b.count.wrapping_sub(j))
    }
}

// std/path.blood
/// Whether two Windows paths share the same volume/prefix (ASCII case-insensitively on drive
/// letters and UNC/verbatim/device prefix names, folding `'/'` and `'\\'` on non-verbatim prefixes).
pub(crate) fn win_prefixes_match(a: &[u8], pa: WinPrefix, b: &[u8], pb: WinPrefix) -> bool {
    if pa.kind != pb.kind {
        return false;
    }
    match pa.kind {
        WinPrefixKind::Relative | WinPrefixKind::Rooted => true,
        WinPrefixKind::DriveRel | WinPrefixKind::DriveAbs | WinPrefixKind::VerbatimDrive => {
            pa.drive == pb.drive
        }
        WinPrefixKind::Unc => rt::path::bytes_eq_ci_seps(
            &a[2..pa.prefix_end as usize],
            &b[2..pb.prefix_end as usize],
            true,
        ),
        WinPrefixKind::VerbatimUnc => rt::path::bytes_eq_ci_seps(
            &a[8..pa.prefix_end as usize],
            &b[8..pb.prefix_end as usize],
            false,
        ),
        WinPrefixKind::Verbatim => rt::path::bytes_eq_ci_seps(
            &a[4..pa.prefix_end as usize],
            &b[4..pb.prefix_end as usize],
            false,
        ),
        WinPrefixKind::Device => rt::path::bytes_eq_ci_seps(
            &a[2..pa.prefix_end as usize],
            &b[2..pb.prefix_end as usize],
            true,
        ),
    }
}

// std/path.blood
/// Joins normalized components `parts` as an absolute (`abs`) or relative POSIX path (`"/"` when
/// absolute and empty, `"."` when relative and empty). Single-component paths avoid heap
/// allocation via `concat`/`clone`; multi-component paths use exact `with_capacity` so `push`
/// stays on `str_push_bytes`'s inline heap fast path instead of SSO's slow path.
pub(crate) fn join_parts(abs: bool, parts: &Vec<Str>) -> Str {
    let n: u64 = parts.len() as u64;
    if n == 0 {
        if abs { Str::lit("/") } else { Str::lit(".") }
    } else if n == 1 {
        if abs {
            rt::str_concat("/", &parts[0])
        } else {
            parts[0].clone()
        }
    } else {
        let mut cap: u64 = if abs { n } else { n.wrapping_sub(1) };
        for i in 0u64..n {
            cap = cap.wrapping_add(parts[i as usize].len() as u64);
        }
        let mut out: Str = Str::with_capacity(cap as usize);
        for i in 0u64..n {
            if abs || i > 0 {
                out.push_str("/");
            }
            out.push_str(&parts[i as usize]);
        }
        out
    }
}

// std/path.blood
/// Joins normalized Windows components with an optional volume `prefix`, root separator flag, and
/// `'\\'` between components.
pub(crate) fn join_parts_win(
    prefix: &str,
    abs: bool,
    prefix_has_sep: bool,
    parts: &Vec<Str>,
) -> Str {
    let n: u64 = parts.len() as u64;
    if n == 0 {
        if abs {
            if prefix.is_empty() {
                Str::lit("\\")
            } else if prefix_has_sep {
                rt::str_concat(prefix, "\\")
            } else {
                rt::owned(&prefix)
            }
        } else if prefix.is_empty() {
            Str::lit(".")
        } else {
            rt::owned(&prefix)
        }
    } else {
        let mut cap: u64 =
            (prefix.len() as u64).wrapping_add((if abs { n } else { n.wrapping_sub(1) }));
        for i in 0u64..n {
            cap = cap.wrapping_add(parts[i as usize].len() as u64);
        }
        let mut out: Str = Str::with_capacity(cap as usize);
        out.push_str(prefix);
        for i in 0u64..n {
            if abs || i > 0 {
                out.push_str("\\");
            }
            out.push_str(&parts[i as usize]);
        }
        out
    }
}

// std/path.blood
/// Whether the bytes `p[lo..hi]` are exactly `.`.
#[inline]
pub(crate) fn seg_is_dot(p: &str, lo: u64, hi: u64) -> bool {
    hi.wrapping_sub(lo) == 1 && p.as_bytes()[lo as usize] == 46
}

// std/path.blood
/// Appends `p[0..end]` into `out`, converting `'/'` to `'\\'` unless `verbatim`.
pub(crate) fn push_win_prefix_str(out: &mut Str, p: &str, end: u64, verbatim: bool) {
    if end == 0 {
        return;
    }
    if verbatim {
        out.push_str(&p[..end as usize]);
        return;
    }
    let mut i: u64 = 0;
    let mut seg_start: u64 = 0;
    while i < end {
        if p.as_bytes()[i as usize] == 47 {
            if i > seg_start {
                out.push_str(&p[seg_start as usize..i as usize]);
            }
            out.push_str("\\");
            seg_start = i.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    if seg_start < end {
        out.push_str(&p[seg_start as usize..end as usize]);
    }
}

// std/path/posix.blood
/// The directories every in-memory filesystem answers for: `/` and `.` themselves.
pub const ROOTS: [&str; 2] = ["/", "."];

// std/path.blood
/// Starts a POSIX symlink-aware walk of `path` anchored at `base` (ignored when `base` is empty
/// or `path` is absolute). Matches `MemFs` and the POSIX operations in `std/path/posix.blood`; use
/// [[std.path.resolve_start_in]] with [[std.path.host_flavor]] for native Windows resolution.
pub fn resolve_start(base: &str, path: &str) -> ResolveWalk {
    rt::path::resolve_start_in(PathFlavor::Posix, base, path)
}

// std/path.blood
pub fn split_paths_in(flavor: PathFlavor, raw: &str) -> Vec<Str> {
    let rb = raw.as_bytes();
    let n: u64 = rb.len() as u64;
    if n == 0 {
        return Vec::new();
    }
    match flavor {
        PathFlavor::Posix => rt::path::split_paths_byte(raw, rb, 58),
        PathFlavor::Windows => {
            if rt::bytes::find_byte(rb, 0, n, 34) == n {
                return rt::path::split_paths_byte(raw, rb, 59);
            }
            let seps: u64 = rt::bytes::count_byte(rb, 59);
            let mut out: Vec<Str> =
                Vec::with_capacity((if seps < 256 { seps + 1 } else { 256 }) as usize);
            let mut cur: Str = Str::new();
            let mut seg_start: u64 = 0;
            let mut in_quote: bool = false;
            let mut i: u64 = 0;
            while i < n {
                let next: u64 = if in_quote {
                    rt::bytes::find_byte(rb, i, n, 34)
                } else {
                    rt::bytes::find_byte2(rb, i, n, 34, 59)
                };
                if next >= n {
                    break;
                }
                if rb[next as usize] == 34 {
                    if next > seg_start {
                        cur.push_str(&raw[seg_start as usize..next as usize]);
                    }
                    in_quote = !in_quote;
                    seg_start = next + 1;
                } else {
                    if cur.is_empty() {
                        if next > seg_start {
                            out.push(rt::path::path_raw_str(
                                &rb[seg_start as usize..next as usize],
                            ));
                        }
                    } else {
                        if next > seg_start {
                            cur.push_str(&raw[seg_start as usize..next as usize]);
                        }
                        if !cur.is_empty() {
                            out.push(cur);
                            cur = Str::new();
                        }
                    }
                    seg_start = next + 1;
                }
                i = next + 1;
            }
            if cur.is_empty() {
                if n > seg_start {
                    out.push(rt::path::path_raw_str(&rb[seg_start as usize..n as usize]));
                }
            } else {
                if n > seg_start {
                    cur.push_str(&raw[seg_start as usize..n as usize]);
                }
                if !cur.is_empty() {
                    out.push(cur);
                }
            }
            out
        }
    }
}

// std/path.blood
/// Whether `path` lies strictly inside directory `dir` at any depth under `flavor`.
/// On Windows, compares volume prefixes via `win_prefixes_match` (refusing either spelling of
/// the bare current-drive root), allows a bare drive-relative base like `C:` without an
/// intervening separator, compares directory bytes ASCII case-insensitively, and folds `'/'`
/// and `'\\'` outside `\\?\` verbatim paths. Compares only the text: it doesn't resolve `..`
/// or symlinks, so it can't confine a path by itself.
pub fn is_under_in(flavor: PathFlavor, path: &str, dir: &str) -> bool {
    match flavor {
        PathFlavor::Posix => {
            let db = dir.as_bytes();
            if db.is_empty() {
                return false;
            }
            let floor: u64 = if db[0] == 47 { 1 } else { 0 };
            let dlen: u64 =
                rt::path::trim_seps_floor(db, floor, db.len() as u64, PathFlavor::Posix, false);
            let pb = path.as_bytes();
            if dlen == 0 {
                false
            } else if dlen == 1 && floor == 1 {
                pb.len() > 1
                    && pb[0] == 47
                    && rt::path::has_non_sep_from(pb, 1, PathFlavor::Posix, false)
            } else if (pb.len() as u64) <= dlen || pb[dlen as usize] != 47 {
                false
            } else {
                rt::bytes::eq(&pb[..dlen as usize], &db[..dlen as usize])
                    && rt::path::has_non_sep_from(
                        pb,
                        dlen.wrapping_add(1),
                        PathFlavor::Posix,
                        false,
                    )
            }
        }
        PathFlavor::Windows => {
            let db = dir.as_bytes();
            let pb = path.as_bytes();
            if db.is_empty() {
                return false;
            }
            let dp: WinPrefix = rt::path::parse_win_prefix_fast(db);
            let verb: bool = rt::path::win_kind_seps_literal(dp.kind);
            let dlen: u64 = rt::path::trim_seps_floor(
                db,
                dp.root_end,
                db.len() as u64,
                PathFlavor::Windows,
                verb,
            );
            if (matches!(dp.kind, WinPrefixKind::Rooted) && dlen == 1)
                || dlen == 0
                || (pb.len() as u64) <= dlen
            {
                return false;
            }
            let kp: WinPrefix = rt::path::parse_win_prefix_fast(pb);
            if !rt::path::win_prefixes_match(pb, kp, db, dp) {
                return false;
            }
            let cmp_from: u64 = if dp.has_root && kp.root_end == dp.root_end {
                dp.root_end
            } else {
                dp.prefix_end
            };
            if cmp_from < dlen
                && !rt::path::bytes_eq_ci_seps(
                    &pb[cmp_from as usize..dlen as usize],
                    &db[cmp_from as usize..dlen as usize],
                    !verb,
                )
            {
                return false;
            }
            if (matches!(dp.kind, WinPrefixKind::DriveRel) && dlen == 2)
                || rt::path::is_sep_mode(
                    PathFlavor::Windows,
                    verb,
                    db[dlen.wrapping_sub(1) as usize],
                )
            {
                rt::path::has_non_sep_from(pb, dlen, PathFlavor::Windows, verb)
            } else {
                rt::path::is_sep_mode(PathFlavor::Windows, verb, pb[dlen as usize])
                    && rt::path::has_non_sep_from(
                        pb,
                        dlen.wrapping_add(1),
                        PathFlavor::Windows,
                        verb,
                    )
            }
        }
    }
}

// std/path.blood
/// Byte offset in `b` after trimming trailing separators down to the parsed prefix's root floor
/// (never stripping bytes below `wp.root_end`, and treating `'/'` as literal in verbatim paths).
#[inline]
pub fn win_trim_end(b: &[u8], wp: WinPrefix) -> u64 {
    let floor: u64 = if wp.root_end <= b.len() as u64 {
        wp.root_end
    } else {
        b.len() as u64
    };
    rt::path::trim_seps_floor(
        b,
        floor,
        b.len() as u64,
        PathFlavor::Windows,
        rt::path::win_kind_seps_literal(wp.kind),
    )
}

// std/path.blood
/// Maximum symlink expansions in one `resolve` before failing `ELOOP`.
pub const MAX_SYMLINKS: u64 = 40;

// std/path.blood
/// Whether raw bytes `b` under parsed prefix `wp` carry enough of a Windows volume, UNC,
/// verbatim, or device prefix to name a stable root: UNC needs a server and a non-empty share,
/// verbatim drive needs its trailing separator (`\\?\C:\`), verbatim UNC needs a server and
/// non-empty share (`\\?\UNC\srv\share`), DOS device UNC prefixes (`\\.\UNC`, `//./UNC`,
/// `\\?/UNC`, `//?/UNC`) also need a non-empty server and share, bare `\\?\` /
/// `\\?\UNC` are incomplete, bare two-separator UNC introducers (`\\`, `//`, `\/`, `/\`)
/// are incomplete, and device needs a name past `\\.\`. Relative and drive paths are always
/// complete; rooted paths are complete except bare two-separator UNC introducers.
pub fn win_prefix_is_complete(b: &[u8], wp: WinPrefix) -> bool {
    if wp.prefix_end > b.len() as u64 || wp.root_end > b.len() as u64 || wp.root_end < wp.prefix_end
    {
        return false;
    }
    match wp.kind {
        WinPrefixKind::Relative | WinPrefixKind::DriveRel | WinPrefixKind::DriveAbs => true,
        WinPrefixKind::Rooted => {
            !(b.len() == 2 && rt::path::is_win_sep(b[0]) && rt::path::is_win_sep(b[1]))
        }
        WinPrefixKind::Unc => rt::path::unc_tail_is_complete(b, 2, false),
        WinPrefixKind::VerbatimDrive => wp.root_end > wp.prefix_end,
        WinPrefixKind::VerbatimUnc => rt::path::unc_tail_is_complete(b, 8, true),
        WinPrefixKind::Verbatim => {
            if wp.prefix_end <= 4 {
                return false;
            }
            if wp.prefix_end == 7 && rt::path::is_unc_label_at_4(b) {
                return false;
            }
            true
        }
        WinPrefixKind::Device => {
            if wp.prefix_end <= 4 {
                return false;
            }
            if rt::path::is_unc_label_at_4(b)
                && rt::path::is_win_sep(b[3])
                && (b.len() == 7 || rt::path::is_win_sep(b[7]))
            {
                return rt::path::unc_tail_is_complete(b, 8, false);
            }
            true
        }
    }
}

// std/path.blood
/// Byte offset in `b[floor..end]` after stripping trailing separators without crossing `floor`.
pub(crate) fn trim_seps_slow(b: &[u8], floor: u64, end: u64, sep: u8, two_win: bool) -> u64 {
    let mut k: u64 = end.wrapping_sub(1);
    if k.wrapping_sub(floor) >= 32 {
        let vs: U8x32 = U8x32::splat(sep);
        let vf: U8x32 = U8x32::splat(47);
        while k.wrapping_sub(floor) >= 32 {
            let v: U8x32 = U8x32::load(b, k.wrapping_sub(32) as usize);
            let m: u32 = if two_win {
                ((!v.eq(vs)) & (!v.eq(vf))).bitmask()
            } else {
                (!v.eq(vs)).bitmask()
            };
            if m != 0 {
                return k.wrapping_sub(m.leading_zeros() as u32 as u64);
            }
            k = k.wrapping_sub(32);
        }
    }
    while k > floor
        && (if two_win {
            rt::path::is_win_sep(b[k.wrapping_sub(1) as usize])
        } else {
            b[k.wrapping_sub(1) as usize] == sep
        })
    {
        k = k.wrapping_sub(1);
    }
    k
}

// std/path.blood
/// Last index of `'/'` or `'\\'` in `b[floor..end]`, or `end` when absent.
pub(crate) fn rfind_win_sep_range(b: &[u8], floor: u64, end: u64) -> u64 {
    let rem: u64 = end.wrapping_sub(floor);
    if rem >= 32 {
        let vf: U8x32 = U8x32::splat(47);
        let vb: U8x32 = U8x32::splat(92);
        let mut cur: u64 = end;
        while cur.wrapping_sub(floor) >= 32 {
            let v: U8x32 = U8x32::load(b, cur.wrapping_sub(32) as usize);
            let m: u32 = (v.eq(vf) | v.eq(vb)).bitmask();
            if m != 0 {
                return cur
                    .wrapping_sub(1)
                    .wrapping_sub(m.leading_zeros() as u32 as u64);
            }
            cur = cur.wrapping_sub(32);
        }
        if cur > floor {
            let v: U8x32 = U8x32::load(b, floor as usize);
            let m: u32 = (v.eq(vf) | v.eq(vb)).bitmask();
            if m != 0 {
                return floor
                    .wrapping_add(31)
                    .wrapping_sub(m.leading_zeros() as u32 as u64);
            }
        }
        return end;
    }
    if rem >= 16 {
        let vf: U8x16 = U8x16::splat(47);
        let vb: U8x16 = U8x16::splat(92);
        let m1: u32 = (U8x16::load(b, end.wrapping_sub(16) as usize).eq(vf)
            | U8x16::load(b, end.wrapping_sub(16) as usize).eq(vb))
        .bitmask();
        if m1 != 0 {
            return end
                .wrapping_add(15)
                .wrapping_sub(m1.leading_zeros() as u32 as u64);
        }
        let m0: u32 = (U8x16::load(b, floor as usize).eq(vf)
            | U8x16::load(b, floor as usize).eq(vb))
        .bitmask();
        return if m0 != 0 {
            floor
                .wrapping_add(31)
                .wrapping_sub(m0.leading_zeros() as u32 as u64)
        } else {
            end
        };
    }
    if rem >= 8 {
        let w1: u64 = load_u64_le(b, end.wrapping_sub(8));
        let m1: u64 = rt::path::eq_byte_mask_u64(w1, 47) | rt::path::eq_byte_mask_u64(w1, 92);
        if m1 != 0 {
            return end
                .wrapping_sub(1)
                .wrapping_sub((m1.leading_zeros() as u64 >> 3u64));
        }
        let w0: u64 = load_u64_le(b, floor);
        let m0: u64 = rt::path::eq_byte_mask_u64(w0, 47) | rt::path::eq_byte_mask_u64(w0, 92);
        return if m0 != 0 {
            floor
                .wrapping_add(7)
                .wrapping_sub((m0.leading_zeros() as u64 >> 3u64))
        } else {
            end
        };
    }
    let mut k: u64 = end;
    while k > floor {
        k = k.wrapping_sub(1);
        if rt::path::is_win_sep(b[k as usize]) {
            return k;
        }
    }
    end
}

// std/path.blood
/// Borrow-free SWAR mask: bit 7 of each byte lane in `w` is set iff that byte equals `c`.
#[inline]
pub(crate) fn eq_byte_mask_u64(w: u64, c: u8) -> u64 {
    let x: u64 = w ^ (c as u64).wrapping_mul(0x0101_0101_0101_0101);
    let lo: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    !((x & lo).wrapping_add(lo) | x | lo)
}

// std/path.blood
#[inline]
pub(crate) fn is_unc_label_at_4(b: &[u8]) -> bool {
    b.len() >= 7
        && rt::path::ascii_upper(b[4]) == 85
        && rt::path::ascii_upper(b[5]) == 78
        && rt::path::ascii_upper(b[6]) == 67
}

// std/path.blood
pub(crate) fn parse_win_unc_at(
    b: &[u8],
    start: u64,
    kind: WinPrefixKind,
    verbatim: bool,
) -> WinPrefix {
    let n: u64 = b.len() as u64;
    let srv_end: u64 = rt::path::scan_until_sep(b, start, verbatim);
    if srv_end > start && srv_end < n {
        let sh_start: u64 = srv_end + 1;
        let sh_end: u64 = rt::path::scan_until_sep(b, sh_start, verbatim);
        if sh_end > sh_start {
            return rt::path::win_pfx(
                kind,
                sh_end,
                if sh_end < n { sh_end + 1 } else { sh_end },
                0,
                true,
            );
        }
        return rt::path::win_pfx(kind, srv_end, srv_end + 1, 0, true);
    }
    rt::path::win_pfx(kind, srv_end, srv_end, 0, true)
}

// std/path.blood
#[inline(always)]
pub(crate) fn scan_until_sep(b: &[u8], from: u64, verbatim: bool) -> u64 {
    let n: u64 = b.len() as u64;
    let mut i: u64 = from;
    while i < n
        && !(if verbatim {
            b[i as usize] == 92
        } else {
            rt::path::is_win_sep(b[i as usize])
        })
    {
        i = i.wrapping_add(1);
    }
    i
}

// std/path.blood
#[inline]
pub(crate) fn check_clean_hits32(
    b: &[u8],
    base: u64,
    sl: u32,
    dt: u32,
    prev: u32,
    sep: u8,
) -> bool {
    let mut hit: u32 = (sl | dt) & ((sl << 1u32) | prev);
    while hit != 0 {
        let j: u64 = base.wrapping_add(hit.trailing_zeros() as u32 as u64);
        if b[j as usize] == sep || rt::path::is_dot_at(b, j, sep) {
            return false;
        }
        hit = hit & hit.wrapping_sub(1);
    }
    true
}

// std/path.blood
#[inline(always)]
pub(crate) fn check_clean_hits64(
    b: &[u8],
    base: u64,
    w: u64,
    prev: u64,
    sep: u8,
    forbid_slash: bool,
) -> bool {
    if forbid_slash && rt::path::eq_byte_mask_u64(w, 47) != 0 {
        return false;
    }
    let sl: u64 = rt::path::eq_byte_mask_u64(w, sep);
    let mut h: u64 = (sl | rt::path::eq_byte_mask_u64(w, 46)) & ((sl << 8u64) | prev);
    while h != 0 {
        let j: u64 = base.wrapping_add((h.trailing_zeros() as u64 >> 3u64));
        if b[j as usize] == sep || rt::path::is_dot_at(b, j, sep) {
            return false;
        }
        h = h & h.wrapping_sub(1);
    }
    true
}

// std/path.blood
/// Whether `b[j..]` (given `j < b.len` and `b[j] == '.'`) starts a `.` or `..` segment.
#[inline]
pub(crate) fn is_dot_at(b: &[u8], j: u64, sep: u8) -> bool {
    let n: u64 = b.len() as u64;
    j.wrapping_add(1) == n
        || b[j.wrapping_add(1) as usize] == sep
        || (b[j.wrapping_add(1) as usize] == 46
            && (j.wrapping_add(2) == n || b[j.wrapping_add(2) as usize] == sep))
}

// std/path.blood
#[inline(always)]
pub(crate) fn fold_sep_into(
    out: &mut Folded,
    b: &[u8],
    from: u64,
    abs: bool,
    sep: u8,
    two_win: bool,
) {
    let n: u64 = b.len() as u64;
    if from >= n {
        return;
    }
    let mut start: u64 = from;
    let mut i: u64 = from;
    if n.wrapping_sub(from) >= 32 {
        let vs: U8x32 = U8x32::splat(sep);
        let vf: U8x32 = U8x32::splat(47);
        while n.wrapping_sub(i) >= 32 {
            let v: U8x32 = U8x32::load(b, i as usize);
            let mut m: u32 = if two_win {
                (v.eq(vs) | v.eq(vf)).bitmask()
            } else {
                v.eq(vs).bitmask()
            };
            while m != 0 {
                let end: u64 = i.wrapping_add(m.trailing_zeros() as u32 as u64);
                rt::path::fold_seg(out, b, start, end, abs);
                start = end.wrapping_add(1);
                m = m & m.wrapping_sub(1);
            }
            i = i.wrapping_add(32);
        }
    }
    while i < n {
        if (if two_win {
            rt::path::is_win_sep(b[i as usize])
        } else {
            b[i as usize] == sep
        }) {
            rt::path::fold_seg(out, b, start, i, abs);
            start = i.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    if n > start {
        rt::path::fold_seg(out, b, start, n, abs);
    }
}

// std/path.blood
#[inline]
pub(crate) fn folded_hi(f: &Folded, k: u64) -> u64 {
    if !f.spill.is_empty() {
        f.spill[k.wrapping_mul(2).wrapping_add(1) as usize]
    } else {
        f.inline[k as usize] & rt::path::PACK_MAX
    }
}

// std/path.blood
#[inline]
pub(crate) fn folded_lo(f: &Folded, k: u64) -> u64 {
    if !f.spill.is_empty() {
        f.spill[k.wrapping_mul(2) as usize]
    } else {
        f.inline[k as usize] >> 32u64
    }
}

// std/path/os_path.blood
/// Writes `dots` `..` components and kept runs `f[from..f.count]` into `dst[at..]`, coalescing
/// contiguous runs separated by `sep` (when `single_sep` is true, every byte between kept adjacent
/// segments is already `sep`; otherwise `b[run_hi] == sep` is checked so `'/'` becomes `'\\'`).
pub(crate) fn write_folded_runs(
    dst: &mut [u8],
    at: u64,
    abs: bool,
    b: &[u8],
    f: &Folded,
    from: u64,
    dots: u64,
    sep: u8,
    single_sep: bool,
) {
    let mut pos: u64 = rt::path::write_dots_at(dst, at, dots, sep, abs);
    let mut k: u64 = from;
    let mut need_sep: bool = abs || dots > 0;
    while k < f.count {
        let run_lo: u64 = rt::path::folded_lo(f, k);
        let mut run_hi: u64 = rt::path::folded_hi(f, k);
        while k.wrapping_add(1) < f.count
            && rt::path::folded_lo(f, k.wrapping_add(1)) == run_hi.wrapping_add(1)
            && (single_sep || b[run_hi as usize] == sep)
        {
            k = k.wrapping_add(1);
            run_hi = rt::path::folded_hi(f, k);
        }
        if need_sep {
            if run_lo > 0 && (single_sep || b[run_lo.wrapping_sub(1) as usize] == sep) {
                let len: u64 = run_hi.wrapping_sub(run_lo.wrapping_sub(1));
                rt::path::copy_bytes_at(
                    dst,
                    pos,
                    &b[run_lo.wrapping_sub(1) as usize..run_hi as usize],
                );
                pos = pos.wrapping_add(len);
            } else {
                dst[pos as usize] = sep;
                let len: u64 = run_hi.wrapping_sub(run_lo);
                rt::path::copy_bytes_at(
                    dst,
                    pos.wrapping_add(1),
                    &b[run_lo as usize..run_hi as usize],
                );
                pos = pos.wrapping_add(1).wrapping_add(len);
            }
        } else {
            let len: u64 = run_hi.wrapping_sub(run_lo);
            rt::path::copy_bytes_at(dst, pos, &b[run_lo as usize..run_hi as usize]);
            pos = pos.wrapping_add(len);
        }
        need_sep = true;
        k = k.wrapping_add(1);
    }
}

// std/path.blood
/// Folds Windows path body `b[start..b.len]` lexically into `out`, treating `'\\'` (and `'/'`
/// when `!verbatim`) as separators and clamping `..` at root when `abs`.
pub(crate) fn fold_win_into(out: &mut Folded, b: &[u8], start: u64, abs: bool, verbatim: bool) {
    rt::path::fold_sep_into(out, b, start, abs, 92, !verbatim);
}

// std/path.blood
#[inline]
pub(crate) fn win_folded_len(wp: WinPrefix, f: &Folded) -> (u64, u64, bool) {
    let total_segs: u64 = f.leading_dots.wrapping_add(f.count);
    let trailing_root: bool = wp.has_root && wp.root_end > wp.prefix_end;
    let total: u64 = if total_segs == 0 {
        wp.prefix_end
            .wrapping_add((if trailing_root { 1 } else { 0 }))
    } else {
        wp.prefix_end
            .wrapping_add(f.leading_dots.wrapping_mul(2))
            .wrapping_add(f.bytes)
            .wrapping_add(
                (if wp.has_root {
                    total_segs
                } else {
                    total_segs.wrapping_sub(1)
                }),
            )
    };
    (total, total_segs, trailing_root)
}

// std/path.blood
/// Cold path for Windows `normalize_win_str`, kept out of line so clean paths take zero `Folded` stack.
/// Writes a normalized Windows path from folded `f` into `dst[0..total]`.
pub(crate) fn write_win_folded(
    dst: &mut [u8],
    pb: &[u8],
    wp: WinPrefix,
    f: &Folded,
    total_segs: u64,
    trailing_root: bool,
) {
    rt::path::write_win_prefix_at(dst, pb, wp.prefix_end, false);
    if total_segs == 0 {
        if trailing_root {
            dst[wp.prefix_end as usize] = 92;
        }
    } else {
        rt::path::write_folded_runs(
            dst,
            wp.prefix_end,
            wp.has_root,
            pb,
            f,
            0,
            f.leading_dots,
            92,
            false,
        );
    }
}

// std/path.blood
/// Writes `dots` `..` components separated by `sep` (prefixed by `sep` when `leading_sep`).
#[inline]
pub(crate) fn write_dots_at(dst: &mut [u8], at: u64, dots: u64, sep: u8, leading_sep: bool) -> u64 {
    if dots == 0 {
        return at;
    }
    let mut pos: u64 = at;
    let mut rem: u64 = if leading_sep {
        dots.wrapping_mul(3)
    } else {
        dst[pos as usize] = 46;
        dst[pos.wrapping_add(1) as usize] = 46;
        pos = pos.wrapping_add(2);
        dots.wrapping_sub(1).wrapping_mul(3)
    };
    let tbl = if sep == 47 {
        &rt::path::DOTS_PX_24[..24]
    } else {
        &rt::path::DOTS_WIN_24[..24]
    };
    while rem >= 24 {
        rt::path::copy_small_into(dst, pos, tbl);
        pos = pos.wrapping_add(24);
        rem = rem.wrapping_sub(24);
    }
    if rem > 0 {
        rt::path::copy_small_into(dst, pos, &tbl[..rem as usize]);
        pos = pos.wrapping_add(rem);
    }
    pos
}

// std/path.blood
/// Joins kept Windows components `f[from..f.count]` of `p` after `dots` `".."` segments as a
/// relative Windows path using `'\\'`, coalescing contiguous `'\\'`-separated runs.
pub(crate) fn join_folded_win_rel(p: &str, f: &Folded, from: u64, dots: u64) -> Str {
    let rem: u64 = f.count.wrapping_sub(from);
    let total_segs: u64 = dots.wrapping_add(rem);
    if total_segs == 0 {
        return Str::lit(".");
    }
    if rem == 0 {
        return rt::path::repeat_dot_dot_sep(dots, 92);
    }
    let seg_bytes: u64 = if from == 0 {
        f.bytes
    } else {
        let mut s: u64 = 0;
        for k in from..f.count {
            s = s.wrapping_add(rt::path::folded_hi(f, k).wrapping_sub(rt::path::folded_lo(f, k)));
        }
        s
    };
    let total: u64 = dots
        .wrapping_mul(2)
        .wrapping_add(seg_bytes)
        .wrapping_add(total_segs.wrapping_sub(1));
    let pb = p.as_bytes();
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::path::write_folded_runs(&mut tmp[..24], 0, false, pb, f, from, dots, 92, false);
        return rt::path::path_raw_str(&tmp[..total as usize]);
    }
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    rt::path::write_folded_runs(
        &mut out[..total as usize],
        0,
        false,
        pb,
        f,
        from,
        dots,
        92,
        false,
    );
    rt::path::path_buf_into_str(out, total)
}

// std/path.blood
/// ASCII case-insensitive equality over two byte slices, optionally treating `'/'` and `'\\'` as equal.
pub(crate) fn bytes_eq_ci_seps(a: &[u8], b: &[u8], fold_seps: bool) -> bool {
    let n: u64 = a.len() as u64;
    if n != b.len() as u64 {
        return false;
    }
    let mut i: u64 = rt::bytes::common_prefix_len(a, b);
    if i == n {
        return true;
    }
    let va_lo: U8x32 = U8x32::splat(65);
    let v25: U8x32 = U8x32::splat(25);
    let v32: U8x32 = U8x32::splat(32);
    let v0: U8x32 = U8x32::splat(0);
    let vfs: U8x32 = U8x32::splat(47);
    let vbs: U8x32 = U8x32::splat(92);
    while n.wrapping_sub(i) >= 32 {
        let xa: U8x32 = U8x32::load(a, i as usize);
        let xb: U8x32 = U8x32::load(b, i as usize);
        let la: U8x32 = xa | (xa - va_lo).le(v25).select(v32, v0);
        let lb: U8x32 = xb | (xb - va_lo).le(v25).select(v32, v0);
        if fold_seps {
            let fa: U8x32 = la.eq(vfs).select(vbs, la);
            let fb: U8x32 = lb.eq(vfs).select(vbs, lb);
            if (!fa.eq(fb)).any() {
                return false;
            }
        } else if (!la.eq(lb)).any() {
            return false;
        }
        i = i.wrapping_add(32);
    }
    while i < n {
        let ca: u8 = a[i as usize];
        let cb: u8 = b[i as usize];
        if ca != cb
            && !(fold_seps && rt::path::is_win_sep(ca) && rt::path::is_win_sep(cb))
            && rt::path::ascii_upper(ca) != rt::path::ascii_upper(cb)
        {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

// std/path.blood
/// Splits a `PATH`-style search-list string under `flavor`, skipping empty entries.
/// - On POSIX, splits on `':'` without stripping quotes.
/// - On Windows, splits on unquoted `';'` while stripping `'"'` quote pairs so entries such as
///   `"C:\Program Files;v2\bin";C:\Windows` stay intact.
/// Splits non-empty UTF-8 `raw` on ASCII `sep`, skipping empty entries, with pre-counted capacity
/// and a 32-byte SIMD bitmask scan.
pub(crate) fn split_paths_byte(raw: &str, rb: &[u8], sep: u8) -> Vec<Str> {
    let n: u64 = rb.len() as u64;
    let seps: u64 = rt::bytes::count_byte(rb, sep);
    if seps == n {
        return Vec::new();
    }
    if seps == 0 {
        let mut single: Vec<Str> = Vec::with_capacity(1);
        single.push(rt::owned(&raw));
        return single;
    }
    let cap: u64 = if seps < 256 {
        seps.wrapping_add(1)
    } else {
        256
    };
    let mut out: Vec<Str> = Vec::with_capacity(cap as usize);
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    if n >= 32 {
        let vsep: U8x32 = U8x32::splat(sep);
        while n.wrapping_sub(i) >= 32 {
            let mut m: u32 = U8x32::load(rb, i as usize).eq(vsep).bitmask();
            while m != 0 {
                let end: u64 = i.wrapping_add(m.trailing_zeros() as u32 as u64);
                if end > start {
                    out.push(rt::path::path_raw_str(&rb[start as usize..end as usize]));
                }
                start = end.wrapping_add(1);
                m = m & m.wrapping_sub(1);
            }
            i = i.wrapping_add(32);
        }
    }
    while i < n {
        if rb[i as usize] == sep {
            if i > start {
                out.push(rt::path::path_raw_str(&rb[start as usize..i as usize]));
            }
            start = i.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    if n > start {
        out.push(rt::path::path_raw_str(&rb[start as usize..n as usize]));
    }
    out
}

// std/path.blood
#[inline(always)]
pub(crate) fn has_non_sep_from(b: &[u8], from: u64, flavor: PathFlavor, verbatim: bool) -> bool {
    let n: u64 = b.len() as u64;
    if from >= n {
        return false;
    }
    if !rt::path::is_sep_mode(flavor, verbatim, b[from as usize]) {
        return true;
    }
    let mut i: u64 = from.wrapping_add(1);
    if n.wrapping_sub(i) < 32 {
        while i < n {
            if !rt::path::is_sep_mode(flavor, verbatim, b[i as usize]) {
                return true;
            }
            i = i.wrapping_add(1);
        }
        return false;
    }
    match flavor {
        PathFlavor::Posix => rt::path::has_non_sep_slow(b, i, 47, false),
        PathFlavor::Windows => rt::path::has_non_sep_slow(b, i, 92, !verbatim),
    }
}

// std/path.blood
/// Whether the bytes after a UNC server at `start` name a non-empty share
/// (`\\srv\share`, `\\?\UNC\srv\share`, ...).
pub(crate) fn unc_tail_is_complete(b: &[u8], start: u64, verbatim: bool) -> bool {
    if (b.len() as u64) <= start {
        return false;
    }
    let srv_end: u64 = rt::path::scan_until_sep(b, start, verbatim);
    srv_end > start
        && srv_end + 1 < b.len() as u64
        && !rt::path::is_sep_mode(PathFlavor::Windows, verbatim, b[(srv_end + 1) as usize])
}

// std/path.blood
/// Folds POSIX path `b` lexically into `out` (caller-owned so no struct copy leaves `fold_into`),
/// dropping empty and `.` components and popping preceding components on `..` (clamping at root
/// when `abs`, incrementing `leading_dots` when relative).
#[inline(always)]
pub(crate) fn fold_seg(out: &mut Folded, b: &[u8], lo: u64, hi: u64, abs: bool) {
    let seg_len: u64 = hi.wrapping_sub(lo);
    if seg_len == 0 {
        return;
    }
    if seg_len <= 2 && b[lo as usize] == 46 {
        if seg_len == 1 {
        } else if b[lo.wrapping_add(1) as usize] == 46 {
            if out.count > 0 {
                rt::path::folded_pop(out);
            } else if !abs {
                out.leading_dots = out.leading_dots.wrapping_add(1);
            }
        } else {
            rt::path::folded_push(out, lo, hi);
        }
    } else {
        rt::path::folded_push(out, lo, hi);
    }
}

// std/path.blood
/// Maximum byte offset representable in a packed 32-bit half-word (`4 GiB - 1`).
pub const PACK_MAX: u64 = 4294967295;

// std/path.blood
/// Copies `src` into `dst[at..at + src.len]` using inline word copies up to 24 bytes.
#[inline]
pub(crate) fn copy_bytes_at(dst: &mut [u8], at: u64, src: &[u8]) {
    if src.len() <= 24 {
        rt::path::copy_small_into(dst, at, src);
    } else {
        let _ = copy_into(
            &mut dst[at as usize..at.wrapping_add(src.len() as u64) as usize],
            src,
        );
    }
}

// std/path/os_path.blood
/// Copies `b[0..end]` into `dst[0..end]`, rewriting `'/'` to `'\\'` unless `verbatim`.
pub(crate) fn write_win_prefix_at(dst: &mut [u8], b: &[u8], end: u64, verbatim: bool) {
    if end == 0 {
        return;
    }
    if verbatim {
        rt::path::copy_bytes_at(dst, 0, &b[..end as usize]);
        return;
    }
    let mut pos: u64 = 0;
    while pos < end {
        let sl: u64 = rt::bytes::find_byte(b, pos, end, 47);
        if sl > pos {
            rt::path::copy_bytes_at(dst, pos, &b[pos as usize..sl as usize]);
        }
        if sl == end {
            break;
        }
        dst[sl as usize] = 92;
        pos = sl.wrapping_add(1);
    }
}

// std/path.blood
/// Pre-built 8-component `"/.."` and `"\\.."` blocks for bulk `..` emission.
pub const DOTS_PX_24: [u8; 24] = [
    47, 46, 46, 47, 46, 46, 47, 46, 46, 47, 46, 46, 47, 46, 46, 47, 46, 46, 47, 46, 46, 47, 46, 46,
];

// std/path.blood
pub const DOTS_WIN_24: [u8; 24] = [
    92, 46, 46, 92, 46, 46, 92, 46, 46, 92, 46, 46, 92, 46, 46, 92, 46, 46, 92, 46, 46, 92, 46, 46,
];

// std/path/posix.blood
/// Zero-copy view of [[std.path.parent]], or `None` where it fails `NotFound`.
#[inline]
pub fn parent_view(p: &str) -> Option<&str> {
    let (lo, hi): (u64, u64) = rt::path::parent_bounds_posix(p.as_bytes())?;
    Some(&p[lo as usize..hi as usize])
}

// std/path.blood
/// Whether `b[from..b.len]` contains at least one non-separator byte under `flavor`/`verbatim`.
pub(crate) fn has_non_sep_slow(b: &[u8], from: u64, sep: u8, two_win: bool) -> bool {
    let n: u64 = b.len() as u64;
    let mut i: u64 = from;
    let vs: U8x32 = U8x32::splat(sep);
    let vf: U8x32 = U8x32::splat(47);
    while n.wrapping_sub(i) >= 32 {
        let v: U8x32 = U8x32::load(b, i as usize);
        if (if two_win {
            ((!v.eq(vs)) & (!v.eq(vf))).any()
        } else {
            (!v.eq(vs)).any()
        }) {
            return true;
        }
        i = i.wrapping_add(32);
    }
    while i < n {
        if !(if two_win {
            rt::path::is_win_sep(b[i as usize])
        } else {
            b[i as usize] == sep
        }) {
            return true;
        }
        i = i.wrapping_add(1);
    }
    false
}

// std/path.blood
#[inline]
pub(crate) fn folded_pop(f: &mut Folded) {
    let last: u64 = f.count.wrapping_sub(1);
    let lo: u64 = rt::path::folded_lo(f, last);
    let hi: u64 = rt::path::folded_hi(f, last);
    f.count = last;
    f.bytes = f.bytes.wrapping_sub(hi.wrapping_sub(lo));
    if !f.spill.is_empty() {
        f.spill.truncate(last.wrapping_mul(2) as usize);
    }
}

// std/path.blood
#[inline]
pub(crate) fn folded_push(f: &mut Folded, lo: u64, hi: u64) {
    if f.spill.is_empty() && f.count < rt::path::INLINE_SEGS && hi <= rt::path::PACK_MAX {
        f.inline[f.count as usize] = (lo << 32u64) | hi;
    } else {
        rt::path::folded_spill_push(f, lo, hi);
    }
    f.count = f.count.wrapping_add(1);
    f.bytes = f.bytes.wrapping_add(hi.wrapping_sub(lo));
}

// std/path.blood
/// Returns the byte end of the next directory component in `b[from..end]` (strictly `> from`),
/// or `0u64` if `b[from..end]` contains only separators or is empty.
pub fn win_next_dir_end(b: &[u8], from: u64, end: u64, verbatim: bool) -> u64 {
    let lim: u64 = if end <= b.len() as u64 {
        end
    } else {
        b.len() as u64
    };
    let mut i: u64 = if from <= lim { from } else { lim };
    while i < lim && rt::path::is_sep_mode(PathFlavor::Windows, verbatim, b[i as usize]) {
        i = i + 1;
    }
    let start: u64 = i;
    while i < lim && !rt::path::is_sep_mode(PathFlavor::Windows, verbatim, b[i as usize]) {
        i = i + 1;
    }
    if i > start { i } else { 0 }
}

// std/path.blood
/// Inline component capacity for lexical folding (`32` packed `(lo << 32) | hi` ranges on the
/// stack for paths under 4 GiB); deeper or huge paths spill to `Vec<u64>`.
pub const INLINE_SEGS: u64 = 32;

// std/path.blood
pub(crate) fn folded_spill_push(f: &mut Folded, lo: u64, hi: u64) {
    if f.spill.is_empty() {
        let mut v: Vec<u64> = Vec::with_capacity(f.count.wrapping_add(8).wrapping_mul(2) as usize);
        for i in 0u64..f.count {
            let packed: u64 = f.inline[i as usize];
            v.push(packed >> 32u64);
            v.push(packed & rt::path::PACK_MAX);
        }
        f.spill = v;
    }
    f.spill.push(lo);
    f.spill.push(hi);
}

// std/path/posix.blood
/// The text after the last `'.'` of `file_name(p)` (excluding a leading `'.'` on a dotfile),
/// or `NotFound`. An owned copy, like [[std.path.file_name]].
#[inline]
#[cfg(test)]
pub fn extension(p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::extension_bounds_posix(pb) {
        Some((lo, hi)) => Ok(rt::path::path_raw_str(&pb[lo as usize..hi as usize])),
        None => Err(NotFound {}),
    }
}

// std/path/posix.blood
/// Zero-copy view of [[std.path.extension]], or `None` where it fails `NotFound`.
#[inline]
#[cfg(test)]
pub fn extension_view(p: &str) -> Option<&str> {
    let (lo, hi): (u64, u64) = rt::path::extension_bounds_posix(p.as_bytes())?;
    Some(&p[lo as usize..hi as usize])
}

// std/path.blood
/// Owned extension of `p` under `flavor`, or `NotFound`.
#[inline]
#[cfg(test)]
pub fn extension_in(flavor: PathFlavor, p: &str) -> Result<Str, NotFound> {
    let pb = p.as_bytes();
    match rt::path::extension_bounds_bytes(pb, flavor) {
        Some((lo, hi)) => Ok(rt::path::path_raw_str(&pb[lo as usize..hi as usize])),
        None => Err(NotFound {}),
    }
}

// std/path.blood
/// Zero-copy view of `p`'s extension under `flavor` (after the last `'.'` of its leaf, excluding a
/// leading `'.'` on a dotfile), or `None`.
#[inline]
#[cfg(test)]
pub fn extension_view_in(flavor: PathFlavor, p: &str) -> Option<&str> {
    let (lo, hi): (u64, u64) = rt::path::extension_bounds_bytes(p.as_bytes(), flavor)?;
    Some(&p[lo as usize..hi as usize])
}

// std/path.blood
/// Whether `p` already carries a verbatim (`\\?\`) or device (`\\.\`) prefix, so a caller never
/// prefixes it twice or rewrites the separators Win32 requires verbatim paths to keep.
#[inline]
#[cfg(test)]
pub fn win_is_verbatim_path(p: &str) -> bool {
    rt::path::win_kind_is_verbatim(rt::path::parse_win_prefix_fast(p.as_bytes()).kind)
}

// std/path.blood
/// Splits a `PATH`-style search-list string using the host target's [[std.path.host_flavor]].
#[cfg(test)]
pub fn split_paths(raw: &str) -> Vec<Str> {
    rt::path::split_paths_in(rt::path::host_flavor(), raw)
}

// std/path.blood
/// The long-path prefix Win32 needs for `path`, whose exact UTF-16 length is `utf16_len` and which
/// carries a dot segment when `has_dot`. A path already verbatim (`\\?\`) or device (`\\.\`) prefixed,
/// shorter than 248 UTF-16 code units, or with a dot segment takes none; otherwise a drive-absolute
/// path takes `\\?\` and a UNC one `\\?\UNC\`. The Win32 PAL writes exactly the prefix this returns,
/// so the two never disagree about what needs prefixing.
#[cfg(test)]
pub fn win_long_prefix(path: &str, utf16_len: u64, has_dot: bool) -> WinLongPrefix {
    if utf16_len < 248 || has_dot {
        return WinLongPrefix::None;
    }
    match rt::path::parse_win_prefix_fast(path.as_bytes()).kind {
        WinPrefixKind::DriveAbs => WinLongPrefix::Drive,
        WinPrefixKind::Unc => WinLongPrefix::Unc,
        WinPrefixKind::Relative
        | WinPrefixKind::Rooted
        | WinPrefixKind::DriveRel
        | WinPrefixKind::VerbatimDrive
        | WinPrefixKind::VerbatimUnc
        | WinPrefixKind::Verbatim
        | WinPrefixKind::Device => WinLongPrefix::None,
    }
}

// std/path.blood
#[inline]
#[cfg(test)]
pub(crate) fn extension_bounds_posix(b: &[u8]) -> Option<(u64, u64)> {
    let end: u64 = rt::path::trim_seps_floor(b, 0, b.len() as u64, PathFlavor::Posix, false);
    rt::path::ext_bounds_trimmed(b, 0, end, 47, false)
}

// std/path.blood
#[inline]
#[cfg(test)]
pub(crate) fn extension_bounds_bytes(b: &[u8], flavor: PathFlavor) -> Option<(u64, u64)> {
    match flavor {
        PathFlavor::Posix => rt::path::extension_bounds_posix(b),
        PathFlavor::Windows => rt::path::extension_bounds_win(b),
    }
}

// std/path/os_path.blood
/// Cold POSIX lexical folder for [[OsPath.normalize_in]], sharing `Folded` and `fold_into` with `std.path`.
#[cfg(test)]
pub(crate) fn os_normalize_dirty(b: &[u8]) -> OsPath {
    let n: u64 = b.len() as u64;
    if n == 0 {
        return rt::OsPath::from_str(".");
    }
    let abs: bool = b[0] == 47;
    if b[n.wrapping_sub(1) as usize] == 47 {
        let trimmed: u64 = rt::path::trim_seps_floor(b, 0, n, PathFlavor::Posix, false);
        if trimmed == 0 {
            return rt::OsPath::from_str("/");
        }
        if rt::path::is_clean_mode(&b[..trimmed as usize], true) {
            return rt::OsPath::from_bytes(&b[..trimmed as usize]);
        }
    }
    let mut f: Folded = rt::path::new_folded();
    rt::path::fold_into(&mut f, b, abs);
    let total_segs: u64 = f.leading_dots.wrapping_add(f.count);
    if total_segs == 0 {
        return if abs {
            rt::OsPath::from_str("/")
        } else {
            rt::OsPath::from_str(".")
        };
    }
    let seps: u64 = if abs {
        total_segs
    } else {
        total_segs.wrapping_sub(1)
    };
    let total: u64 = f
        .leading_dots
        .wrapping_mul(2)
        .wrapping_add(f.bytes)
        .wrapping_add(seps);
    let mut out: Vec<u8> = Vec::new();
    rt::path::path_grow_u8(&mut out, 0, total);
    rt::path::write_folded_runs(
        &mut out[..total as usize],
        0,
        abs,
        b,
        &f,
        0,
        f.leading_dots,
        47,
        true,
    );
    out.truncate(total as usize);
    OsPath { raw: out }
}

// std/path/os_path.blood
/// Windows lexical folder for [[OsPath.normalize_in]], sharing `parse_win_prefix` and `fold_win_into`.
/// Win32 verbatim paths (`\\?\...`) are returned verbatim without folding `.`, `..`, or `/`.
#[cfg(test)]
pub(crate) fn os_normalize_win(b: &[u8]) -> OsPath {
    if b.is_empty() {
        return rt::OsPath::from_str(".");
    }
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(b);
    if rt::path::win_kind_is_verbatim(wp.kind) || rt::path::is_clean_win(b, wp) {
        return rt::OsPath::from_bytes(b);
    }
    rt::path::os_normalize_win_dirty(b, wp)
}

// std/path/posix.blood
/// Whether POSIX path `p` is already lexically normalized (`std.path.normalize(p) == p`):
/// non-empty, with no repeated `'/'`, no `.` component except `"."`, no trailing `'/'` except
/// `"/"`, and no `..` except leading relative `..`. Purely lexical and host-independent, like
/// [[std.path.normalize]]; does not inspect NUL bytes or the filesystem.
#[inline]
#[cfg(test)]
pub fn is_normalized(p: &str) -> bool {
    rt::path::is_clean_mode(p.as_bytes(), true)
}

// std/path.blood
/// Index of the last `'.'` strictly after `start` in `b[start..end]`, or `None`.
#[inline]
#[cfg(test)]
pub(crate) fn ext_dot_bytes(b: &[u8], start: u64, end: u64) -> Option<u64> {
    if end <= start.wrapping_add(1) {
        return None;
    }
    let d: u64 = rt::path::rfind_byte_range(b, start.wrapping_add(1), end, 46);
    if d == end { None } else { Some(d) }
}

// std/path.blood
/// Byte offset past a single optional leading ASCII `'.'` in an extension slice.
#[inline]
#[cfg(test)]
pub(crate) fn ext_dot_offset(ext: &[u8]) -> u64 {
    if !ext.is_empty() && ext[0] == 46 {
        1
    } else {
        0
    }
}

// std/path.blood
/// Byte offset where the leaf's extension begins (the last `'.'` strictly after the leaf start),
/// or the trimmed leaf end when extensionless, or `None` when `b` has no file name (`""`, root,
/// prefix, `"."`, or `".."`).
#[inline]
#[cfg(test)]
pub(crate) fn stem_end_bytes(b: &[u8], flavor: PathFlavor) -> Option<u64> {
    let (start, end): (u64, u64) = rt::path::leaf_bounds_bytes(b, flavor)?;
    if rt::path::is_dot_leaf_bytes(b, start, end) {
        return None;
    }
    match rt::path::ext_dot_bytes(b, start, end) {
        Some(dot) => Some(dot),
        None => Some(end),
    }
}

// std/path.blood
/// Extension byte range `(dot + 1, end)` inside `b[floor..end]` (where `b[end - 1]` is not a sep).
#[inline]
#[cfg(test)]
pub(crate) fn ext_bounds_trimmed(
    b: &[u8],
    floor: u64,
    end: u64,
    sep: u8,
    two_win: bool,
) -> Option<(u64, u64)> {
    if end <= floor {
        return None;
    }
    if end.wrapping_sub(floor) >= 32 {
        let base: u64 = end.wrapping_sub(32);
        let v: U8x32 = U8x32::load(b, base as usize);
        let sl: u32 = if two_win {
            (v.eq(U8x32::splat(47)) | v.eq(U8x32::splat(92))).bitmask()
        } else {
            v.eq(U8x32::splat(sep)).bitmask()
        };
        let dt: u32 = v.eq(U8x32::splat(46)).bitmask();
        if sl != 0 {
            let start_rel: u32 = 32u32.wrapping_sub(sl.leading_zeros() as u32);
            if start_rel >= 31 {
                return None;
            }
            let md: u32 = dt & 0xffff_ffffu32.wrapping_shl(start_rel.wrapping_add(1));
            if md == 0 || (start_rel == 30 && (dt & 0x4000_0000) != 0) {
                return None;
            }
            return Some((end.wrapping_sub(md.leading_zeros() as u32 as u64), end));
        }
        if dt > 1 {
            return Some((end.wrapping_sub(dt.leading_zeros() as u32 as u64), end));
        }
        if dt == 1 {
            if base > floor
                && !(if two_win {
                    rt::path::is_win_sep(b[base.wrapping_sub(1) as usize])
                } else {
                    b[base.wrapping_sub(1) as usize] == sep
                })
            {
                return Some((base.wrapping_add(1), end));
            }
            return None;
        }
        if base == floor {
            return None;
        }
        let sp: u64 = if two_win {
            rt::path::rfind_win_sep_range(b, floor, base)
        } else {
            rt::path::rfind_byte_range(b, floor, base, sep)
        };
        let start: u64 = if sp == base {
            floor
        } else {
            sp.wrapping_add(1)
        };
        let dot: u64 = rt::path::ext_dot_bytes(b, start, base)?;
        return Some((dot.wrapping_add(1), end));
    }
    let sp: u64 = if two_win {
        rt::path::rfind_win_sep_range(b, floor, end)
    } else {
        rt::path::rfind_byte_range(b, floor, end, sep)
    };
    let start: u64 = if sp == end { floor } else { sp.wrapping_add(1) };
    if rt::path::is_dot_leaf_bytes(b, start, end) {
        return None;
    }
    let dot: u64 = rt::path::ext_dot_bytes(b, start, end)?;
    Some((dot.wrapping_add(1), end))
}

// std/path.blood
#[cfg(test)]
pub(crate) fn extension_bounds_win(b: &[u8]) -> Option<(u64, u64)> {
    let wp: WinPrefix = rt::path::parse_win_prefix_fast(b);
    let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
    let end: u64 =
        rt::path::trim_seps_floor(b, wp.root_end, b.len() as u64, PathFlavor::Windows, verb);
    rt::path::ext_bounds_trimmed(b, wp.root_end, end, 92, !verb)
}

// std/path/os_path.blood
#[cfg(test)]
pub(crate) fn os_normalize_win_dirty(b: &[u8], wp: WinPrefix) -> OsPath {
    if b.len() as u64 > wp.root_end && b[(b.len() as u64).wrapping_sub(1) as usize] == 92 {
        let trimmed: u64 =
            rt::path::trim_seps_floor(b, wp.root_end, b.len() as u64, PathFlavor::Windows, false);
        if trimmed > 0 && rt::path::is_clean_win(&b[..trimmed as usize], wp) {
            return rt::OsPath::from_bytes(&b[..trimmed as usize]);
        }
    }
    let mut f: Folded = rt::path::new_folded();
    rt::path::fold_win_into(&mut f, b, wp.root_end, wp.has_root, false);
    let (total, total_segs, trailing_root) = rt::path::win_folded_len(wp, &f);
    if total_segs == 0 && matches!(wp.kind, WinPrefixKind::Relative) {
        return rt::OsPath::from_str(".");
    }
    let mut out: Vec<u8> = Vec::new();
    if total > 0 {
        rt::path::path_grow_u8(&mut out, 0, total);
        rt::path::write_win_folded(
            &mut out[..total as usize],
            b,
            wp,
            &f,
            total_segs,
            trailing_root,
        );
        out.truncate(total as usize);
    }
    OsPath { raw: out }
}
