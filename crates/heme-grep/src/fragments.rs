//! Unprivileged, cross-platform, sound persistent multi-slot fragment + directory snapshot cache (`TFRGBGC2`).
//!
//! Only provable absence of a required trigram (or a cached binary-without-prefix verdict) can
//! avoid reading a file. Every file's live `(dev, ino, mtime_ns, ctime_ns, size)` is verified
//! against strict racy-git bounds before any cached row is trusted, so in-place edits are never
//! missed. Directory snapshots (`DSN3`) skip `getdents64` + ignore-globbing only for clean
//! subdirectories whose live `(dev, ino, mtime_ns, ctime_ns)` and active root/ancestor ignore-file
//! signature match; every kept child file still undergoes live `fstatat` validation.
//!
//! Binary layout (little-endian, pre-indexed & zero-copy mmap'd via `std.os.mmap_ro_fd`):
//! - Header (96 B): magic, root `(dev, ino)`, `build_before_ns`, `row_count`, `table_len`
//!   (power of 2), `slot_count` (`0..=8`), `flags`, `slot_descs[8]`, `dir_section_off`, `header_xxh64`.
//! - File hash table (`table_len * 4` B): 1-based dense row indices, Fibonacci-hashed by `ino`.
//! - Dense file rows (`row_count * 64` B, 1 cache line each): `ino`, `mtime_ns`, `ctime_ns`,
//!   `size_and_flags` (bit 31 = binary no-prefix), `valid_slots` (`u16`), `row_tag` (`u16`),
//!   `slot_bits[8]` (`u32` follower bitmaps).
//! - Optional DirSnap section (`dir_section_off..file_len - 8`): 32 B header (`DSN3`, `dir_count`,
//!   `dir_table_len`, `dir_filter_sig`, `dir_hdr_xxh64`), `dir_table_len * 4` B hash index, and
//!   packed NUL-terminated subdirectory + `d_ino`-sorted regular-file records.
//! - Footer (8 B): `MAGIC_V2 ^ row_count ^ dir_section_off`.
use crate::*;

mod write;

pub use write::*;

pub const FRAG_MAX_SLOTS: usize = 8;

pub const FRAG_DESC_FOLD: u32 = 0x0001_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrigramReq {
    pub desc: u32,
    pub bit: u32,
    pub slot: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentPlan {
    pub is_and: bool,
    pub count: u8,
    pub reqs: [TrigramReq; 8],
}

#[inline]
pub fn lower_ascii_u8(b: u8) -> u8 {
    if b.is_ascii_uppercase() { b + 32 } else { b }
}

#[inline]
pub fn is_uni_fold_risk_byte(b: u8) -> bool {
    b == b's' || b == b'S' || b == b'k' || b == b'K' || b >= 128
}

#[inline]
pub fn follower_bit32(last: u8) -> u32 {
    1 << (((last as usize).wrapping_mul(2654435761) >> 27) & 31) as u32
}

#[inline]
pub fn trigram_desc(b0: u8, b1: u8, fold: bool) -> u32 {
    if fold {
        lower_ascii_u8(b0) as u32 | ((lower_ascii_u8(b1) as u32) << 8) | FRAG_DESC_FOLD
    } else {
        b0 as u32 | ((b1 as u32) << 8)
    }
}

#[inline]
pub fn byte_freq_cost(b: u8, fold: bool) -> usize {
    if fold && is_ascii_alpha(b) {
        let lo = lower_ascii_u8(b) as usize;
        heme_regex::BYTE_FREQ[lo] as usize + heme_regex::BYTE_FREQ[lo - 32] as usize
    } else {
        heme_regex::BYTE_FREQ[b as usize] as usize
    }
}

#[inline]
pub fn trigram_cost(lit: &[u8], pos: usize, fold: bool) -> usize {
    let c0 = byte_freq_cost(lit[pos], fold);
    let c1 = byte_freq_cost(lit[pos + 1], fold);
    let c2 = byte_freq_cost(lit[pos + 2], fold);
    (c0 + c1) * 2 + c2
}

pub fn make_trigram_req(lit: &[u8], pos: usize, fold: bool) -> TrigramReq {
    let desc = trigram_desc(lit[pos], lit[pos + 1], fold);
    let last: u8 = if fold {
        lower_ascii_u8(lit[pos + 2])
    } else {
        lit[pos + 2]
    };
    TrigramReq {
        desc,
        bit: follower_bit32(last),
        slot: 255,
    }
}

pub fn best_trigram_pos(lit: &[u8], fold: bool) -> usize {
    let mut best: usize = 0;
    let mut best_cost = trigram_cost(lit, 0, fold);
    for pos in 1..(lit.len() - 2) {
        let cost = trigram_cost(lit, pos, fold);
        if cost < best_cost {
            best = pos;
            best_cost = cost;
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragFold {
    Exact,
    AsciiFold,
    UniFold,
}

pub fn safe_lit_span(lit: &[u8], mode: FragFold) -> (usize, usize) {
    let mut best_s: usize = 0;
    let mut best_e: usize = 0;
    let mut cur_s: usize = 0;
    for i in 0..lit.len() {
        let b = lit[i];
        let bad = match mode {
            FragFold::Exact => b == b'\n',
            FragFold::AsciiFold => b == b'\n' || b >= 128,
            FragFold::UniFold => b == b'\n' || is_uni_fold_risk_byte(b),
        };
        if bad {
            if i - cur_s > best_e - best_s {
                best_s = cur_s;
                best_e = i;
            }
            cur_s = i + 1;
        }
    }
    if lit.len() - cur_s > best_e - best_s {
        best_s = cur_s;
        best_e = lit.len();
    }
    (best_s, best_e)
}

pub fn empty_req() -> TrigramReq {
    TrigramReq {
        desc: 0,
        bit: 0,
        slot: 255,
    }
}

pub fn plan_single_literal(lit: &[u8], mode: FragFold) -> Option<FragmentPlan> {
    let fold = !matches!(mode, FragFold::Exact);
    let (s, e) = safe_lit_span(lit, mode);
    if e - s < 3 {
        return None;
    }
    let sub = &lit[s..e];
    let p1 = best_trigram_pos(sub, fold);
    let r1 = make_trigram_req(sub, p1, fold);
    let mut reqs: [TrigramReq; 8] = [empty_req(); 8];
    reqs[0] = r1;
    let mut count: u8 = 1;
    if sub.len() >= 5 || (fold && sub.len() >= 4) {
        let mut p2 = sub.len();
        let mut p2_cost = usize::MAX;
        for pos in 0..(sub.len() - 2) {
            if pos == p1 {
                continue;
            }
            let d = trigram_desc(sub[pos], sub[pos + 1], fold);
            if d == r1.desc {
                continue;
            }
            let overlap_pen: usize = if (pos > p1 && pos - p1 < 2) || (p1 > pos && p1 - pos < 2) {
                500
            } else {
                0
            };
            let cost = trigram_cost(sub, pos, fold) + overlap_pen;
            if cost < p2_cost {
                p2 = pos;
                p2_cost = cost;
            }
        }
        if p2 < sub.len() {
            reqs[1] = make_trigram_req(sub, p2, fold);
            count = 2;
        }
    }
    Some(FragmentPlan {
        is_and: true,
        count,
        reqs,
    })
}

pub fn plan_choices(arms: &[Vec<u8>], mode: FragFold) -> Option<FragmentPlan> {
    let fold = !matches!(mode, FragFold::Exact);
    let n = arms.len();
    if n == 0 || n > FRAG_MAX_SLOTS {
        return None;
    }
    if n == 1 {
        return plan_single_literal(&arms[0][..], mode);
    }
    let mut reqs: [TrigramReq; 8] = [empty_req(); 8];
    let mut count: usize = 0;
    for i in 0..n {
        let arm = &arms[i][..];
        let (s, e) = safe_lit_span(arm, mode);
        if e - s < 3 {
            return None;
        }
        let sub = &arm[s..e];
        let pos = best_trigram_pos(sub, fold);
        let r = make_trigram_req(sub, pos, fold);
        let merged = 'scan: {
            for j in 0..count {
                if reqs[j].desc == r.desc {
                    reqs[j].bit |= r.bit;
                    break 'scan true;
                }
            }
            false
        };
        if !merged {
            reqs[count] = r;
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    Some(FragmentPlan {
        is_and: count == 1,
        count: count as u8,
        reqs,
    })
}

pub fn fragment_plan_opts(e: &Engine, no_unicode: bool) -> Option<FragmentPlan> {
    match e {
        Engine::Literal { needle, fold, .. } => {
            let mode = if !*fold {
                FragFold::Exact
            } else if no_unicode {
                FragFold::AsciiFold
            } else {
                FragFold::UniFold
            };
            plan_single_literal(&needle[..], mode)
        }
        Engine::Literals {
            plan, has_empty, ..
        } => {
            if *has_empty {
                None
            } else {
                let mode = if !plan.fold {
                    FragFold::Exact
                } else if no_unicode {
                    FragFold::AsciiFold
                } else {
                    FragFold::UniFold
                };
                plan_choices(&plan.needles, mode)
            }
        }
        Engine::Regex {
            req_lits, req_fold, ..
        } => plan_choices(
            req_lits,
            if *req_fold {
                FragFold::AsciiFold
            } else {
                FragFold::Exact
            },
        ),
        Engine::Pcre { .. } => None,
    }
}

pub fn partition_bits32(data: &[u8], desc: u32) -> u32 {
    if data.len() < 3 {
        return 0;
    }
    let fold = (desc & FRAG_DESC_FOLD) != 0;
    let a = (desc & 255) as u8;
    let b = ((desc >> 8) & 255) as u8;
    let mut bits: u32 = 0;
    let mut i: usize = 0;
    if !fold {
        while i + 66 <= data.len() {
            let mut starts = mask64(data, i, a) & mask64(data, i + 1, b);
            while starts != 0 {
                bits |= follower_bit32(data[i + 2 + starts.trailing_zeros() as usize]);
                starts &= starts - 1;
            }
            i += 64;
        }
        while i + 2 < data.len() {
            let at = find_byte(data, i, data.len() - 2, a);
            if at + 2 >= data.len() {
                break;
            }
            if data[at + 1] == b {
                bits |= follower_bit32(data[at + 2]);
            }
            i = at + 1;
        }
    } else {
        let ma: u8 = if (97..=122).contains(&a) { 32 } else { 0 };
        let mb: u8 = if b.is_ascii_lowercase() { 32 } else { 0 };
        while i + 66 <= data.len() {
            let mut starts = mask64_fold(data, i, a, ma) & mask64_fold(data, i + 1, b, mb);
            while starts != 0 {
                bits |= follower_bit32(lower_ascii_u8(
                    data[i + 2 + starts.trailing_zeros() as usize],
                ));
                starts &= starts - 1;
            }
            i += 64;
        }
        while i + 2 < data.len() {
            if (data[i] | ma) == a && (data[i + 1] | mb) == b {
                bits |= follower_bit32(lower_ascii_u8(data[i + 2]));
            }
            i += 1;
        }
    }
    bits
}

// ============================================================================
// TFRGBGC2 + DSN3 binary format, zero-copy mmap load & DirSnap
// ============================================================================
pub const HEADER_V2: usize = 96;

pub const ROW_V2: usize = 64;

pub const FOOTER_V2: usize = 8;

pub const MAX_ROWS_V2: usize = 1_000_000;

pub const BINARY_ROW: u32 = 0x8000_0000;

pub const MAGIC_V2: usize = 0x3243474247524654;

pub const FIB_HASH: usize = 0x9e3779b97f4a7c15;

pub const DIR_MAGIC: u32 = 0x334E5344;

pub const DIR_HEADER: usize = 32;

pub const DIR_REC_HDR: usize = 48;

pub const MAX_DIRS_V2: usize = 250_000;

pub const MAX_DIR_BLOB_V2: usize = 32_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentKey {
    pub ino: usize,
    pub modified: usize,
    pub changed: usize,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentCache {
    pub path: String,
    pub root: DevIno,
    pub plan: FragmentPlan,
    pub before: usize,
    pub written: usize,
    pub header_before: usize,
    pub row_count: usize,
    pub table_len: usize,
    pub table_mask: usize,
    pub rows_off: usize,
    pub dir_section_off: usize,
    pub dir_snap_ok: bool,
    pub dir_filter_sig: usize,
    pub dir_has_loaded: bool,
    pub dir_count: usize,
    pub dir_table_len: usize,
    pub dir_table_mask: usize,
    pub dir_blob_off: usize,
    pub dir_blob_end: usize,
    pub active_slot_count: u32,
    pub active_descs: [u32; 8],
    pub evicted_mask: u16,
    pub has_loaded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FragmentLog {
    /// Only newly learned or updated 64-byte file rows (empty on clean cache hits).
    pub rows: Vec<u8>,
    /// Only newly learned or updated DirSnap records (empty on clean DirSnap hits).
    pub dir_rows: Vec<u8>,
    pub dirty: bool,
}

pub fn stamp(ts: os::Timespec) -> Option<usize> {
    if ts.sec < 0 || ts.sec > 18_446_744_072 || ts.nsec < 0 || ts.nsec >= 1_000_000_000 {
        return None;
    }
    Some(ts.sec as usize * 1_000_000_000 + ts.nsec as usize)
}

pub fn fragment_key(c: &FragmentCache, st: sys::CStat) -> Option<FragmentKey> {
    let size = sys::stat_size(st);
    let ino = sys::stat_ino(st);
    if size <= 0
        || size >= BINARY_ROW as i64
        || ino == 0
        || sys::stat_dev(st) != c.root.dev
        || (sys::stat_mode(st) & 0xf000) != 0x8000
    {
        return None;
    }
    let modified = stamp(sys::stat_mtime(st))?;
    let changed = stamp(sys::stat_ctime(st))?;
    if modified >= c.before || changed >= c.before {
        return None;
    }
    Some(FragmentKey {
        ino,
        modified,
        changed,
        size: size as u32,
    })
}

pub fn cache_dir() -> Option<String> {
    let flavor = path::host_flavor();
    let custom = sys::Env::var("HGREP_CACHE_DIR").unwrap_or_default();
    if path::is_abs_in(flavor, &custom) {
        return Some(custom);
    }
    let xdg = sys::Env::var("XDG_CACHE_HOME").unwrap_or_default();
    if path::is_abs_in(flavor, &xdg) {
        return Some(format!("{xdg}/hgrep"));
    }
    let home = sys::Env::var("HOME")?;
    if !path::is_abs_in(flavor, &home) {
        return None;
    }
    Some(format!("{home}/.cache/hgrep"))
}

#[inline]
pub fn slot_idx(ino: usize, mask: usize) -> usize {
    (ino.wrapping_mul(FIB_HASH) >> 16) & mask
}

#[inline]
pub fn compute_row_tag(
    ino: usize,
    modified: usize,
    changed: usize,
    size_flags: u32,
    valid_slots: u16,
    b0: u32,
    b1: u32,
    b2: u32,
    b3: u32,
    b4: u32,
    b5: u32,
    b6: u32,
    b7: u32,
) -> u16 {
    let mut h = MAGIC_V2 ^ ino;
    h = (h ^ modified).wrapping_mul(FIB_HASH);
    h = (h ^ changed).wrapping_mul(FIB_HASH);
    let f1 = size_flags as usize | ((valid_slots as usize) << 32);
    h = (h ^ f1).wrapping_mul(FIB_HASH);
    let w0 = b0 as usize | ((b1 as usize) << 32);
    let w1 = b2 as usize | ((b3 as usize) << 32);
    let w2 = b4 as usize | ((b5 as usize) << 32);
    let w3 = b6 as usize | ((b7 as usize) << 32);
    h = (h ^ w0).wrapping_mul(FIB_HASH);
    h = (h ^ w1).wrapping_mul(FIB_HASH);
    h = (h ^ w2).wrapping_mul(FIB_HASH);
    h = (h ^ w3).wrapping_mul(FIB_HASH);
    ((h >> 48) ^ (h >> 32)) as u16
}

#[inline]
pub fn row_tag_ok(bytes: &[u8], p: usize) -> bool {
    let ino = load_u64_le(bytes, p);
    let m = load_u64_le(bytes, p + 8);
    let c = load_u64_le(bytes, p + 16);
    let sf = load_u32_le(bytes, p + 24);
    let vt = load_u32_le(bytes, p + 28);
    let vs = (vt & 0xFFFF) as u16;
    let tag = (vt >> 16) as u16;
    let expected = compute_row_tag(
        ino,
        m,
        c,
        sf,
        vs,
        load_u32_le(bytes, p + 32),
        load_u32_le(bytes, p + 36),
        load_u32_le(bytes, p + 40),
        load_u32_le(bytes, p + 44),
        load_u32_le(bytes, p + 48),
        load_u32_le(bytes, p + 52),
        load_u32_le(bytes, p + 56),
        load_u32_le(bytes, p + 60),
    );
    tag == expected
}

#[inline]
pub fn compute_dir_tag(
    ino: usize,
    mtime: usize,
    ctime: usize,
    dig_sig: usize,
    n_subs: u32,
    n_files: u32,
    names_len: u32,
    payload: &[u8],
) -> u32 {
    let mut h = (MAGIC_V2 ^ ino).wrapping_mul(FIB_HASH);
    h = (h ^ mtime).wrapping_mul(FIB_HASH);
    h = (h ^ ctime).wrapping_mul(FIB_HASH);
    h = (h ^ dig_sig).wrapping_mul(FIB_HASH);
    let meta = n_subs as usize | ((n_files as usize) << 24) | ((names_len as usize) << 48);
    h = (h ^ meta).wrapping_mul(FIB_HASH);
    let ph = hash::xxh64(payload, h);
    ((ph >> 32) ^ ph) as u32
}

/// Mixes a subdirectory's local ignore files (`.gitignore`, `.ignore`, `.rgignore`) into
/// `parent_sig` (returning `(false, 0)` when `dots.local_git` is set, since nested `.git`
/// boundaries stay live; root/ancestor `.git` exclude files are stamped separately via
/// `mix_dir_ignore_files`) so clean descendants under a subdirectory that has its own `.gitignore`
/// can still use DirSnap soundly — any edit to that `.gitignore` changes `child_sig` and invalidates
/// every descendant snapshot automatically.
pub fn mix_dir_local_ignores_sig(
    c: &FragmentCache,
    parent_sig: usize,
    dir_path: &[u8],
    dots: walker::DirMeta,
) -> (bool, usize) {
    if !c.dir_snap_ok {
        return (false, 0);
    }
    // A nested `.git` repository boundary changes ignore repo scoping; stay live below it.
    if dots.local_git.is_some() {
        return (false, 0);
    }
    let mut sig = (parent_sig ^ 0x9e3779b97f4a7c15).wrapping_mul(FIB_HASH);
    if dots.has_gitignore && !mix_ignore_in_dir(&mut sig, dir_path, b".gitignore", c.before) {
        return (false, 0);
    }
    if dots.has_ignore && !mix_ignore_in_dir(&mut sig, dir_path, b".ignore", c.before) {
        return (false, 0);
    }
    if dots.has_rgignore && !mix_ignore_in_dir(&mut sig, dir_path, b".rgignore", c.before) {
        return (false, 0);
    }
    (true, sig)
}

/// Mixes a path's live `(dev, ino, mtime_ns, ctime_ns, size)` into `sig`. Returns `false` if the
/// file exists and was modified/changed within the racy current-second window (`>= before`).
pub fn mix_ignore_file_stat(sig: &mut usize, path: &[u8], before: usize) -> bool {
    *sig = (*sig ^ 0x517cc1b727220a95).wrapping_mul(FIB_HASH);
    match stat_at_bytes(path, 0) {
        Err(err) => err.code == os::ENOENT || err.code == os::ENOTDIR,
        Ok(st) => {
            let Some(m) = stamp(sys::stat_mtime(st)) else {
                return false;
            };
            let Some(ch) = stamp(sys::stat_ctime(st)) else {
                return false;
            };
            if m >= before || ch >= before {
                return false;
            }
            *sig = (*sig ^ sys::stat_dev(st)).wrapping_mul(FIB_HASH);
            *sig = (*sig ^ sys::stat_ino(st)).wrapping_mul(FIB_HASH);
            *sig = (*sig ^ m).wrapping_mul(FIB_HASH);
            *sig = (*sig ^ ch).wrapping_mul(FIB_HASH);
            *sig = (*sig ^ sys::stat_size(st) as usize).wrapping_mul(FIB_HASH);
            true
        }
    }
}

pub fn mix_ignore_in_dir(sig: &mut usize, dir_path: &[u8], name: &[u8], before: usize) -> bool {
    let mut p = Vec::with_capacity(dir_path.len() + 1 + name.len());
    p.extend_from_slice(dir_path);
    if !dir_path.is_empty() && dir_path[dir_path.len() - 1] != b'/' {
        p.push(b'/');
    }
    p.extend_from_slice(name);
    mix_ignore_file_stat(sig, &p[..], before)
}

/// Stamps what the walker reads for `<dir>/.git`: its kind (absent, directory, pointer file), so a
/// new or removed repository boundary invalidates, and through `walk.git_exclude_path` the exact
/// exclude file it loads; a linked worktree's pointer file leads to the shared `commondir` exclude,
/// and the pointer itself is stamped so a retargeted worktree invalidates too.
pub fn mix_git_dir(sig: &mut usize, dir: &[u8], before: usize) -> bool {
    let git = walker::join_path_bytes(dir, b".git");
    let kind = match stat_at_bytes(&git[..], 0) {
        Err(err) => {
            if err.code != os::ENOENT && err.code != os::ENOTDIR {
                return false;
            }
            *sig = (*sig ^ 0x6a09e667f3bcc908).wrapping_mul(FIB_HASH);
            return true;
        }
        Ok(st) => {
            let fmt = sys::stat_mode(st) & 0xf000;
            if fmt == 0x4000 {
                sys::FileKind::Dir
            } else if fmt == 0x8000 {
                sys::FileKind::File
            } else {
                sys::FileKind::Other
            }
        }
    };
    let tag: usize = if matches!(kind, sys::FileKind::Dir) {
        1
    } else if matches!(kind, sys::FileKind::File) {
        2
    } else {
        3
    };
    *sig = (*sig ^ 0xbb67ae8584caa73b ^ tag).wrapping_mul(FIB_HASH);
    if matches!(kind, sys::FileKind::File) && !mix_ignore_file_stat(sig, &git[..], before) {
        return false;
    }
    match walker::git_exclude_path(dir, kind) {
        Some(excl) => {
            *sig = hash::xxh64(&excl[..], *sig);
            mix_ignore_file_stat(sig, &excl[..], before)
        }
        None => true,
    }
}

/// Stamps one directory's ignore files: `.gitignore`, `.ignore`, `.rgignore`, and its `.git`.
pub fn mix_dir_ignore_files(sig: &mut usize, dir: &[u8], before: usize) -> bool {
    mix_ignore_in_dir(sig, dir, b".gitignore", before)
        && mix_ignore_in_dir(sig, dir, b".ignore", before)
        && mix_ignore_in_dir(sig, dir, b".rgignore", before)
        && mix_git_dir(sig, dir, before)
}

/// The absolute, canonical directory the DirSnap ancestor walk starts from, matching the walker's
/// own root canonicalization: a relative root (`.` for `bgrep foo`, or `sub`) is joined to `cwd`
/// first, because a lexical parent walk of a relative path stops at its first component and would
/// never stamp the parent `.gitignore` / `.git/info/exclude` the walker does load. `None` (no
/// DirSnap) when no absolute anchor can be established.
pub fn dir_sig_anchor(root_path: &[u8], cwd: &[u8]) -> Option<Vec<u8>> {
    let joined = if path_is_abs_bytes(root_path) {
        path_bytes(root_path)
    } else {
        if !path_is_abs_bytes(cwd) {
            return None;
        }
        let mut j = Vec::with_capacity(cwd.len() + 1 + root_path.len());
        j.extend_from_slice(cwd);
        if cwd[cwd.len() - 1] != b'/' {
            j.push(b'/');
        }
        j.extend_from_slice(root_path);
        j
    };
    // A non-UTF-8 path cannot be canonicalized like the walker's own root (a symlinked UTF-8
    // prefix would stamp the wrong ancestors), so only DirSnap stays off; file fragments still work.
    if !std::str::from_utf8(&joined[..]).is_ok() {
        return None;
    }
    (|| -> Result<Option<Vec<u8>>, sys::IoError> {
        Ok(Some(path_bytes(
            sys::Fs::resolve(&path_lossy(&joined[..]))?.as_bytes(),
        )))
    })()
    .unwrap_or(None)
}

/// Computes a soundness signature covering all walk/ignore options and the live stat of every root,
/// ancestor, and global ignore file. Any change to flags or ignore files invalidates DirSnap.
pub fn compute_dir_filter_sig(opts: &Options, root_path: &[u8], before: usize) -> (bool, usize) {
    let cwd = if path_is_abs_bytes(root_path) {
        Vec::new()
    } else {
        match cwd_path_bytes() {
            Some(c) => c,
            None => {
                return (false, 0);
            }
        }
    };
    compute_dir_filter_sig_at(opts, root_path, &cwd[..], before)
}

/// `compute_dir_filter_sig` with the working directory a relative `root_path` resolves against.
pub fn compute_dir_filter_sig_at(
    opts: &Options,
    root_path: &[u8],
    cwd: &[u8],
    before: usize,
) -> (bool, usize) {
    if opts.follow
        || opts.one_file_system
        || !opts.ignore_files.is_empty()
        || !opts.raw_ignore_files.is_empty()
        || !opts.globs.is_empty()
        || opts.types.has_inc
        || opts.types.has_exc
        || opts.max_depth.is_some()
        || opts.max_filesize.is_some()
    {
        return (false, 0);
    }
    let flags = (if opts.hidden { 1 } else { 0 })
        | (if opts.no_ignore { 2 } else { 0 })
        | (if opts.no_ignore_vcs { 4 } else { 0 })
        | (if opts.no_ignore_dot { 8 } else { 0 })
        | (if opts.no_ignore_global { 16 } else { 0 })
        | (if opts.no_ignore_exclude { 32 } else { 0 })
        | (if opts.no_ignore_files { 64 } else { 0 })
        | (if opts.no_ignore_parent { 128 } else { 0 })
        | (if opts.no_require_git { 256 } else { 0 })
        | (if opts.ignore_file_case_insensitive {
            512
        } else {
            0
        });
    let mut sig = (MAGIC_V2 ^ flags).wrapping_mul(FIB_HASH);
    if opts.no_ignore {
        return (true, sig);
    }
    let Some(anchor) = dir_sig_anchor(root_path, cwd) else {
        return (false, 0);
    };
    if !mix_dir_ignore_files(&mut sig, &anchor[..], before) {
        return (false, 0);
    }
    // Every ancestor up to `/`. Under `--no-ignore-parent` their rules are not read, but an
    // ancestor `.git` still decides whether the root is inside a repository, so its kind stays in.
    let mut cur = anchor;
    for _step in 0..256usize {
        match parent_path_bytes(&cur[..]) {
            None => {
                break;
            }
            Some(p) => {
                if p.is_empty() || p[..] == cur[..] {
                    break;
                }
                cur = p;
                let ok = if opts.no_ignore_parent {
                    mix_git_dir(&mut sig, &cur[..], before)
                } else {
                    mix_dir_ignore_files(&mut sig, &cur[..], before)
                };
                if !ok {
                    return (false, 0);
                }
            }
        }
    }
    // The global gitignore the walker loads (`core.excludesFile` first, see
    // `walk.resolve_global_ignore_env`), keyed by path so a config edit that retargets it also
    // invalidates, plus `~/.gitconfig` itself.
    if !opts.no_ignore_global {
        let home = sys::Env::var("HOME").unwrap_or_default();
        if !home.is_empty() && !mix_ignore_in_dir(&mut sig, home.as_bytes(), b".gitconfig", before)
        {
            return (false, 0);
        }
        if let Some(g) = walker::resolve_global_ignore_env() {
            sig = hash::xxh64(&g, sig);
            if !mix_ignore_file_stat(&mut sig, &g, before) {
                return (false, 0);
            }
        }
    }
    (true, sig)
}

pub fn resolve_plan_slots(c: &mut FragmentCache) {
    let n = c.plan.count as usize;
    let mut pinned_mask: u16 = 0;
    for i in 0..n {
        let d = c.plan.reqs[i].desc;
        let mut found: u8 = 255;
        for s in 0..c.active_slot_count as usize {
            if c.active_descs[s] == d {
                found = s as u8;
                pinned_mask |= 1 << s as u16;
                break;
            }
        }
        c.plan.reqs[i].slot = found;
    }
    let mut next_victim: usize = 0;
    for i in 0..n {
        if c.plan.reqs[i].slot != 255 {
            continue;
        }
        let d = c.plan.reqs[i].desc;
        let mut dup: u8 = 255;
        for s in 0..c.active_slot_count as usize {
            if c.active_descs[s] == d {
                dup = s as u8;
                break;
            }
        }
        if dup != 255 {
            c.plan.reqs[i].slot = dup;
            continue;
        }
        if c.active_slot_count < FRAG_MAX_SLOTS as u32 {
            let s = c.active_slot_count as usize;
            c.active_descs[s] = d;
            c.active_slot_count += 1;
            pinned_mask |= 1 << s as u16;
            c.plan.reqs[i].slot = s as u8;
        } else {
            while next_victim < FRAG_MAX_SLOTS && (pinned_mask & (1 << next_victim as u16)) != 0 {
                next_victim += 1;
            }
            let s: usize = if next_victim < FRAG_MAX_SLOTS {
                next_victim
            } else {
                0
            };
            c.active_descs[s] = d;
            c.evicted_mask |= 1 << s as u16;
            pinned_mask |= 1 << s as u16;
            c.plan.reqs[i].slot = s as u8;
            next_victim = s + 1;
        }
    }
}

/// Zero-copy maps the cache generation read-only via `std.os.mmap_ro_fd` and validates its header,
/// bounds, footer, and optional DirSnap header in O(1) time.
pub fn load_generation_mmap(c: &mut FragmentCache) -> Result<ReadMap, os::Errno> {
    let fd = os::open(&c.path, os::O_RDONLY | os::O_NONBLOCK | os::o_nofollow(), 0)?;

    let st = fd.fstat()?;
    let len = sys::stat_size(st);
    let max_len = (HEADER_V2
        + MAX_ROWS_V2 * 8
        + MAX_ROWS_V2 * ROW_V2
        + MAX_DIR_BLOB_V2
        + MAX_DIRS_V2 * 8
        + FOOTER_V2) as i64;
    if (sys::stat_mode(st) & 0xf000) != 0x8000
        || len < (HEADER_V2 + FOOTER_V2) as i64
        || len > max_len
    {
        return Ok(ReadMap::empty());
    }
    let n = len as usize;
    let map = os::mmap_ro_fd(fd.borrow(), n)?;
    let mut ok = false;
    {
        let bytes = map.view_of();
        if bytes.len() == n
            && load_u64_le(bytes, 0) == MAGIC_V2
            && load_u64_le(bytes, 8) == c.root.dev
            && load_u64_le(bytes, 16) == c.root.ino
            && load_u64_le(bytes, 88) == hash::xxh64(&bytes[..88], MAGIC_V2)
        {
            let header_before = load_u64_le(bytes, 24);
            let row_count = load_u32_le(bytes, 32) as usize;
            let table_len = load_u32_le(bytes, 36) as usize;
            let slot_count = load_u32_le(bytes, 40);
            let dir_off = load_u64_le(bytes, 80);
            let rows_off = HEADER_V2 + table_len * 4;
            let rows_end = rows_off + row_count * ROW_V2;
            if row_count <= MAX_ROWS_V2
                && slot_count <= FRAG_MAX_SLOTS as u32
                && table_len > 0
                && (table_len & (table_len - 1)) == 0
                && rows_end <= n - FOOTER_V2
                && dir_off >= rows_end
                && dir_off <= n - FOOTER_V2
                && load_u64_le(bytes, n - FOOTER_V2) == (MAGIC_V2 ^ row_count ^ dir_off)
                && let Some(written) = stamp(sys::stat_mtime(st))
            {
                c.written = written;
                c.header_before = header_before;
                c.row_count = row_count;
                c.table_len = table_len;
                c.table_mask = table_len - 1;
                c.rows_off = rows_off;
                c.dir_section_off = dir_off;
                c.active_slot_count = slot_count;
                for s in 0..slot_count as usize {
                    c.active_descs[s] = load_u32_le(bytes, 48 + s * 4);
                }
                c.has_loaded = true;
                ok = true;
                // Validate optional DirSnap section if present and filter signature matches.
                let dir_avail = (n - FOOTER_V2) - dir_off;
                if c.dir_snap_ok
                    && dir_avail >= DIR_HEADER
                    && load_u32_le(bytes, dir_off) == DIR_MAGIC
                    && load_u64_le(bytes, dir_off + 16) == c.dir_filter_sig
                    && load_u64_le(bytes, dir_off + 24)
                        == hash::xxh64(&bytes[dir_off..dir_off + 24], MAGIC_V2)
                {
                    let dc = load_u32_le(bytes, dir_off + 4) as usize;
                    let dtl = load_u32_le(bytes, dir_off + 8) as usize;
                    let dblob = dir_off + DIR_HEADER + dtl * 4;
                    if dc <= MAX_DIRS_V2
                        && dtl > 0
                        && (dtl & (dtl - 1)) == 0
                        && dblob <= n - FOOTER_V2
                    {
                        c.dir_count = dc;
                        c.dir_table_len = dtl;
                        c.dir_table_mask = dtl - 1;
                        c.dir_blob_off = dblob;
                        c.dir_blob_end = n - FOOTER_V2;
                        c.dir_has_loaded = true;
                    }
                }
            }
        }
    }
    if !ok {
        let _closed = (|| -> Result<bool, os::Errno> {
            drop(map);
            Ok(true)
        })()
        .unwrap_or(false);
        return Ok(ReadMap::empty());
    }
    Ok(map)
}

pub fn open_fragments(opts: &Options, e: &Engine) -> (Option<FragmentCache>, ReadMap) {
    if sys::Env::var("HGREP_NO_CACHE") == Some("1".to_string()) {
        return (None, ReadMap::empty());
    }
    // Opt-in, as the README promises: `--cache` or `BGREP_CACHE=1`; the default does no cache I/O.
    let enabled = opts
        .cache
        .unwrap_or(sys::Env::var("HGREP_CACHE") == Some("1".to_string()));
    if !enabled
        || os::target_os() >= 2
        || opts.roots.len() != 1
        || opts.search_zip
        || opts.text
        || opts.binary
        || opts.invert
        || opts.passthru
        || opts.include_zero
        || opts.null_data
        || opts.multiline
        || opts.json
        || opts.stats
        || opts.crlf
        || opts.is_sorted()
        || !matches!(opts.encoding, Encoding::Auto)
        || opts.follow
        || matches!(opts.mode, Mode::Files)
        || matches!(opts.mode, Mode::FilesWithoutMatch)
        || is_early_stream(opts, file_shape(opts))
    {
        return (None, ReadMap::empty());
    }
    let Some(plan) = fragment_plan_opts(e, query_no_unicode(opts)) else {
        return (None, ReadMap::empty());
    };
    let Some(dir) = cache_dir() else {
        return (None, ReadMap::empty());
    };
    let root_path = &opts.roots[0][..];
    let Some(st) = stat_at_bytes(root_path, 0).ok() else {
        return (None, ReadMap::empty());
    };
    if (sys::stat_mode(st) & 0xf000) != 0x4000 {
        return (None, ReadMap::empty());
    }
    let root = DevIno {
        dev: sys::stat_dev(st),
        ino: sys::stat_ino(st),
    };
    let path = format!("{dir}/fragments-{}-{}.v2.bin", root.dev, root.ino);
    let now = time::wall_ns();
    if now <= 0 {
        return (None, ReadMap::empty());
    }
    let before = now as usize / 1_000_000_000 * 1_000_000_000;
    let (dir_snap_ok, dir_filter_sig) = compute_dir_filter_sig(opts, root_path, before);
    let mut cache = FragmentCache {
        path,
        root,
        plan,
        before,
        written: 0,
        header_before: 0,
        row_count: 0,
        table_len: 0,
        table_mask: 0,
        rows_off: 0,
        dir_section_off: 0,
        dir_snap_ok,
        dir_filter_sig,
        dir_has_loaded: false,
        dir_count: 0,
        dir_table_len: 0,
        dir_table_mask: 0,
        dir_blob_off: 0,
        dir_blob_end: 0,
        active_slot_count: 0,
        active_descs: [0; 8],
        evicted_mask: 0,
        has_loaded: false,
    };
    let map = match load_generation_mmap(&mut cache) {
        Ok(v) => v,
        Err(os::Errno { .. }) => ReadMap::empty(),
    };
    // A root with no usable generation is about to get a new file: bound the directory first.
    if !cache.has_loaded {
        prune_cache_dir(&dir, &cache.path);
    }
    resolve_plan_slots(&mut cache);
    (Some(cache), map)
}
