//! Translated from `std.path.OsPath`.
pub use crate::made::types::*;
use crate::path::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/path/os_path.blood
impl OsPath {
    /// Formats `p` for diagnostics without ever substituting `U+FFFD` for ill-formed bytes:
    /// valid UTF-8 runs (including literal `U+FFFD`) stay verbatim, while each ill-formed byte is
    /// escaped as `\xHH` so a non-UTF-8 filename never prints as an existing `U+FFFD` sibling.
    pub fn display_safe(&self) -> Str {
        let b = &self.raw;
        let mut first_at: u64 = 0;
        let fast: Option<Str> = match 'try_1: {
            Ok(Some(match bytes_to_str(b) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Malformed { at }) => {
                first_at = at;
                None
            }
        };
        if let Some(s) = &fast {
            return rt::owned(&s);
        }
        let n: u64 = b.len() as u64;
        let mut out: Str = Str::with_capacity((n + 16) as usize);
        let mut i: u64 = 0;
        let mut first: bool = true;
        while i < n {
            let bad_rel: Option<u64> = if first {
                first = false;
                Some(first_at)
            } else {
                match 'try_3: {
                    match rt::bytes::validate_utf8(&b[i as usize..n as usize]) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(Malformed { at }) => Some(at),
                }
            };
            match bad_rel {
                None => {
                    out.push_str(&rt::path::path_raw_str(&b[i as usize..n as usize]));
                    break;
                }
                Some(at) => {
                    let safe: u64 = rt::path::utf8_rewind_safe(b, i, i + at);
                    let start: u64 = i;
                    i = safe;
                    while i < n {
                        let width: Option<u64> = match 'try_5: {
                            Ok(Some(match rt::bytes::utf8_step(b, i) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            }))
                        } {
                            Ok(v) => v,
                            Err(Malformed { .. }) => None,
                        };
                        match width {
                            Some(w) => {
                                i = i + w;
                            }
                            None => {
                                break;
                            }
                        }
                    }
                    if i > start {
                        out.push_str(&rt::path::path_raw_str(&b[start as usize..i as usize]));
                    }
                    if i < n {
                        rt::path::push_hex_escape_byte(&mut out, b[i as usize]);
                        i = i + 1;
                    }
                }
            }
        }
        out
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Copies UTF-8 text `s` into an `OsPath`.
    #[inline]
    pub fn from_str(s: &str) -> OsPath {
        let mut raw: Bytes = Bytes::with_capacity(s.len());
        rt::push_bytes(&mut raw, s.as_bytes());
        OsPath { raw }
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Joins `p` and raw segment `seg` under `flavor`.
    pub fn join_in(&self, flavor: PathFlavor, seg: &[u8]) -> OsPath {
        let base = &self.raw;
        if seg.is_empty() {
            return rt::OsPath::from_bytes(base);
        }
        let plan: OsJoinPlan = rt::path::plan_os_join(base, flavor, seg);
        rt::path::os_join_bytes(
            &base[..plan.keep_base as usize],
            plan.sep,
            plan.has_sep,
            &seg[plan.seg_start as usize..seg.len()],
        )
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Decodes `p` as UTF-8, replacing each maximal ill-formed byte subsequence with
    /// `U+FFFD` (`\u{fffd}`). Never panics.
    #[inline]
    pub fn to_str_lossy(&self) -> Str {
        rt::text::from_utf8_lossy(&self.raw)
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Byte length of `p`.
    #[inline]
    pub fn len(&self) -> u64 {
        self.raw.len() as u64
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Zero-copy view of `p`'s raw bytes, matching `Bytes.view_of` and `Vec.view_of`.
    #[inline]
    pub fn view_of(&self) -> &[u8] {
        &self.raw
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Copies raw bytes `b` into an `OsPath`.
    #[inline]
    pub fn from_bytes(b: &[u8]) -> OsPath {
        let mut raw: Bytes = Bytes::with_capacity(b.len());
        rt::push_bytes(&mut raw, b);
        OsPath { raw }
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Empty `OsPath` (allocates nothing).
    #[inline]
    pub fn new() -> OsPath {
        OsPath { raw: Bytes::new() }
    }
}

// std/path/os_path.blood
impl OsPath {
    /// Final component of `p` without trailing separators under `flavor` as a zero-copy byte slice,
    /// or `.None` when `p` is empty, at a root/prefix, or ends in `"."` or `".."`.
    pub fn file_name_in(&self, flavor: PathFlavor) -> Option<&[u8]> {
        let b = &self.raw;
        let (start, end) = rt::path::leaf_bounds_bytes(b, flavor)?;
        if rt::path::is_dot_leaf_bytes(b, start, end) {
            None
        } else {
            Some(&b[start as usize..end as usize])
        }
    }
}

// std/path/os_path.blood
impl OsPath {
    /// `p` without its final component under `flavor` as a zero-copy byte slice, or `.None` when `p`
    /// is empty or already at a root/prefix.
    pub fn parent_in(&self, flavor: PathFlavor) -> Option<&[u8]> {
        let b = &self.raw;
        let (lo, hi) = rt::path::parent_bounds_bytes(b, flavor)?;
        Some(&b[lo as usize..hi as usize])
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Lexically normalizes `p` byte-for-byte under `flavor`, matching [[std.path.normalize_in]].
    pub fn normalize_in(&self, flavor: PathFlavor) -> OsPath {
        let b = &self.raw;
        match flavor {
            PathFlavor::Posix => {
                if rt::path::is_clean_mode(b, true) {
                    rt::OsPath::from_bytes(b)
                } else {
                    rt::path::os_normalize_dirty(b)
                }
            }
            PathFlavor::Windows => rt::path::os_normalize_win(b),
        }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Validates `p` as UTF-8 and copies it into an owned `str`, failing `Malformed { at }`
    /// at the first invalid byte (matching `std.bytes.Bytes.to_str`).
    #[inline]
    pub fn to_str(&self) -> Result<Str, Malformed> {
        bytes_to_str(&self.raw)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Wraps an owned `std.bytes.Bytes` buffer as an `OsPath` without copying.
    #[inline]
    pub fn from_owned_bytes(raw: Bytes) -> OsPath {
        OsPath { raw }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` is the single ASCII dash `"-"` (stdin/stdout convention when not after `--`).
    #[inline]
    pub fn is_dash(&self) -> bool {
        let b = &self.raw;
        b.len() == 1 && b[0] == 45
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` contains an embedded NUL byte (`0u8`), which OS syscalls reject.
    #[inline]
    pub fn has_nul(&self) -> bool {
        let b = &self.raw;
        rt::bytes::find_byte(b, 0, b.len() as u64, 0) < b.len() as u64
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Consumes `p` and returns its underlying `std.bytes.Bytes` buffer without copying.
    #[inline]
    pub fn into_bytes(self) -> Bytes {
        match &self {
            OsPath { raw } => rt::clone_vec(raw),
        }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` is absolute/rooted using the host OS's path flavor (`'/'` on POSIX; drive-absolute,
    /// UNC, verbatim, device, or rooted on Windows).
    #[inline]
    pub fn is_absolute(&self) -> bool {
        self.is_absolute_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` holds zero bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p`'s bytes are valid UTF-8, without allocating or copying.
    #[inline]
    pub fn is_valid_utf8(&self) -> bool {
        rt::bytes::is_valid_utf8(&self.raw)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Empty `OsPath` with space reserved for `cap` bytes.
    #[inline]
    pub fn with_capacity(cap: u64) -> OsPath {
        OsPath {
            raw: Bytes::with_capacity(cap as usize),
        }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Joins `p` and raw segment `seg` using the host OS's path flavor. An empty `seg` keeps `p`;
    /// an empty `p` or an absolute/prefixed `seg` returns `seg`; a trailing separator avoids doubling.
    #[inline]
    pub fn join(&self, seg: &[u8]) -> OsPath {
        self.join_in(rt::path::host_flavor(), seg)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Joins `p` and another `OsPath`, following [[OsPath.join]] rules.
    #[inline]
    pub fn join_path(&self, other: &OsPath) -> OsPath {
        self.join(&other.raw)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Joins `p` and UTF-8 segment `seg`, following [[OsPath.join]] rules.
    #[inline]
    pub fn join_str(&self, seg: &str) -> OsPath {
        self.join(seg.as_bytes())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Joins `p` and UTF-8 segment `seg` under `flavor`, following [[OsPath.join_in]] rules.
    #[inline]
    pub fn join_str_in(&self, flavor: PathFlavor, seg: &str) -> OsPath {
        self.join_in(flavor, seg.as_bytes())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Appends raw segment `seg` onto `p` in place using the host OS's path flavor.
    #[inline]
    pub fn push(&mut self, seg: &[u8]) {
        self.push_in(rt::path::host_flavor(), seg);
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Appends raw segment `seg` onto `p` in place under `flavor`.
    pub fn push_in(&mut self, flavor: PathFlavor, seg: &[u8]) {
        if seg.is_empty() {
            return;
        }
        let plan: OsJoinPlan = rt::path::plan_os_join(&self.raw, flavor, seg);
        if plan.keep_base < self.raw.len() as u64 {
            self.raw.truncate(plan.keep_base as usize);
        }
        let extra: u64 = (if plan.has_sep { 1 } else { 0 }) + (seg.len() as u64 - plan.seg_start);
        bytes_reserve(&mut self.raw, extra);
        if plan.has_sep {
            rt::push_byte(&mut self.raw, plan.sep);
        }
        if plan.seg_start < seg.len() as u64 {
            rt::push_bytes(&mut self.raw, &seg[plan.seg_start as usize..seg.len()]);
        }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Appends another `OsPath` onto `p` in place, following [[OsPath.push]] rules.
    #[inline]
    pub fn push_path(&mut self, other: &OsPath) {
        self.push(&other.raw);
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Appends UTF-8 segment `seg` onto `p` in place, following [[OsPath.push]] rules.
    #[inline]
    pub fn push_str(&mut self, seg: &str) {
        self.push(seg.as_bytes());
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Bytes after the last `'.'` of `file_name(p)` (excluding a leading `'.'` on a dotfile),
    /// as a zero-copy byte slice, or `.None` when extensionless or without a file name.
    #[inline]
    pub fn extension(&self) -> Option<&[u8]> {
        self.extension_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Final component of `p` without trailing separators as a zero-copy byte slice, or `.None`
    /// when `p` is empty, at a root/prefix, or ends in `"."` or `".."`.
    #[inline]
    pub fn file_name(&self) -> Option<&[u8]> {
        self.file_name_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// `file_name(p)` without its trailing `.extension` (keeping leading dots on dotfiles
    /// such as `".bashrc"` -> `".bashrc"`, `".env.local"` -> `".env"`), or `.None` where
    /// [[OsPath.file_name]] is `.None`.
    #[inline]
    pub fn file_stem(&self) -> Option<&[u8]> {
        self.file_stem_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// `p` without its final component as a zero-copy byte slice (`"/a/b"` -> `"/a"`,
    /// `"/a"` -> `"/"`, `"a"` -> `""`), or `.None` when `p` is empty or at a root.
    #[inline]
    pub fn parent(&self) -> Option<&[u8]> {
        self.parent_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` ends with raw byte suffix `suffix`.
    #[inline]
    pub fn ends_with_bytes(&self, suffix: &[u8]) -> bool {
        let b = &self.raw;
        suffix.len() <= b.len() && &b[b.len() - suffix.len()..b.len()] == suffix
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Lexically normalizes `p` byte-for-byte using the host OS's path flavor, matching
    /// `std.path.normalize_in(std.path.host_flavor(), ...)`.
    #[inline]
    pub fn normalize(&self) -> OsPath {
        self.normalize_in(rt::path::host_flavor())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Appends UTF-8 segment `seg` onto `p` in place under `flavor`, following [[OsPath.push_in]] rules.
    #[inline]
    pub fn push_str_in(&mut self, flavor: PathFlavor, seg: &str) {
        self.push_in(flavor, seg.as_bytes());
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p`'s raw bytes equal `other` exactly.
    #[inline]
    pub fn eq_bytes(&self, other: &[u8]) -> bool {
        &self.raw == other
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` starts with raw byte prefix `prefix`.
    #[inline]
    pub fn starts_with_bytes(&self, prefix: &[u8]) -> bool {
        let b = &self.raw;
        prefix.len() <= b.len() && &b[..prefix.len()] == prefix
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Bytes after the last `'.'` of `file_name_in(p, flavor)` (excluding a leading `'.'` on a
    /// dotfile), as a zero-copy byte slice, or `.None` when extensionless or without a file name.
    pub fn extension_in(&self, flavor: PathFlavor) -> Option<&[u8]> {
        let b = &self.raw;
        let (lo, hi) = rt::path::extension_bounds_bytes(b, flavor)?;
        Some(&b[lo as usize..hi as usize])
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// `file_name_in(p, flavor)` without its trailing `.extension` (keeping leading dots on dotfiles),
    /// or `.None` where [[OsPath.file_name_in]] is `.None`.
    pub fn file_stem_in(&self, flavor: PathFlavor) -> Option<&[u8]> {
        let b = &self.raw;
        let (start, end) = rt::path::leaf_bounds_bytes(b, flavor)?;
        if rt::path::is_dot_leaf_bytes(b, start, end) {
            return None;
        }
        match rt::path::ext_dot_bytes(b, start, end) {
            Some(dot) => Some(&b[start as usize..dot as usize]),
            None => Some(&b[start as usize..end as usize]),
        }
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Whether `p` is absolute/rooted under `flavor`.
    #[inline]
    pub fn is_absolute_in(&self, flavor: PathFlavor) -> bool {
        rt::path::is_abs_bytes(&self.raw, flavor)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Encodes `p` as a NUL-terminated UTF-16 path for Win32 `*W` APIs via
    /// [[std.sys.to_win32_wide_path]], rewriting `'/'` to `'\\'` outside verbatim paths and adding
    /// `\\?\` / `\\?\UNC\` for normalized long (>= 248 UTF-16 unit) drive-absolute or UNC paths.
    /// Fails closed with `Malformed { at }` on invalid UTF-8 or embedded NUL bytes (matching
    /// [[OsPath.to_cstr]]), so ill-formed paths are never silently rewritten to a different filename.
    pub fn to_win32_wide(&self) -> Result<Vec<u16>, Malformed> {
        let b = &self.raw;
        let nul: u64 = rt::bytes::find_byte(b, 0, b.len() as u64, 0);
        if nul < b.len() as u64 {
            return Err(Malformed { at: nul });
        }
        rt::bytes::validate_utf8(b)?;
        Ok(rt::sys::to_win32_wide_path(&rt::path::path_raw_str(b)))
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Returns `p` with its leaf extension replaced by raw bytes `ext` under the host flavor (see
    /// [[OsPath.with_extension_in]]).
    #[inline]
    pub fn with_extension(&self, ext: &[u8]) -> Option<OsPath> {
        self.with_extension_in(rt::path::host_flavor(), ext)
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Returns `p` with its leaf extension replaced by raw bytes `ext` under `flavor`, or `.None`
    /// where [[OsPath.file_name_in]] is `.None`. Preserves arbitrary non-UTF-8 bytes, trims trailing
    /// separators, keeps leading dots on dotfiles, strips a single leading `'.'` from `ext`, removes
    /// the extension and `'.'` when `ext` is empty (or `"."`), and appends any remaining bytes
    /// verbatim after `'.'`.
    pub fn with_extension_in(&self, flavor: PathFlavor, ext: &[u8]) -> Option<OsPath> {
        let b = &self.raw;
        let stem_end: u64 = rt::path::stem_end_bytes(b, flavor)?;
        let rest = &ext[rt::path::ext_dot_offset(ext) as usize..ext.len()];
        if rest.is_empty() {
            return Some(rt::OsPath::from_bytes(&b[..stem_end as usize]));
        }
        Some(rt::path::os_join_bytes(
            &b[..stem_end as usize],
            46,
            true,
            rest,
        ))
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Returns `p` with its leaf extension replaced by UTF-8 `ext` under the host flavor (see
    /// [[OsPath.with_extension_in]]).
    #[inline]
    pub fn with_extension_str(&self, ext: &str) -> Option<OsPath> {
        self.with_extension_in(rt::path::host_flavor(), ext.as_bytes())
    }
}

// std/path/os_path.blood
#[cfg(test)]
impl OsPath {
    /// Returns `p` with its leaf extension replaced by UTF-8 `ext` under `flavor` (see
    /// [[OsPath.with_extension_in]]).
    #[inline]
    pub fn with_extension_str_in(&self, flavor: PathFlavor, ext: &str) -> Option<OsPath> {
        self.with_extension_in(flavor, ext.as_bytes())
    }
}
