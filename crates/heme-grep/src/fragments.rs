//! `apps/bgrep/fragments.blood`.
use crate::*;

pub const FRAG_MAX_SLOTS: u64 = 8;

pub const FRAG_DESC_FOLD: u32 = 0x0001_0000;

#[derive(Clone, Copy, Debug)]
pub struct TrigramReq {
pub desc: u32,
pub bit: u32,
pub slot: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct FragmentPlan {
pub is_and: bool,
pub count: u8,
pub reqs: [TrigramReq; 8],
}

#[inline]
pub(crate) fn lower_ascii_u8(b: u8) -> u8 {
if b >= b'A' && b <= b'Z' {
b + 32
} else {
b
}
}

#[inline]
pub(crate) fn is_uni_fold_risk_byte(b: u8) -> bool {
b == b's' || b == b'S' || b == b'k' || b == b'K' || b >= 128
}

#[inline]
pub(crate) fn follower_bit32(last: u8) -> u32 {
1u32 << (((last as u64).wrapping_mul(2654435761) >> 27) & 31) as u32
}

#[inline]
pub(crate) fn trigram_desc(b0: u8, b1: u8, fold: bool) -> u32 {
if fold {
lower_ascii_u8(b0) as u32 | ((lower_ascii_u8(b1) as u32) << 8) | FRAG_DESC_FOLD
} else {
b0 as u32 | ((b1 as u32) << 8)
}
}

#[inline]
pub(crate) fn byte_freq_cost(b: u8, fold: bool) -> u64 {
if fold && b.is_ascii_alphabetic() {
let lo: u64 = lower_ascii_u8(b) as u64;
heme_regex::BYTE_FREQ[lo as usize] as u64 + heme_regex::BYTE_FREQ[(lo - 32) as usize] as u64
} else {
heme_regex::BYTE_FREQ[b as u64 as usize] as u64
}
}

#[inline]
pub(crate) fn trigram_cost(lit: &[u8], pos: u64, fold: bool) -> u64 {
let c0: u64 = byte_freq_cost(lit[pos as usize], fold);
let c1: u64 = byte_freq_cost(lit[(pos + 1) as usize], fold);
let c2: u64 = byte_freq_cost(lit[(pos + 2) as usize], fold);
(c0 + c1) * 2 + c2
}

pub(crate) fn make_trigram_req(lit: &[u8], pos: u64, fold: bool) -> TrigramReq {
let desc: u32 = trigram_desc(lit[pos as usize], lit[(pos + 1) as usize], fold);
let last: u8 = if fold {
lower_ascii_u8(lit[(pos + 2) as usize])
} else {
lit[(pos + 2) as usize]
};
TrigramReq { desc, bit: follower_bit32(last), slot: 255 }
}

pub(crate) fn best_trigram_pos(lit: &[u8], fold: bool) -> u64 {
let mut best: u64 = 0;
let mut best_cost: u64 = trigram_cost(lit, 0, fold);
for pos in 1..(lit.len() as u64 - 2) {
let cost: u64 = trigram_cost(lit, pos, fold);
if cost < best_cost {
best = pos;
best_cost = cost;
}
}
best
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FragFold {
Exact,
AsciiFold,
UniFold,
}

pub(crate) fn safe_lit_span(lit: &[u8], mode: FragFold) -> (u64, u64) {
let mut best_s: u64 = 0;
let mut best_e: u64 = 0;
let mut cur_s: u64 = 0;
for i in 0..lit.len() as u64 {
let b: u8 = lit[i as usize];
let bad: bool = match mode {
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
if lit.len() as u64 - cur_s > best_e - best_s {
best_s = cur_s;
best_e = lit.len() as u64;
}
(best_s, best_e)
}

pub(crate) fn empty_req() -> TrigramReq {
TrigramReq { desc: 0, bit: 0, slot: 255 }
}

pub(crate) fn plan_single_literal(lit: &[u8], mode: FragFold) -> Option<FragmentPlan> {
let fold: bool = !matches!(mode, FragFold::Exact);
let (s, e) = safe_lit_span(lit, mode);
if e - s < 3 {
return None;
}
let sub = &lit[s as usize..e as usize];
let p1: u64 = best_trigram_pos(sub, fold);
let r1: TrigramReq = make_trigram_req(sub, p1, fold);
let mut reqs: [TrigramReq; 8] = [empty_req(); 8];
reqs[0] = r1;
let mut count: u8 = 1;
if sub.len() >= 5 || (fold && sub.len() >= 4) {
let mut p2: u64 = sub.len() as u64;
let mut p2_cost: u64 = u64::MAX;
for pos in 0..(sub.len() as u64 - 2) {
if pos == p1 {
continue;
}
let d: u32 = trigram_desc(sub[pos as usize], sub[(pos + 1) as usize], fold);
if d == r1.desc {
continue;
}
let overlap_pen: u64 = if (pos > p1 && pos - p1 < 2) || (p1 > pos && p1 - pos < 2) {
500
} else {
0
};
let cost: u64 = trigram_cost(sub, pos, fold) + overlap_pen;
if cost < p2_cost {
p2 = pos;
p2_cost = cost;
}
}
if p2 < sub.len() as u64 {
reqs[1] = make_trigram_req(sub, p2, fold);
count = 2;
}
}
Some(FragmentPlan { is_and: true, count, reqs })
}

pub(crate) fn plan_choices(arms: &Vec<Vec<u8>>, mode: FragFold) -> Option<FragmentPlan> {
let fold: bool = !matches!(mode, FragFold::Exact);
let n: u64 = arms.len() as u64;
if n == 0 || n > FRAG_MAX_SLOTS {
return None;
}
if n == 1 {
return plan_single_literal(&arms[0], mode);
}
let mut reqs: [TrigramReq; 8] = [empty_req(); 8];
let mut count: u64 = 0;
for i in 0..n {
let arm = &arms[i as usize];
let (s, e) = safe_lit_span(arm, mode);
if e - s < 3 {
return None;
}
let sub = &arm[s as usize..e as usize];
let pos: u64 = best_trigram_pos(sub, fold);
let r: TrigramReq = make_trigram_req(sub, pos, fold);
let merged: bool = 'find_5: { for j in 0..count {
if reqs[j as usize].desc == r.desc {
reqs[j as usize].bit = reqs[j as usize].bit | r.bit;
break 'find_5 true;
}
}
false
 };
if !merged {
reqs[count as usize] = r;
count += 1;
}
}
if count == 0 {
return None;
}
Some(FragmentPlan { is_and: count == 1, count: count as u8, reqs })
}

pub fn fragment_plan_opts(e: &Engine, no_unicode: bool) -> Option<FragmentPlan> {
match e {
Engine::Literal { needle, fold, .. } => {
let mode: FragFold = if !*fold {
FragFold::Exact
} else if no_unicode {
FragFold::AsciiFold
} else {
FragFold::UniFold
};
plan_single_literal(needle, mode)
},
Engine::Literals { plan, has_empty, .. } => if *has_empty {
None
} else {
let mode: FragFold = if !plan.fold {
FragFold::Exact
} else if no_unicode {
FragFold::AsciiFold
} else {
FragFold::UniFold
};
plan_choices(&plan.needles, mode)
},
Engine::Regex { req_lits, req_fold, .. } => plan_choices(req_lits, if *req_fold {
FragFold::AsciiFold
} else {
FragFold::Exact
}),
Engine::Pcre { .. } => None,
}
}

pub fn partition_bits32(data: &[u8], desc: u32) -> u32 {
if data.len() < 3 {
return 0;
}
let fold: bool = (desc & FRAG_DESC_FOLD) != 0;
let a: u8 = (desc & 255) as u8;
let b: u8 = ((desc >> 8) & 255) as u8;
let mut bits: u32 = 0;
let mut i: u64 = 0;
if !fold {
while i + 66 <= data.len() as u64 {
let mut starts: u64 = rt::bytes::mask64(data, i, a) & rt::bytes::mask64(data, i + 1, b);
while starts != 0 {
bits |= follower_bit32(data[(i + 2 + starts.trailing_zeros() as u64) as usize]);
starts &= starts - 1;
}
i += 64;
}
while i + 2 < data.len() as u64 {
let at: u64 = rt::bytes::find_byte(data, i, data.len() as u64 - 2, a);
if at + 2 >= data.len() as u64 {
break;
}
if data[(at + 1) as usize] == b {
bits |= follower_bit32(data[(at + 2) as usize]);
}
i = at + 1;
}
} else {
let ma: u8 = if a >= 97 && a <= 122 {
32
} else {
0
};
let mb: u8 = if b >= b'a' && b <= b'z' {
32
} else {
0
};
while i + 66 <= data.len() as u64 {
let mut starts: u64 = mask64_fold(data, i, a, ma) & mask64_fold(data, i + 1, b, mb);
while starts != 0 {
bits |= follower_bit32(lower_ascii_u8(data[(i + 2 + starts.trailing_zeros() as u64) as usize]));
starts &= starts - 1;
}
i += 64;
}
while i + 2 < data.len() as u64 {
if (data[i as usize] | ma) == a && (data[(i + 1) as usize] | mb) == b {
bits |= follower_bit32(lower_ascii_u8(data[(i + 2) as usize]));
}
i += 1;
}
}
bits
}

// ============================================================================
// TFRGBGC2 + DSN4 binary format, zero-copy mmap load & DirSnap
// ============================================================================
pub(crate) const HEADER_V2: u64 = 96;

pub(crate) const ROW_V2: u64 = 64;

pub(crate) const FOOTER_V2: u64 = 8;

pub(crate) const MAX_ROWS_V2: u64 = 1_000_000;

pub(crate) const BINARY_ROW: u32 = 0x8000_0000;

pub(crate) const MAGIC_V2: u64 = 0x3243474247524654;

pub(crate) const FIB_HASH: u64 = 0x9e3779b97f4a7c15;

pub(crate) const DIR_MAGIC: u32 = 0x344E5344;

pub(crate) const DIR_HEADER: u64 = 32;

pub(crate) const DIR_REC_HDR: u64 = 48;

pub(crate) const MAX_DIRS_V2: u64 = 250_000;

pub(crate) const MAX_DIR_BLOB_V2: u64 = 32_000_000;

#[derive(Clone, Copy, Debug)]
pub struct FragmentKey {
pub ino: u64,
pub modified: u64,
pub changed: u64,
pub size: u32,
}

#[derive(Clone, Debug)]
pub struct FragmentCache {
pub path: Str,
pub root: FileId,
pub plan: FragmentPlan,
pub before: u64,
pub written: u64,
pub header_before: u64,
pub row_count: u64,
pub table_len: u64,
pub table_mask: u64,
pub rows_off: u64,
pub dir_section_off: u64,
pub dir_snap_ok: bool,
pub dir_filter_sig: u64,
pub dir_has_loaded: bool,
pub dir_count: u64,
pub dir_table_len: u64,
pub dir_table_mask: u64,
pub dir_blob_off: u64,
pub dir_blob_end: u64,
pub active_slot_count: u32,
pub active_descs: [u32; 8],
pub evicted_mask: u16,
pub has_loaded: bool,
}

#[derive(Debug)]
pub struct FragmentLog {
/// Only newly learned or updated 64-byte file rows (empty on clean cache hits).
pub rows: Bytes,
/// Only newly learned or updated DirSnap records (empty on clean DirSnap hits).
pub dir_rows: Bytes,
pub dirty: bool,
}

pub(crate) fn stamp(ts: Timespec) -> Option<u64> {
if ts.sec < 0 || ts.sec > 18_446_744_072 || ts.nsec < 0 || ts.nsec >= 1_000_000_000 {
return None;
}
Some(ts.sec as u64 * 1_000_000_000 + ts.nsec as u64)
}

/// Accepts only a present 64-bit `FileId` for the v2 fragment cache filename and header.
pub(crate) fn fragment_root_id(id: Option<FileId>) -> Option<FileId> {
let Some(root) = id else {
return None;
};
if root.high != 0 {
return None;
}
Some(root)
}

pub fn fragment_key(c: &FragmentCache, st: CStat) -> Option<FragmentKey> {
let size = rt::sys::stat_size(st);
let ino = rt::sys::stat_ino(st);
if size <= 0 || size >= BINARY_ROW as i64 || ino == 0 || rt::sys::stat_dev(st) != c.root.dev || (rt::sys::stat_mode(st) & 0xf000) != 0x8000 {
return None;
}
let modified = stamp(rt::sys::stat_mtime(st))?;
let changed = stamp(rt::sys::stat_ctime(st))?;
if modified >= c.before || changed >= c.before {
return None;
}
Some(FragmentKey { ino, modified, changed, size: size as u32 })
}

pub(crate) fn cache_dir() -> Option<Str> {
let flavor = rt::path::host_flavor();
let custom = crate::own_var("CACHE_DIR").unwrap_or_default();
if rt::path::is_abs_in(flavor, &custom) {
return Some(custom);
}
let xdg = rt::sys::env::var("XDG_CACHE_HOME").unwrap_or_default();
if rt::path::is_abs_in(flavor, &xdg) {
return Some(rt::text(&[&xdg, &"/bgrep"]));
}
let home = rt::sys::env::var("HOME")?;
if !rt::path::is_abs_in(flavor, &home) {
return None;
}
Some(rt::text(&[&home, &"/.cache/bgrep"]))
}

#[inline]
pub(crate) fn slot_idx(ino: u64, mask: u64) -> u64 {
(ino.wrapping_mul(FIB_HASH) >> 16) & mask
}

#[inline]
pub(crate) fn compute_row_tag(ino: u64, modified: u64, changed: u64, size_flags: u32, valid_slots: u16, b0: u32, b1: u32, b2: u32, b3: u32, b4: u32, b5: u32, b6: u32, b7: u32) -> u16 {
let mut h: u64 = MAGIC_V2 ^ ino;
h = (h ^ modified).wrapping_mul(FIB_HASH);
h = (h ^ changed).wrapping_mul(FIB_HASH);
let f1: u64 = size_flags as u64 | ((valid_slots as u64) << 32);
h = (h ^ f1).wrapping_mul(FIB_HASH);
let w0: u64 = b0 as u64 | ((b1 as u64) << 32);
let w1: u64 = b2 as u64 | ((b3 as u64) << 32);
let w2: u64 = b4 as u64 | ((b5 as u64) << 32);
let w3: u64 = b6 as u64 | ((b7 as u64) << 32);
h = (h ^ w0).wrapping_mul(FIB_HASH);
h = (h ^ w1).wrapping_mul(FIB_HASH);
h = (h ^ w2).wrapping_mul(FIB_HASH);
h = (h ^ w3).wrapping_mul(FIB_HASH);
((h >> 48) ^ (h >> 32)) as u16
}

#[inline]
pub(crate) fn row_tag_ok(bytes: &[u8], p: u64) -> bool {
let ino: u64 = load_u64_le(bytes, p);
let m: u64 = load_u64_le(bytes, p + 8);
let c: u64 = load_u64_le(bytes, p + 16);
let sf: u32 = load_u32_le(bytes, p + 24);
let vt: u32 = load_u32_le(bytes, p + 28);
let vs: u16 = (vt & 0xFFFF) as u16;
let tag: u16 = (vt >> 16u32) as u16;
let expected: u16 = compute_row_tag(ino, m, c, sf, vs, load_u32_le(bytes, p + 32), load_u32_le(bytes, p + 36), load_u32_le(bytes, p + 40), load_u32_le(bytes, p + 44), load_u32_le(bytes, p + 48), load_u32_le(bytes, p + 52), load_u32_le(bytes, p + 56), load_u32_le(bytes, p + 60));
tag == expected
}

#[inline]
pub(crate) fn compute_dir_tag(ino: u64, mtime: u64, ctime: u64, dig_sig: u64, n_subs: u32, n_files: u32, names_len: u32, payload: &[u8]) -> u32 {
let mut h: u64 = (MAGIC_V2 ^ ino).wrapping_mul(FIB_HASH);
h = (h ^ mtime).wrapping_mul(FIB_HASH);
h = (h ^ ctime).wrapping_mul(FIB_HASH);
h = (h ^ dig_sig).wrapping_mul(FIB_HASH);
let meta: u64 = n_subs as u64 | ((n_files as u64) << 24) | ((names_len as u64) << 48);
h = (h ^ meta).wrapping_mul(FIB_HASH);
let ph: u64 = rt::hash::xxh64(payload, h);
((ph >> 32) ^ ph) as u32
}

/// Mixes a subdirectory's local ignore files (`.gitignore`, `.ignore`, `.rgignore`) into
/// `parent_sig` (returning `(false, 0)` when `dots.local_git` is set, since nested `.git`
/// boundaries stay live; root/ancestor `.git` exclude files are stamped separately via
/// `mix_dir_ignore_files`) so clean descendants under a subdirectory that has its own `.gitignore`
/// can still use DirSnap soundly — any edit to that `.gitignore` changes `child_sig` and invalidates
/// every descendant snapshot automatically.
pub fn mix_dir_local_ignores_sig(c: &FragmentCache, parent_sig: u64, dir_path: &[u8], dots: heme_walk::DirMeta) -> (bool, u64) {
if !c.dir_snap_ok {
return (false, 0);
}
// A nested `.git` repository boundary changes ignore repo scoping; stay live below it.
if matches!(dots.local_git, Some(_)) {
return (false, 0);
}
let mut sig: u64 = (parent_sig ^ 0x9e3779b97f4a7c15).wrapping_mul(FIB_HASH);
if dots.has_gitignore {
if !mix_ignore_in_dir(&mut sig, dir_path, b".gitignore", c.before) {
return (false, 0);
}
}
if dots.has_ignore {
if !mix_ignore_in_dir(&mut sig, dir_path, b".ignore", c.before) {
return (false, 0);
}
}
if dots.has_rgignore {
if !mix_ignore_in_dir(&mut sig, dir_path, b".rgignore", c.before) {
return (false, 0);
}
}
(true, sig)
}

/// Mixes a path's live `(dev, ino, mtime_ns, ctime_ns, size)` into `sig`. Returns `false` if the
/// file exists and was modified/changed within the racy current-second window (`>= before`).
pub(crate) fn mix_ignore_file_stat(sig: &mut u64, path: &[u8], before: u64) -> bool {
*sig = (*sig ^ 0x517cc1b727220a95).wrapping_mul(FIB_HASH);
match stat_at_bytes(path, 0) {
Err(err) => err.code == libc::ENOENT || err.code == libc::ENOTDIR,
Ok(st) => {
let Some(m) = stamp(rt::sys::stat_mtime(st)) else {
return false;
};
let Some(ch) = stamp(rt::sys::stat_ctime(st)) else {
return false;
};
if m >= before || ch >= before {
return false;
}
*sig = (*sig ^ rt::sys::stat_dev(st)).wrapping_mul(FIB_HASH);
*sig = (*sig ^ rt::sys::stat_ino(st)).wrapping_mul(FIB_HASH);
*sig = (*sig ^ m).wrapping_mul(FIB_HASH);
*sig = (*sig ^ ch).wrapping_mul(FIB_HASH);
*sig = (*sig ^ rt::sys::stat_size(st) as u64).wrapping_mul(FIB_HASH);
true
},
}
}

pub(crate) fn mix_ignore_in_dir(sig: &mut u64, dir_path: &[u8], name: &[u8], before: u64) -> bool {
let mut p = Bytes::with_capacity(dir_path.len() + 1 + name.len());
rt::push_bytes(&mut p, dir_path);
if !dir_path.is_empty() && dir_path[dir_path.len() - 1] != b'/' {
rt::push_byte(&mut p, b'/');
}
rt::push_bytes(&mut p, name);
mix_ignore_file_stat(sig, &p, before)
}

/// Stamps what the walker reads for `<dir>/.git`: its kind (absent, directory, pointer file), so a
/// new or removed repository boundary invalidates, and through [[walk.git_exclude_path]] the exact
/// exclude file it loads; a linked worktree's pointer file leads to the shared `commondir` exclude,
/// and the pointer itself is stamped so a retargeted worktree invalidates too.
pub(crate) fn mix_git_dir(sig: &mut u64, dir: &[u8], before: u64) -> bool {
let git: Bytes = heme_walk::join_path_bytes(dir, b".git");
let kind: FileKind = match stat_at_bytes(&git, 0) {
Err(err) => {
if err.code != libc::ENOENT && err.code != libc::ENOTDIR {
return false;
}
*sig = (*sig ^ 0x6a09e667f3bcc908).wrapping_mul(FIB_HASH);
return true;
},
Ok(st) => {
let fmt: u16 = rt::sys::stat_mode(st) & 0xf000;
if fmt == 0x4000 {
FileKind::Dir
} else if fmt == 0x8000 {
FileKind::File
} else {
FileKind::Other
}
},
};
let tag: u64 = if matches!(kind, FileKind::Dir) {
1
} else if matches!(kind, FileKind::File) {
2
} else {
3
};
*sig = (*sig ^ 0xbb67ae8584caa73b ^ tag).wrapping_mul(FIB_HASH);
if matches!(kind, FileKind::File) {
if !mix_ignore_file_stat(sig, &git, before) {
return false;
}
}
match heme_walk::git_exclude_path(dir, kind) {
Some(excl) => {
*sig = rt::hash::xxh64(&excl, *sig);
mix_ignore_file_stat(sig, &excl, before)
},
None => true,
}
}

/// Stamps one directory's ignore files: `.gitignore`, `.ignore`, `.rgignore`, and its `.git`.
pub(crate) fn mix_dir_ignore_files(sig: &mut u64, dir: &[u8], before: u64) -> bool {
mix_ignore_in_dir(sig, dir, b".gitignore", before) && mix_ignore_in_dir(sig, dir, b".ignore", before) && mix_ignore_in_dir(sig, dir, b".rgignore", before) && mix_git_dir(sig, dir, before)
}

/// The absolute, canonical directory the DirSnap ancestor walk starts from, matching the walker's
/// own root canonicalization: a relative root (`.` for `bgrep foo`, or `sub`) is joined to `cwd`
/// first, because a lexical parent walk of a relative path stops at its first component and would
/// never stamp the parent `.gitignore` / `.git/info/exclude` the walker does load. `None` (no
/// DirSnap) when no absolute anchor can be established.
pub(crate) fn dir_sig_anchor(root_path: &[u8], cwd: &[u8]) -> Option<Bytes> {
let joined: Bytes = if path_is_abs_bytes(root_path) {
path_bytes(root_path)
} else {
if !path_is_abs_bytes(cwd) {
return None;
}
let mut j: Bytes = Bytes::with_capacity(cwd.len() + 1 + root_path.len());
rt::push_bytes(&mut j, cwd);
if cwd[cwd.len() - 1] != b'/' {
rt::push_byte(&mut j, b'/');
}
rt::push_bytes(&mut j, root_path);
j
};
// A non-UTF-8 path cannot be canonicalized like the walker's own root (a symlinked UTF-8
// prefix would stamp the wrong ancestors), so only DirSnap stays off; file fragments still work.
if !rt::bytes::is_valid_utf8(&joined) {
return None;
}
match 'try_13: {
Ok(Some(path_bytes(match rt::sys::fs::resolve(&path_lossy(&joined)) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }.as_bytes())))
} { Ok(v) => v, Err(IoError { .. }) => None, }
}

/// Computes a soundness signature covering all walk/ignore options and the live stat of every root,
/// ancestor, and global ignore file. Any change to flags or ignore files invalidates DirSnap.
pub(crate) fn compute_dir_filter_sig(opts: &Options, root_path: &[u8], before: u64) -> (bool, u64) {
let cwd: Bytes = if path_is_abs_bytes(root_path) {
Bytes::new()
} else {
match cwd_path_bytes() {
Some(c) => c,
None => return (false, 0),
}
};
compute_dir_filter_sig_at(opts, root_path, &cwd, before)
}

/// [[compute_dir_filter_sig]] with the working directory a relative `root_path` resolves against.
pub(crate) fn compute_dir_filter_sig_at(opts: &Options, root_path: &[u8], cwd: &[u8], before: u64) -> (bool, u64) {
if opts.follow || opts.one_file_system || !opts.ignore_files.is_empty() || !opts.raw_ignore_files.is_empty() || !opts.globs.is_empty() || opts.types.has_inc || opts.types.has_exc || matches!(opts.max_depth, Some(_)) || matches!(opts.max_filesize, Some(_)) {
return (false, 0);
}
let flags: u64 = (if opts.hidden {
1
} else {
0
}) | (if opts.no_ignore {
2
} else {
0
}) | (if opts.no_ignore_vcs {
4
} else {
0
}) | (if opts.no_ignore_dot {
8
} else {
0
}) | (if opts.no_ignore_global {
16
} else {
0
}) | (if opts.no_ignore_exclude {
32
} else {
0
}) | (if opts.no_ignore_files {
64
} else {
0
}) | (if opts.no_ignore_parent {
128
} else {
0
}) | (if opts.no_require_git {
256
} else {
0
}) | (if opts.ignore_file_case_insensitive {
512
} else {
0
});
let mut sig: u64 = (MAGIC_V2 ^ flags).wrapping_mul(FIB_HASH);
if opts.no_ignore {
return (true, sig);
}
let Some(anchor) = dir_sig_anchor(root_path, cwd) else {
return (false, 0);
};
if !mix_dir_ignore_files(&mut sig, &anchor, before) {
return (false, 0);
}
// Every ancestor up to `/`. Under `--no-ignore-parent` their rules are not read, but an
// ancestor `.git` still decides whether the root is inside a repository, so its kind stays in.
let mut cur: Bytes = anchor;
for _step in 0u64..256 {
match parent_path_bytes(&cur) {
None => break,
Some(p) => {
if p.is_empty() || rt::bytes::eq(&p, &cur) {
break;
}
cur = p;
let ok: bool = if opts.no_ignore_parent {
mix_git_dir(&mut sig, &cur, before)
} else {
mix_dir_ignore_files(&mut sig, &cur, before)
};
if !ok {
return (false, 0);
}
},
}
}
// The global gitignore the walker loads (`core.excludesFile` first, see
// [[walk.resolve_global_ignore_env]]), keyed by path so a config edit that retargets it also
// invalidates, plus `~/.gitconfig` itself.
if !opts.no_ignore_global {
let home = rt::sys::env::var("HOME").unwrap_or_default();
if !home.is_empty() {
if !mix_ignore_in_dir(&mut sig, home.as_bytes(), b".gitconfig", before) {
return (false, 0);
}
}
if let Some(g) = heme_walk::resolve_global_ignore_env() {
sig = rt::hash::xxh64(g.as_bytes(), sig);
if !mix_ignore_file_stat(&mut sig, g.as_bytes(), before) {
return (false, 0);
}
}
}
(true, sig)
}

pub(crate) fn resolve_plan_slots(c: &mut FragmentCache) {
let n: u64 = c.plan.count as u64;
let mut pinned_mask: u16 = 0;
for i in 0..n {
let d: u32 = c.plan.reqs[i as usize].desc;
let mut found: u8 = 255;
for s in 0..c.active_slot_count as u64 {
if c.active_descs[s as usize] == d {
found = s as u8;
pinned_mask |= (1u16 << s as u16);
break;
}
}
c.plan.reqs[i as usize].slot = found;
}
let mut next_victim: u64 = 0;
for i in 0..n {
if c.plan.reqs[i as usize].slot != 255 {
continue;
}
let d: u32 = c.plan.reqs[i as usize].desc;
let mut dup: u8 = 255;
for s in 0..c.active_slot_count as u64 {
if c.active_descs[s as usize] == d {
dup = s as u8;
break;
}
}
if dup != 255 {
c.plan.reqs[i as usize].slot = dup;
continue;
}
if c.active_slot_count < FRAG_MAX_SLOTS as u32 {
let s: u64 = c.active_slot_count as u64;
c.active_descs[s as usize] = d;
c.active_slot_count += 1;
pinned_mask |= (1u16 << s as u16);
c.plan.reqs[i as usize].slot = s as u8;
} else {
while next_victim < FRAG_MAX_SLOTS && (pinned_mask & (1u16 << next_victim as u16)) != 0 {
next_victim += 1;
}
let s: u64 = if next_victim < FRAG_MAX_SLOTS {
next_victim
} else {
0
};
c.active_descs[s as usize] = d;
c.evicted_mask |= (1u16 << s as u16);
pinned_mask |= (1u16 << s as u16);
c.plan.reqs[i as usize].slot = s as u8;
next_victim = s + 1;
}
}
}

/// Zero-copy maps the cache generation read-only via `std.os.mmap_ro_fd` and validates its header,
/// bounds, footer, and optional DirSnap header in O(1) time.
pub(crate) fn load_generation_mmap(c: &mut FragmentCache) -> Result<ReadMap, Errno> {
let fd = rt::os::open(&c.path, rt::os::O_RDONLY | rt::os::O_NONBLOCK | rt::os::o_nofollow(), 0)?;
let end_20__ = 'defer_20: {
let st = match fd.fstat() { Ok(v) => v, Err(e) => break 'defer_20 Err(e) };
let len = rt::sys::stat_size(st);
let max_len: i64 = (HEADER_V2 + MAX_ROWS_V2 * 8 + MAX_ROWS_V2 * ROW_V2 + MAX_DIR_BLOB_V2 + MAX_DIRS_V2 * 8 + FOOTER_V2) as i64;
if (rt::sys::stat_mode(st) & 0xf000) != 0x8000 || len < (HEADER_V2 + FOOTER_V2) as i64 || len > max_len {
break 'defer_20 Ok(rt::ReadMap::empty());
}
let n: u64 = len as u64;
let map: ReadMap = match rt::os::mmap_ro_fd(fd, n) { Ok(v) => v, Err(e) => break 'defer_20 Err(e) };
let mut ok: bool = false;
{
let bytes = rt::ReadMap::view_of(&map);
if bytes.len() as u64 == n && load_u64_le(bytes, 0) == MAGIC_V2 && load_u64_le(bytes, 8) == c.root.dev && load_u64_le(bytes, 16) == c.root.low && load_u64_le(bytes, 88) == rt::hash::xxh64(&bytes[..88], MAGIC_V2) {
let header_before: u64 = load_u64_le(bytes, 24);
let row_count: u64 = load_u32_le(bytes, 32) as u64;
let table_len: u64 = load_u32_le(bytes, 36) as u64;
let slot_count: u32 = load_u32_le(bytes, 40);
let dir_off: u64 = load_u64_le(bytes, 80);
let rows_off: u64 = HEADER_V2 + table_len * 4;
let rows_end: u64 = rows_off + row_count * ROW_V2;
if row_count <= MAX_ROWS_V2 && slot_count <= FRAG_MAX_SLOTS as u32 && table_len > 0 && (table_len & (table_len - 1)) == 0 && rows_end <= n - FOOTER_V2 && dir_off >= rows_end && dir_off <= n - FOOTER_V2 && load_u64_le(bytes, n - FOOTER_V2) == (MAGIC_V2 ^ row_count ^ dir_off) {
if let Some(written) = stamp(rt::sys::stat_mtime(st)) {
c.written = written;
c.header_before = header_before;
c.row_count = row_count;
c.table_len = table_len;
c.table_mask = table_len - 1;
c.rows_off = rows_off;
c.dir_section_off = dir_off;
c.active_slot_count = slot_count;
for s in 0..slot_count as u64 {
c.active_descs[s as usize] = load_u32_le(bytes, 48 + s * 4);
}
c.has_loaded = true;
ok = true;
// Validate optional DirSnap section if present and filter signature matches.
let dir_avail: u64 = (n - FOOTER_V2) - dir_off;
if c.dir_snap_ok && dir_avail >= DIR_HEADER {
if load_u32_le(bytes, dir_off) == DIR_MAGIC && load_u64_le(bytes, dir_off + 16) == c.dir_filter_sig && load_u64_le(bytes, dir_off + 24) == rt::hash::xxh64(&bytes[dir_off as usize..(dir_off + 24) as usize], MAGIC_V2) {
let dc: u64 = load_u32_le(bytes, dir_off + 4) as u64;
let dtl: u64 = load_u32_le(bytes, dir_off + 8) as u64;
let dblob: u64 = dir_off + DIR_HEADER + dtl * 4;
if dc <= MAX_DIRS_V2 && dtl > 0 && (dtl & (dtl - 1)) == 0 && dblob <= n - FOOTER_V2 {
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
}
}
if !ok {
let _closed: bool = match 'try_22: {
match rt::ReadMap::close(map) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
break 'defer_20 Ok(rt::ReadMap::empty());
}
Ok(map)
};
rt::os::close_quiet(fd);
end_20__
}

pub fn open_fragments(opts: &Options, e: &Engine) -> (Option<FragmentCache>, ReadMap) {
if crate::own_var("NO_CACHE") == Some(Str::lit("1")) {
return (None, rt::ReadMap::empty());
}
// Opt-in, as the README promises: `--cache` or `BGREP_CACHE=1`; the default does no cache I/O.
let enabled: bool = opts.cache.unwrap_or_else(|| (crate::own_var("CACHE") == Some(Str::lit("1"))));
if !enabled || opts.roots.len() != 1 || opts.search_zip || opts.text || opts.binary || opts.invert || opts.passthru || opts.include_zero || opts.null_data || opts.multiline || opts.json || opts.stats || opts.crlf || opts.is_sorted() || !matches!(opts.encoding, Encoding::Auto) || opts.follow || matches!(opts.mode, Mode::Files) || matches!(opts.mode, Mode::FilesWithoutMatch) || is_early_stream(opts, file_shape(opts)) {
return (None, rt::ReadMap::empty());
}
let Some(plan) = fragment_plan_opts(e, query_no_unicode(opts)) else {
return (None, rt::ReadMap::empty());
};
let Some(dir) = cache_dir() else {
return (None, rt::ReadMap::empty());
};
let root_path = &opts.roots[0];
let Some(st) = stat_at_bytes(root_path, 0).ok() else {
return (None, rt::ReadMap::empty());
};
if (rt::sys::stat_mode(st) & 0xf000) != 0x4000 {
return (None, rt::ReadMap::empty());
}
let Some(root) = fragment_root_id(rt::sys::stat_meta(st).file_id()) else {
return (None, rt::ReadMap::empty());
};
let path = rt::text(&[&dir, &"/fragments-", &root.dev, &"-", &root.low, &".v2.bin"]);
let now = rt::time::wall_ns();
if now <= 0 {
return (None, rt::ReadMap::empty());
}
let before = now as u64 / 1_000_000_000 * 1_000_000_000;
let (dir_snap_ok, dir_filter_sig) = compute_dir_filter_sig(opts, root_path, before);
let mut cache = FragmentCache { path, root, plan, before, written: 0, header_before: 0, row_count: 0, table_len: 0, table_mask: 0, rows_off: 0, dir_section_off: 0, dir_snap_ok, dir_filter_sig, dir_has_loaded: false, dir_count: 0, dir_table_len: 0, dir_table_mask: 0, dir_blob_off: 0, dir_blob_end: 0, active_slot_count: 0, active_descs: [0u32; 8], evicted_mask: 0, has_loaded: false };
let map: ReadMap = match load_generation_mmap(&mut cache) { Ok(v) => v, Err(Errno { .. }) => rt::ReadMap::empty(), };
// A root with no usable generation is about to get a new file: bound the directory first.
if !cache.has_loaded {
prune_cache_dir(&dir, &cache.path);
}
resolve_plan_slots(&mut cache);
(Some(cache), map)
}
