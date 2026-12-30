//! `pkg/walk/walk/ancestor_cache.blood`.
use crate::*;

/// Whether a root-ignore load consults and populates the per-walk ancestor cache.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CacheMode {
Bypass,
Reuse,
}

/// How a directory wearing an ignore file's name (`EISDIR`) is handled when reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirIgnorePolicy {
Quiet,
Report,
}

/// Which portion of `AncestorCache` owns a budget charge and is evicted first on overflow.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CacheBucket {
Meta,
Files,
}

pub(crate) fn dir_ignore_policy(tool: ToolIgnore) -> DirIgnorePolicy {
if tool_quiet_dir(tool) {
DirIgnorePolicy::Quiet
} else {
DirIgnorePolicy::Report
}
}

/// Ceiling on total accounted ancestor-cache charges across all three maps (16 MiB), covering keys,
/// values, negative entries, and amortized per-entry `BTreeMap` overhead (not exact physical bytes
/// after allocator size-class rounding or high-water slab retention in non-empty maps).
pub(crate) const MAX_CACHED_ANCESTOR_BYTES: u64 = 16_777_216;

/// Amortized per-entry charge covering `OsPath`, `ReadFileRes`, and `BTreeMap` node/slot capacity,
/// including half-full 32-slot `BTreeNode` key buffers and doubled backing slabs.
pub(crate) const CACHED_ENTRY_OVERHEAD: u64 = 256;

/// Per-`Walk` cache of ancestor `.git` probes, resolved exclude paths, and ignore-file reads.
/// Invariant: `meta_bytes` equals the sum of charges in `git_kinds` and `git_excludes`,
/// `file_bytes` equals the sum of charges in `files`, and
/// `meta_bytes + file_bytes <= MAX_CACHED_ANCESTOR_BYTES`.
#[derive(Clone, Debug)]
pub(crate) struct AncestorCache {
pub(crate) dir_policy: DirIgnorePolicy,
pub(crate) git_kinds: AncestorMap<OsPath, Option<FileKind>>,
pub(crate) git_excludes: AncestorMap<OsPath, Option<OsPath>>,
pub(crate) files: AncestorMap<OsPath, ReadFileRes>,
pub(crate) meta_bytes: u64,
pub(crate) file_bytes: u64,
}

/// Creates an empty ancestor cache without allocating.
pub(crate) fn new_ancestor_cache() -> AncestorCache {
AncestorCache { dir_policy: DirIgnorePolicy::Quiet, git_kinds: AncestorMap::new(), git_excludes: AncestorMap::new(), files: AncestorMap::new(), meta_bytes: 0, file_bytes: 0 }
}

/// Drops cached ignore-file outcomes and releases backing buffers (`BTreeMap.clear` retains them).
pub(crate) fn clear_cached_files(cache: &mut AncestorCache) {
cache.files = AncestorMap::new();
cache.file_bytes = 0;
}

/// Drops cached `.git` probe and exclude-path metadata and releases backing buffers.
pub(crate) fn clear_cached_meta(cache: &mut AncestorCache) {
cache.git_kinds = AncestorMap::new();
cache.git_excludes = AncestorMap::new();
cache.meta_bytes = 0;
}

/// Overflow-safe byte charge for one entry in any of the three `AncestorCache` maps.
pub(crate) fn cached_entry_charge(key_len: u64, value_bytes: u64) -> u64 {
key_len.saturating_add(value_bytes).saturating_add(CACHED_ENTRY_OVERHEAD)
}

pub(crate) fn read_file_res_bytes(res: &ReadFileRes) -> u64 {
match res {
ReadFileRes::Ok(data) => data.len() as u64,
ReadFileRes::Skip | ReadFileRes::Err => 0,
}
}

pub(crate) fn exclude_path_bytes(excl: &Option<OsPath>) -> u64 {
match excl {
Some(p) => p.len(),
None => 0,
}
}

/// Reserves `charge` inside `MAX_CACHED_ANCESTOR_BYTES` across `meta_bytes + file_bytes`, clearing
/// `bucket` first and then the other bucket if still needed. Returns `false` without clearing when
/// `charge` alone exceeds `MAX_CACHED_ANCESTOR_BYTES`.
pub(crate) fn reserve_ancestor_budget(cache: &mut AncestorCache, bucket: CacheBucket, charge: u64) -> bool {
if charge > MAX_CACHED_ANCESTOR_BYTES {
return false;
}
let used = cache.meta_bytes.saturating_add(cache.file_bytes);
if charge > MAX_CACHED_ANCESTOR_BYTES.saturating_sub(used) {
match bucket {
CacheBucket::Files => {
clear_cached_files(cache);
if charge > MAX_CACHED_ANCESTOR_BYTES.saturating_sub(cache.meta_bytes) {
clear_cached_meta(cache);
}
},
CacheBucket::Meta => {
clear_cached_meta(cache);
if charge > MAX_CACHED_ANCESTOR_BYTES.saturating_sub(cache.file_bytes) {
clear_cached_files(cache);
}
},
}
}
match bucket {
CacheBucket::Files => {
cache.file_bytes += charge;
},
CacheBucket::Meta => {
cache.meta_bytes += charge;
},
}
true
}

/// Aligns cached file outcomes with the active `EISDIR` policy when reuse is enabled.
pub(crate) fn prepare_ancestor_cache(cache: &mut AncestorCache, mode: CacheMode, tool: ToolIgnore) {
if matches!(mode, CacheMode::Bypass) {
return;
}
let policy = dir_ignore_policy(tool);
if cache.dir_policy != policy {
clear_cached_files(cache);
cache.dir_policy = policy;
}
}

/// Inserts or replaces a `.git` probe result with a compacted key, enforcing the shared budget.
pub(crate) fn insert_cached_git_kind(cache: &mut AncestorCache, dir: &OsPath, kind: Option<FileKind>) {
let charge = cached_entry_charge(dir.len(), 0);
if matches!(cache.git_kinds.remove(dir), Some(_)) {
cache.meta_bytes = cache.meta_bytes.saturating_sub(charge);
}
if !reserve_ancestor_budget(cache, CacheBucket::Meta, charge) {
if cache.git_kinds.len() == 0 {
cache.git_kinds = AncestorMap::new();
}
return;
}
let compact_key = rt::OsPath::from_bytes(dir.view_of());
cache.git_kinds.insert(compact_key, kind);
}

/// Inserts or replaces a resolved `info/exclude` path with compacted key and value buffers,
/// enforcing the shared budget.
pub(crate) fn insert_cached_git_exclude(cache: &mut AncestorCache, dir: &OsPath, excl: &Option<OsPath>) {
let key_len = dir.len();
if let Some(old) = cache.git_excludes.remove(dir) {
let old_charge = cached_entry_charge(key_len, exclude_path_bytes(&old));
cache.meta_bytes = cache.meta_bytes.saturating_sub(old_charge);
}
let charge = cached_entry_charge(key_len, exclude_path_bytes(excl));
if !reserve_ancestor_budget(cache, CacheBucket::Meta, charge) {
if cache.git_excludes.len() == 0 {
cache.git_excludes = AncestorMap::new();
}
return;
}
let compact_key = rt::OsPath::from_bytes(dir.view_of());
let compact_excl: Option<OsPath> = match excl {
Some(p) => Some(rt::OsPath::from_bytes(p.view_of())),
None => None,
};
cache.git_excludes.insert(compact_key, compact_excl);
}

/// Finds ancestor directories carrying a `.git` entry in ascending (innermost-to-outermost) order,
/// memoizing positive and negative probes when `mode` is `.Reuse`. Isolating policies stop at the
/// innermost hit; `Always` collects every ancestor `.git` when ancestor excludes are enabled.
pub(crate) fn find_ancestor_git(cache: &mut AncestorCache, mode: CacheMode, ancestors: &[RawAncestor], local_git: Option<FileKind>, policy: GitIgnorePolicy, iopts: IgnoreOptions, mut stat_git: impl FnMut(&[u8]) -> Option<FileKind>) -> Vec<(u64, FileKind)> {
let mut out: Vec<(u64, FileKind)> = Vec::new();
if !should_probe_ancestor_git(local_git, policy, iopts) {
return out;
}
let isolate = isolates_nested_git(policy);
for i in 0..ancestors.len() as u64 {
let dir = &ancestors[i as usize].dir;
let found = match mode {
CacheMode::Bypass => stat_git(dir),
CacheMode::Reuse => {
let key = rt::OsPath::from_bytes(dir);
if let Some(hit) = cache.git_kinds.get_cloned(&key) {
hit
} else {
let probed = stat_git(dir);
insert_cached_git_kind(cache, &key, probed);
probed
}
},
};
if let Some(kind) = found {
out.push((i, kind));
if isolate {
break;
}
}
}
out
}

/// Compacts spare key and read-buffer capacity and inserts or replaces `res` in `cache.files`,
/// enforcing the shared `MAX_CACHED_ANCESTOR_BYTES` budget across all three maps.
pub(crate) fn insert_cached_ignore_file(cache: &mut AncestorCache, path: &OsPath, res: &ReadFileRes) {
let key_len = path.len();
if let Some(old) = cache.files.remove(path) {
let old_charge = cached_entry_charge(key_len, read_file_res_bytes(&old));
cache.file_bytes = cache.file_bytes.saturating_sub(old_charge);
}
let charge = cached_entry_charge(key_len, read_file_res_bytes(res));
if !reserve_ancestor_budget(cache, CacheBucket::Files, charge) {
if cache.files.len() == 0 {
clear_cached_files(cache);
}
return;
}
// Always copy `.Ok` payloads: `Bytes.cap()` hides spare capacity from `Bytes.from_vec`.
let compact = match res {
ReadFileRes::Ok(data) => ReadFileRes::Ok(raw_bytes_from_slice(data)),
ReadFileRes::Skip => ReadFileRes::Skip,
ReadFileRes::Err => ReadFileRes::Err,
};
let compact_key = rt::OsPath::from_bytes(path.view_of());
cache.files.insert(compact_key, compact);
}

/// Executes planned root and ancestor ignore jobs in order, caching only `.Ancestor` exclude-path
/// resolutions and file reads when `mode` is `.Reuse`.
pub(crate) fn apply_root_ignore_jobs(cache: &mut AncestorCache, mode: CacheMode, ig: &mut Ignore, jobs: Vec<RootIgnoreJob>, tool: ToolIgnore, iopts: IgnoreOptions, bad: &mut Option<Str>, errors: &mut Vec<Str>, mut resolve_exclude: impl FnMut(&[u8], FileKind) -> Option<OsPath>, mut read_file: impl FnMut(&[u8]) -> ReadFileRes) {
let report_non_utf8 = tool_reports_non_utf8(tool, iopts);
for job in jobs {
let (path_opt, base, bkind, tier) = match job {
RootIgnoreJob::GitExclude { dir: gd, base, bkind, kind } => {
let excl = if matches!(bkind, BaseKind::Ancestor) && matches!(mode, CacheMode::Reuse) {
let key = rt::OsPath::from_owned_bytes(gd);
if let Some(hit) = cache.git_excludes.get_cloned(&key) {
hit
} else {
let found = resolve_exclude(key.view_of(), kind);
insert_cached_git_exclude(cache, &key, &found);
found
}
} else {
resolve_exclude(&gd, kind)
};
(excl, base, bkind, Tier::Exclude)
},
RootIgnoreJob::File { path, base, bkind, tier } => {
(Some(rt::OsPath::from_owned_bytes(path)), base, bkind, tier)
},
};
let Some(path) = path_opt else {
continue;
};
let job_mode: CacheMode = if matches!(bkind, BaseKind::Ancestor) {
mode
} else {
CacheMode::Bypass
};
if matches!(job_mode, CacheMode::Reuse) && let Some(res) = cache.files.get_view(&path) {
apply_read_res_opt(ig, &base, bkind, res, tier, path.view_of(), report_non_utf8, bad, errors);
continue;
}
let res = read_file(path.view_of());
apply_read_res_opt(ig, &base, bkind, &res, tier, path.view_of(), report_non_utf8, bad, errors);
if matches!(job_mode, CacheMode::Reuse) {
insert_cached_ignore_file(cache, &path, &res);
}
}
}
