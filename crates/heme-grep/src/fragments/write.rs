//! `apps/bgrep/fragments/write.blood`.
use crate::*;

pub(crate) fn push_row_v2(dst: &mut Bytes, ino: u64, modified: u64, changed: u64, size_flags: u32, valid_slots: u16, bits: [u32; 8]) {
let tag: u16 = compute_row_tag(ino, modified, changed, size_flags, valid_slots, bits[0], bits[1], bits[2], bits[3], bits[4], bits[5], bits[6], bits[7]);
rt::push_bytes(dst, &ino.to_le_bytes());
rt::push_bytes(dst, &modified.to_le_bytes());
rt::push_bytes(dst, &changed.to_le_bytes());
rt::push_bytes(dst, &size_flags.to_le_bytes());
rt::push_bytes(dst, &valid_slots.to_le_bytes());
rt::push_bytes(dst, &tag.to_le_bytes());
for s in 0..FRAG_MAX_SLOTS {
rt::push_bytes(dst, &bits[s as usize].to_le_bytes());
}
}

/// Streaming trigram accumulator for huge (`>= WALKED_WHOLE_MAX`) files processed line-chunk by
/// line-chunk. Because `safe_lit_span` excludes `\n`, trigrams never cross a line boundary.
#[derive(Clone, Copy, Debug)]
pub struct FragmentAccum {
pub active: bool,
pub valid: u16,
pub need_mask: u16,
pub bits: [u32; 8],
}

impl FragmentAccum {
pub fn begin(c: &FragmentCache, frag_bytes: &[u8], existing_pos: u64) -> FragmentAccum {
let mut valid: u16 = 0;
let mut bits: [u32; 8] = [0u32; 8];
if existing_pos > 0 && existing_pos + ROW_V2 <= frag_bytes.len() as u64 {
valid = (load_u32_le(frag_bytes, existing_pos + 28) & 0xFFFF) as u16 & (0xFFFF ^ c.evicted_mask);
for s in 0..FRAG_MAX_SLOTS {
if (valid & (1u16 << s as u16)) != 0 {
bits[s as usize] = load_u32_le(frag_bytes, existing_pos + 32 + s * 4);
}
}
}
let mut need_mask: u16 = 0;
let n: u64 = c.plan.count as u64;
for i in 0..n {
let s: u16 = c.plan.reqs[i as usize].slot as u16;
let bit: u16 = 1u16 << s;
if (valid & bit) == 0 {
need_mask |= bit;
}
}
FragmentAccum { active: true, valid, need_mask, bits }
}
}

impl FragmentAccum {
pub fn feed(&mut self, c: &FragmentCache, chunk: &[u8]) {
if !self.active || self.need_mask == 0 || chunk.len() < 3 {
return;
}
let n: u64 = c.plan.count as u64;
for i in 0..n {
let s: u64 = c.plan.reqs[i as usize].slot as u64;
let bit: u16 = 1u16 << s as u16;
if (self.need_mask & bit) != 0 {
self.bits[s as usize] = self.bits[s as usize] | partition_bits32(chunk, c.plan.reqs[i as usize].desc);
}
}
}
}

impl FragmentAccum {
pub fn commit(self, log: &mut FragmentLog, k: FragmentKey) {
if !self.active || log.rows.len() as u64 >= ROW_V2 * MAX_ROWS_V2 {
return;
}
let valid: u16 = self.valid | self.need_mask;
push_row_v2(&mut log.rows, k.ino, k.modified, k.changed, k.size, valid, self.bits);
log.dirty = true;
}
}

pub fn learn_fragment_row(c: &FragmentCache, frag_bytes: &[u8], log: &mut FragmentLog, k: FragmentKey, existing_pos: u64, data: &[u8], binary: bool) {
if log.rows.len() as u64 >= ROW_V2 * MAX_ROWS_V2 {
return;
}
let size_flags: u32 = if binary {
k.size | BINARY_ROW
} else {
k.size
};
let mut valid: u16 = 0;
let mut bits: [u32; 8] = [0u32; 8];
if !binary {
if existing_pos > 0 && existing_pos + ROW_V2 <= frag_bytes.len() as u64 {
valid = (load_u32_le(frag_bytes, existing_pos + 28) & 0xFFFF) as u16 & (0xFFFF ^ c.evicted_mask);
for s in 0..FRAG_MAX_SLOTS {
if (valid & (1u16 << s as u16)) != 0 {
bits[s as usize] = load_u32_le(frag_bytes, existing_pos + 32 + s * 4);
}
}
}
let n: u64 = c.plan.count as u64;
for i in 0..n {
let s: u64 = c.plan.reqs[i as usize].slot as u64;
let bit: u16 = 1u16 << s as u16;
if (valid & bit) == 0 {
bits[s as usize] = partition_bits32(data, c.plan.reqs[i as usize].desc);
valid |= bit;
}
}
}
push_row_v2(&mut log.rows, k.ino, k.modified, k.changed, size_flags, valid, bits);
log.dirty = true;
}

#[derive(Clone, Copy, Debug)]
pub enum FragmentProbe {
Skip,
Search,
Learn(u64),
}

pub fn probe_fragments(c: &FragmentCache, frag_bytes: &[u8], dir: &DirFd, names: &Bytes, off: u64, len: u64) -> FragmentProbe {
if !c.has_loaded || c.table_len == 0 || frag_bytes.is_empty() {
return FragmentProbe::Learn(0);
}
let mut st = rt::sys::zero_stat();
if matches!(dir.fstatat_in(names, off, len, &mut st, rt::os::AT_SYMLINK_NOFOLLOW), Err(_)) {
return FragmentProbe::Search;
}
let Some(k) = fragment_key(c, st) else {
return FragmentProbe::Search;
};
if k.modified >= c.written || k.changed >= c.written || k.modified >= c.header_before || k.changed >= c.header_before {
return FragmentProbe::Learn(0);
}
let mask: u64 = c.table_mask;
let mut i: u64 = slot_idx(k.ino, mask);
for _probe in 0u64..32 {
let entry: u32 = load_u32_le(frag_bytes, HEADER_V2 + i * 4);
if entry == 0 {
break;
}
if entry as u64 > c.row_count {
return FragmentProbe::Learn(0);
}
let p: u64 = c.rows_off + (entry as u64 - 1) * ROW_V2;
if p + ROW_V2 > frag_bytes.len() as u64 {
return FragmentProbe::Learn(0);
}
if load_u64_le(frag_bytes, p) == k.ino {
if load_u64_le(frag_bytes, p + 8) == k.modified && load_u64_le(frag_bytes, p + 16) == k.changed && (load_u32_le(frag_bytes, p + 24) & (BINARY_ROW - 1)) == k.size && row_tag_ok(frag_bytes, p) {
if (load_u32_le(frag_bytes, p + 24) & BINARY_ROW) != 0 {
return FragmentProbe::Skip;
}
let valid: u16 = (load_u32_le(frag_bytes, p + 28) & 0xFFFF) as u16 & (0xFFFF ^ c.evicted_mask);
let n: u64 = c.plan.count as u64;
if c.plan.is_and {
let mut missing: bool = false;
for r in 0..n {
let req: TrigramReq = c.plan.reqs[r as usize];
let s: u64 = req.slot as u64;
if (valid & (1u16 << s as u16)) != 0 {
if (load_u32_le(frag_bytes, p + 32 + s * 4) & req.bit) == 0 {
return FragmentProbe::Skip;
}
} else {
missing = true;
}
}
return if missing {
FragmentProbe::Learn(p)
} else {
FragmentProbe::Search
};
} else {
let mut missing: bool = false;
let mut any_hit: bool = false;
for r in 0..n {
let req: TrigramReq = c.plan.reqs[r as usize];
let s: u64 = req.slot as u64;
if (valid & (1u16 << s as u16)) != 0 {
if (load_u32_le(frag_bytes, p + 32 + s * 4) & req.bit) != 0 {
any_hit = true;
}
} else {
missing = true;
}
}
if missing {
return FragmentProbe::Learn(p);
}
return if any_hit {
FragmentProbe::Search
} else {
FragmentProbe::Skip
};
}
}
return FragmentProbe::Learn(0);
}
i = (i + 1) & mask;
}
FragmentProbe::Learn(0)
}

// ============================================================================
// DirSnap probe & record
// ============================================================================
/// Attempts to satisfy a clean subdirectory listing from the mmap'd DirSnap section by verifying
/// the open directory's live `(dev, ino, mtime_ns, ctime_ns)`. On hit, populates `names`, `subs`,
/// and `kept_files` (pre-sorted by `d_ino`) and returns `true`, skipping `getdents64` and globbing.
/// On any `false` return, `subs` and `kept_files` are cleared so callers never observe stale or
/// partial snapshot entries.
pub fn probe_dir_snap(c: &FragmentCache, frag_bytes: &[u8], dir: &DirFd, dig_sig: u64, names: &mut Bytes, subs: &mut Vec<heme_walk::RawDirItem>, kept_files: &mut Vec<heme_walk::RawDirItem>) -> bool {
subs.clear();
kept_files.clear();
if !c.dir_has_loaded || !c.dir_snap_ok || c.dir_table_len == 0 || frag_bytes.is_empty() {
return false;
}
let Some(st) = dir.borrow().fstat().ok() else {
return false;
};
if rt::sys::stat_dev(st) != c.root.dev || (rt::sys::stat_mode(st) & 0xf000) != 0x4000 {
return false;
}
let ino: u64 = rt::sys::stat_ino(st);
if ino == 0 {
return false;
}
let Some(mtime) = stamp(rt::sys::stat_mtime(st)) else {
return false;
};
let Some(ctime) = stamp(rt::sys::stat_ctime(st)) else {
return false;
};
if mtime >= c.before || ctime >= c.before || mtime >= c.written || ctime >= c.written || mtime >= c.header_before || ctime >= c.header_before {
return false;
}
let tab_off: u64 = c.dir_section_off + DIR_HEADER;
let mask: u64 = c.dir_table_mask;
let mut i: u64 = slot_idx(ino, mask);
for _probe in 0u64..32 {
let entry: u32 = load_u32_le(frag_bytes, tab_off + i * 4);
if entry == 0 {
return false;
}
let p: u64 = c.dir_blob_off + (entry as u64 - 1);
if p + DIR_REC_HDR > c.dir_blob_end {
return false;
}
if load_u64_le(frag_bytes, p) == ino {
if load_u64_le(frag_bytes, p + 8) != mtime || load_u64_le(frag_bytes, p + 16) != ctime || load_u64_le(frag_bytes, p + 24) != dig_sig {
return false;
}
let n_subs: u32 = load_u32_le(frag_bytes, p + 32);
let n_files: u32 = load_u32_le(frag_bytes, p + 36);
let names_len: u32 = load_u32_le(frag_bytes, p + 40);
let tag: u32 = load_u32_le(frag_bytes, p + 44);
let pay_start: u64 = p + DIR_REC_HDR;
let pay_end: u64 = pay_start + names_len as u64;
if pay_end > c.dir_blob_end {
return false;
}
let payload = &frag_bytes[pay_start as usize..pay_end as usize];
if compute_dir_tag(ino, mtime, ctime, dig_sig, n_subs, n_files, names_len, payload) != tag {
return false;
}
let mut cur: u64 = 0;
for _s in 0..n_subs as u64 {
if cur >= payload.len() as u64 {
subs.clear();
kept_files.clear();
return false;
}
let z: u64 = rt::bytes::find_byte(payload, cur, payload.len() as u64, 0);
if z >= payload.len() as u64 || z == cur {
subs.clear();
kept_files.clear();
return false;
}
subs.push(heme_walk::RawDirItem { off: cur as u32, len: (z - cur) as u32, kind: FileKind::Dir, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
cur = z + 1;
}
for _f in 0..n_files as u64 {
if cur >= payload.len() as u64 {
subs.clear();
kept_files.clear();
return false;
}
let z: u64 = rt::bytes::find_byte(payload, cur, payload.len() as u64, 0);
if z >= payload.len() as u64 || z == cur {
subs.clear();
kept_files.clear();
return false;
}
kept_files.push(heme_walk::RawDirItem { off: cur as u32, len: (z - cur) as u32, kind: FileKind::File, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
cur = z + 1;
}
if cur != payload.len() as u64 {
subs.clear();
kept_files.clear();
return false;
}
names.clear();
rt::push_bytes(names, payload);
return true;
}
i = (i + 1) & mask;
}
false
}

/// Records one clean directory's filtered children (`subs` + `DT_REG` `kept_files`) into `log.dir_rows`.
pub fn record_dir_snap(c: &FragmentCache, log: &mut FragmentLog, dir: &DirFd, dig_sig: u64, names: &Bytes, subs: &[heme_walk::RawDirItem], kept_files: &[heme_walk::RawDirItem]) {
if !c.dir_snap_ok || log.dir_rows.len() as u64 >= MAX_DIR_BLOB_V2 {
return;
}
let Some(st) = dir.borrow().fstat().ok() else {
return;
};
if rt::sys::stat_dev(st) != c.root.dev || (rt::sys::stat_mode(st) & 0xf000) != 0x4000 {
return;
}
let ino: u64 = rt::sys::stat_ino(st);
if ino == 0 {
return;
}
let Some(mtime) = stamp(rt::sys::stat_mtime(st)) else {
return;
};
let Some(ctime) = stamp(rt::sys::stat_ctime(st)) else {
return;
};
if mtime >= c.before || ctime >= c.before {
return;
}
for &sp in kept_files.iter() {
if !matches!(sp.kind, FileKind::File) {
return;
}
}
let nv = names;
let mut pay_len: u64 = 0;
for &sp in subs.iter() {
pay_len += sp.len as u64 + 1;
}
for &sp in kept_files.iter() {
pay_len += sp.len as u64 + 1;
}
if pay_len > 0x00FF_FFFF {
return;
}
let mut payload = Bytes::with_capacity(pay_len as usize);
for &sp in subs.iter() {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
rt::push_bytes(&mut payload, &nv[off as usize..(off + len) as usize]);
rt::push_byte(&mut payload, 0);
}
for &sp in kept_files.iter() {
let off: u64 = sp.off as u64;
let len: u64 = sp.len as u64;
rt::push_bytes(&mut payload, &nv[off as usize..(off + len) as usize]);
rt::push_byte(&mut payload, 0);
}
let n_subs: u32 = subs.len() as u64 as u32;
let n_files: u32 = kept_files.len() as u64 as u32;
let names_len: u32 = payload.len() as u64 as u32;
let tag: u32 = compute_dir_tag(ino, mtime, ctime, dig_sig, n_subs, n_files, names_len, &payload);
rt::push_bytes(&mut log.dir_rows, &ino.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &mtime.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &ctime.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &dig_sig.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &n_subs.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &n_files.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &names_len.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &tag.to_le_bytes());
rt::push_bytes(&mut log.dir_rows, &payload);
log.dirty = true;
}

// ============================================================================
// Atomic merge & save
// ============================================================================
pub(crate) fn next_pow2_min(n: u64) -> u64 {
let mut cap: u64 = 16;
while cap < n {
cap = cap * 2;
}
cap
}

/// Most generations the cache directory keeps. Each searched root gets its own file (up to tens of
/// MiB for a huge tree), so without a cap the directory grows with every distinct root ever searched.
pub(crate) const CACHE_MAX_FILES: u64 = 32;

/// Bounds the cache directory before a new root's generation is first written: removes dead pre-v2
/// `fragments-*.bin` files and, at [[CACHE_MAX_FILES]], the least recently written generations so
/// the new one fits. Only regular files this cache names are touched, and never through a
/// symlinked cache directory. Failures are ignored: a cache that cannot prune is still harmless.
pub(crate) fn prune_cache_dir(dir: &str, keep: &str) {
if !cache_dir_is_safe_dir(dir) {
return;
}
let entries: Vec<DirEntry> = match rt::sys::fs::list(dir) { Ok(v) => v, Err(IoError { .. }) => return, };
let mut paths: Vec<Str> = Vec::new();
let mut written: Vec<u64> = Vec::new();
for ent in entries.iter() {
if !matches!(ent.kind, FileKind::File) || !ent.name.starts_with("fragments-") || !ent.name.ends_with(".bin") {
continue;
}
let p: Str = rt::text(&[&dir, &"/", &ent.name]);
if p == *keep {
continue;
}
if !ent.name.ends_with(".v2.bin") {
let _removed: bool = match 'try_20: {
match rt::sys::fs::remove(&p) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
continue;
}
let Some(st) = stat_at_bytes(p.as_bytes(), rt::os::AT_SYMLINK_NOFOLLOW).ok() else {
continue;
};
paths.push(p);
written.push(stamp(rt::sys::stat_mtime(st)).unwrap_or(0));
}
// Keep `CACHE_MAX_FILES - 1` others, so with `keep` the directory holds at most the cap.
let n: u64 = paths.len() as u64;
if n < CACHE_MAX_FILES {
return;
}
let mut gone: Vec<bool> = vec![false; n as usize];
for _k in 0..(n - (CACHE_MAX_FILES - 1)) {
let mut oldest: u64 = n;
for i in 0..n {
if !gone[i as usize] && (oldest == n || written[i as usize] < written[oldest as usize]) {
oldest = i;
}
}
if oldest == n {
break;
}
gone[oldest as usize] = true;
let _removed: bool = match 'try_23: {
match rt::sys::fs::remove(&paths[oldest as usize]) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}
}

pub(crate) fn cache_dir_is_safe_dir(dir: &str) -> bool {
if dir.is_empty() {
return false;
}
let st = stat_at_bytes(dir.as_bytes(), rt::os::AT_SYMLINK_NOFOLLOW).ok();
match st {
Some(s) => (rt::sys::stat_mode(s) & 0xf000) == 0x4000,
None => false,
}
}

/// Inserts packed DirSnap records from `src` into `dir_blob` + `dir_slots`, deduplicating by `ino`.
pub(crate) fn merge_dir_records(src: &[u8], dir_blob: &mut Bytes, dir_slots: &mut Vec<u32>, dir_mask: u64, dir_count: &mut u64) {
let mut pos: u64 = 0;
while pos + DIR_REC_HDR <= src.len() as u64 && *dir_count < MAX_DIRS_V2 {
let ino: u64 = load_u64_le(src, pos);
let names_len: u64 = load_u32_le(src, pos + 40) as u64;
let rec_len: u64 = DIR_REC_HDR + names_len;
if pos + rec_len > src.len() as u64 {
break;
}
if dir_blob.len() as u64 + rec_len <= MAX_DIR_BLOB_V2 {
let mut si: u64 = slot_idx(ino, dir_mask);
for _probe in 0u64..32 {
let cur: u32 = dir_slots[si as usize];
if cur == 0 {
let boff: u64 = dir_blob.len() as u64;
if boff + 1 <= 0xFFFF_FFFF {
rt::push_bytes(dir_blob, &src[pos as usize..(pos + rec_len) as usize]);
dir_slots[si as usize] = (boff + 1) as u32;
*dir_count += 1;
}
break;
}
let existing_off: u64 = cur as u64 - 1;
if load_u64_le(dir_blob, existing_off) == ino {
break;
}
si = (si + 1) & dir_mask;
}
}
pos += rec_len;
}
}

pub fn save_fragments(c: &FragmentCache, frag_bytes: &[u8], log: &FragmentLog) {
if !log.dirty {
return;
}
let upd_bytes = &log.rows[..];
if upd_bytes.len() as u64 % ROW_V2 != 0 {
return;
}
let upd_count: u64 = upd_bytes.len() as u64 / ROW_V2;
let old_count: u64 = if c.has_loaded && !frag_bytes.is_empty() {
c.row_count
} else {
0
};
let mut est_rows: u64 = (if upd_count > old_count {
upd_count
} else {
old_count
}) + (if old_count > 0 && upd_count > 0 {
old_count / 4 + upd_count / 4
} else {
0
});
if est_rows < upd_count {
est_rows = upd_count;
}
if est_rows > MAX_ROWS_V2 {
est_rows = MAX_ROWS_V2;
}
if est_rows == 0 {
return;
}
let mut table_len: u64 = next_pow2_min(est_rows * 2);
let table_mask: u64 = table_len - 1;
let mut slots: Vec<u32> = vec![0; table_len as usize];
let mut merged = Bytes::with_capacity((est_rows * ROW_V2) as usize);
let mut row_count: u64 = 0;
// 1. Insert new/updated file rows first.
for idx in 0..upd_count {
if row_count >= MAX_ROWS_V2 {
break;
}
let p: u64 = idx * ROW_V2;
let ino: u64 = load_u64_le(upd_bytes, p);
let mut si: u64 = slot_idx(ino, table_mask);
for _probe in 0u64..32 {
let cur: u32 = slots[si as usize];
if cur == 0 {
rt::push_bytes(&mut merged, &upd_bytes[p as usize..(p + ROW_V2) as usize]);
row_count += 1;
slots[si as usize] = row_count as u32;
break;
}
let mp: u64 = (cur as u64 - 1) * ROW_V2;
if load_u64_le(&merged, mp) == ino {
break;
}
si = (si + 1) & table_mask;
}
}
// 2. Carry forward existing valid rows not overridden by `log.rows`.
if c.has_loaded && old_count > 0 && frag_bytes.len() as u64 >= c.rows_off + old_count * ROW_V2 {
let keep_mask: u16 = 0xFFFF ^ c.evicted_mask;
for idx in 0..old_count {
if row_count >= MAX_ROWS_V2 {
break;
}
let p: u64 = c.rows_off + idx * ROW_V2;
if !row_tag_ok(frag_bytes, p) {
continue;
}
let ino: u64 = load_u64_le(frag_bytes, p);
let mut si: u64 = slot_idx(ino, table_mask);
for _probe in 0u64..32 {
let cur: u32 = slots[si as usize];
if cur == 0 {
if c.evicted_mask == 0 {
rt::push_bytes(&mut merged, &frag_bytes[p as usize..(p + ROW_V2) as usize]);
} else {
let m: u64 = load_u64_le(frag_bytes, p + 8);
let ch: u64 = load_u64_le(frag_bytes, p + 16);
let sf: u32 = load_u32_le(frag_bytes, p + 24);
let vs: u16 = (load_u32_le(frag_bytes, p + 28) & 0xFFFF) as u16 & keep_mask;
let mut bits: [u32; 8] = [0u32; 8];
for s in 0..FRAG_MAX_SLOTS {
if (vs & (1u16 << s as u16)) != 0 {
bits[s as usize] = load_u32_le(frag_bytes, p + 32 + s * 4);
}
}
push_row_v2(&mut merged, ino, m, ch, sf, vs, bits);
}
row_count += 1;
slots[si as usize] = row_count as u32;
break;
}
let mp: u64 = (cur as u64 - 1) * ROW_V2;
if load_u64_le(&merged, mp) == ino {
break;
}
si = (si + 1) & table_mask;
}
}
}
if row_count == 0 {
return;
}
// 3. Compact file hash table if `row_count * 2 <= table_len / 2`.
let final_tlen: u64 = next_pow2_min(row_count * 2);
if final_tlen < table_len {
let fmask: u64 = final_tlen - 1;
let mut fslots: Vec<u32> = vec![0; final_tlen as usize];
let mv = &merged[..];
for r in 0..row_count {
let ino: u64 = load_u64_le(mv, r * ROW_V2);
let mut si: u64 = slot_idx(ino, fmask);
for _probe in 0u64..32 {
if fslots[si as usize] == 0 {
fslots[si as usize] = (r + 1) as u32;
break;
}
si = (si + 1) & fmask;
}
}
table_len = final_tlen;
slots = fslots;
}
// 4. Build optional DirSnap section (merging new dir_rows + existing valid DirSnap blob).
let mut dir_blob = Bytes::new();
let mut dir_slots: Vec<u32> = Vec::new();
let mut dir_count: u64 = 0;
let mut dir_tlen: u64 = 0;
if c.dir_snap_ok && (!log.dir_rows.is_empty() || c.dir_has_loaded) {
let mut est_dirs: u64 = (if c.dir_has_loaded {
c.dir_count
} else {
0
}) + log.dir_rows.len() as u64 / 64 + 16;
if est_dirs > MAX_DIRS_V2 {
est_dirs = MAX_DIRS_V2;
}
dir_tlen = next_pow2_min(est_dirs * 2);
let dir_mask: u64 = dir_tlen - 1;
dir_slots = vec![0; dir_tlen as usize];
if !log.dir_rows.is_empty() {
merge_dir_records(&log.dir_rows, &mut dir_blob, &mut dir_slots, dir_mask, &mut dir_count);
}
if c.dir_has_loaded && c.dir_blob_end > c.dir_blob_off && c.dir_blob_end <= frag_bytes.len() as u64 {
merge_dir_records(&frag_bytes[c.dir_blob_off as usize..c.dir_blob_end as usize], &mut dir_blob, &mut dir_slots, dir_mask, &mut dir_count);
}
if dir_count > 0 {
let compact_dtlen: u64 = next_pow2_min(dir_count * 2);
if compact_dtlen < dir_tlen {
let cmask: u64 = compact_dtlen - 1;
let mut cslots: Vec<u32> = vec![0; compact_dtlen as usize];
let dbv = &dir_blob[..];
let mut pos: u64 = 0;
while pos + DIR_REC_HDR <= dbv.len() as u64 {
let ino: u64 = load_u64_le(dbv, pos);
let nlen: u64 = load_u32_le(dbv, pos + 40) as u64;
let rlen: u64 = DIR_REC_HDR + nlen;
if pos + rlen > dbv.len() as u64 {
break;
}
let mut si: u64 = slot_idx(ino, cmask);
for _probe in 0u64..32 {
if cslots[si as usize] == 0 {
cslots[si as usize] = (pos + 1) as u32;
break;
}
si = (si + 1) & cmask;
}
pos += rlen;
}
dir_tlen = compact_dtlen;
dir_slots = cslots;
}
}
}
let dir_off: u64 = HEADER_V2 + table_len * 4 + row_count * ROW_V2;
let dir_sec_len: u64 = if dir_count > 0 {
DIR_HEADER + dir_tlen * 4 + dir_blob.len() as u64
} else {
0
};
let total_len: u64 = dir_off + dir_sec_len + FOOTER_V2;
let mut out = Bytes::with_capacity(total_len as usize);
// Header [0..88]
rt::push_bytes(&mut out, &MAGIC_V2.to_le_bytes());
rt::push_bytes(&mut out, &c.root.dev.to_le_bytes());
rt::push_bytes(&mut out, &c.root.low.to_le_bytes());
rt::push_bytes(&mut out, &c.before.to_le_bytes());
rt::push_bytes(&mut out, &(row_count as u32).to_le_bytes());
rt::push_bytes(&mut out, &(table_len as u32).to_le_bytes());
rt::push_bytes(&mut out, &c.active_slot_count.to_le_bytes());
rt::push_bytes(&mut out, &1u32.to_le_bytes());
for s in 0..FRAG_MAX_SLOTS {
rt::push_bytes(&mut out, &c.active_descs[s as usize].to_le_bytes());
}
rt::push_bytes(&mut out, &dir_off.to_le_bytes());
let hdr_crc: u64 = rt::hash::xxh64(&(&out)[..88], MAGIC_V2);
rt::push_bytes(&mut out, &hdr_crc.to_le_bytes());
// File hash table + dense rows
for i in 0..table_len {
rt::push_bytes(&mut out, &slots[i as usize].to_le_bytes());
}
rt::push_bytes(&mut out, &merged);
// DirSnap section (if non-empty)
if dir_count > 0 {
let dh_start: u64 = out.len() as u64;
rt::push_bytes(&mut out, &DIR_MAGIC.to_le_bytes());
rt::push_bytes(&mut out, &(dir_count as u32).to_le_bytes());
rt::push_bytes(&mut out, &(dir_tlen as u32).to_le_bytes());
rt::push_bytes(&mut out, &0u32.to_le_bytes());
rt::push_bytes(&mut out, &c.dir_filter_sig.to_le_bytes());
let dh_crc: u64 = rt::hash::xxh64(&(&out)[dh_start as usize..(dh_start + 24) as usize], MAGIC_V2);
rt::push_bytes(&mut out, &dh_crc.to_le_bytes());
for i in 0..dir_tlen {
rt::push_bytes(&mut out, &dir_slots[i as usize].to_le_bytes());
}
rt::push_bytes(&mut out, &dir_blob);
}
// Footer
rt::push_bytes(&mut out, &(MAGIC_V2 ^ row_count ^ dir_off).to_le_bytes());
let dir = rt::path::parent_in(rt::path::host_flavor(), &c.path).unwrap_or_default();
let _created: bool = match 'try_38: {
match rt::os::mkdir_all(&dir) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !cache_dir_is_safe_dir(&dir) {
return;
}
let _saved: bool = match 'try_39: {
match rt::os::replace_file(&c.path, &out, Durability::RenameOnly) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
