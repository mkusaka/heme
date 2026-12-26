//! Fragment accumulation, probing, `DirSnap` recording/probing, and atomic cache persistence.
use crate::*;

pub fn push_row_v2(
    dst: &mut Vec<u8>,
    ino: usize,
    modified: usize,
    changed: usize,
    size_flags: u32,
    valid_slots: u16,
    bits: &[u32; 8],
) {
    let tag = compute_row_tag(
        ino,
        modified,
        changed,
        size_flags,
        valid_slots,
        bits[0],
        bits[1],
        bits[2],
        bits[3],
        bits[4],
        bits[5],
        bits[6],
        bits[7],
    );
    dst.extend_from_slice(&ino.to_le_bytes());
    dst.extend_from_slice(&modified.to_le_bytes());
    dst.extend_from_slice(&changed.to_le_bytes());
    dst.extend_from_slice(&size_flags.to_le_bytes());
    dst.extend_from_slice(&valid_slots.to_le_bytes());
    dst.extend_from_slice(&tag.to_le_bytes());
    for s in 0..FRAG_MAX_SLOTS {
        dst.extend_from_slice(&bits[s].to_le_bytes());
    }
}

/// Streaming trigram accumulator for huge (`>= WALKED_WHOLE_MAX`) files processed line-chunk by
/// line-chunk. Because `safe_lit_span` excludes `\n`, trigrams never cross a line boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FragmentAccum {
    pub active: bool,
    pub valid: u16,
    pub need_mask: u16,
    pub bits: [u32; 8],
}

impl FragmentAccum {
    pub fn begin(c: &FragmentCache, frag_bytes: &[u8], existing_pos: usize) -> FragmentAccum {
        let mut valid: u16 = 0;
        let mut bits: [u32; 8] = [0; 8];
        if existing_pos > 0 && existing_pos + ROW_V2 <= frag_bytes.len() {
            valid = (load_u32_le(frag_bytes, existing_pos + 28) & 0xFFFF) as u16
                & (0xFFFF ^ c.evicted_mask);
            for s in 0..FRAG_MAX_SLOTS {
                if (valid & (1 << s as u16)) != 0 {
                    bits[s] = load_u32_le(frag_bytes, existing_pos + 32 + s * 4);
                }
            }
        }
        let mut need_mask: u16 = 0;
        let n = c.plan.count as usize;
        for i in 0..n {
            let s = c.plan.reqs[i].slot as u16;
            let bit = 1 << s;
            if (valid & bit) == 0 {
                need_mask |= bit;
            }
        }
        FragmentAccum {
            active: true,
            valid,
            need_mask,
            bits,
        }
    }
}

impl FragmentAccum {
    pub fn feed(&mut self, c: &FragmentCache, chunk: &[u8]) {
        if !self.active || self.need_mask == 0 || chunk.len() < 3 {
            return;
        }
        let n = c.plan.count as usize;
        for i in 0..n {
            let s = c.plan.reqs[i].slot as usize;
            let bit = 1 << s as u16;
            if (self.need_mask & bit) != 0 {
                self.bits[s] |= partition_bits32(chunk, c.plan.reqs[i].desc);
            }
        }
    }
}

impl FragmentAccum {
    pub fn commit(self, log: &mut FragmentLog, k: FragmentKey) {
        if !self.active || log.rows.len() >= ROW_V2 * MAX_ROWS_V2 {
            return;
        }
        let valid = self.valid | self.need_mask;
        push_row_v2(
            &mut log.rows,
            k.ino,
            k.modified,
            k.changed,
            k.size,
            valid,
            &self.bits,
        );
        log.dirty = true;
    }
}

pub fn learn_fragment_row(
    c: &FragmentCache,
    frag_bytes: &[u8],
    log: &mut FragmentLog,
    k: FragmentKey,
    existing_pos: usize,
    data: &[u8],
    binary: bool,
) {
    if log.rows.len() >= ROW_V2 * MAX_ROWS_V2 {
        return;
    }
    let size_flags: u32 = if binary { k.size | BINARY_ROW } else { k.size };
    let mut valid: u16 = 0;
    let mut bits: [u32; 8] = [0; 8];
    if !binary {
        if existing_pos > 0 && existing_pos + ROW_V2 <= frag_bytes.len() {
            valid = (load_u32_le(frag_bytes, existing_pos + 28) & 0xFFFF) as u16
                & (0xFFFF ^ c.evicted_mask);
            for s in 0..FRAG_MAX_SLOTS {
                if (valid & (1 << s as u16)) != 0 {
                    bits[s] = load_u32_le(frag_bytes, existing_pos + 32 + s * 4);
                }
            }
        }
        let n = c.plan.count as usize;
        for i in 0..n {
            let s = c.plan.reqs[i].slot as usize;
            let bit = 1 << s as u16;
            if (valid & bit) == 0 {
                bits[s] = partition_bits32(data, c.plan.reqs[i].desc);
                valid |= bit;
            }
        }
    }
    push_row_v2(
        &mut log.rows,
        k.ino,
        k.modified,
        k.changed,
        size_flags,
        valid,
        &bits,
    );
    log.dirty = true;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentProbe {
    Skip,
    Search,
    Learn { existing_pos: usize },
}

pub fn probe_fragments(
    c: &FragmentCache,
    frag_bytes: &[u8],
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
) -> FragmentProbe {
    if !c.has_loaded || c.table_len == 0 || frag_bytes.is_empty() {
        return FragmentProbe::Learn { existing_pos: 0 };
    }
    let mut st = sys::zero_stat();
    if dir
        .fstatat_in(names, off, len, &mut st, os::AT_SYMLINK_NOFOLLOW)
        .is_err()
    {
        return FragmentProbe::Search;
    }
    let Some(k) = fragment_key(c, st) else {
        return FragmentProbe::Search;
    };
    if k.modified >= c.written
        || k.changed >= c.written
        || k.modified >= c.header_before
        || k.changed >= c.header_before
    {
        return FragmentProbe::Learn { existing_pos: 0 };
    }
    let mask = c.table_mask;
    let mut i = slot_idx(k.ino, mask);
    for _probe in 0..32usize {
        let entry = load_u32_le(frag_bytes, HEADER_V2 + i * 4);
        if entry == 0 {
            break;
        }
        if entry as usize > c.row_count {
            return FragmentProbe::Learn { existing_pos: 0 };
        }
        let p = c.rows_off + (entry as usize - 1) * ROW_V2;
        if p + ROW_V2 > frag_bytes.len() {
            return FragmentProbe::Learn { existing_pos: 0 };
        }
        if load_u64_le(frag_bytes, p) == k.ino {
            if load_u64_le(frag_bytes, p + 8) == k.modified
                && load_u64_le(frag_bytes, p + 16) == k.changed
                && (load_u32_le(frag_bytes, p + 24) & (BINARY_ROW - 1)) == k.size
                && row_tag_ok(frag_bytes, p)
            {
                if (load_u32_le(frag_bytes, p + 24) & BINARY_ROW) != 0 {
                    return FragmentProbe::Skip;
                }
                let valid =
                    (load_u32_le(frag_bytes, p + 28) & 0xFFFF) as u16 & (0xFFFF ^ c.evicted_mask);
                let n = c.plan.count as usize;
                if c.plan.is_and {
                    let mut missing = false;
                    for r in 0..n {
                        let req = c.plan.reqs[r];
                        let s = req.slot as usize;
                        if (valid & (1 << s as u16)) != 0 {
                            if (load_u32_le(frag_bytes, p + 32 + s * 4) & req.bit) == 0 {
                                return FragmentProbe::Skip;
                            }
                        } else {
                            missing = true;
                        }
                    }
                    return if missing {
                        FragmentProbe::Learn { existing_pos: p }
                    } else {
                        FragmentProbe::Search
                    };
                } else {
                    let mut missing = false;
                    let mut any_hit = false;
                    for r in 0..n {
                        let req = c.plan.reqs[r];
                        let s = req.slot as usize;
                        if (valid & (1 << s as u16)) != 0 {
                            if (load_u32_le(frag_bytes, p + 32 + s * 4) & req.bit) != 0 {
                                any_hit = true;
                            }
                        } else {
                            missing = true;
                        }
                    }
                    if missing {
                        return FragmentProbe::Learn { existing_pos: p };
                    }
                    return if any_hit {
                        FragmentProbe::Search
                    } else {
                        FragmentProbe::Skip
                    };
                }
            }
            return FragmentProbe::Learn { existing_pos: 0 };
        }
        i = (i + 1) & mask;
    }
    FragmentProbe::Learn { existing_pos: 0 }
}

// ============================================================================
// DirSnap probe & record
// ============================================================================
/// Attempts to satisfy a clean subdirectory listing from the mmap'd DirSnap section by verifying
/// the open directory's live `(dev, ino, mtime_ns, ctime_ns)`. On hit, populates `names`, `subs`,
/// and `kept_files` (pre-sorted by `d_ino`) and returns `true`, skipping `getdents64` and globbing.
/// On any `false` return, `subs` and `kept_files` are cleared so callers never observe stale or
/// partial snapshot entries.
pub fn probe_dir_snap(
    c: &FragmentCache,
    frag_bytes: &[u8],
    dir: &os::DirFd,
    dig_sig: usize,
    names: &mut Vec<u8>,
    subs: &mut Vec<walker::RawDirItem>,
    kept_files: &mut Vec<walker::RawDirItem>,
) -> bool {
    subs.clear();
    kept_files.clear();
    if !c.dir_has_loaded || !c.dir_snap_ok || c.dir_table_len == 0 || frag_bytes.is_empty() {
        return false;
    }
    let Some(st) = dir.borrow().fstat().ok() else {
        return false;
    };
    if sys::stat_dev(st) != c.root.dev || (sys::stat_mode(st) & 0xf000) != 0x4000 {
        return false;
    }
    let ino = sys::stat_ino(st);
    if ino == 0 {
        return false;
    }
    let Some(mtime) = stamp(sys::stat_mtime(st)) else {
        return false;
    };
    let Some(ctime) = stamp(sys::stat_ctime(st)) else {
        return false;
    };
    if mtime >= c.before
        || ctime >= c.before
        || mtime >= c.written
        || ctime >= c.written
        || mtime >= c.header_before
        || ctime >= c.header_before
    {
        return false;
    }
    let tab_off = c.dir_section_off + DIR_HEADER;
    let mask = c.dir_table_mask;
    let mut i = slot_idx(ino, mask);
    for _probe in 0..32usize {
        let entry = load_u32_le(frag_bytes, tab_off + i * 4);
        if entry == 0 {
            return false;
        }
        let p = c.dir_blob_off + (entry as usize - 1);
        if p + DIR_REC_HDR > c.dir_blob_end {
            return false;
        }
        if load_u64_le(frag_bytes, p) == ino {
            if load_u64_le(frag_bytes, p + 8) != mtime
                || load_u64_le(frag_bytes, p + 16) != ctime
                || load_u64_le(frag_bytes, p + 24) != dig_sig
            {
                return false;
            }
            let n_subs = load_u32_le(frag_bytes, p + 32);
            let n_files = load_u32_le(frag_bytes, p + 36);
            let names_len = load_u32_le(frag_bytes, p + 40);
            let tag = load_u32_le(frag_bytes, p + 44);
            let pay_start = p + DIR_REC_HDR;
            let pay_end = pay_start + names_len as usize;
            if pay_end > c.dir_blob_end {
                return false;
            }
            let payload = &frag_bytes[pay_start..pay_end];
            if compute_dir_tag(
                ino, mtime, ctime, dig_sig, n_subs, n_files, names_len, payload,
            ) != tag
            {
                return false;
            }
            let mut cur: usize = 0;
            for _s in 0..n_subs as usize {
                if cur >= payload.len() {
                    subs.clear();
                    kept_files.clear();
                    return false;
                }
                let z = find_byte(payload, cur, payload.len(), 0);
                if z >= payload.len() || z == cur {
                    subs.clear();
                    kept_files.clear();
                    return false;
                }
                subs.push(walker::RawDirItem {
                    off: cur as u32,
                    len: (z - cur) as u32,
                    kind: sys::FileKind::Dir,
                    ino: 0,
                    meta: walker::BulkMeta::default(),
                });
                cur = z + 1;
            }
            for _f in 0..n_files as usize {
                if cur >= payload.len() {
                    subs.clear();
                    kept_files.clear();
                    return false;
                }
                let z = find_byte(payload, cur, payload.len(), 0);
                if z >= payload.len() || z == cur {
                    subs.clear();
                    kept_files.clear();
                    return false;
                }
                kept_files.push(walker::RawDirItem {
                    off: cur as u32,
                    len: (z - cur) as u32,
                    kind: sys::FileKind::File,
                    ino: 0,
                    meta: walker::BulkMeta::default(),
                });
                cur = z + 1;
            }
            if cur != payload.len() {
                subs.clear();
                kept_files.clear();
                return false;
            }
            names.clear();
            names.extend_from_slice(payload);
            return true;
        }
        i = (i + 1) & mask;
    }
    false
}

/// Records one clean directory's filtered children (`subs` + `DT_REG` `kept_files`) into `log.dir_rows`.
pub fn record_dir_snap(
    c: &FragmentCache,
    log: &mut FragmentLog,
    dir: &os::DirFd,
    dig_sig: usize,
    names: &[u8],
    subs: &[walker::RawDirItem],
    kept_files: &[walker::RawDirItem],
) {
    if !c.dir_snap_ok || log.dir_rows.len() >= MAX_DIR_BLOB_V2 {
        return;
    }
    let Some(st) = dir.borrow().fstat().ok() else {
        return;
    };
    if sys::stat_dev(st) != c.root.dev || (sys::stat_mode(st) & 0xf000) != 0x4000 {
        return;
    }
    let ino = sys::stat_ino(st);
    if ino == 0 {
        return;
    }
    let Some(mtime) = stamp(sys::stat_mtime(st)) else {
        return;
    };
    let Some(ctime) = stamp(sys::stat_ctime(st)) else {
        return;
    };
    if mtime >= c.before || ctime >= c.before {
        return;
    }
    for sp in kept_files {
        if !matches!(sp.kind, sys::FileKind::File) {
            return;
        }
    }
    let nv = names;
    let mut pay_len: usize = 0;
    for sp in subs {
        pay_len += sp.len as usize + 1;
    }
    for sp in kept_files {
        pay_len += sp.len as usize + 1;
    }
    if pay_len > 0x00FF_FFFF {
        return;
    }
    let mut payload = Vec::with_capacity(pay_len);
    for sp in subs {
        let off = sp.off as usize;
        let len = sp.len as usize;
        payload.extend_from_slice(&nv[off..off + len]);
        payload.push(0);
    }
    for sp in kept_files {
        let off = sp.off as usize;
        let len = sp.len as usize;
        payload.extend_from_slice(&nv[off..off + len]);
        payload.push(0);
    }
    let n_subs = subs.len() as u32;
    let n_files = kept_files.len() as u32;
    let names_len = payload.len() as u32;
    let tag = compute_dir_tag(
        ino,
        mtime,
        ctime,
        dig_sig,
        n_subs,
        n_files,
        names_len,
        &payload[..],
    );
    log.dir_rows.extend_from_slice(&ino.to_le_bytes());
    log.dir_rows.extend_from_slice(&mtime.to_le_bytes());
    log.dir_rows.extend_from_slice(&ctime.to_le_bytes());
    log.dir_rows.extend_from_slice(&dig_sig.to_le_bytes());
    log.dir_rows.extend_from_slice(&n_subs.to_le_bytes());
    log.dir_rows.extend_from_slice(&n_files.to_le_bytes());
    log.dir_rows.extend_from_slice(&names_len.to_le_bytes());
    log.dir_rows.extend_from_slice(&tag.to_le_bytes());
    log.dir_rows.extend_from_slice(&payload[..]);
    log.dirty = true;
}

// ============================================================================
// Atomic merge & save
// ============================================================================
pub fn next_pow2_min(n: usize) -> usize {
    let mut cap: usize = 16;
    while cap < n {
        cap *= 2;
    }
    cap
}

/// Most generations the cache directory keeps. Each searched root gets its own file (up to tens of
/// MiB for a huge tree), so without a cap the directory grows with every distinct root ever searched.
pub const CACHE_MAX_FILES: usize = 32;

/// Bounds the cache directory before a new root's generation is first written: removes dead pre-v2
/// `fragments-*.bin` files and, at `CACHE_MAX_FILES`, the least recently written generations so
/// the new one fits. Only regular files this cache names are touched, and never through a
/// symlinked cache directory. Failures are ignored: a cache that cannot prune is still harmless.
pub fn prune_cache_dir(dir: &str, keep: &str) {
    if !cache_dir_is_safe_dir(dir) {
        return;
    }
    let entries = match sys::Fs::list(dir) {
        Ok(v) => v,
        Err(sys::IoError { .. }) => {
            return;
        }
    };
    let mut paths: Vec<String> = Vec::new();
    let mut written: Vec<usize> = Vec::new();
    for ent in &entries {
        if !matches!(ent.kind, sys::FileKind::File)
            || !ent.name.starts_with("fragments-")
            || !ent.name.ends_with(".bin")
        {
            continue;
        }
        let p = format!("{dir}/{}", ent.name);
        if p == *keep {
            continue;
        }
        if !ent.name.ends_with(".v2.bin") {
            let _removed = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove(&p)?;
                Ok(true)
            })()
            .unwrap_or(false);
            continue;
        }
        let Some(st) = stat_at_bytes(p.as_bytes(), os::AT_SYMLINK_NOFOLLOW).ok() else {
            continue;
        };
        paths.push(p);
        written.push(stamp(sys::stat_mtime(st)).unwrap_or(0));
    }
    // Keep `CACHE_MAX_FILES - 1` others, so with `keep` the directory holds at most the cap.
    let n = paths.len();
    if n < CACHE_MAX_FILES {
        return;
    }
    let mut gone = vec![false; n];
    for _k in 0..(n - (CACHE_MAX_FILES - 1)) {
        let mut oldest = n;
        for i in 0..n {
            if !gone[i] && (oldest == n || written[i] < written[oldest]) {
                oldest = i;
            }
        }
        if oldest == n {
            break;
        }
        gone[oldest] = true;
        let _removed = (|| -> Result<bool, sys::IoError> {
            sys::Fs::remove(&paths[oldest])?;
            Ok(true)
        })()
        .unwrap_or(false);
    }
}

pub fn cache_dir_is_safe_dir(dir: &str) -> bool {
    if dir.is_empty() {
        return false;
    }
    let st = stat_at_bytes(dir.as_bytes(), os::AT_SYMLINK_NOFOLLOW).ok();
    match st {
        Some(s) => (sys::stat_mode(s) & 0xf000) == 0x4000,
        None => false,
    }
}

/// Inserts packed DirSnap records from `src` into `dir_blob` + `dir_slots`, deduplicating by `ino`.
pub fn merge_dir_records(
    src: &[u8],
    dir_blob: &mut Vec<u8>,
    dir_slots: &mut [u32],
    dir_mask: usize,
    dir_count: &mut usize,
) {
    let mut pos: usize = 0;
    while pos + DIR_REC_HDR <= src.len() && *dir_count < MAX_DIRS_V2 {
        let ino = load_u64_le(src, pos);
        let names_len = load_u32_le(src, pos + 40) as usize;
        let rec_len = DIR_REC_HDR + names_len;
        if pos + rec_len > src.len() {
            break;
        }
        if dir_blob.len() + rec_len <= MAX_DIR_BLOB_V2 {
            let mut si = slot_idx(ino, dir_mask);
            for _probe in 0..32usize {
                let cur = dir_slots[si];
                if cur == 0 {
                    let boff = dir_blob.len();
                    if boff < 0xFFFF_FFFF {
                        dir_blob.extend_from_slice(&src[pos..pos + rec_len]);
                        dir_slots[si] = (boff + 1) as u32;
                        *dir_count += 1;
                    }
                    break;
                }
                let existing_off = cur as usize - 1;
                if load_u64_le(&dir_blob[..], existing_off) == ino {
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
    if !upd_bytes.len().is_multiple_of(ROW_V2) {
        return;
    }
    let upd_count = upd_bytes.len() / ROW_V2;
    let old_count: usize = if c.has_loaded && !frag_bytes.is_empty() {
        c.row_count
    } else {
        0
    };
    let mut est_rows = (if upd_count > old_count {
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
    let mut table_len = next_pow2_min(est_rows * 2);
    let table_mask = table_len - 1;
    let mut slots = vec![0; table_len];
    let mut merged = Vec::with_capacity(est_rows * ROW_V2);
    let mut row_count: usize = 0;
    // 1. Insert new/updated file rows first.
    for idx in 0..upd_count {
        if row_count >= MAX_ROWS_V2 {
            break;
        }
        let p = idx * ROW_V2;
        let ino = load_u64_le(upd_bytes, p);
        let mut si = slot_idx(ino, table_mask);
        for _probe in 0..32usize {
            let cur = slots[si];
            if cur == 0 {
                merged.extend_from_slice(&upd_bytes[p..p + ROW_V2]);
                row_count += 1;
                slots[si] = row_count as u32;
                break;
            }
            let mp = (cur as usize - 1) * ROW_V2;
            if load_u64_le(&merged[..], mp) == ino {
                break;
            }
            si = (si + 1) & table_mask;
        }
    }
    // 2. Carry forward existing valid rows not overridden by `log.rows`.
    if c.has_loaded && old_count > 0 && frag_bytes.len() >= c.rows_off + old_count * ROW_V2 {
        let keep_mask = 0xFFFF ^ c.evicted_mask;
        for idx in 0..old_count {
            if row_count >= MAX_ROWS_V2 {
                break;
            }
            let p = c.rows_off + idx * ROW_V2;
            if !row_tag_ok(frag_bytes, p) {
                continue;
            }
            let ino = load_u64_le(frag_bytes, p);
            let mut si = slot_idx(ino, table_mask);
            for _probe in 0..32usize {
                let cur = slots[si];
                if cur == 0 {
                    if c.evicted_mask == 0 {
                        merged.extend_from_slice(&frag_bytes[p..p + ROW_V2]);
                    } else {
                        let m = load_u64_le(frag_bytes, p + 8);
                        let ch = load_u64_le(frag_bytes, p + 16);
                        let sf = load_u32_le(frag_bytes, p + 24);
                        let vs = (load_u32_le(frag_bytes, p + 28) & 0xFFFF) as u16 & keep_mask;
                        let mut bits: [u32; 8] = [0; 8];
                        for s in 0..FRAG_MAX_SLOTS {
                            if (vs & (1 << s as u16)) != 0 {
                                bits[s] = load_u32_le(frag_bytes, p + 32 + s * 4);
                            }
                        }
                        push_row_v2(&mut merged, ino, m, ch, sf, vs, &bits);
                    }
                    row_count += 1;
                    slots[si] = row_count as u32;
                    break;
                }
                let mp = (cur as usize - 1) * ROW_V2;
                if load_u64_le(&merged[..], mp) == ino {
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
    let final_tlen = next_pow2_min(row_count * 2);
    if final_tlen < table_len {
        let fmask = final_tlen - 1;
        let mut fslots = vec![0; final_tlen];
        let mv = &merged[..];
        for r in 0..row_count {
            let ino = load_u64_le(mv, r * ROW_V2);
            let mut si = slot_idx(ino, fmask);
            for _probe in 0..32usize {
                if fslots[si] == 0 {
                    fslots[si] = (r + 1) as u32;
                    break;
                }
                si = (si + 1) & fmask;
            }
        }
        table_len = final_tlen;
        slots = fslots;
    }
    // 4. Build optional DirSnap section (merging new dir_rows + existing valid DirSnap blob).
    let mut dir_blob = Vec::new();
    let mut dir_slots: Vec<u32> = Vec::new();
    let mut dir_count: usize = 0;
    let mut dir_tlen: usize = 0;
    if c.dir_snap_ok && (!log.dir_rows.is_empty() || c.dir_has_loaded) {
        let mut est_dirs =
            (if c.dir_has_loaded { c.dir_count } else { 0 }) + log.dir_rows.len() / 64 + 16;
        if est_dirs > MAX_DIRS_V2 {
            est_dirs = MAX_DIRS_V2;
        }
        dir_tlen = next_pow2_min(est_dirs * 2);
        let dir_mask = dir_tlen - 1;
        dir_slots = vec![0; dir_tlen];
        if !log.dir_rows.is_empty() {
            merge_dir_records(
                &log.dir_rows[..],
                &mut dir_blob,
                &mut dir_slots,
                dir_mask,
                &mut dir_count,
            );
        }
        if c.dir_has_loaded && c.dir_blob_end > c.dir_blob_off && c.dir_blob_end <= frag_bytes.len()
        {
            merge_dir_records(
                &frag_bytes[c.dir_blob_off..c.dir_blob_end],
                &mut dir_blob,
                &mut dir_slots,
                dir_mask,
                &mut dir_count,
            );
        }
        if dir_count > 0 {
            let compact_dtlen = next_pow2_min(dir_count * 2);
            if compact_dtlen < dir_tlen {
                let cmask = compact_dtlen - 1;
                let mut cslots = vec![0; compact_dtlen];
                let dbv = &dir_blob[..];
                let mut pos: usize = 0;
                while pos + DIR_REC_HDR <= dbv.len() {
                    let ino = load_u64_le(dbv, pos);
                    let nlen = load_u32_le(dbv, pos + 40) as usize;
                    let rlen = DIR_REC_HDR + nlen;
                    if pos + rlen > dbv.len() {
                        break;
                    }
                    let mut si = slot_idx(ino, cmask);
                    for _probe in 0..32usize {
                        if cslots[si] == 0 {
                            cslots[si] = (pos + 1) as u32;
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
    let dir_off = HEADER_V2 + table_len * 4 + row_count * ROW_V2;
    let dir_sec_len: usize = if dir_count > 0 {
        DIR_HEADER + dir_tlen * 4 + dir_blob.len()
    } else {
        0
    };
    let total_len = dir_off + dir_sec_len + FOOTER_V2;
    let mut out = Vec::with_capacity(total_len);
    // Header [0..88]
    out.extend_from_slice(&MAGIC_V2.to_le_bytes());
    out.extend_from_slice(&c.root.dev.to_le_bytes());
    out.extend_from_slice(&c.root.ino.to_le_bytes());
    out.extend_from_slice(&c.before.to_le_bytes());
    out.extend_from_slice(&(row_count as u32).to_le_bytes());
    out.extend_from_slice(&(table_len as u32).to_le_bytes());
    out.extend_from_slice(&c.active_slot_count.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    for s in 0..FRAG_MAX_SLOTS {
        out.extend_from_slice(&c.active_descs[s].to_le_bytes());
    }
    out.extend_from_slice(&dir_off.to_le_bytes());
    let hdr_crc = hash::xxh64(&out[..88], MAGIC_V2);
    out.extend_from_slice(&hdr_crc.to_le_bytes());
    // File hash table + dense rows
    for i in 0..table_len {
        out.extend_from_slice(&slots[i].to_le_bytes());
    }
    out.extend_from_slice(&merged[..]);
    // DirSnap section (if non-empty)
    if dir_count > 0 {
        let dh_start = out.len();
        out.extend_from_slice(&DIR_MAGIC.to_le_bytes());
        out.extend_from_slice(&(dir_count as u32).to_le_bytes());
        out.extend_from_slice(&(dir_tlen as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&c.dir_filter_sig.to_le_bytes());
        let dh_crc = hash::xxh64(&out[dh_start..dh_start + 24], MAGIC_V2);
        out.extend_from_slice(&dh_crc.to_le_bytes());
        for i in 0..dir_tlen {
            out.extend_from_slice(&dir_slots[i].to_le_bytes());
        }
        out.extend_from_slice(&dir_blob[..]);
    }
    // Footer
    out.extend_from_slice(&(MAGIC_V2 ^ row_count ^ dir_off).to_le_bytes());
    let dir = path::parent_in(path::host_flavor(), &c.path).unwrap_or_default();
    let _created = (|| -> Result<bool, os::Errno> {
        os::mkdir_all(&dir)?;
        Ok(true)
    })()
    .unwrap_or(false);
    if !cache_dir_is_safe_dir(&dir) {
        return;
    }
    let _saved = (|| -> Result<bool, os::Errno> {
        os::replace_file(&c.path, &out[..], os::Durability::RenameOnly)?;
        Ok(true)
    })()
    .unwrap_or(false);
}
