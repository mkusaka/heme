use crate::*;

// INTEGER PRIMARY KEY AUTOINCREMENT: sqlite_sequence bookkeeping.
pub const SEQ_CACHE_MAX: u64 = 64;

pub const SEQ_NAME_MAX: u64 = 256;

pub const SEQ_TOTAL_NAME_MAX: u64 = 4096;

#[derive(Clone, Copy, Debug)]
pub struct SeqRow {
    pub rowid: i64,
    pub seq: i64,
}

#[derive(Debug)]
pub struct SeqEntry {
    pub name: String,
    pub rowid: i64,
    pub seq: i64,
    pub serial: u8,
    pub seq_off: u32,
}

/// Transaction-scoped cache of a single-leaf sqlite_sequence page, stored in
/// Versions so every page write on `root`, rollback, rollback-to, seal, extent
/// shrink, and commit invalidates it automatically.
/// - `root == 0`: cold; reload on next access.
/// - `root == spec.root.raw && complete`: full snapshot of every row on `root`.
/// - `root == spec.root.raw && !complete`: uncacheable layout (multi-page,
///   overflow, duplicate names, > SEQ_CACHE_MAX rows, or non-canonical record).
#[derive(Debug)]
pub struct SeqTxCache {
    pub root: u32,
    pub complete: bool,
    pub schema: Epoch,
    pub snap: Epoch,
    pub lease: Epoch,
    pub ticket: Option<Ticket>,
    pub entries: Vec<SeqEntry>,
}

#[inline]
pub fn seq_cache_clear(cache: &mut SeqTxCache) {
    cache.root = 0;
    cache.complete = false;
    cache.ticket = None;
    if !cache.entries.is_empty() {
        cache.entries.clear();
    }
}

#[inline]
pub fn seq_cache_touch(cache: &mut SeqTxCache, page: PageId) {
    if cache.root != page.raw {
        return;
    }
    if cache.root != 0 {
        cache.root = 0;
        cache.complete = false;
        cache.ticket = None;
    }
}

#[inline]
pub fn seq_cache_matches(p: &Pager, cat: &Catalog, root: PageId) -> bool {
    p.fast_paths
        && matches!(p.phase, Phase::Editing)
        && p.edits.live.is_some()
        && root.raw >= 2
        && p.edits.seq.root == root.raw
        && p.edits.seq.schema.raw == cat.epoch.raw
        && p.edits.seq.snap.raw == p.snap.id.raw
        && p.edits.seq.lease.raw == p.lease.id.raw
        && cat.epoch.raw == p.schema_epoch.raw
}

#[inline]
pub fn seq_cache_can_use(p: &Pager, cat: &Catalog, root: PageId) -> bool {
    p.fast_paths
        && matches!(p.phase, Phase::Editing)
        && p.edits.live.is_some()
        && root.raw >= 2
        && cat.epoch.raw == p.schema_epoch.raw
}

#[inline]
pub fn seq_cache_find(cache: &SeqTxCache, name: &str) -> Option<u64> {
    for i in 0..cache.entries.len() as u64 {
        if name_eq(&cache.entries[i as usize].name, name) {
            return Some(i);
        }
    }
    None
}

pub fn seq_table(cat: &Catalog) -> Option<u64> {
    cat.schema.table_index("sqlite_sequence")
}

pub fn seq_scan(p: &mut Pager, cat: &Catalog, name: &str) -> Result<Option<SeqRow>, Error> {
    let Some(si) = seq_table(cat) else {
        return Ok(None);
    };
    if si >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let mut d = decode_new();
    let mut at = first(p, spec, &mut c)?;
    let mut found: Option<SeqRow> = None;
    while let Some(pos) = at {
        let rowid = place_rowid(p, spec, &c, pos)?;
        let data = payload_at(p, spec, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
        rec_fill(&d.bytes, 2, &mut d.left)?;
        let namev = rec_val(&d.bytes, &d.left, 0)?;
        let buf = Buf {
            row: &d.bytes,
            lits: b"",
            agg: b"",
        };
        if is_text(namev) {
            let bytes = val_bytes(namev, buf);
            let stored = bytes_to_str(bytes).unwrap_or_default();
            if name_eq(&stored, name) {
                let seqv = rec_val(&d.bytes, &d.left, 1)?;
                let seq = integer_value(seqv, buf);
                found = Some(SeqRow { rowid, seq });
                break;
            }
        }
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(found)
}

pub fn seq_load_leaf(p: &mut Pager, cat: &Catalog, spec: &TreeSpec) -> Result<bool, Error> {
    let t = fetch(p, spec.root, VisibilityAt::Current, ReadHint::Seek)?;
    let g = p.pool.geometry;
    let mut entries: Vec<SeqEntry> = Vec::new();
    let mut ok = true;
    let low = page_header_off(spec.root.raw);
    let mut name_bytes = 0u64;
    let mut d = decode_new();
    {
        let page = page_view(p, t)?;
        let n = tr_head(page, spec.root, g, spec)?;
        if !matches!(n.kind, NodeKind::TableLeaf) || n.count as u64 > SEQ_CACHE_MAX {
            ok = false;
        } else {
            for slot in 0..n.count {
                let (cell, maybe_data) = tr_cell_at(page, spec.root, g, n, slot)?;
                let Some(rowid) = cell.rowid else {
                    return Err(Error::Corrupt);
                };
                let Some(data) = maybe_data else {
                    ok = false;
                    break;
                };
                if data.first.is_some() {
                    ok = false;
                    break;
                }
                let start = data.off as u64;
                let end = start + data.local as u64;
                if end > g.usable || end > page.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let payload = &page[start as usize..end as usize];
                rec_fill(payload, 3, &mut d.left)?;
                if d.left.types.len() != 2 {
                    ok = false;
                    break;
                }
                let namev = rec_val(payload, &d.left, 0)?;
                if !is_text(namev) {
                    ok = false;
                    break;
                }
                let buf = Buf {
                    row: payload,
                    lits: b"",
                    agg: b"",
                };
                let bytes = val_bytes(namev, buf);
                let decoded = bytes_to_str(bytes);
                let Ok(stored) = &decoded else {
                    ok = false;
                    break;
                };
                if stored.len() as u64 > SEQ_NAME_MAX
                    || name_bytes + stored.len() as u64 > SEQ_TOTAL_NAME_MAX
                {
                    ok = false;
                    break;
                }
                let dup = 'find_1: {
                    for prev in entries.iter() {
                        if name_eq(&prev.name, stored) {
                            break 'find_1 true;
                        }
                    }
                    false
                };
                if dup {
                    ok = false;
                    break;
                }
                let seqv = rec_val(payload, &d.left, 1)?;
                let seq = integer_value(seqv, buf);
                let seq_serial = d.left.types[1];
                let mut seq_off = 0u32;
                if seq_serial >= 1 && seq_serial <= 6 && seq_serial == serial_int(seq) {
                    let w = tr_int_width(seq_serial);
                    let body_off = start + d.left.offs[1];
                    if body_off >= low && body_off + w <= end {
                        seq_off = body_off as u32;
                    }
                }
                name_bytes += stored.len() as u64;
                entries.push(SeqEntry {
                    name: stored.to_string(),
                    rowid,
                    seq,
                    serial: seq_serial as u8,
                    seq_off,
                });
            }
        }
    }
    p.edits.seq.root = spec.root.raw;
    p.edits.seq.schema = cat.epoch;
    p.edits.seq.snap = p.snap.id;
    p.edits.seq.lease = p.lease.id;
    if ok {
        p.edits.seq.entries = entries;
        p.edits.seq.complete = true;
        p.edits.seq.ticket = Some(t);
        Ok(true)
    } else {
        if !p.edits.seq.entries.is_empty() {
            p.edits.seq.entries.clear();
        }
        p.edits.seq.complete = false;
        p.edits.seq.ticket = None;
        Ok(false)
    }
}

pub fn seq_patch_value(
    p: &mut Pager,
    leaf: PageId,
    cached_ticket: Option<Ticket>,
    at: u32,
    bytes: &[u8],
) -> Result<Option<Ticket>, Error> {
    tr_maybe_materialize(p)?;
    let permit = permit_page(p, leaf, WriteCause::Existing)?;
    let w = match cached_ticket {
        Some(t) => writable_known(p, permit, t)?,
        None => writable(p, permit)?,
    };
    let (ws, wt, wi) = (w.frame.slot, w.frame.tag, w.frame.incarnation);
    patch_page(p, w, Patch::Replace(at, bytes))?;
    Ok(tr_ticket_after_patch(p, ws, wt, wi))
}

pub fn seq_max_rowid(p: &mut Pager, primary: &TreeSpec) -> Result<Option<i64>, Error> {
    let mut id = primary.root;
    let g = p.pool.geometry;
    let mut depth = 0u64;
    loop {
        if depth >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
        let page = page_view(p, t)?;
        let n = tr_table_head(page, id, g, primary)?;
        if tr_leaf(n.kind) {
            if n.count == 0 {
                if depth != 0 {
                    return Err(Error::Corrupt);
                }
                return Ok(None);
            }
            let (cell, _) = tr_cell_at(page, id, g, n, n.count - 1)?;
            let Some(r) = cell.rowid else {
                return Err(Error::Corrupt);
            };
            return Ok(Some(r));
        }
        let Some(right) = n.right else {
            return Err(Error::Corrupt);
        };
        id = right;
        depth += 1;
    }
}

pub fn seq_advance(p: &mut Pager, cat: &Catalog, name: &str, id: i64) -> Result<(), Error> {
    let mut cache: SeqCache = SeqCache::Unknown;
    seq_advance_cached(p, cat, name, id, &mut cache)
}

pub fn seq_scan_all(p: &mut Pager, spec: &TreeSpec, name: &str) -> Result<Vec<SeqRow>, Error> {
    let mut found: Vec<SeqRow> = Vec::new();
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Asc);
    let mut d = decode_new();
    let mut at = first(p, spec, &mut c)?;
    while let Some(pos) = at {
        let rowid = place_rowid(p, spec, &c, pos)?;
        let data = payload_at(p, spec, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
        rec_fill(&d.bytes, 2, &mut d.left)?;
        let namev = rec_val(&d.bytes, &d.left, 0)?;
        let buf = Buf {
            row: &d.bytes,
            lits: b"",
            agg: b"",
        };
        if is_text(namev) {
            let bytes = val_bytes(namev, buf);
            let stored = bytes_to_str(bytes).unwrap_or_default();
            if name_eq(&stored, name) {
                let seqv = rec_val(&d.bytes, &d.left, 1)?;
                let seq = integer_value(seqv, buf);
                found.push(SeqRow { rowid, seq });
            }
        }
        at = advance(p, spec, &mut c, &mut d)?;
    }
    Ok(found)
}

pub fn seq_rename(p: &mut Pager, cat: &Catalog, from: &str, to: &str) -> Result<(), Error> {
    seq_cache_clear(&mut p.edits.seq);
    let Some(si) = seq_table(cat) else {
        return Ok(());
    };
    if si >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
    let rows = seq_scan_all(p, spec, from)?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut tw = tree_work();
    let mut bytes = Bytes::new();
    for &row in rows.iter() {
        let vals: Vec<OwnedVal> = vec![ss_text(to), OwnedVal::Int(row.seq)];
        bytes.clear();
        put_record(&vals, row.rowid, &[], &mut bytes)?;
        change_cell(
            p,
            spec,
            Change::Replace(Key::Rowid(row.rowid), &bytes),
            &mut tw,
        )?;
    }
    Ok(())
}

pub fn seq_delete(p: &mut Pager, cat: &Catalog, name: &str) -> Result<(), Error> {
    seq_cache_clear(&mut p.edits.seq);
    let Some(si) = seq_table(cat) else {
        return Ok(());
    };
    if si >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
    let rows = seq_scan_all(p, spec, name)?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut tw = tree_work();
    for &row in rows.iter() {
        change_cell(p, spec, Change::Remove(Key::Rowid(row.rowid)), &mut tw)?;
    }
    Ok(())
}

/// One statement's view of its sqlite_sequence row. A multi-row INSERT with
/// no triggers or upsert is the only writer of that row while it runs, so the
/// row is scanned once and then read and advanced from here.
#[derive(Clone, Copy, Debug)]
pub enum SeqCache {
    Unknown,
    Missing,
    Row(SeqRow),
}

pub fn seq_cached(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    cache: &mut SeqCache,
) -> Result<Option<SeqRow>, Error> {
    match *cache {
        SeqCache::Row(row) => return Ok(Some(row)),
        SeqCache::Missing => return Ok(None),
        SeqCache::Unknown => {}
    }
    let Some(si) = seq_table(cat) else {
        *cache = SeqCache::Missing;
        return Ok(None);
    };
    if si >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
    if seq_cache_can_use(p, cat, spec.root) {
        let ready = if seq_cache_matches(p, cat, spec.root) {
            p.edits.seq.complete
        } else {
            seq_load_leaf(p, cat, spec)?
        };
        if ready {
            if let Some(i) = seq_cache_find(&p.edits.seq, name) {
                let entry = &p.edits.seq.entries[i as usize];
                let row = SeqRow {
                    rowid: entry.rowid,
                    seq: entry.seq,
                };
                *cache = SeqCache::Row(row);
                return Ok(Some(row));
            }
            *cache = SeqCache::Missing;
            return Ok(None);
        }
    }
    let found = seq_scan(p, cat, name)?;
    *cache = match found {
        Some(row) => SeqCache::Row(row),
        None => SeqCache::Missing,
    };
    Ok(found)
}

/// `autoinc_next_id` that reads the sequence through `cache`. Like SQLite,
/// an empty table starts at 1 even below a negative sequence.
pub fn autoinc_next_cached(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    primary: &TreeSpec,
    cache: &mut SeqCache,
) -> Result<i64, Error> {
    let seq = match seq_cached(p, cat, name, cache)? {
        Some(row) => row.seq,
        None => 0,
    };
    let maxid = if p.fast_paths {
        match seq_max_rowid(p, primary)? {
            Some(last) => {
                if last > seq {
                    last
                } else {
                    seq
                }
            }
            None => {
                if seq > 0 {
                    seq
                } else {
                    0
                }
            }
        }
    } else {
        let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Desc);
        let top = first(p, primary, &mut c)?;
        if let Some(pos) = top {
            let last = place_rowid(p, primary, &c, pos)?;
            if last > seq { last } else { seq }
        } else if seq > 0 {
            seq
        } else {
            0
        }
    };
    if maxid == i64::MAX {
        return Err(Error::Full);
    }
    Ok(maxid + 1)
}

/// Raise the sequence to cover `id`: the one sqlite_sequence writer. It
/// skips the scan and the write when `cache` already covers `id`.
pub fn seq_advance_cached(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    id: i64,
    cache: &mut SeqCache,
) -> Result<(), Error> {
    let old = seq_cached(p, cat, name, cache)?;
    let want: i64 = if let Some(row) = old {
        if row.seq >= id {
            return Ok(());
        }
        id
    } else if id > 0 {
        id
    } else {
        0
    };
    let Some(si) = seq_table(cat) else {
        return Err(Error::Corrupt);
    };
    if si >= cat.tables.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[cat.tables[si as usize].primary.raw as usize];
    if let Some(old_row) = old
        && seq_cache_can_use(p, cat, spec.root)
    {
        let ready = if seq_cache_matches(p, cat, spec.root) {
            p.edits.seq.complete
        } else {
            seq_load_leaf(p, cat, spec)?
        };
        if ready && let Some(i) = seq_cache_find(&p.edits.seq, name) {
            let entry = &p.edits.seq.entries[i as usize];
            let want_serial = serial_int(want);
            if entry.rowid == old_row.rowid
                && entry.name == *name
                && entry.seq_off != 0
                && entry.serial as u64 == want_serial
            {
                let rowid = entry.rowid;
                let off = entry.seq_off;
                let w = tr_int_width(want_serial);
                let ticket = p.edits.seq.ticket;
                let mut buf = [0; 8];
                let bits = want as u64;
                for k in 0..w {
                    buf[k as usize] = ((bits >> ((w - 1 - k) * 8)) & 0xff) as u8;
                }
                let next_t = seq_patch_value(p, spec.root, ticket, off, &buf[..w as usize])?;
                p.edits.seq.entries[i as usize].seq = want;
                p.edits.seq.ticket = next_t;
                p.edits.seq.complete = true;
                p.edits.seq.root = spec.root.raw;
                *cache = SeqCache::Row(SeqRow { rowid, seq: want });
                return Ok(());
            }
        }
    }
    let vals: Vec<OwnedVal> = vec![ss_text(name), OwnedVal::Int(want)];
    let mut bytes = Bytes::new();
    let mut tw = tree_work();
    let rowid = match old {
        Some(row) => {
            put_record(&vals, row.rowid, &[], &mut bytes)?;
            change_cell(
                p,
                spec,
                Change::Replace(Key::Rowid(row.rowid), &bytes),
                &mut tw,
            )?;
            row.rowid
        }
        None => {
            let mut d = decode_new();
            let rowid = mu_next_id(p, spec, "sqlite_sequence", &mut d)?;
            put_record(&vals, rowid, &[], &mut bytes)?;
            change_cell(p, spec, Change::Add(Key::Rowid(rowid), &bytes), &mut tw)?;
            rowid
        }
    };
    *cache = SeqCache::Row(SeqRow { rowid, seq: want });
    Ok(())
}

pub fn autoinc_next_id(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    primary: &TreeSpec,
) -> Result<i64, Error> {
    let mut cache: SeqCache = SeqCache::Unknown;
    autoinc_next_cached(p, cat, name, primary, &mut cache)
}
