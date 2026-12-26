pub mod plan;
pub mod probe;
pub mod scan;
pub use plan::*;
pub use probe::*;
pub use scan::*;

use crate::*;

pub const EMPTY_SLOT: u32 = u32::MAX;

pub const MIN_INDEX_PROBE_ROWS: u64 = 64;

pub const MAX_EST_ROWS: u64 = 1_000_000_000;

pub const INDEX_BATCH_CAP: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailWhere {
    Defer,
    Inline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdxScanMode {
    RangeAsc,
    RangeDesc,
    UniqueEqAsc,
    UniqueEqDesc,
}

/// Both sides use the same comparison affinity. Keep the ON predicate unless
/// the probe proves equality. Runs preserve the input order of duplicate keys.
#[derive(Clone, Copy, Debug)]
pub struct JoinKey {
    pub left: u32,
    pub right: u32,
    pub coll: Collation,
    pub mode: KeyCoercion,
    pub matched: ExprId,
    pub can_strip: bool,
}

#[derive(Debug)]
pub struct Lookup {
    pub keys: Vec<JoinKey>,
    pub positions: SecureMap<Vec<u8>, u64>,
    pub runs: Vec<Vec<u64>>,
    pub key_has_real: Vec<bool>,
}

/// Flat-chained hash index for strictly INTEGER build keys. Rows are inserted
/// in reverse order so walking a bucket chain preserves ascending build-row
/// order without a separate tail array. When `rows` is empty, slot `i` maps
/// directly to `rel.rows[i]`; otherwise `rows[i]` stores the source row index.
#[derive(Debug)]
pub struct IntLookup {
    pub key: JoinKey,
    pub head: Vec<u32>,
    pub next: Vec<u32>,
    pub keys: Vec<i64>,
    pub rows: Vec<u32>,
    pub mask: u64,
    pub hash_key: SipKey,
}

/// Flat-chained hash index for strictly INTEGER 2-column composite build keys.
/// Rows are inserted in reverse order so walking a bucket chain preserves
/// ascending build-row order without a separate tail array.
#[derive(Debug)]
pub struct Int2Lookup {
    pub k0: JoinKey,
    pub k1: JoinKey,
    pub head: Vec<u32>,
    pub next: Vec<u32>,
    pub keys0: Vec<i64>,
    pub keys1: Vec<i64>,
    pub rows: Vec<u32>,
    pub mask: u64,
    pub hash_key: SipKey,
}

#[derive(Clone, Copy, Debug)]
pub enum Residual {
    All,
    None,
    One(ExprId),
}

/// Per-step metadata for a direct secondary-index or clustered-PK join probe
/// covering 1..=MAX_INDEX_EQ leading equality columns.
#[derive(Debug)]
pub struct IndexProbe {
    pub keys: [JoinKey; 4],
    pub index_keys: [IndexKey; 4],
    pub probe_affs: [Affinity; 4],
    pub eq_count: u8,
    pub table_idx: u64,
    pub root: u32,
    pub arity: u64,
    pub tail: IndexTail,
    pub unique_single: bool,
    pub slots: Vec<u64>,
    pub primary: Vec<IndexKey>,
}

/// Identity of the borrowed clustered page currently copied into `ScanBuffers.page`.
#[derive(Debug)]
pub struct ClusteredPageCache {
    pub pgno: u32,
    pub slot: u32,
    pub usable: u64,
    pub inc: u64,
    pub content: u64,
    pub mutation: u64,
    pub schema_epoch: u64,
    pub snap_id: u64,
    pub lease_id: u64,
    pub version: VersionKey,
}

/// Reusable scratch buffers kept per join step for rowid and index probes.
#[derive(Debug)]
pub struct ProbeState {
    pub ic: IndexCursor,
    pub buf: ScanBuffers,
    pub cpage: ClusteredPageCache,
    pub key_buf: Bytes,
    pub key_peak: u64,
    pub cell_tmp: Bytes,
    pub target: Vec<OwnedVal>,
    pub leaf_gen: u64,
    pub leaf_root: u32,
    pub leaf_pgno: u32,
    pub leaf_slot: u32,
    pub leaf_inc: u64,
    pub leaf_content: u64,
    pub leaf_layout: SeekLayout,
    pub leaf_bounds: RowRange,
    pub leaf_strict_bounds: bool,
    pub leaf_root_budget: u64,
    pub leaf_sub_budget: u64,
    pub leaf_depth: u64,
    pub root_gen: u64,
    pub root_pgno: u32,
    pub root_slot: u32,
    pub root_inc: u64,
    pub root_content: u64,
    pub root_layout: SeekLayout,
}

/// Demanded-column projection for one physical base-table source.
#[derive(Debug)]
pub struct SourceScan {
    pub is_base: bool,
    pub pack: bool,
    pub width: u64,
    pub scan: Query,
    pub demanded: Vec<u32>,
    pub packed_locals: Vec<u32>,
    pub has_rowid: bool,
    pub need_rowid: bool,
    pub fast_load: bool,
    pub fast_need: u8,
    pub fast_count: u8,
    pub fast_slot: [u8; 4],
    pub fast_dst: [u16; 4],
    pub fast_real: [bool; 4],
}

pub fn empty_source_scan() -> SourceScan {
    SourceScan {
        is_base: false,
        pack: false,
        width: 0,
        scan: empty_query(),
        demanded: Vec::new(),
        packed_locals: Vec::new(),
        has_rowid: false,
        need_rowid: false,
        fast_load: false,
        fast_need: 0,
        fast_count: 0,
        fast_slot: [0; 4],
        fast_dst: [0; 4],
        fast_real: [false; 4],
    }
}

pub fn step_packing(sscan: &SourceScan) -> (bool, Vec<u32>) {
    if sscan.is_base && sscan.pack {
        (true, sscan.packed_locals.clone())
    } else {
        (false, Vec::new())
    }
}

/// Entry path for a base table or already-materialized join source.
#[derive(Clone, Copy, Debug)]
pub enum SourceAccess {
    Materialized(u64),
    Empty,
    RowidPoint(i64),
    RowidRange(RowRange),
    IndexScan(IndexPlan, bool, bool),
    FullTable,
}

#[derive(Debug)]
pub struct SourceEstimate {
    pub access: SourceAccess,
    pub table_rows: u64,
    pub est_rows: u64,
    pub selective: bool,
}

#[derive(Debug)]
pub enum JoinStep {
    Walk(Residual),
    WalkRows(Vec<u64>, Residual),
    Probe(Lookup, Residual),
    ProbeInt(IntLookup, Residual),
    ProbeInt2(Int2Lookup, Residual),
    ProbeRowid(JoinKey, u64, Residual),
    ProbeIndex(IndexProbe, Residual),
    Tvf(TvfKind, Vec<ExprId>, Residual),
}

#[derive(Debug)]
pub struct StepPlan {
    pub source: u64,
    pub start: u64,
    pub width: u64,
    pub packed: bool,
    pub packed_locals: Vec<u32>,
    pub step: JoinStep,
    /// Conjuncts checked before a row counts as matched (used for reordered
    /// inner joins where ON/WHERE conjuncts are attached once fully bound).
    pub on_filters: Vec<ExprId>,
    /// Conjuncts from WHERE checked after a step produces a row (matched or
    /// LEFT JOIN NULL-padded), so outer-join padding is never altered.
    pub post_filters: Vec<ExprId>,
}

#[derive(Debug)]
pub struct Conjunct {
    pub expr: ExprId,
    pub from_where: bool,
    pub srcs: Vec<u64>,
    pub max_src: u64,
    pub assigned: bool,
}

#[derive(Debug)]
pub struct Kept {
    pub active: bool,
    pub applied: bool,
    pub rows: Vec<u64>,
}

#[derive(Debug)]
pub struct InnerPlan {
    pub steps: Vec<StepPlan>,
    pub plan: Plan,
    pub empty: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CandScore {
    pub tier: u64,
    pub probe_rank: u64,
    pub equi: u64,
    pub rows: u64,
    pub preds: u64,
    pub source: u64,
}

pub fn empty_probe_state() -> ProbeState {
    ProbeState {
        ic: IndexCursor {
            frames: Vec::new(),
            spare: Bytes::new(),
            next_page: None,
            remaining: 0,
            scratch: Bytes::new(),
            rec: Rec {
                types: Vec::new(),
                offs: Vec::new(),
                body: 0,
            },
            borrowed: true,
            phase: 0,
            has_seek: false,
            seek_mode: 0,
            seek_flags: 0,
            seek_unique: false,
            seek_aff: Affinity::None,
            seek_rng_aff: Affinity::None,
            seek_tail: IndexTail::Rowid,
            seek_root: 0,
            seek_arity: 0,
            seek_eq: 0,
            seek_lo: 0,
            seek_hi: 0,
            seek_t_off: 0,
            seek_t_len: 0,
            seek_col0: 0,
            seek_rng_col: 0,
            seek_plan: Vec::new(),
            no_shortcut: false,
            exhausted: false,
            exhaust_depth: 0,
            exhaust_pgno: 0,
            exhaust_at: 0,
        },
        buf: ScanBuffers::empty(),
        key_buf: Bytes::new(),
        cell_tmp: Bytes::new(),
        target: Vec::new(),
        cpage: ClusteredPageCache {
            pgno: 0,
            slot: 0,
            usable: 0,
            inc: 0,
            content: 0,
            mutation: 0,
            schema_epoch: 0,
            snap_id: 0,
            lease_id: 0,
            version: VersionKey::Virtual(Epoch { raw: 0 }),
        },
        key_peak: 0,
        leaf_gen: 0,
        leaf_root: 0,
        leaf_pgno: 0,
        leaf_slot: 0,
        leaf_inc: 0,
        leaf_content: 0,
        leaf_layout: SeekLayout {
            header: PageLayout {
                kind: 0,
                first: 0,
                count: 0,
                content: 0,
            },
            low: 0,
            high: 0,
        },
        leaf_bounds: RowRange {
            lo: i64::MIN,
            hi: i64::MAX,
        },
        leaf_strict_bounds: false,
        leaf_root_budget: 0,
        leaf_sub_budget: 0,
        leaf_depth: 0,
        root_gen: 0,
        root_pgno: 0,
        root_slot: 0,
        root_inc: 0,
        root_content: 0,
        root_layout: SeekLayout {
            header: PageLayout {
                kind: 0,
                first: 0,
                count: 0,
                content: 0,
            },
            low: 0,
            high: 0,
        },
    }
}

#[inline]
pub fn is_src_rowid_local(table: &Table, local: u64) -> bool {
    if table.without_rowid {
        return false;
    }
    if local == 0 {
        return true;
    }
    matches!(table.rowid_alias, Some(a) if local == a as u64 + 1)
}

#[inline]
pub fn local_to_table_col(table: &Table, local: u64) -> Option<u32> {
    if table.without_rowid {
        if local < table.cols.len() as u64 {
            return Some(local as u32);
        }
        return None;
    }
    if local == 0 || local > table.cols.len() as u64 {
        return None;
    }
    Some((local - 1) as u32)
}

#[inline]
pub fn table_ref_of(table: &Table) -> TableRef<'_> {
    TableRef {
        cols: &table.cols,
        without_rowid: table.without_rowid,
        rowid_alias: table.rowid_alias,
        root: table.root,
        generated: Some(&table.generated),
    }
}

pub fn build_source_scan(
    q: &Query,
    table: &Table,
    start: u64,
    width: u64,
) -> Result<SourceScan, Error> {
    let has_rowid: bool = !table.without_rowid;
    let rowid_off: u64 = if has_rowid { 1 } else { 0 };
    let ncols = table.cols.len() as u64;
    let mut demand = vec![false; ncols as usize];
    let mut need_rowid = false;
    for &node in q.exprs.iter() {
        let gcol = match node.kind {
            ExprKind::Col(ci) => Some(ci),
            ExprKind::CmpCol(x) => Some(x.col),
            _ => None,
        };
        if let Some(ci) = gcol {
            let cu = ci as u64;
            if cu >= start && cu < start + width {
                let local: u64 = cu - start;
                if has_rowid && local == 0 {
                    need_rowid = true;
                } else if let Some(tc) = local_to_table_col(table, local) {
                    demand[tc as usize] = true;
                }
            }
        }
    }
    let src = table_ref_of(table);
    let mut scan = empty_query();
    scan.sql = q.sql;
    let has_dflt = 'find_1: {
        for j in 0..ncols {
            if !matches!(table.cols[j as usize].dflt, Dflt::None) {
                break 'find_1 true;
            }
        }
        false
    };
    if has_dflt {
        bind_defaults(&mut scan, src)?;
    }
    let mut demanded: Vec<u32> = Vec::new();
    let mut packed_locals: Vec<u32> = Vec::new();
    if has_rowid && need_rowid {
        packed_locals.push(0);
    }
    let mut has_virt = false;
    for j in 0..ncols {
        if !demand[j as usize] {
            continue;
        }
        let col = j as u32;
        demanded.push(col);
        packed_locals.push((j + rowid_off) as u32);
        if table.cols[j as usize].generated_virtual {
            has_virt = true;
        }
        let end = tree_slot(src, col);
        if end > scan.need {
            scan.need = end;
        }
        if end > 0 {
            if scan.resident.is_empty() {
                scan.resident = vec![false; ncols as usize];
            }
            if (scan.resident.len() as u64) < end {
                scan.resident
                    .reserve((end - scan.resident.len() as u64) as usize);
            }
            while (scan.resident.len() as u64) < end {
                scan.resident.push(false);
            }
            scan.resident[(end - 1) as usize] = true;
        }
    }
    if has_virt {
        for ci in 0..ncols {
            let slot = table.cols[ci as usize].slot;
            if slot >= 0 && slot as u64 + 1 > scan.need {
                scan.need = slot as u64 + 1;
            }
        }
        if (scan.resident.len() as u64) < scan.need {
            scan.resident
                .reserve((scan.need - scan.resident.len() as u64) as usize);
        }
        while (scan.resident.len() as u64) < scan.need {
            scan.resident.push(true);
        }
        for item in scan.resident.iter_mut() {
            *item = true;
        }
    }
    scan.need_cmp = scan.need;
    let mut fast_load = !has_virt && demanded.len() <= 4 && scan.need <= 8;
    let mut fast_slot = [0; 4];
    let mut fast_dst = [0; 4];
    let mut fast_real = [false; 4];
    if fast_load {
        for i in 0..demanded.len() as u64 {
            let col = demanded[i as usize];
            let dst: u64 = rowid_off + col as u64;
            if dst > 65535 {
                fast_load = false;
                break;
            }
            fast_dst[i as usize] = dst as u16;
            if is_rowid_col(src, col) {
                fast_slot[i as usize] = 0xff;
                fast_real[i as usize] = false;
            } else {
                let slot = table.cols[col as usize].slot;
                if slot < 0 || slot >= 8 || slot as u64 >= scan.need {
                    fast_load = false;
                    break;
                }
                fast_slot[i as usize] = slot as u8;
                fast_real[i as usize] = matches!(table.cols[col as usize].affinity, Affinity::Real);
            }
        }
    }
    let fast_need: u8 = if fast_load { scan.need as u8 } else { 0 };
    let fast_count: u8 = if fast_load {
        demanded.len() as u64 as u8
    } else {
        0
    };
    // Pack only when skipping at least two slots (or every slot); dense and
    // rowid-only-excluded widths avoid per-row packed_locals indirection.
    let pack = width > 0 && (packed_locals.is_empty() || packed_locals.len() as u64 + 2 <= width);
    Ok(SourceScan {
        is_base: true,
        pack,
        width,
        scan,
        demanded,
        packed_locals,
        has_rowid,
        need_rowid,
        fast_load,
        fast_need,
        fast_count,
        fast_slot,
        fast_dst,
        fast_real,
    })
}

/// Estimates the row count of a table b-tree from at most two cached pool reads.
/// Leaf roots return their exact cell count.
pub fn estimate_table_rows(p: &mut Pager, root: u32) -> Result<u64, Error> {
    let u = usable(p);
    let (is_leaf, count, child) = {
        let t = fetch(
            p,
            PageId { raw: root },
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        let page = &page_view(p, t)?[..u as usize];
        let hdr = page_header_off(root);
        let h = page_layout(page, hdr)?;
        if h.kind == PAGE_LEAF_TABLE || h.kind == PAGE_LEAF_INDEX {
            (true, h.count, 0)
        } else if h.kind == PAGE_INTERIOR_TABLE || h.kind == PAGE_INTERIOR_INDEX {
            let first: u32 = if h.count == 0 {
                page_right_child(page, hdr)?
            } else {
                be32(page, h.cell(page, 0)?)?
            };
            (false, h.count, first)
        } else {
            return Err(Error::Corrupt);
        }
    };
    if is_leaf {
        return Ok(count);
    }
    let children: u64 = count + 1;
    if child < 2 || child as u64 > page_count(p) {
        return Ok(MAX_EST_ROWS.min(children * 64));
    }
    let ct = fetch(
        p,
        PageId { raw: child },
        VisibilityAt::Current,
        ReadHint::Seek,
    )?;
    let cpage = &page_view(p, ct)?[..u as usize];
    let ch = page_layout(cpage, 0)?;
    let est: u64 = if ch.kind == PAGE_LEAF_TABLE || ch.kind == PAGE_LEAF_INDEX {
        children.saturating_mul(ch.count.max(1))
    } else {
        children.saturating_mul(ch.count + 1).saturating_mul(64)
    };
    Ok(MAX_EST_ROWS.min(est.max(1)))
}

pub fn equi_key_from(
    q: &Query,
    t: TableRef<'_>,
    op: ExprBin,
    a: u32,
    b: u32,
    left: u32,
    right: u32,
    start: u64,
    e: ExprId,
) -> Option<JoinKey> {
    if (right as u64) < start {
        return None;
    }
    let lhs = q.facts[op.lhs.raw as usize].aff;
    let rhs = q.facts[op.rhs.raw as usize].aff;
    let mode = coercion(lhs, rhs);
    if matches!(mode, KeyCoercion::Text) {
        // A derived TEXT column can carry a number. Two numbers compare
        // numerically even when their TEXT keys differ (1 and 1.0).
        let text_col = if matches!(lhs, Affinity::Text) { a } else { b };
        if !q.sources[t.cols[text_col as usize].source as usize].is_base_table {
            return None;
        }
    }
    let coll = comparison_coll(q, op.lhs, op.rhs);
    let can_strip = matches!(coll, Collation::Binary)
        && lhs == t.cols[a as usize].affinity
        && rhs == t.cols[b as usize].affinity;
    Some(JoinKey {
        left,
        right: right - start as u32,
        coll,
        mode,
        matched: e,
        can_strip,
    })
}

#[derive(Clone, Copy, Debug)]
pub enum ProbeTarget {
    Rowid,
    Clustered(bool),
    Index { idx: u64, unique_full: bool },
}

impl ProbeTarget {
    pub fn is_unique_full(self) -> bool {
        match self {
            ProbeTarget::Rowid => true,
            ProbeTarget::Clustered(unique_full) | ProbeTarget::Index { unique_full, .. } => {
                unique_full
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProbeMatch {
    pub target: ProbeTarget,
    pub eq_count: u8,
    pub key_idxs: [u32; 4],
}

pub fn probe_match_score(pm: ProbeMatch) -> u64 {
    match pm.target {
        ProbeTarget::Rowid => 10_000,
        ProbeTarget::Clustered(true) => 8_000,
        ProbeTarget::Clustered(false) => pm.eq_count as u64 * 100 + 50,
        ProbeTarget::Index {
            unique_full: true, ..
        } => 6_000,
        ProbeTarget::Index {
            unique_full: false, ..
        } => pm.eq_count as u64 * 100,
    }
}

pub fn usable_table_index(ix: &DbIndex, table: &Table) -> bool {
    name_eq(&ix.table, &table.name)
        && ix.predicate.is_empty()
        && ix.layout.arity > 0
        && ix.root >= 2
        && !ix.layout.keys.is_empty()
}

pub fn primary_locator(
    schema: &Schema,
    table: &Table,
    ix_idx: u64,
) -> Result<Option<(Vec<IndexKey>, Vec<u64>)>, Error> {
    let Some(cluster) = &table.cluster else {
        return Ok(None);
    };
    if !cluster.ordered {
        return Ok(None);
    }
    let primary = cluster.terms.clone();
    let slots = locator_slots(&schema.indexes[ix_idx as usize].layout.keys, &primary)?;
    Ok(Some((primary, slots)))
}

pub fn index_primary_locator(
    schema: &Schema,
    table: &Table,
    tail: IndexTail,
) -> Result<(Vec<IndexKey>, Vec<u64>), Error> {
    if let IndexTail::Primary(ix_idx) = tail {
        if let Some(pair) = primary_locator(schema, table, ix_idx)? {
            return Ok(pair);
        }
        return Err(Error::Unsupported);
    }
    Ok((Vec::new(), Vec::new()))
}

/// Matches the longest contiguous leading equality prefix of `terms` (up to
/// `MAX_INDEX_EQ`) against `keys`, requiring exact collation equality.
pub fn match_index_prefix(table: &Table, terms: &[IndexKey], keys: &[JoinKey]) -> (u8, [u32; 4]) {
    let limit = (terms.len() as u64).min(MAX_INDEX_EQ);
    let mut idxs = [0; 4];
    let mut eq: u64 = 0;
    for ti in 0..limit {
        let term = terms[ti as usize];
        if matches!(term.coll, Collation::Unknown) {
            break;
        }
        if term.column as u64 >= table.cols.len() as u64 {
            break;
        }
        let col = &table.cols[term.column as usize];
        if col.generated_virtual || col.slot < 0 {
            break;
        }
        let mut found: Option<u64> = None;
        let mut found_fast = false;
        for j in 0..keys.len() as u64 {
            let k = keys[j as usize];
            let Some(tc) = local_to_table_col(table, k.right as u64) else {
                continue;
            };
            if tc != term.column || k.coll != term.coll {
                continue;
            }
            // A numeric comparison can match several distinct TEXT or BLOB index keys.
            if matches!(k.mode, KeyCoercion::Number) && !numeric_affinity(col.affinity) {
                continue;
            }
            let fast = k.can_strip && matches!(k.mode, KeyCoercion::Number);
            if found.is_none() || (fast && !found_fast) {
                found = Some(j);
                found_fast = fast;
            }
        }
        let Some(pick) = found else {
            break;
        };
        idxs[eq as usize] = pick as u32;
        eq += 1;
    }
    (eq as u8, idxs)
}

/// Finds the best direct rowid, clustered PK, or composite secondary index
/// probe on `table` given all ready equi-join keys `keys`.
pub fn find_best_join_probe(
    schema: &Schema,
    table: &Table,
    hint: &IndexHint,
    keys: &[JoinKey],
) -> Option<ProbeMatch> {
    for j in 0..keys.len() as u64 {
        let k = keys[j as usize];
        if is_src_rowid_local(table, k.right as u64) && k.can_probe_int() {
            return Some(ProbeMatch {
                target: ProbeTarget::Rowid,
                eq_count: 1,
                key_idxs: [j as u32, 0, 0, 0],
            });
        }
    }
    if matches!(hint, IndexHint::Table) || matches!(hint, IndexHint::Force(_)) {
        return None;
    }
    let mut best: Option<ProbeMatch> = None;
    let mut best_sc: u64 = 0;
    if table.without_rowid
        && let Some(cluster) = &table.cluster
        && cluster.ordered
        && !cluster.terms.is_empty()
    {
        let (eq, idxs) = match_index_prefix(table, &cluster.terms, keys);
        if eq > 0 {
            let unique_full = eq as u64 == cluster.terms.len() as u64;
            let cand = ProbeMatch {
                target: ProbeTarget::Clustered(unique_full),
                eq_count: eq,
                key_idxs: idxs,
            };
            best_sc = probe_match_score(cand);
            best = Some(cand);
        }
    }
    for i in 0..schema.indexes.len() as u64 {
        let ix = &schema.indexes[i as usize];
        if !usable_table_index(ix, table) {
            continue;
        }
        let (eq, idxs) = match_index_prefix(table, &ix.layout.keys, keys);
        if eq == 0 {
            continue;
        }
        let unique_full = ix.unique && eq as u64 == ix.layout.keys.len() as u64;
        let cand = ProbeMatch {
            target: ProbeTarget::Index {
                idx: i,
                unique_full,
            },
            eq_count: eq,
            key_idxs: idxs,
        };
        let sc = probe_match_score(cand);
        if best.is_none() || sc > best_sc {
            best = Some(cand);
            best_sc = sc;
        }
    }
    best
}

pub fn fill_index_probe_keys(
    table: &Table,
    terms: &[IndexKey],
    keys: &[JoinKey],
    pm: ProbeMatch,
    pkeys: &mut [JoinKey; 4],
    ikeys: &mut [IndexKey; 4],
    paffs: &mut [Affinity; 4],
) -> bool {
    let eq_n = pm.eq_count as u64;
    if eq_n > terms.len() as u64 {
        return false;
    }
    for j in 0..eq_n {
        let k = keys[pm.key_idxs[j as usize] as u64 as usize];
        let Some(tc) = local_to_table_col(table, k.right as u64) else {
            return false;
        };
        let ab = table.cols[tc as usize].affinity;
        // A direct comparison must suppress the index's TEXT conversion.
        pkeys[j as usize] = k;
        ikeys[j as usize] = terms[j as usize];
        paffs[j as usize] = if matches!(k.mode, KeyCoercion::Direct) {
            Affinity::Blob
        } else {
            ab
        };
    }
    true
}

pub fn build_index_probe(
    schema: &Schema,
    table_idx: u64,
    table: &Table,
    keys: &[JoinKey],
    pm: ProbeMatch,
) -> Result<Option<IndexProbe>, Error> {
    let eq_n = pm.eq_count as u64;
    if eq_n == 0 || eq_n > MAX_INDEX_EQ {
        return Ok(None);
    }
    let empty_jk = JoinKey {
        left: 0,
        right: 0,
        coll: Collation::Binary,
        mode: KeyCoercion::Direct,
        matched: expr_id(0),
        can_strip: false,
    };
    let mut pkeys = [empty_jk; 4];
    let mut ikeys = [EMPTY_INDEX_KEY; 4];
    let mut paffs = [Affinity::None; 4];
    match pm.target {
        ProbeTarget::Rowid => Ok(None),
        ProbeTarget::Clustered(unique_full) => {
            let Some(cluster) = &table.cluster else {
                return Ok(None);
            };
            if !fill_index_probe_keys(
                table,
                &cluster.terms,
                keys,
                pm,
                &mut pkeys,
                &mut ikeys,
                &mut paffs,
            ) {
                return Ok(None);
            }
            Ok(Some(IndexProbe {
                keys: pkeys,
                index_keys: ikeys,
                probe_affs: paffs,
                eq_count: pm.eq_count,
                table_idx,
                root: table.root,
                arity: cluster.terms.len() as u64,
                tail: IndexTail::Clustered(table_idx),
                unique_single: unique_full,
                slots: Vec::new(),
                primary: Vec::new(),
            }))
        }
        ProbeTarget::Index { idx, unique_full } => {
            let ix = &schema.indexes[idx as usize];
            if !fill_index_probe_keys(
                table,
                &ix.layout.keys,
                keys,
                pm,
                &mut pkeys,
                &mut ikeys,
                &mut paffs,
            ) {
                return Ok(None);
            }
            let (tail, slots, primary) = if table.without_rowid {
                let Some((prim, loc)) = primary_locator(schema, table, idx)? else {
                    return Ok(None);
                };
                (IndexTail::Primary(idx), loc, prim)
            } else {
                (IndexTail::Rowid, Vec::new(), Vec::new())
            };
            Ok(Some(IndexProbe {
                keys: pkeys,
                index_keys: ikeys,
                probe_affs: paffs,
                eq_count: pm.eq_count,
                table_idx,
                root: ix.root,
                arity: ix.layout.arity,
                tail,
                unique_single: unique_full,
                slots,
                primary,
            }))
        }
    }
}

pub fn should_use_join_probe(
    pm: ProbeMatch,
    total_equi: u64,
    outer_est: u64,
    inner_est: u64,
) -> bool {
    if inner_est < MIN_INDEX_PROBE_ROWS {
        return false;
    }
    // A non-unique index that covers fewer keys than the available equi-join keys
    // risks scanning huge low-cardinality buckets; keep it from preempting a
    // multi-key hash join unless the outer input is tiny.
    if !pm.target.is_unique_full() && (pm.eq_count as u64) < total_equi {
        return outer_est <= 16 && outer_est.saturating_mul(8) <= inner_est;
    }
    match pm.target {
        ProbeTarget::Rowid => outer_est <= inner_est.saturating_mul(2) || outer_est <= 256,
        ProbeTarget::Clustered(_) => outer_est.saturating_mul(2) <= inner_est || outer_est <= 128,
        ProbeTarget::Index {
            unique_full: true, ..
        } => outer_est.saturating_mul(4) <= inner_est || outer_est <= 128,
        ProbeTarget::Index {
            unique_full: false, ..
        } => outer_est.saturating_mul(8) <= inner_est || outer_est <= 128,
    }
}

pub fn join_key(q: &Query, t: TableRef<'_>, source: u64, start: u64, e: ExprId) -> Option<JoinKey> {
    let kind = q.exprs[e.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        if let Some(k) = join_key(q, t, source, start, a) {
            return Some(k);
        }
        return join_key(q, t, source, start, b);
    }
    let ExprKind::Bin(op) = kind else {
        return None;
    };
    if op.op != CMP_EQ {
        return None;
    }
    let ExprKind::Col(a) = q.exprs[op.lhs.raw as usize].kind else {
        return None;
    };
    let ExprKind::Col(b) = q.exprs[op.rhs.raw as usize].kind else {
        return None;
    };
    let left: u32 = if a < b { a } else { b };
    let right: u32 = if a < b { b } else { a };
    if left as u64 >= start || t.cols[right as usize].source as u64 != source {
        return None;
    }
    equi_key_from(q, t, op, a, b, left, right, start, e)
}

pub fn push_unique_join_key(k: JoinKey, out: &mut Vec<JoinKey>) -> bool {
    for &prev in out.iter() {
        if prev.left == k.left
            && prev.right == k.right
            && prev.coll == k.coll
            && prev.mode == k.mode
        {
            return false;
        }
    }
    out.push(k);
    true
}

pub fn collect_on_keys(
    q: &Query,
    t: TableRef<'_>,
    n: u64,
    source: u64,
    start: u64,
    e: ExprId,
    all_safe: bool,
    out: &mut Vec<JoinKey>,
) {
    let mut raw: Vec<ExprId> = Vec::new();
    flatten_and(q, e, &mut raw);
    if !all_safe {
        // Keep left-to-right ON evaluation when any conjunct may fail or vary:
        // only collect equalities appearing strictly before the first unsafe conjunct.
        let mut srcs: Vec<u64> = Vec::new();
        for &ce in raw.iter() {
            srcs.clear();
            if !collect_sources(q, t, n, ce, &mut srcs) {
                break;
            }
            if let Some(k) = join_key(q, t, source, start, ce) {
                let _ = push_unique_join_key(k, out);
            }
        }
        return;
    }
    for &ce in raw.iter() {
        if let Some(k) = join_key(q, t, source, start, ce) {
            let _ = push_unique_join_key(k, out);
        }
    }
}

pub fn equi_key(
    q: &Query,
    t: TableRef<'_>,
    source: u64,
    start: u64,
    placed: &[bool],
    e: ExprId,
) -> Option<JoinKey> {
    let ExprKind::Bin(op) = q.exprs[e.raw as usize].kind else {
        return None;
    };
    if op.op != CMP_EQ {
        return None;
    }
    let ExprKind::Col(a) = q.exprs[op.lhs.raw as usize].kind else {
        return None;
    };
    let ExprKind::Col(b) = q.exprs[op.rhs.raw as usize].kind else {
        return None;
    };
    if a as u64 >= t.cols.len() as u64 || b as u64 >= t.cols.len() as u64 {
        return None;
    }
    let sa = t.cols[a as usize].source as u64;
    let sb = t.cols[b as usize].source as u64;
    let (left, right) = if sa == source && sb < placed.len() as u64 && placed[sb as usize] {
        (b, a)
    } else if sb == source && sa < placed.len() as u64 && placed[sa as usize] {
        (a, b)
    } else {
        return None;
    };
    equi_key_from(q, t, op, a, b, left, right, start, e)
}

pub fn pack_join_key(k: JoinKey, packed: bool, packed_locals: &[u32]) -> Result<JoinKey, Error> {
    if !packed {
        return Ok(k);
    }
    for j in 0..packed_locals.len() as u64 {
        if packed_locals[j as usize] == k.right {
            return Ok(JoinKey {
                left: k.left,
                right: j as u32,
                coll: k.coll,
                mode: k.mode,
                matched: k.matched,
                can_strip: k.can_strip,
            });
        }
    }
    Err(Error::Corrupt)
}

pub fn pack_join_keys(
    keys: &[JoinKey],
    packed: bool,
    packed_locals: &[u32],
) -> Result<Vec<JoinKey>, Error> {
    let mut out = Vec::with_capacity(keys.len());
    for &k in keys.iter() {
        out.push(pack_join_key(k, packed, packed_locals)?);
    }
    Ok(out)
}

pub fn contains_u64(xs: &[u64], v: u64) -> bool {
    for &x in xs.iter() {
        if x == v {
            return true;
        }
    }
    false
}

pub fn contains_expr(xs: &[ExprId], e: ExprId) -> bool {
    for &x in xs.iter() {
        if x.raw == e.raw {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
pub enum StripState {
    Dropped,
    Same,
    One(ExprId),
    Mixed,
}

pub fn strip_on_rec(q: &Query, e: ExprId, skipped: &[ExprId]) -> StripState {
    if contains_expr(skipped, e) {
        return StripState::Dropped;
    }
    if let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind {
        let la = strip_on_rec(q, a, skipped);
        let rb = strip_on_rec(q, b, skipped);
        return match (la, rb) {
            (StripState::Dropped, StripState::Dropped) => StripState::Dropped,
            (StripState::Dropped, StripState::Same) => StripState::One(b),
            (StripState::Dropped, StripState::One(x)) => StripState::One(x),
            (StripState::Same, StripState::Dropped) => StripState::One(a),
            (StripState::One(x), StripState::Dropped) => StripState::One(x),
            (StripState::Same, StripState::Same) => StripState::Same,
            _ => StripState::Mixed,
        };
    }
    StripState::Same
}

/// A probe hit proves only the matched equalities in `skipped` TRUE. Strip them
/// from a top-level `AND` tree when doing so leaves zero or one single surviving
/// subexpression; partial multi-conjunct remainders keep the whole ON expression
/// so three-valued evaluation still reaches every operand.
pub fn strip_on_many(q: &Query, root: ExprId, skipped: &[ExprId]) -> Residual {
    if skipped.is_empty() {
        return Residual::All;
    }
    match strip_on_rec(q, root, skipped) {
        StripState::Dropped => Residual::None,
        StripState::One(e) => Residual::One(e),
        StripState::Same | StripState::Mixed => Residual::All,
    }
}

pub fn flatten_and(q: &Query, e: ExprId, out: &mut Vec<ExprId>) {
    if let ExprKind::And(a, b) = q.exprs[e.raw as usize].kind {
        flatten_and(q, a, out);
        flatten_and(q, b, out);
        return;
    }
    out.push(e);
}

pub fn add_col_source(t: TableRef<'_>, n: u64, ci: u32, srcs: &mut Vec<u64>) -> bool {
    if ci == ROWID_COL || ci as u64 >= t.cols.len() as u64 {
        return false;
    }
    if t.cols[ci as usize].generated_virtual {
        return false;
    }
    let s = t.cols[ci as usize].source as u64;
    if s >= n {
        return false;
    }
    for &x in srcs.iter() {
        if x == s {
            return true;
        }
    }
    srcs.push(s);
    true
}

/// Records distinct source indices referenced by `e`, failing closed when `e`
/// may raise a runtime error, is non-deterministic, or cannot be pinned to
/// explicit tuple slots. Preserves generic 3VL error semantics (`Unknown AND err`)
/// and avoids spurious errors when pre-filtering materialized relations.
pub fn collect_sources(q: &Query, t: TableRef<'_>, n: u64, e: ExprId, srcs: &mut Vec<u64>) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) => true,
        ExprKind::Col(ci) => add_col_source(t, n, ci, srcs),
        ExprKind::CmpCol(x) => add_col_source(t, n, x.col, srcs),
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            collect_sources(q, t, n, x, srcs)
        }
        ExprKind::IsNull(x) => collect_sources(q, t, n, x.operand, srcs),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            collect_sources(q, t, n, a, srcs) && collect_sources(q, t, n, b, srcs)
        }
        ExprKind::Bin(x) => {
            if x.op == OP_ARROW || x.op == OP_ARROW2 || x.op == OP_CONCAT {
                return false;
            }
            collect_sources(q, t, n, x.lhs, srcs) && collect_sources(q, t, n, x.rhs, srcs)
        }
        ExprKind::Between(x) => {
            collect_sources(q, t, n, x.operand, srcs)
                && collect_sources(q, t, n, x.lo, srcs)
                && collect_sources(q, t, n, x.hi, srcs)
        }
        ExprKind::InList(x) => {
            if !collect_sources(q, t, n, x.operand, srcs) {
                return false;
            }
            for i in 0..x.count as u64 {
                if !collect_sources(q, t, n, q.args[(x.first as u64 + i) as usize], srcs) {
                    return false;
                }
            }
            true
        }
        ExprKind::SetTest(x) => {
            if row_test_is_pair(x.kind) {
                return false;
            }
            if !collect_sources(q, t, n, x.probe, srcs) {
                return false;
            }
            if (x.id as u64) < q.sets.len() as u64
                && (row_test_args(&q.sets[x.id as usize], x.kind) > 0
                    || !q.sets[x.id as usize].errs.is_empty())
            {
                return false;
            }
            true
        }
        // All scalar calls (abs overflow, JSON/date/escape parse, buffer limits,
        // random) and LIKE fail closed so pushdown/reordering cannot suppress or
        // introduce runtime errors compared to the generic executor.
        ExprKind::Like(_)
        | ExprKind::Call(_)
        | ExprKind::Rowid
        | ExprKind::Star
        | ExprKind::Agg(_)
        | ExprKind::Win(_)
        | ExprKind::Name(_)
        | ExprKind::Extension(_) => false,
    }
}

pub fn expr_has_src_ge(q: &Query, t: TableRef<'_>, e: ExprId, min_src: u64, depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Col(ci) => {
            ci as u64 >= t.cols.len() as u64 || t.cols[ci as usize].source as u64 >= min_src
        }
        ExprKind::CmpCol(x) => {
            x.col as u64 >= t.cols.len() as u64 || t.cols[x.col as usize].source as u64 >= min_src
        }
        ExprKind::Alias(x) | ExprKind::Positive(x) | ExprKind::Neg(x) | ExprKind::Not(x) => {
            expr_has_src_ge(q, t, x, min_src, depth + 1)
        }
        ExprKind::IsNull(x) => expr_has_src_ge(q, t, x.operand, min_src, depth + 1),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            expr_has_src_ge(q, t, a, min_src, depth + 1)
                || expr_has_src_ge(q, t, b, min_src, depth + 1)
        }
        ExprKind::Bin(x) => {
            expr_has_src_ge(q, t, x.lhs, min_src, depth + 1)
                || expr_has_src_ge(q, t, x.rhs, min_src, depth + 1)
        }
        ExprKind::Between(x) => {
            expr_has_src_ge(q, t, x.operand, min_src, depth + 1)
                || expr_has_src_ge(q, t, x.lo, min_src, depth + 1)
                || expr_has_src_ge(q, t, x.hi, min_src, depth + 1)
        }
        ExprKind::Like(x) => {
            expr_has_src_ge(q, t, x.operand, min_src, depth + 1)
                || expr_has_src_ge(q, t, x.pattern, min_src, depth + 1)
                || matches!(x.escape, Some(es) if expr_has_src_ge(q, t, es, min_src, depth + 1))
        }
        ExprKind::InList(x) => {
            if x.count == 0 {
                return false;
            }
            if expr_has_src_ge(q, t, x.operand, min_src, depth + 1) {
                return true;
            }
            for i in 0..x.count as u64 {
                if expr_has_src_ge(
                    q,
                    t,
                    q.args[(x.first as u64 + i) as usize],
                    min_src,
                    depth + 1,
                ) {
                    return true;
                }
            }
            false
        }
        ExprKind::Call(c) => {
            for i in 0..c.count as u64 {
                if expr_has_src_ge(
                    q,
                    t,
                    q.args[(c.first as u64 + i) as usize],
                    min_src,
                    depth + 1,
                ) {
                    return true;
                }
            }
            false
        }
        ExprKind::SetTest(x) => {
            if matches!(x.kind, TestKind::RowListIn(_, 0)) {
                return false;
            }
            if matches!(x.kind, TestKind::DeferredErr(_)) && x.id == u32::MAX {
                return expr_has_src_ge(q, t, x.probe, min_src, depth + 1);
            }
            let Some((base, cnt, visit_probe)) = set_test_children(q, x) else {
                return true;
            };
            if visit_probe && expr_has_src_ge(q, t, x.probe, min_src, depth + 1) {
                return true;
            }
            for i in 0..cnt {
                if expr_has_src_ge(q, t, q.args[(base + i) as usize], min_src, depth + 1) {
                    return true;
                }
            }
            false
        }
        ExprKind::Rowid => min_src == 0,
        ExprKind::Star
        | ExprKind::Agg(_)
        | ExprKind::Win(_)
        | ExprKind::Name(_)
        | ExprKind::Extension(_) => true,
        _ => false,
    }
}

pub fn pass2_row_cmp_target(q: &Query, e: ExprId) -> Option<(u8, u64)> {
    let mut cur = e;
    let mut steps: u32 = 0;
    while steps < MAX_EXPR_DEPTH && (cur.raw as u64) < q.exprs.len() as u64 {
        if (q.exprs[cur.raw as usize].hint & (EXPR_HINT_SCALAR_SUB | EXPR_HINT_LIFTED_IN)) != 0
            || find_sub_by_target(q, cur).is_some()
        {
            return None;
        }
        match q.exprs[cur.raw as usize].kind {
            ExprKind::Alias(a) => {
                cur = a;
                steps += 1;
            }
            ExprKind::Or(a, b) => {
                if is_const_false(expr_eval_class(q, b, false, false, 0)) {
                    cur = a;
                    steps += 1;
                } else if is_const_false(expr_eval_class(q, a, false, false, 0)) {
                    cur = b;
                    steps += 1;
                } else {
                    return None;
                }
            }
            ExprKind::SetTest(x) => match x.kind {
                TestKind::RowListCmp(op)
                    if (op == CMP_EQ || op == CMP_IS) && (x.id as u64) < q.sets.len() as u64 =>
                {
                    return Some((op, x.id as u64));
                }
                _ => return None,
            },
            _ => return None,
        }
    }
    None
}

/// Saved expression node and facts temporarily pinned after a nondeterministic
/// TVF prefix guard passes in Pass 3 (restored in reverse on `join_next` exit).
#[derive(Debug)]
pub struct PinnedGuardExpr {
    pub id: ExprId,
    pub node: ExprNode,
    pub facts: ExprFacts,
    pub has_facts: bool,
}

/// Backing-block byte size for a `Vec<T>` of capacity `cap`, including cached
/// slab rounding (`arena_slab_cap`) and the 8-byte trailing runtime guard.
#[inline]
pub fn vec_alloc_bytes(cap: u64, elem_size: u64) -> u64 {
    if cap == 0 || elem_size == 0 {
        return 0;
    }
    if cap > u64::MAX / elem_size {
        return u64::MAX;
    }
    let usable = arena_slab_cap(cap * elem_size);
    if usable > u64::MAX - 8 {
        u64::MAX
    } else {
        usable + 8
    }
}

/// Upper bound on the backing-block increase from `before` to `after` slots across
/// both slab-rounded mode (`arena_slab_cap`) and exact `BLOOD_RT_GUARD=1` mode
/// (e.g. `8 -> 16` 4-byte `ExprId`s grows `40 -> 72` = `32` B under guarded mode vs
/// `72 - 64 = 8` B slab-rounded). Always `<= vec_grow_delta_bytes`.
#[inline]
pub fn vec_cap_delta(before: u64, after: u64, elem_size: u64) -> u64 {
    if after <= before || elem_size == 0 {
        return 0;
    }
    let b = vec_alloc_bytes(before, elem_size);
    let a = vec_alloc_bytes(after, elem_size);
    let slab_d: u64 = if a > b { a - b } else { 0 };
    let diff: u64 = after - before;
    let exact_raw: u64 = if diff > u64::MAX / elem_size {
        u64::MAX
    } else {
        diff * elem_size
    };
    let exact_d: u64 = if before == 0 && exact_raw <= u64::MAX - 8 {
        exact_raw + 8
    } else {
        exact_raw
    };
    slab_d.max(exact_d)
}

/// Upper bound on backing-block byte increase when growing a `Vec<T>` from `(len, cap)`
/// to hold `add` more elements: covers both `push` (`buf_cap`: min 4, power of 2) and
/// `reserve` (`max(want, cap * 2)`), `arena_slab_cap` rounding, and the 8-byte guard.
pub fn vec_grow_delta_bytes(len: u64, cap: u64, add: u64, elem_size: u64) -> Option<u64> {
    if add == 0 || elem_size == 0 {
        return Some(0);
    }
    if add > u64::MAX - len {
        return None;
    }
    let want: u64 = len + add;
    if want <= cap {
        return Some(0);
    }
    let pow2: u64 = if want <= 4 {
        4
    } else if want > (1 << 62u64) {
        return None;
    } else {
        1 << (64 - (want - 1).leading_zeros() as u64)
    };
    let doubled: u64 = if cap > u64::MAX / 2 {
        u64::MAX
    } else {
        want.max(cap * 2)
    };
    let worst_cap = pow2.max(doubled);
    if worst_cap > u64::MAX / elem_size || cap > u64::MAX / elem_size {
        return None;
    }
    let new_usable = arena_slab_cap(worst_cap * elem_size);
    if new_usable > u64::MAX - 8 {
        return None;
    }
    let new_bytes: u64 = new_usable + 8;
    let old_bytes: u64 = if cap == 0 { 0 } else { cap * elem_size + 8 };
    Some(if new_bytes > old_bytes {
        new_bytes - old_bytes
    } else {
        0
    })
}

#[derive(Debug)]
pub struct PinnedGuardState {
    pub exprs: Vec<PinnedGuardExpr>,
    pub orig_exprs: u64,
    pub orig_facts: u64,
    pub orig_args: u64,
    pub orig_sets: u64,
    pub one_id: Option<ExprId>,
    pub budget: u64,
    pub charged: u64,
    pub vec_charged: u64,
    pub q_cap_bytes: u64,
}

pub fn new_pinned_guards(q: &Query, budget: u64) -> PinnedGuardState {
    PinnedGuardState {
        orig_exprs: q.exprs.len() as u64,
        orig_facts: q.facts.len() as u64,
        orig_args: q.args.len() as u64,
        orig_sets: q.sets.len() as u64,
        budget,
        exprs: Vec::new(),
        one_id: None,
        charged: 0,
        vec_charged: 0,
        q_cap_bytes: 0,
    }
}

#[inline]
pub fn pin_remaining(pinned: &PinnedGuardState) -> u64 {
    if pinned.charged >= pinned.budget {
        0
    } else {
        pinned.budget - pinned.charged
    }
}

pub fn pin_record_deltas(pinned: &mut PinnedGuardState, dq: u64, dv: u64) -> Result<(), Error> {
    let rem = pin_remaining(pinned);
    pinned.q_cap_bytes = if dq > u64::MAX - pinned.q_cap_bytes {
        u64::MAX
    } else {
        pinned.q_cap_bytes + dq
    };
    pinned.vec_charged = if dv > u64::MAX - pinned.vec_charged {
        u64::MAX
    } else {
        pinned.vec_charged + dv
    };
    let over = dq > rem || dv > rem - dq;
    pinned.charged = if over {
        pinned.budget
    } else {
        pinned.charged + dq + dv
    };
    if over {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

pub fn push_pinned_expr(q: &mut Query, id: ExprId, repl: ExprNode, pinned: &mut PinnedGuardState) {
    let idx = id.raw as u64;
    if idx >= q.exprs.len() as u64 {
        return;
    }
    let has_facts = idx < q.facts.len() as u64;
    let facts = if has_facts {
        q.facts[idx as usize]
    } else {
        ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        }
    };
    pinned.exprs.push(PinnedGuardExpr {
        id,
        node: q.exprs[idx as usize],
        facts,
        has_facts,
    });
    q.exprs[idx as usize] = repl;
    if has_facts {
        q.facts[idx as usize] = ExprFacts {
            aff: Affinity::None,
            declared: None,
            explicit: None,
            ep_collate: false,
            depth: 1,
            aggregate: false,
            window: false,
            need: 0,
        };
    }
}

pub fn pin_guard_expr(
    q: &mut Query,
    id: ExprId,
    repl: ExprNode,
    pinned: &mut PinnedGuardState,
) -> Result<(), Error> {
    if id.raw as u64 >= q.exprs.len() as u64 {
        return Ok(());
    }
    let vsz = std::mem::size_of::<PinnedGuardExpr>() as u64;
    let vc0 = pinned.exprs.capacity() as u64;
    let Some(need) = vec_grow_delta_bytes(pinned.exprs.len() as u64, vc0, 1, vsz) else {
        return Err(Error::ResourceLimit);
    };
    if need > pin_remaining(pinned) {
        return Err(Error::ResourceLimit);
    }
    push_pinned_expr(q, id, repl, pinned);
    {
        let dv = vec_cap_delta(vc0, pinned.exprs.capacity() as u64, vsz);
        pin_record_deltas(pinned, 0, dv)
    }
}

pub fn restore_pinned_guards(q: &mut Query, pinned: &PinnedGuardState) {
    if pinned.exprs.is_empty()
        && q.exprs.len() as u64 == pinned.orig_exprs
        && q.facts.len() as u64 == pinned.orig_facts
        && q.args.len() as u64 == pinned.orig_args
        && q.sets.len() as u64 == pinned.orig_sets
    {
        return;
    }
    let mut i = pinned.exprs.len() as u64;
    while i > 0 {
        i -= 1;
        let pe = &pinned.exprs[i as usize];
        q.exprs[pe.id.raw as usize] = pe.node;
        if pe.has_facts {
            q.facts[pe.id.raw as usize] = pe.facts;
        }
    }
    q.exprs.truncate(pinned.orig_exprs as usize);
    q.facts.truncate(pinned.orig_facts as usize);
    q.args.truncate(pinned.orig_args as usize);
    q.sets.truncate(pinned.orig_sets as usize);
}

pub fn expr_at_level(q: &Query, t: TableRef<'_>, e: ExprId, lvl: u64) -> bool {
    !expr_has_src_ge(q, t, e, lvl + 1, 0) && (lvl == 0 || expr_has_src_ge(q, t, e, lvl, 0))
}

pub fn pair_at_level(q: &Query, t: TableRef<'_>, a: ExprId, b: ExprId, lvl: u64) -> bool {
    !expr_has_src_ge(q, t, a, lvl + 1, 0)
        && !expr_has_src_ge(q, t, b, lvl + 1, 0)
        && (lvl == 0 || expr_has_src_ge(q, t, a, lvl, 0) || expr_has_src_ge(q, t, b, lvl, 0))
}

#[inline]
pub fn guard_col_may_fail(ci: u32, cols: &[ColSpec]) -> bool {
    ci != ROWID_COL
        && (ci as u64 >= cols.len() as u64
            || cols[ci as u64 as usize].is_json_tvf_val
            || cols[ci as u64 as usize].generated_virtual)
}

/// True when `e` may raise a runtime error if evaluated after an earlier skipped
/// same-prefix guard. Matches `expr_may_fail_mode(q, e, cols, depth, true)` with
/// explicit bounds checks, except that 1-argument `json_valid(x)` (whose strict
/// parser maps `Error.Sql` and `Error.ResourceLimit` to `0`) delegates to `x`,
/// while JSON-subtype-producing TVF columns and `.Tvf`/`.Fn` text literals (which
/// append to `tmp` via `computed_json` and can raise `Error.ResourceLimit`),
/// `LIKE`, and all other calls remain fallible.
pub fn guard_expr_may_fail(q: &Query, e: ExprId, cols: &[ColSpec], depth: u32) -> bool {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return true;
    }
    let node = q.exprs[e.raw as usize];
    match node.kind {
        ExprKind::Lit(v) => {
            matches!(node.json_lit, JsonLit::Tvf | JsonLit::Fn) && matches!(v, Val::LitText { .. })
        }
        ExprKind::Col(ci) => guard_col_may_fail(ci, cols),
        ExprKind::CmpCol(cc) => guard_col_may_fail(cc.col, cols),
        ExprKind::Truth(_) | ExprKind::Rowid => false,
        ExprKind::Alias(_)
        | ExprKind::Not(_)
        | ExprKind::Positive(_)
        | ExprKind::Neg(_)
        | ExprKind::IsNull(_)
        | ExprKind::And(_, _)
        | ExprKind::Or(_, _)
        | ExprKind::Between(_)
        | ExprKind::InList(_) => {
            expr_any_std_child(q, node.kind, ExprWalk::GuardMayFail, depth + 1, cols, &[])
        }
        ExprKind::Bin(bn) if bn.op != OP_CONCAT && bn.op != OP_ARROW && bn.op != OP_ARROW2 => {
            expr_any_std_child(q, node.kind, ExprWalk::GuardMayFail, depth + 1, cols, &[])
        }
        ExprKind::Call(c) if matches!(c.func, Scalar::Json(JsonFn::JsonValid)) && c.count == 1 => {
            expr_any_std_child(q, node.kind, ExprWalk::GuardMayFail, depth + 1, cols, &[])
        }
        _ => true,
    }
}

/// Evaluate each independently eligible component of a top-level row `=`/`IS` comparison in
/// forward order. When `pass2` is `true`, evaluates only 0-column pure constants (ignoring
/// `skipped_prior` and never mutating `q`). When `pass2` is `false`, evaluates components at
/// prefix join level `lvl`, evaluating and pinning eligible nondeterministic components once.
/// Returns `false` if any component evaluates to false or NULL.
pub fn eval_row_cmp_guard_parts(
    q: &mut Query,
    t: TableRef<'_>,
    ce: ExprId,
    op: u8,
    set_id: u64,
    lvl: u64,
    pass2: bool,
    tuple: &Tuple,
    skipped_prior: &mut bool,
    pinned: &mut PinnedGuardState,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let w = q.sets[set_id as usize].width as u64;
    let mut base = q.sets[set_id as usize].probe_first as u64;
    if w == 0 {
        return Ok(true);
    }
    if w > u64::MAX / 2 || !expr_args_in_bounds(q.args.len() as u64, base, w * 2) {
        if !pass2 {
            *skipped_prior = true;
        }
        return Ok(true);
    }
    let arg_cnt: u64 = w * 2;
    let mut cloned = false;
    let mut shadow_sid: u32 = 0;
    let row = tuple_view(tuple, t, &[]);
    for j in 0..w {
        let ae = q.args[(base + j) as usize];
        let be = q.args[(base + w + j) as usize];
        if ae.raw as u64 >= q.facts.len() as u64 || be.raw as u64 >= q.facts.len() as u64 {
            if !pass2 {
                *skipped_prior = true;
            }
            continue;
        }
        if pass2 {
            if expr_has_src_ge(q, t, ae, lvl, 0) || expr_has_src_ge(q, t, be, lvl, 0) {
                continue;
            }
            if expr_has_nondet(q, ae, 0)
                || expr_has_nondet(q, be, 0)
                || expr_has_param_or_sub_mode(q, ae, true, 0)
                || expr_has_param_or_sub_mode(q, be, true, 0)
            {
                continue;
            }
            tmp.clear();
            let res = cmp_row_exprs(q, row, op, 1, base + j, base + w + j, tmp)?;
            if !matches!(res, Val::Int(1)) {
                return Ok(false);
            }
            continue;
        }
        if !pair_at_level(q, t, ae, be, lvl) {
            continue;
        }
        if !expr_eval_safe_prefix(q, ae, 0) || !expr_eval_safe_prefix(q, be, 0) {
            *skipped_prior = true;
            continue;
        }
        let is_nd = expr_has_nondet(q, ae, 0) || expr_has_nondet(q, be, 0);
        let in_proj = (ae.raw as u64) < q.projected || (be.raw as u64) < q.projected;
        let can_copy = ce.raw as u64 >= q.projected
            && (ce.raw as u64) < q.exprs.len() as u64
            && q.facts.len() == q.exprs.len();
        if is_nd
            && ((in_proj && !can_copy)
                || ae.raw as u64 >= q.exprs.len() as u64
                || be.raw as u64 >= q.exprs.len() as u64)
        {
            *skipped_prior = true;
            continue;
        }
        if *skipped_prior
            && (guard_expr_may_fail(q, ae, t.cols, 0) || guard_expr_may_fail(q, be, t.cols, 0))
        {
            continue;
        }
        tmp.clear();
        let res = cmp_row_exprs(q, row, op, 1, base + j, base + w + j, tmp)?;
        if !matches!(res, Val::Int(1)) {
            return Ok(false);
        }
        if is_nd {
            if !in_proj && !cloned {
                let vsz = std::mem::size_of::<PinnedGuardExpr>() as u64;
                let Some(need2) = vec_grow_delta_bytes(
                    pinned.exprs.len() as u64,
                    pinned.exprs.capacity() as u64,
                    2,
                    vsz,
                ) else {
                    return Err(Error::ResourceLimit);
                };
                if need2 > pin_remaining(pinned) {
                    return Err(Error::ResourceLimit);
                }
                pin_guard_expr(
                    q,
                    ae,
                    ExprNode {
                        kind: ExprKind::Lit(Val::Int(1)),
                        qualifier: None,
                        outer_col: NO_TRIGGER_OUTER_COL,
                        in_main: false,
                        no_alias: false,
                        from_outer: false,
                        hint: 0,
                        json_lit: JsonLit::None,
                        affinity: Affinity::None,
                        register_coll: None,
                        collate: None,
                    },
                    pinned,
                )?;
                pin_guard_expr(
                    q,
                    be,
                    ExprNode {
                        kind: ExprKind::Lit(Val::Int(1)),
                        qualifier: None,
                        outer_col: NO_TRIGGER_OUTER_COL,
                        in_main: false,
                        no_alias: false,
                        from_outer: false,
                        hint: 0,
                        json_lit: JsonLit::None,
                        affinity: Affinity::None,
                        register_coll: None,
                        collate: None,
                    },
                    pinned,
                )?;
            } else {
                // Operand aliases a SELECT-list node (< q.projected); shadow the RowListCmp at `ce`
                // without mutating the projection AST (truncated back in `restore_pinned_guards`).
                // Reuse one immutable literal-one ExprId per frame and preflight actual backing-vector
                // capacity growth (including slab rounding and existing `Query` doubling) before
                // allocating; `empty_row_membership` allocates no inner heap buffers.
                let need_node: u64 = if pinned.one_id.is_none() { 1 } else { 0 };
                let add_args: u64 = if !cloned { arg_cnt } else { 0 };
                let add_one: u64 = if !cloned { 1 } else { 0 };
                let new_base = q.args.len() as u64;
                let new_sid = q.sets.len() as u64;
                let one_idx = q.exprs.len() as u64;
                if need_node == 1 && (one_idx > u32::MAX as u64 || q.facts.len() as u64 != one_idx)
                {
                    return Err(Error::ResourceLimit);
                }
                if !cloned
                    && (arg_cnt > u32::MAX as u64
                        || new_base > u32::MAX as u64 - arg_cnt
                        || new_sid > u32::MAX as u64)
                {
                    return Err(Error::ResourceLimit);
                }
                let esz = std::mem::size_of::<ExprNode>() as u64;
                let fsz = std::mem::size_of::<ExprFacts>() as u64;
                let asz = std::mem::size_of::<ExprId>() as u64;
                let ssz = std::mem::size_of::<Membership>() as u64;
                let vsz = std::mem::size_of::<PinnedGuardExpr>() as u64;
                let ec0 = q.exprs.capacity() as u64;
                let fc0 = q.facts.capacity() as u64;
                let ac0 = q.args.capacity() as u64;
                let sc0 = q.sets.capacity() as u64;
                let vc0 = pinned.exprs.capacity() as u64;
                let Some(de) = vec_grow_delta_bytes(q.exprs.len() as u64, ec0, need_node, esz)
                else {
                    return Err(Error::ResourceLimit);
                };
                let Some(df) = vec_grow_delta_bytes(q.facts.len() as u64, fc0, need_node, fsz)
                else {
                    return Err(Error::ResourceLimit);
                };
                let Some(da) = vec_grow_delta_bytes(q.args.len() as u64, ac0, add_args, asz) else {
                    return Err(Error::ResourceLimit);
                };
                let Some(ds) = vec_grow_delta_bytes(q.sets.len() as u64, sc0, add_one, ssz) else {
                    return Err(Error::ResourceLimit);
                };
                let Some(dv) = vec_grow_delta_bytes(pinned.exprs.len() as u64, vc0, add_one, vsz)
                else {
                    return Err(Error::ResourceLimit);
                };
                let rem = pin_remaining(pinned);
                if de > rem
                    || df > rem - de
                    || da > rem - de - df
                    || ds > rem - de - df - da
                    || dv > rem - de - df - da - ds
                {
                    return Err(Error::ResourceLimit);
                }
                let one_id = match pinned.one_id {
                    Some(id) => id,
                    None => {
                        let id = ExprId {
                            raw: one_idx as u32,
                        };
                        q.exprs.push(ExprNode {
                            kind: ExprKind::Lit(Val::Int(1)),
                            qualifier: None,
                            outer_col: NO_TRIGGER_OUTER_COL,
                            in_main: false,
                            no_alias: false,
                            from_outer: false,
                            hint: 0,
                            json_lit: JsonLit::None,
                            affinity: Affinity::None,
                            register_coll: None,
                            collate: None,
                        });
                        q.facts.push(ExprFacts {
                            aff: Affinity::None,
                            declared: None,
                            explicit: None,
                            ep_collate: false,
                            depth: 1,
                            aggregate: false,
                            window: false,
                            need: 0,
                        });
                        pinned.one_id = Some(id);
                        id
                    }
                };
                if !cloned {
                    q.args.reserve(arg_cnt as usize);
                    for m in 0..arg_cnt {
                        q.args.push(q.args[(base + m) as usize]);
                    }
                    let probe0 = q.args[new_base as usize];
                    q.sets.push(empty_row_membership(new_base as u32, w as u32));
                    shadow_sid = new_sid as u32;
                    push_pinned_expr(
                        q,
                        ce,
                        ExprNode {
                            kind: ExprKind::SetTest(SetTest {
                                probe: probe0,
                                id: shadow_sid,
                                kind: TestKind::RowListCmp(op),
                            }),
                            qualifier: None,
                            outer_col: NO_TRIGGER_OUTER_COL,
                            in_main: false,
                            no_alias: false,
                            from_outer: false,
                            hint: 0,
                            json_lit: JsonLit::None,
                            affinity: Affinity::None,
                            register_coll: None,
                            collate: None,
                        },
                        pinned,
                    );
                    base = new_base;
                    cloned = true;
                }
                q.args[(base + j) as usize] = one_id;
                q.args[(base + w + j) as usize] = one_id;
                if j == 0 {
                    q.exprs[ce.raw as usize].kind = ExprKind::SetTest(SetTest {
                        probe: one_id,
                        id: shadow_sid,
                        kind: TestKind::RowListCmp(op),
                    });
                }
                let dq_act: u64 = vec_cap_delta(ec0, q.exprs.capacity() as u64, esz)
                    + vec_cap_delta(fc0, q.facts.capacity() as u64, fsz)
                    + vec_cap_delta(ac0, q.args.capacity() as u64, asz)
                    + vec_cap_delta(sc0, q.sets.capacity() as u64, ssz);
                let dv_act = vec_cap_delta(vc0, pinned.exprs.capacity() as u64, vsz);
                pin_record_deltas(pinned, dq_act, dv_act)?;
            }
        }
    }
    Ok(true)
}

pub fn eval_tvf_const_guards(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    tuple: &Tuple,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let mut raw: Vec<ExprId> = Vec::new();
    flatten_and(q, e, &mut raw);
    for &ce in raw.iter() {
        if pass2_row_cmp_target(q, ce).is_some() {
            continue;
        }
        if expr_has_src_ge(q, t, ce, 0, 0) {
            continue;
        }
        if expr_has_param_or_sub_mode(q, ce, true, 0) || expr_has_nondet(q, ce, 0) {
            continue;
        }
        if !eval_pred_fast(q, t, ce, tuple, tmp)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn eval_tvf_row_guards(
    q: &mut Query,
    t: TableRef<'_>,
    lvl: u64,
    pass2: bool,
    e: ExprId,
    tuple: &Tuple,
    skipped_prior: &mut bool,
    pinned: &mut PinnedGuardState,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let mut raw: Vec<ExprId> = Vec::new();
    flatten_and(q, e, &mut raw);
    let mut i = raw.len() as u64;
    while i > 0 {
        i -= 1;
        let ce = raw[i as usize];
        if let Some((op, sid)) = pass2_row_cmp_target(q, ce)
            && !eval_row_cmp_guard_parts(
                q,
                t,
                ce,
                op,
                sid,
                lvl,
                pass2,
                tuple,
                skipped_prior,
                pinned,
                tmp,
            )?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn eval_tvf_pre_guards(
    q: &mut Query,
    t: TableRef<'_>,
    lvl: u64,
    e: ExprId,
    tuple: &Tuple,
    skipped_prior: &mut bool,
    pinned: &mut PinnedGuardState,
    tmp: &mut Bytes,
) -> Result<bool, Error> {
    let mut raw: Vec<ExprId> = Vec::new();
    flatten_and(q, e, &mut raw);
    for &ce in raw.iter() {
        // RowListCmp conjuncts run in Pass 3b after Pass 3a scalar conjuncts at the same level
        // (SQLite where.c order), so deferring them to Pass 3b is not a skipped predicate.
        if pass2_row_cmp_target(q, ce).is_some() {
            continue;
        }
        if !expr_at_level(q, t, ce, lvl) {
            continue;
        }
        if !expr_eval_safe_prefix(q, ce, 0) {
            *skipped_prior = true;
            continue;
        }
        let is_nd = expr_has_nondet(q, ce, 0);
        if is_nd && ((ce.raw as u64) < q.projected || ce.raw as u64 >= q.exprs.len() as u64) {
            *skipped_prior = true;
            continue;
        }
        if *skipped_prior && guard_expr_may_fail(q, ce, t.cols, 0) {
            continue;
        }
        if !eval_pred_fast(q, t, ce, tuple, tmp)? {
            return Ok(false);
        }
        if is_nd {
            pin_guard_expr(
                q,
                ce,
                ExprNode {
                    kind: ExprKind::Truth(true),
                    qualifier: None,
                    outer_col: NO_TRIGGER_OUTER_COL,
                    in_main: false,
                    no_alias: false,
                    from_outer: false,
                    hint: 0,
                    json_lit: JsonLit::None,
                    affinity: Affinity::None,
                    register_coll: None,
                    collate: None,
                },
                pinned,
            )?;
        }
    }
    Ok(true)
}

pub fn push_conjunct(
    q: &Query,
    t: TableRef<'_>,
    n: u64,
    e: ExprId,
    from_where: bool,
    out: &mut Vec<Conjunct>,
) -> bool {
    let mut srcs: Vec<u64> = Vec::new();
    if !collect_sources(q, t, n, e, &mut srcs) {
        return false;
    }
    let mut max_src: u64 = 0;
    for &s in srcs.iter() {
        if s > max_src {
            max_src = s;
        }
    }
    out.push(Conjunct {
        expr: e,
        from_where,
        srcs,
        max_src,
        assigned: false,
    });
    true
}

pub fn conjunct_ready(srcs: &[u64], placed: &[bool], add: u64) -> bool {
    for &s in srcs.iter() {
        if s != add && !placed[s as usize] {
            return false;
        }
    }
    true
}

pub fn better_candidate(a: CandScore, b: CandScore) -> bool {
    if a.tier != b.tier {
        return a.tier < b.tier;
    }
    if a.probe_rank != b.probe_rank {
        return a.probe_rank > b.probe_rank;
    }
    if a.equi != b.equi {
        return a.equi > b.equi;
    }
    if a.rows != b.rows {
        return a.rows < b.rows;
    }
    if a.preds != b.preds {
        return a.preds > b.preds;
    }
    a.source < b.source
}

#[inline]
pub fn join_probe_cap(env_retained: u64, acc: &Acc, peak: u64) -> u64 {
    let used = env_retained
        .saturating_add(acc.tvf_retained)
        .saturating_add(acc.results.retained);
    let avail: u64 = if used >= MAX_RETAINED {
        0
    } else {
        MAX_RETAINED - used
    };
    MAX_RETAINED.min(peak.saturating_add(avail))
}

/// Check each non-NULL key component against the remaining budget before
/// growing the joined key. Only numeric rendering uses the reusable scratch.
pub fn append_join_bytes_capped(
    k: JoinKey,
    v: Val,
    buf: Buf<'_>,
    cap: u64,
    scratch: &mut Bytes,
    bytes: &mut Bytes,
) -> Result<(), Error> {
    let room = cap.saturating_sub(bytes.len() as u64);
    if matches!(k.mode, KeyCoercion::Text) && is_num(v) {
        if room < 10 {
            return Err(Error::ResourceLimit);
        }
        set_key(v, k.mode, k.coll, buf, scratch);
        let result: Result<_, Error> = (|| {
            if scratch.len() as u64 > room {
                return Err(Error::ResourceLimit);
            }
            bytes.extend_from_slice(scratch);
            Ok(())
        })();
        scratch.clear();
        return result;
    }
    if matches!(k.mode, KeyCoercion::Number) && is_text(v) {
        if room < 9 {
            return Err(Error::ResourceLimit);
        }
        if let Some(n) = parse_numeric(val_bytes(v, buf), true) {
            push_key(n, buf, bytes);
            return Ok(());
        }
    }
    append_key_capped(v, buf, k.coll, cap, bytes)
}

#[inline]
pub fn as_col_lit_cmp(q: &Query, t: TableRef<'_>, e: ExprId) -> Option<CmpCol> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::CmpCol(x) => Some(x),
        ExprKind::Bin(bn) if !t.cols.is_empty() => match fold_comparison(q, t, bn) {
            Some(ExprKind::CmpCol(x)) => Some(x),
            _ => None,
        },
        _ => None,
    }
}

pub fn has_null_outer_conjunct(q: &Query, t: TableRef<'_>, exprs: &[ExprId]) -> bool {
    for &e in exprs.iter() {
        if let Some(x) = as_col_lit_cmp(q, t, e)
            && rowid_op(x.op)
            && matches!(x.lit, Val::Null)
        {
            return true;
        }
    }
    false
}

pub fn extract_src_rowid_range(
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    start: u64,
    width: u64,
    exprs: &[ExprId],
) -> RowRange {
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    if table.without_rowid || exprs.is_empty() {
        return range;
    }
    for &e in exprs.iter() {
        if let Some(x) = as_col_lit_cmp(q, t, e) {
            let cu = x.col as u64;
            if cu >= start
                && cu < start + width
                && is_src_rowid_local(table, cu - start)
                && rowid_op(x.op)
            {
                if matches!(x.aff, Affinity::Integer)
                    && let Some(bound) = lit_bound(x.lit, &q.lits)
                {
                    restrict_rowid(&mut range, x.op, bound);
                } else if let Val::Int(n) = x.lit {
                    restrict_rows(&mut range, x.op, n);
                }
            }
        } else if let ExprKind::Between(b) = q.exprs[e.raw as usize].kind
            && !b.negated
            && let ExprKind::Col(ci) = q.exprs[b.operand.raw as usize].kind
        {
            let cu = ci as u64;
            if cu >= start
                && cu < start + width
                && is_src_rowid_local(table, cu - start)
                && matches!(q.facts[b.operand.raw as usize].aff, Affinity::Integer)
            {
                if let Some(lo) = edge_bound(q, b.lo, &[]) {
                    restrict_rowid(&mut range, CMP_GE, lo);
                }
                if let Some(hi) = edge_bound(q, b.hi, &[]) {
                    restrict_rowid(&mut range, CMP_LE, hi);
                }
            }
        }
    }
    range
}

#[derive(Debug)]
pub struct SrcColBound {
    pub lo: Option<Edge>,
    pub hi: Option<Edge>,
    pub equal: bool,
}

pub fn cmp_src_bound(
    lit: Val,
    prev: Val,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
) -> Option<Ordering> {
    let buf = Buf {
        row: b"",
        lits,
        agg: b"",
    };
    if matches!(aff, Affinity::Text) && is_num(lit) && is_num(prev) {
        let mut ab = Bytes::with_capacity(32);
        let mut bb = Bytes::with_capacity(32);
        push_val(lit, buf, &mut ab);
        push_val(prev, buf, &mut bb);
        return Some(compare_text(&ab, &bb, coll));
    }
    compare(lit, aff, prev, Affinity::None, coll, buf)
}

pub fn tighter_edge(
    edge: Edge,
    cur: Option<Edge>,
    want: Ordering,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
) -> bool {
    let Some(prev) = cur else {
        return true;
    };
    match cmp_src_bound(edge.value, prev.value, aff, coll, lits) {
        Some(ord) => {
            (ord == want) || (matches!(ord, Ordering::Equal) && !edge.inclusive && prev.inclusive)
        }
        None => false,
    }
}

pub fn update_src_bound(
    op: u8,
    lit: Val,
    aff: Affinity,
    coll: Collation,
    lits: &[u8],
    b: &mut SrcColBound,
) {
    if b.equal {
        return;
    }
    let edge = Edge {
        value: lit,
        inclusive: op != CMP_LT && op != CMP_GT,
    };
    if op == CMP_EQ {
        b.lo = Some(edge);
        b.hi = Some(edge);
        b.equal = true;
    } else if op == CMP_GT || op == CMP_GE {
        if tighter_edge(edge, b.lo, Ordering::Greater, aff, coll, lits) {
            b.lo = Some(edge);
        }
    } else if (op == CMP_LT || op == CMP_LE)
        && tighter_edge(edge, b.hi, Ordering::Less, aff, coll, lits)
    {
        b.hi = Some(edge);
    }
}

pub fn narrow_src_keys(
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    start: u64,
    keys: &[IndexKey],
    exprs: &[ExprId],
) -> Option<(IndexAccess, u64, bool, Option<u64>)> {
    if keys.is_empty() || exprs.is_empty() {
        return None;
    }
    let rowid_off: u64 = if table.without_rowid { 0 } else { 1 };
    let lits = &q.lits;
    let mut spec = CompositeSpec {
        eq_count: 0,
        has_range: false,
        like_byte: 0,
        eq_keys: [EMPTY_INDEX_KEY; 4],
        eq_affs: [Affinity::None; 4],
        eq_vals: [BoundVal::Lit(Val::Null); 4],
        range_key: EMPTY_INDEX_KEY,
        range_aff: Affinity::None,
        range_lo: None,
        range_hi: None,
    };
    let mut int_span: Option<u64> = None;
    let limit = (keys.len() as u64).min(4);
    for k in 0..limit {
        let key = keys[k as usize];
        if matches!(key.coll, Collation::Unknown) || key.column as u64 >= table.cols.len() as u64 {
            break;
        }
        let col = &table.cols[key.column as usize];
        if col.generated_virtual || col.slot < 0 {
            break;
        }
        let aff = if table.rowid_alias == Some(key.column) {
            Affinity::Integer
        } else {
            col.affinity
        };
        let gcol = (start + rowid_off + key.column as u64) as u32;
        let mut b = SrcColBound {
            lo: None,
            hi: None,
            equal: false,
        };
        for &e in exprs.iter() {
            if b.equal {
                break;
            }
            if let Some(x) = as_col_lit_cmp(q, t, e) {
                if x.col == gcol
                    && x.coll == key.coll
                    && x.aff == aff
                    && rowid_op(x.op)
                    && !matches!(x.lit, Val::Null)
                {
                    update_src_bound(x.op, x.lit, aff, key.coll, lits, &mut b);
                }
            } else if let ExprKind::Between(bt) = q.exprs[e.raw as usize].kind
                && !bt.negated
                && let ExprKind::Col(ci) = q.exprs[bt.operand.raw as usize].kind
                && ci == gcol
                && q.facts[bt.operand.raw as usize].aff == aff
            {
                for &(op, bound_e) in [(CMP_GE, bt.lo), (CMP_LE, bt.hi)].iter() {
                    if comparison_coll(q, bt.operand, bound_e) == key.coll
                        && matches!(q.facts[bound_e.raw as usize].aff, Affinity::None)
                        && let ExprKind::Lit(v) = q.exprs[bound_e.raw as usize].kind
                        && !matches!(v, Val::Null)
                    {
                        update_src_bound(op, v, aff, key.coll, lits, &mut b);
                    }
                }
            }
        }
        if b.equal {
            let Some(edge) = b.lo else {
                break;
            };
            spec.eq_keys[k as usize] = key;
            spec.eq_affs[k as usize] = aff;
            spec.eq_vals[k as usize] = BoundVal::Lit(edge.value);
            spec.eq_count += 1;
            continue;
        }
        if b.lo.is_some() || b.hi.is_some() {
            spec.has_range = true;
            spec.range_key = key;
            spec.range_aff = aff;
            if let Some(le) = b.lo {
                spec.range_lo = Some(KeyEdge {
                    value: BoundVal::Lit(le.value),
                    inclusive: le.inclusive,
                });
            }
            if let Some(he) = b.hi {
                spec.range_hi = Some(KeyEdge {
                    value: BoundVal::Lit(he.value),
                    inclusive: he.inclusive,
                });
            }
            if k == 0
                && let Some(le) = b.lo
                && let Some(he) = b.hi
                && let Val::Int(lo_i) = le.value
                && let Val::Int(hi_i) = he.value
                && hi_i >= lo_i
            {
                int_span = Some((hi_i as u64).wrapping_sub(lo_i as u64));
            }
        }
        break;
    }
    if spec.eq_count == 0 && !spec.has_range {
        return None;
    }
    let closed = spec.has_range && spec.range_lo.is_some() && spec.range_hi.is_some();
    Some((pack_access(spec), spec.eq_count as u64, closed, int_span))
}

#[derive(Clone, Copy, Debug)]
pub enum IndexRole {
    Clustered,
    Unique,
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub enum BoundShape {
    UniqueEq,
    Eq,
    ClosedRange,
    OpenRange,
}

#[derive(Debug)]
pub struct BestIndexAccess {
    pub score: u64,
    pub plan: Option<IndexPlan>,
    pub unique_eq: bool,
    pub has_eq: bool,
    pub est: u64,
    pub sel: bool,
}

pub fn consider_index_access(
    q: &Query,
    t: TableRef<'_>,
    table: &Table,
    start: u64,
    keys: &[IndexKey],
    exprs: &[ExprId],
    tail: IndexTail,
    root: u32,
    arity: u64,
    role: IndexRole,
    table_rows: u64,
    best: &mut BestIndexAccess,
) {
    let Some((access, eq, closed, int_span)) = narrow_src_keys(q, t, table, start, keys, exprs)
    else {
        return;
    };
    let is_clustered = matches!(role, IndexRole::Clustered);
    let is_unique: bool = !matches!(role, IndexRole::Plain);
    let sc = access_score(access, is_clustered, is_unique, keys.len() as u64);
    if sc <= best.score {
        return;
    }
    let ueq = is_unique && (is_clustered || !table.without_rowid) && eq == keys.len() as u64;
    let shape = if ueq {
        BoundShape::UniqueEq
    } else if eq > 0 {
        BoundShape::Eq
    } else if closed {
        BoundShape::ClosedRange
    } else {
        BoundShape::OpenRange
    };
    let (est, sel) = index_access_est(table_rows, shape, role, int_span);
    best.score = sc;
    best.plan = Some(IndexPlan {
        tail,
        root,
        arity,
        access,
        unique_eq: false,
        all_stripped: false,
    });
    best.unique_eq = ueq;
    best.has_eq = eq > 0;
    best.est = est;
    best.sel = sel;
}

pub fn consider_secondary_index(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    table: &Table,
    start: u64,
    exprs: &[ExprId],
    idx: u64,
    table_rows: u64,
    best: &mut BestIndexAccess,
) {
    let ix = &schema.indexes[idx as usize];
    if !usable_table_index(ix, table) {
        return;
    }
    let tail = if table.without_rowid {
        IndexTail::Primary(idx)
    } else {
        IndexTail::Rowid
    };
    let role = if ix.unique {
        IndexRole::Unique
    } else {
        IndexRole::Plain
    };
    consider_index_access(
        q,
        t,
        table,
        start,
        &ix.layout.keys,
        exprs,
        tail,
        ix.root,
        ix.layout.arity,
        role,
        table_rows,
        best,
    );
}

pub fn plan_src_access_with_rows(
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    table_idx: u64,
    table: &Table,
    hint: &IndexHint,
    start: u64,
    exprs: &[ExprId],
    range: RowRange,
    table_rows: u64,
    index_ids: &[u64],
    use_index_ids: bool,
) -> SourceEstimate {
    let bounded_lo = range.lo != i64::MIN;
    let bounded_hi = range.hi != i64::MAX;
    if bounded_lo || bounded_hi {
        let est: u64 = if bounded_lo && bounded_hi {
            let span = (range.hi as u64).wrapping_sub(range.lo as u64);
            if span == u64::MAX {
                table_rows
            } else {
                table_rows.min(span + 1)
            }
        } else {
            (table_rows / 4).max(1)
        };
        let selective =
            (bounded_lo && bounded_hi) && (est <= 64 || est.saturating_mul(4) <= table_rows);
        return SourceEstimate {
            access: SourceAccess::RowidRange(range),
            table_rows,
            est_rows: est,
            selective,
        };
    }
    if !matches!(hint, IndexHint::Table)
        && !matches!(hint, IndexHint::Force(_))
        && !exprs.is_empty()
    {
        let mut best = BestIndexAccess {
            est: table_rows,
            score: 0,
            plan: None,
            unique_eq: false,
            has_eq: false,
            sel: false,
        };
        if table.without_rowid
            && let Some(cluster) = &table.cluster
            && cluster.ordered
            && !cluster.terms.is_empty()
        {
            consider_index_access(
                q,
                t,
                table,
                start,
                &cluster.terms,
                exprs,
                IndexTail::Clustered(table_idx),
                table.root,
                cluster.terms.len() as u64,
                IndexRole::Clustered,
                table_rows,
                &mut best,
            );
        }
        if use_index_ids {
            for &i in index_ids.iter() {
                if i < schema.indexes.len() as u64 {
                    consider_secondary_index(
                        q, t, schema, table, start, exprs, i, table_rows, &mut best,
                    );
                }
            }
        } else {
            for i in 0..schema.indexes.len() as u64 {
                consider_secondary_index(
                    q, t, schema, table, start, exprs, i, table_rows, &mut best,
                );
            }
        }
        if let Some(plan) = best.plan
            && (best.sel || best.has_eq || table_rows >= MIN_INDEX_PROBE_ROWS)
        {
            return SourceEstimate {
                access: SourceAccess::IndexScan(plan, best.unique_eq, best.has_eq),
                table_rows,
                est_rows: best.est,
                selective: best.sel,
            };
        }
    }
    let est: u64 = if !exprs.is_empty() {
        (table_rows / 2).max(1)
    } else {
        table_rows
    };
    SourceEstimate {
        access: SourceAccess::FullTable,
        table_rows,
        est_rows: est,
        selective: false,
    }
}

pub fn plan_src_access(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    schema: &Schema,
    table_idx: u64,
    hint: &IndexHint,
    start: u64,
    width: u64,
    exprs: &[ExprId],
) -> Result<SourceEstimate, Error> {
    let table = &schema.tables[table_idx as usize];
    if has_null_outer_conjunct(q, t, exprs) {
        return Ok(SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        });
    }
    let range = extract_src_rowid_range(q, t, table, start, width, exprs);
    if range.lo > range.hi {
        return Ok(SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        });
    }
    if range.lo == range.hi {
        return Ok(SourceEstimate {
            access: SourceAccess::RowidPoint(range.lo),
            table_rows: 1,
            est_rows: 1,
            selective: true,
        });
    }
    let table_rows: u64 = estimate_table_rows(p, table.root)?;
    if table_rows == 0 {
        return Ok(SourceEstimate {
            access: SourceAccess::Empty,
            table_rows: 0,
            est_rows: 0,
            selective: true,
        });
    }
    Ok(plan_src_access_with_rows(
        q,
        t,
        schema,
        table_idx,
        table,
        hint,
        start,
        exprs,
        range,
        table_rows,
        &[],
        false,
    ))
}

pub fn index_access_est(
    table_rows: u64,
    shape: BoundShape,
    role: IndexRole,
    int_span: Option<u64>,
) -> (u64, bool) {
    match shape {
        BoundShape::UniqueEq => (1, true),
        BoundShape::Eq => (table_rows.min((table_rows / 64).max(8)).max(1), true),
        BoundShape::ClosedRange => {
            let est: u64 = if let Some(span) = int_span {
                let base: u64 = if span == u64::MAX {
                    table_rows
                } else {
                    span.saturating_add(1)
                };
                let scaled: u64 = if matches!(role, IndexRole::Plain) {
                    base.saturating_mul(4)
                } else {
                    base
                };
                table_rows.min(scaled.max(1))
            } else {
                table_rows.min((table_rows / 16).max(16)).max(1)
            };
            (est, est <= 256 || est.saturating_mul(4) <= table_rows)
        }
        BoundShape::OpenRange => ((table_rows / 4).max(1), false),
    }
}

/// Sizes, charges, and allocates the flat-chained `head` and `next` arrays (plus bucket mask) for
/// a specialized integer hash lookup, yielding `.None` when the retained-memory budget is exceeded.
pub fn alloc_int_lookup_buckets(
    non_null: u64,
    count: u64,
    per_row: u64,
    retained: &mut u64,
) -> Option<(Vec<u32>, Vec<u32>, u64)> {
    let max_buckets: u64 = 1 << 30;
    let mut buckets: u64 = 16;
    let target = non_null * 2;
    while buckets < target && buckets < max_buckets {
        buckets *= 2;
    }
    if charge(retained, buckets * 4 + count * per_row).is_err() {
        return None;
    }
    Some((
        vec![EMPTY_SLOT; buckets as usize],
        vec![EMPTY_SLOT; count as usize],
        buckets - 1,
    ))
}

impl JoinKey {
    pub fn can_probe_int(self) -> bool {
        matches!(self.coll, Collation::Binary)
            && matches!(self.mode, KeyCoercion::Direct | KeyCoercion::Number)
    }
}

pub fn build_int_lookup_rows_with_key(
    k: JoinKey,
    rel: &Relation,
    keep: &[u64],
    use_keep: bool,
    hash_key: SipKey,
    retained: &mut u64,
) -> Option<IntLookup> {
    let count: u64 = if use_keep {
        keep.len() as u64
    } else {
        rel.rows.len() as u64
    };
    if !k.can_probe_int() || rel.rows.len() as u64 >= u32::MAX as u64 {
        return None;
    }
    let mut non_null: u64 = 0;
    for pos in 0..count {
        let at: u64 = if use_keep { keep[pos as usize] } else { pos };
        match rel.rows[at as usize].vals[k.right as usize] {
            OwnedVal::Null => {}
            OwnedVal::Int(_) => {
                non_null += 1;
            }
            _ => return None,
        }
    }
    if non_null == 0 {
        return Some(IntLookup {
            key: k,
            head: Vec::new(),
            next: Vec::new(),
            keys: Vec::new(),
            rows: Vec::new(),
            mask: 0,
            hash_key,
        });
    }
    let per_row: u64 = if use_keep { 16 } else { 12 };
    let Some((mut head, mut next, mask)) =
        alloc_int_lookup_buckets(non_null, count, per_row, retained)
    else {
        return None;
    };
    let mut keys = vec![0; count as usize];
    let mut rows = if use_keep {
        vec![0; count as usize]
    } else {
        Vec::new()
    };
    let mut pos = count;
    while pos > 0 {
        pos -= 1;
        let at: u64 = if use_keep { keep[pos as usize] } else { pos };
        if let OwnedVal::Int(x) = &rel.rows[at as usize].vals[k.right as usize] {
            let b: u64 = hash_key.hash13_le(*x as u64, 8) & mask;
            keys[pos as usize] = *x;
            if use_keep {
                rows[pos as usize] = at as u32;
            }
            next[pos as usize] = head[b as usize];
            head[b as usize] = pos as u32;
        }
    }
    Some(IntLookup {
        key: k,
        head,
        next,
        keys,
        rows,
        mask,
        hash_key,
    })
}

#[inline]
pub fn hash_int2(hash_key: SipKey, x0: i64, x1: i64) -> u64 {
    let h0 = hash_key.hash13_le(x0 as u64, 8);
    hash_key.hash13_le(h0 ^ x1 as u64, 8)
}

pub fn build_int2_lookup_rows(
    k0: JoinKey,
    k1: JoinKey,
    rel: &Relation,
    keep: &[u64],
    use_keep: bool,
    hash_key: SipKey,
    retained: &mut u64,
) -> Option<Int2Lookup> {
    let count: u64 = if use_keep {
        keep.len() as u64
    } else {
        rel.rows.len() as u64
    };
    if !k0.can_probe_int() || !k1.can_probe_int() || rel.rows.len() as u64 >= u32::MAX as u64 {
        return None;
    }
    let mut non_null: u64 = 0;
    for pos in 0..count {
        let at: u64 = if use_keep { keep[pos as usize] } else { pos };
        let v0 = &rel.rows[at as usize].vals[k0.right as usize];
        let v1 = &rel.rows[at as usize].vals[k1.right as usize];
        if matches!(v0, OwnedVal::Null) || matches!(v1, OwnedVal::Null) {
            continue;
        }
        if matches!(v0, OwnedVal::Int(_)) && matches!(v1, OwnedVal::Int(_)) {
            non_null += 1;
        } else {
            return None;
        }
    }
    if non_null == 0 {
        return Some(Int2Lookup {
            k0,
            k1,
            head: Vec::new(),
            next: Vec::new(),
            keys0: Vec::new(),
            keys1: Vec::new(),
            rows: Vec::new(),
            mask: 0,
            hash_key,
        });
    }
    let per_row: u64 = if use_keep { 24 } else { 20 };
    let Some((mut head, mut next, mask)) =
        alloc_int_lookup_buckets(non_null, count, per_row, retained)
    else {
        return None;
    };
    let mut keys0 = vec![0; count as usize];
    let mut keys1 = vec![0; count as usize];
    let mut rows = if use_keep {
        vec![0; count as usize]
    } else {
        Vec::new()
    };
    let mut pos = count;
    while pos > 0 {
        pos -= 1;
        let at: u64 = if use_keep { keep[pos as usize] } else { pos };
        if let OwnedVal::Int(x0) = &rel.rows[at as usize].vals[k0.right as usize]
            && let OwnedVal::Int(x1) = &rel.rows[at as usize].vals[k1.right as usize]
        {
            let b: u64 = hash_int2(hash_key, *x0, *x1) & mask;
            keys0[pos as usize] = *x0;
            keys1[pos as usize] = *x1;
            if use_keep {
                rows[pos as usize] = at as u32;
            }
            next[pos as usize] = head[b as usize];
            head[b as usize] = pos as u32;
        }
    }
    Some(Int2Lookup {
        k0,
        k1,
        head,
        next,
        keys0,
        keys1,
        rows,
        mask,
        hash_key,
    })
}
