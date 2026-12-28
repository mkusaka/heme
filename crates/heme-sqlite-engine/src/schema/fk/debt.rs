use crate::*;

/// A programmer-visible transaction can span catalog rebuilds. Use the
/// physical schema rowid, not the position of the table in today's catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleKey {
    pub owner: ObjectRef,
    pub ordinal: u32,
}

#[derive(Debug)]
pub struct Violation {
    pub rule: RuleKey,
    pub child: SavedKey,
    pub overridden: bool,
}

#[derive(Debug)]
pub enum DebtDelta {
    Open(Violation),
    Resolve(Violation),
}

#[derive(Clone, Copy, Debug)]
pub struct DebtMark {
    pub at: LevelId,
    pub changes: u64,
}

pub const DEBT_TAG_RULE: u8 = 0;

pub const DEBT_TAG_UNINDEXED: u8 = 1;

pub const DEBT_TAG_KEY: u8 = 2;

pub const DEBT_RULE_PROMOTED: u64 = 0xffff_ffff_ffff_ffff;

pub const DEBT_KEY_MAX_BYTES: u64 = 4096;

pub const DEBT_ENTRY_OVERHEAD: u64 = 72;

pub const DEBT_RETAIN_MAX: u64 = 256;

pub const DEBT_HINT_MAX_BYTES: u64 = 4_194_304;

pub const DEBT_INDEX_MAX_BYTES: u64 = 16_777_216;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebtKeyKind {
    Keyed,
    Unmatchable,
    Unindexed,
}

#[derive(Clone, Copy, Debug)]
pub struct DebtMarkState {
    pub override_seen: bool,
    pub seen_epoch: Option<Epoch>,
}

/// Per-rule live counts, per-statement pending parent-key hints, and a lazy
/// append-only index from canonical `(rule, key)` bytes to `ConstraintLog.changes`
/// indices of `Open` entries.
#[derive(Debug)]
pub struct DebtRepair {
    pub rule_slots: SecureMap<Vec<u8>, u64>,
    pub rule_counts: Vec<u64>,
    pub targeted: bool,
    pub full: bool,
    pub override_seen: bool,
    pub seen_epoch: Option<Epoch>,
    pub mark_states: Vec<DebtMarkState>,
    pub hint_bytes: u64,
    pub hint_slots: SecureMap<Vec<u8>, u64>,
    pub hint_vals: Vec<u64>,
    pub index_valid: bool,
    pub index_overflow: bool,
    pub index_epoch: Option<Epoch>,
    pub index_built_at: u64,
    pub index_cursor: u64,
    pub index_entries: u64,
    pub index_bytes: u64,
    pub index_scans: u64,
    pub index_map: SecureMap<Vec<u8>, u64>,
    pub index_buckets: Vec<Vec<u64>>,
    pub index_orphans: Vec<u64>,
}

#[derive(Debug)]
pub struct ConstraintLog {
    pub changes: Vec<DebtDelta>,
    pub marks: Vec<DebtMark>,
    pub live: SecureMap<Vec<u8>, u64>,
    pub retained: u64,
    pub immediate_live: u64,
    pub prev_open: Vec<u64>,
    pub delta_immediate: Vec<bool>,
    pub delta_live: Vec<bool>,
    pub repair_idx: Vec<DebtRepair>,
    pub repair_checks: u64,
    pub hash_key: SipKey,
}

pub fn constraint_log_with_key(hash_key: SipKey) -> ConstraintLog {
    ConstraintLog {
        live: SecureMap::with_key(hash_key),
        hash_key,
        changes: Vec::new(),
        marks: Vec::new(),
        retained: 0,
        immediate_live: 0,
        prev_open: Vec::new(),
        delta_immediate: Vec::new(),
        delta_live: Vec::new(),
        repair_idx: Vec::new(),
        repair_checks: 0,
    }
}

#[derive(Debug)]
pub struct RuleState {
    pub recursive: bool,
    pub cache: TriggerCache,
    pub flow: TriggerFlow,
    pub schema_used: bool,
    pub foreign_keys: bool,
    pub defer_all: bool,
    pub log: ConstraintLog,
    pub repair: bool,
    pub callbacks: bool,
}

pub fn rule_state_with_key(hash_key: SipKey) -> RuleState {
    RuleState {
        log: constraint_log_with_key(hash_key),
        cache: trigger_cache_with_key(hash_key),
        recursive: false,
        flow: TriggerFlow::Continue,
        schema_used: false,
        foreign_keys: false,
        defer_all: false,
        repair: false,
        callbacks: false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckTime {
    Statement,
    Transaction,
}

pub fn table_object(cat: &Catalog, table: TableId) -> Result<ObjectRef, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if let ObjectSlot::Table(t) = entry.slot
            && t == table
        {
            return Ok(entry.id);
        }
    }
    Err(Error::Corrupt)
}

pub fn object_table(cat: &Catalog, id: ObjectRef) -> Result<TableId, Error> {
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    for &entry in objects.order.iter() {
        if entry.id == id
            && let ObjectSlot::Table(t) = entry.slot
        {
            return Ok(t);
        }
    }
    Err(Error::Corrupt)
}

pub fn rule_key(cat: &Catalog, rule: &ReferenceRule) -> Result<RuleKey, Error> {
    Ok(RuleKey {
        owner: table_object(cat, rule.owner)?,
        ordinal: rule.ordinal,
    })
}

pub fn rule_by_key(objects: &SqlObjects, key: RuleKey) -> Result<&ReferenceRule, Error> {
    let mut owner: Option<TableId> = None;
    for &entry in objects.order.iter() {
        if entry.id == key.owner
            && let ObjectSlot::Table(t) = entry.slot
        {
            owner = Some(t);
            break;
        }
    }
    for i in 0..objects.references.len() as u64 {
        let r = &objects.references[i as usize];
        if owner == Some(r.owner) && r.ordinal == key.ordinal {
            return Ok(&objects.references[i as usize]);
        }
    }
    Err(Error::Corrupt)
}

pub fn child_locator(primary: &TreeSpec, row: &WriteRow) -> Result<SavedKey, Error> {
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        return Ok(SavedKey::Rowid(row.id));
    }
    let mut buf = Bytes::new();
    mu_locator(primary, row, &mut buf)?;
    Ok(SavedKey::Record(buf, primary.order.len() as u64 as u32))
}

pub fn find_saved(
    p: &mut Pager,
    primary: &TreeSpec,
    saved: &SavedKey,
    d: &mut Decode,
) -> Result<bool, Error> {
    match saved {
        SavedKey::Rowid(id) => mu_find(p, primary, Key::Rowid(*id), d),
        SavedKey::Record(b, n) => mu_find(p, primary, Key::Record(b, *n), d),
    }
}

pub fn current_child(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    saved: &SavedKey,
    d: &mut Decode,
) -> Result<Option<WriteRow>, Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    if !find_saved(p, primary, saved, d)? {
        return Ok(None);
    }
    let id = if let SavedKey::Rowid(n) = saved {
        *n
    } else {
        0i64
    };
    let t = &cat.schema.tables[table.raw as usize];
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    Ok(Some(mu_decode(primary, t, &defaults, id, d)?))
}

pub fn violation_key(v: &Violation) -> Bytes {
    let mut b = Bytes::new();
    b.push_bytes(&(v.rule.owner.rowid as u64).to_le_bytes());
    b.push_bytes(&v.rule.ordinal.to_le_bytes());
    match &v.child {
        SavedKey::Rowid(id) => {
            b.push_bytes(&0u32.to_le_bytes());
            b.push_bytes(&(*id as u64).to_le_bytes());
        }
        SavedKey::Record(raw, n) => {
            b.push_bytes(&(*n).to_le_bytes());
            b.push_bytes(raw);
        }
    }
    b
}

pub fn debt_active(log: &ConstraintLog, v: &Violation) -> bool {
    let b = violation_key(v);
    log.live
        .index_of_slice_opt(&b)
        .ok_or(NotFound {})
        .ok()
        .is_some()
}

pub fn debt_cost(b: &Bytes) -> u64 {
    256 + b.len() as u64 * 2
}

pub fn debt_meta_ok(log: &ConstraintLog) -> bool {
    log.prev_open.len() == log.changes.len()
        && log.delta_immediate.len() == log.changes.len()
        && log.delta_live.len() == log.changes.len()
        && (log.repair_idx.is_empty() || log.repair_idx[0].mark_states.len() == log.marks.len())
}

pub fn debt_repair_snapshot(r: &DebtRepair) -> DebtMarkState {
    DebtMarkState {
        override_seen: r.override_seen,
        seen_epoch: r.seen_epoch,
    }
}

pub fn debt_repair_ensure(log: &mut ConstraintLog) {
    if log.repair_idx.is_empty() {
        let mut r = DebtRepair {
            rule_slots: SecureMap::with_key(log.hash_key),
            hint_slots: SecureMap::with_key(log.hash_key),
            index_map: SecureMap::with_key(log.hash_key),
            rule_counts: Vec::new(),
            targeted: false,
            full: false,
            override_seen: false,
            seen_epoch: None,
            mark_states: Vec::new(),
            hint_bytes: 0,
            hint_vals: Vec::new(),
            index_valid: false,
            index_overflow: false,
            index_epoch: None,
            index_built_at: 0,
            index_cursor: 0,
            index_entries: 0,
            index_bytes: 0,
            index_scans: 0,
            index_buckets: Vec::new(),
            index_orphans: Vec::new(),
        };
        for _ in log.marks.iter() {
            r.mark_states.push(DebtMarkState {
                override_seen: false,
                seen_epoch: None,
            });
        }
        log.repair_idx.push(r);
    }
}

pub fn debt_slot_ensure(
    slots: &mut SecureMap<Vec<u8>, u64>,
    vals: &mut Vec<u64>,
    key: &[u8],
) -> u64 {
    if let Some(pos) = slots.index_of_slice_opt(key) {
        return slots.values[pos as usize];
    }
    let slot = vals.len() as u64;
    slots.insert(own_bytes(key), slot);
    vals.push(0);
    slot
}

pub fn debt_repair_clear_hints(r: &mut DebtRepair, drop_storage: bool, hash_key: SipKey) {
    r.targeted = false;
    r.full = false;
    r.hint_bytes = 0;
    if drop_storage || r.hint_slots.len() > DEBT_RETAIN_MAX {
        r.hint_slots = SecureMap::with_key(hash_key);
    } else {
        r.hint_slots.clear();
    }
    if drop_storage || r.hint_vals.len() as u64 > DEBT_RETAIN_MAX {
        r.hint_vals = Vec::new();
    } else {
        r.hint_vals.clear();
    }
}

pub fn debt_repair_clear_index(r: &mut DebtRepair, drop_storage: bool, hash_key: SipKey) {
    r.index_valid = false;
    r.index_overflow = false;
    r.index_epoch = None;
    r.index_built_at = 0;
    r.index_cursor = 0;
    r.index_entries = 0;
    r.index_bytes = 0;
    if drop_storage || r.index_map.len() > DEBT_RETAIN_MAX {
        r.index_map = SecureMap::with_key(hash_key);
    } else {
        r.index_map.clear();
    }
    if drop_storage || r.index_buckets.len() as u64 > DEBT_RETAIN_MAX {
        r.index_buckets = Vec::new();
    } else {
        r.index_buckets.clear();
    }
    if drop_storage || r.index_orphans.len() as u64 > DEBT_RETAIN_MAX {
        r.index_orphans = Vec::new();
    } else {
        r.index_orphans.clear();
    }
}

pub fn debt_repair_reset(log: &mut ConstraintLog) {
    if log.repair_idx.is_empty() {
        return;
    }
    log.repair_idx[0].rule_slots = SecureMap::with_key(log.hash_key);
    log.repair_idx[0].rule_counts = Vec::new();
    log.repair_idx[0].override_seen = false;
    log.repair_idx[0].seen_epoch = None;
    {
        let hash_key = log.hash_key;
        debt_repair_clear_hints(&mut log.repair_idx[0], true, hash_key)
    };
    {
        let hash_key = log.hash_key;
        debt_repair_clear_index(&mut log.repair_idx[0], true, hash_key)
    }
}

pub fn debt_rule_inc(log: &mut ConstraintLog, rk: &[u8]) {
    debt_repair_ensure(log);
    let repair = &mut log.repair_idx[0];
    let slot = debt_slot_ensure(&mut repair.rule_slots, &mut repair.rule_counts, rk);
    log.repair_idx[0].rule_counts[slot as usize] += 1;
}

pub fn debt_rule_dec(r: &mut DebtRepair, rk: &[u8]) -> Result<(), Error> {
    let Some(pos) = r.rule_slots.index_of_slice_opt(rk) else {
        return Err(Error::Corrupt);
    };
    let slot = r.rule_slots.values[pos as usize];
    if slot >= r.rule_counts.len() as u64 || r.rule_counts[slot as usize] == 0 {
        return Err(Error::Corrupt);
    }
    r.rule_counts[slot as usize] -= 1;
    Ok(())
}

pub fn debt_rule_count(log: &ConstraintLog, rk: &[u8]) -> u64 {
    if log.repair_idx.is_empty() {
        return 0;
    }
    let Some(pos) = log.repair_idx[0].rule_slots.index_of_slice_opt(rk) else {
        return 0;
    };
    let slot = log.repair_idx[0].rule_slots.values[pos as usize];
    log.repair_idx[0].rule_counts[slot as usize]
}

pub fn debt_entry_immediate(log: &ConstraintLog, at: u64) -> Result<bool, Error> {
    if !debt_meta_ok(log) || at >= log.delta_immediate.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(log.delta_immediate[at as usize])
}

/// Record a new live transition. The map indexes the surviving Open for
/// each physical child.
pub fn open_debt(log: &mut ConstraintLog, v: Violation, immediate: bool) -> Result<(), Error> {
    if !debt_meta_ok(log) {
        return Err(Error::Corrupt);
    }
    let b = violation_key(&v);
    let active = log.live.index_of_slice_opt(&b).is_some();
    if active {
        return Ok(());
    }
    charge(&mut log.retained, debt_cost(&b))?;
    debt_rule_inc(log, &b[..12]);
    {
        let v = log.changes.len() as u64;
        log.live.insert(b, v)
    };
    log.prev_open.push(0);
    log.delta_immediate.push(immediate);
    log.delta_live.push(true);
    log.changes.push(DebtDelta::Open(v));
    if immediate {
        log.immediate_live += 1;
    };
    Ok(())
}

/// Record a new live transition and anchor `seen_epoch` when a live batch starts,
/// so a subsequent schema change before the first reconciliation triggers a rescan.
pub fn open_debt_at(
    log: &mut ConstraintLog,
    v: Violation,
    immediate: bool,
    epoch: Epoch,
) -> Result<(), Error> {
    let was_empty = log.live.len() == 0;
    open_debt(log, v, immediate)?;
    if was_empty && log.live.len() > 0 && !log.repair_idx.is_empty() {
        log.repair_idx[0].seen_epoch = Some(epoch);
    };
    Ok(())
}

/// Record resolution of a live transition, retaining the identity needed for rewind.
pub fn resolve_debt(log: &mut ConstraintLog, v: Violation) -> Result<(), Error> {
    if !debt_meta_ok(log) {
        return Err(Error::Corrupt);
    }
    let b = violation_key(&v);
    let Some(pos) = log.live.index_of_slice_opt(&b) else {
        return Ok(());
    };
    let open_at = log.live.values[pos as usize];
    if open_at >= log.delta_immediate.len() as u64 || !log.delta_live[open_at as usize] {
        return Err(Error::Corrupt);
    }
    let was_immediate = log.delta_immediate[open_at as usize];
    if was_immediate && log.immediate_live == 0 {
        return Err(Error::Corrupt);
    }
    if log.repair_idx.is_empty() {
        return Err(Error::Corrupt);
    }
    charge(&mut log.retained, debt_cost(&b))?;
    debt_rule_dec(&mut log.repair_idx[0], &b[..12])?;
    let Some(removed_at) = log.live.remove(&b) else {
        return Err(Error::Corrupt);
    };
    if removed_at != open_at {
        return Err(Error::Corrupt);
    }
    log.delta_live[open_at as usize] = false;
    log.prev_open.push(open_at);
    log.delta_immediate.push(was_immediate);
    log.delta_live.push(false);
    log.changes.push(DebtDelta::Resolve(v));
    if was_immediate {
        log.immediate_live -= 1;
    }
    if log.live.len() == 0 {
        debt_repair_reset(log);
    };
    Ok(())
}

pub fn debt_mark(log: &mut ConstraintLog, level: LevelId) {
    log.marks.push(DebtMark {
        at: level,
        changes: log.changes.len() as u64,
    });
    if !log.repair_idx.is_empty() {
        let st = debt_repair_snapshot(&log.repair_idx[0]);
        log.repair_idx[0].mark_states.push(st);
    }
}

pub fn debt_point(log: &ConstraintLog, level: LevelId) -> Result<DebtMark, Error> {
    if level.raw as u64 >= log.marks.len() as u64 {
        return Err(Error::Corrupt);
    }
    let mark = log.marks[level.raw as usize];
    if mark.at != level || mark.changes > log.changes.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(mark)
}

/// Reverse only the deltas above `level` (`mark.changes == 0` clears directly
/// and avoids replay). Because `SecureMap.remove` swap-removes and `SecureMap.insert`
/// re-appends at the end, rewinding a mid-map `Resolve` does not preserve
/// `live`'s dense iteration order; it is deterministic and restores the exact
/// key-to-open-index mapping, `retained` charge, and `immediate_live` count
/// without replaying from 0.
pub fn debt_rewind(log: &mut ConstraintLog, level: LevelId) -> Result<(), Error> {
    let mark = debt_point(log, level)?;
    if !debt_meta_ok(log) {
        return Err(Error::Corrupt);
    }
    let target = level.raw as u64;
    log.marks.truncate((target + 1) as usize);
    if !log.repair_idx.is_empty() {
        let saved = log.repair_idx[0].mark_states[target as usize];
        log.repair_idx[0]
            .mark_states
            .truncate((target + 1) as usize);
        log.repair_idx[0].override_seen = saved.override_seen;
        log.repair_idx[0].seen_epoch = saved.seen_epoch;
        {
            let hash_key = log.hash_key;
            debt_repair_clear_hints(&mut log.repair_idx[0], false, hash_key)
        };
    }
    let old_len = log.changes.len() as u64;
    if mark.changes == old_len {
        if log.live.len() == 0 {
            debt_repair_reset(log);
        }
        return Ok(());
    }
    if mark.changes == 0 {
        log.changes.truncate(0);
        log.prev_open.truncate(0);
        log.delta_immediate.truncate(0);
        log.delta_live.truncate(0);
        log.live = SecureMap::with_key(log.hash_key);
        log.retained = 0;
        log.immediate_live = 0;
        debt_repair_reset(log);
        return Ok(());
    }
    let mut clear_idx = !log.repair_idx.is_empty()
        && log.repair_idx[0].index_valid
        && mark.changes < log.repair_idx[0].index_built_at;
    let mut i = old_len;
    while i > mark.changes {
        i -= 1;
        let imm = log.delta_immediate[i as usize];
        let prev = log.prev_open[i as usize];
        let is_open = matches!(log.changes[i as usize], DebtDelta::Open(_));
        let b = match &log.changes[i as usize] {
            DebtDelta::Open(v) => violation_key(v),
            DebtDelta::Resolve(v) => violation_key(v),
        };
        let cost = debt_cost(&b);
        if is_open {
            if cost > log.retained {
                return Err(Error::Corrupt);
            }
            if imm && log.immediate_live == 0 {
                return Err(Error::Corrupt);
            }
            if log.repair_idx.is_empty() {
                return Err(Error::Corrupt);
            }
            debt_rule_dec(&mut log.repair_idx[0], &b[..12])?;
            let Some(open_at) = log.live.remove(&b) else {
                return Err(Error::Corrupt);
            };
            if open_at != i {
                return Err(Error::Corrupt);
            }
            if log.repair_idx[0].index_valid && i < log.repair_idx[0].index_cursor {
                clear_idx = true;
            }
            log.retained -= cost;
            if imm {
                log.immediate_live -= 1;
            }
        } else {
            if prev >= i {
                return Err(Error::Corrupt);
            }
            let prev_is_open = matches!(log.changes[prev as usize], DebtDelta::Open(_));
            if !prev_is_open
                || log.delta_immediate[prev as usize] != imm
                || log.delta_live[prev as usize]
            {
                return Err(Error::Corrupt);
            }
            if cost > log.retained {
                return Err(Error::Corrupt);
            }
            let existed = log.live.index_of_slice_opt(&b).is_some();
            if existed {
                return Err(Error::Corrupt);
            }
            debt_rule_inc(log, &b[..12]);
            log.live.insert(b, prev);
            log.delta_live[prev as usize] = true;
            log.retained -= cost;
            if imm {
                log.immediate_live += 1;
            }
        }
    }
    log.changes.truncate(mark.changes as usize);
    log.prev_open.truncate(mark.changes as usize);
    log.delta_immediate.truncate(mark.changes as usize);
    log.delta_live.truncate(mark.changes as usize);
    if log.live.len() == 0 {
        debt_repair_reset(log);
    } else if clear_idx {
        if !log.repair_idx.is_empty() {
            {
                let hash_key = log.hash_key;
                debt_repair_clear_index(&mut log.repair_idx[0], false, hash_key)
            };
        }
    } else if !log.repair_idx.is_empty()
        && log.repair_idx[0].index_valid
        && log.repair_idx[0].index_cursor > mark.changes
    {
        log.repair_idx[0].index_cursor = mark.changes;
    };
    Ok(())
}

/// The root baseline is always empty. Once it is the only mark, pairs
/// which cancel can be dropped without changing any rollback destination.
pub fn debt_release(log: &mut ConstraintLog, level: LevelId) -> Result<(), Error> {
    let _ = debt_point(log, level)?;
    if !debt_meta_ok(log) {
        return Err(Error::Corrupt);
    }
    let target = level.raw as u64;
    log.marks.truncate(target as usize);
    if !log.repair_idx.is_empty() {
        log.repair_idx[0].mark_states.truncate(target as usize);
    }
    if log.marks.len() != 1 || (log.changes.len() as u64) <= 2 * log.live.len() {
        return Ok(());
    }
    let mut active: Vec<bool> = Vec::new();
    for _ in log.changes.iter() {
        active.push(false);
    }
    for &i in log.live.values.iter() {
        active[i as usize] = true;
    }
    let old = std::mem::take(&mut log.changes);
    let old_imm = std::mem::take(&mut log.delta_immediate);
    log.prev_open = Vec::new();
    log.delta_live = Vec::new();
    log.live = SecureMap::with_key(log.hash_key);
    log.retained = 0;
    log.immediate_live = 0;
    let keep_state = if !log.repair_idx.is_empty() {
        debt_repair_snapshot(&log.repair_idx[0])
    } else {
        DebtMarkState {
            override_seen: false,
            seen_epoch: None,
        }
    };
    debt_repair_reset(log);
    if keep_state.override_seen || keep_state.seen_epoch.is_some() {
        debt_repair_ensure(log);
        log.repair_idx[0].override_seen = keep_state.override_seen;
        log.repair_idx[0].seen_epoch = keep_state.seen_epoch;
    }
    let mut i = 0u64;
    for delta in old {
        if active[i as usize] {
            let DebtDelta::Open(v) = delta else {
                return Err(Error::Corrupt);
            };
            open_debt(log, v, old_imm[i as usize])?;
        }
        i += 1;
    }
    if log.live.len() == 0 {
        debt_repair_reset(log);
    };
    Ok(())
}

pub fn copy_violation(v: &Violation) -> Violation {
    let child = match &v.child {
        SavedKey::Rowid(id) => SavedKey::Rowid(*id),
        SavedKey::Record(raw, n) => SavedKey::Record(own_bytes(raw), *n),
    };
    Violation {
        rule: v.rule,
        child,
        overridden: v.overridden,
    }
}

/// Turning defer_foreign_keys off explicitly clears even declared debt in
/// SQLite. Keep this operation reversible across a savepoint nonetheless.
pub fn clear_debt(log: &mut ConstraintLog) -> Result<(), Error> {
    let from = log.changes.len() as u64;
    let saved_state = if !log.repair_idx.is_empty() {
        debt_repair_snapshot(&log.repair_idx[0])
    } else {
        DebtMarkState {
            override_seen: false,
            seen_epoch: None,
        }
    };
    let run = 'try_1: {
        while log.live.len() > 0 {
            let at = log.live.values[0];
            let DebtDelta::Open(v) = &log.changes[at as usize] else {
                break 'try_1 Err(Error::Corrupt);
            };
            let item = copy_violation(v);
            match resolve_debt(log, item) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(())
    };
    if let Err(e) = run {
        let level = LevelId {
            raw: log.marks.len() as u64 as u32,
        };
        log.marks.push(DebtMark {
            at: level,
            changes: from,
        });
        if !log.repair_idx.is_empty() {
            log.repair_idx[0].mark_states.push(saved_state);
        }
        debt_rewind(log, level)?;
        debt_release(log, level)?;
        return Err(e);
    };
    Ok(())
}

/// Never veto a transaction because an unrelated, pre-existing orphan is
/// visible. Only the surviving transitions are re-read, against Current.
pub fn check_debt(
    p: &mut Pager,
    cat: &Catalog,
    log: &ConstraintLog,
    when: CheckTime,
) -> Result<(), Error> {
    if !debt_meta_ok(log) {
        return Err(Error::Corrupt);
    }
    if log.live.len() == 0 || (when == CheckTime::Statement && log.immediate_live == 0) {
        return Ok(());
    }
    let mut d = decode_new();
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let facts = empty_evidence();
    for &at in log.live.values.iter() {
        let DebtDelta::Open(v) = &log.changes[at as usize] else {
            return Err(Error::Corrupt);
        };
        let rule = rule_by_key(objects, v.rule)?;
        if when == CheckTime::Statement && (v.overridden || rule.timing == RefTime::Deferred) {
            continue;
        }
        if let Some(child) = current_child(p, cat, rule.owner, &v.child, &mut d)?
            && foreign_missing(p, cat, rule, &child, &facts, &mut d, true)?
        {
            fail_constraint(p, EXT_CONSTRAINT_FOREIGNKEY)?;
        }
        // A savepoint may have restored an overridden obligation while
        // the connection flag stayed OFF. Only actions in its own timing
        // channel can pay it (or an explicit OFF can clear the counter).
        if v.overridden {
            fail_constraint(p, EXT_CONSTRAINT_FOREIGNKEY)?;
        }
    }
    Ok(())
}

pub fn debt_append_rule_tag(tag: u8, rule: RuleKey, out: &mut Bytes) {
    out.clear();
    out.push_byte(tag);
    out.push_bytes(&(rule.owner.rowid as u64).to_le_bytes());
    out.push_bytes(&rule.ordinal.to_le_bytes());
}

pub fn debt_spec_can_key(spec: &TreeSpec, n: u64) -> bool {
    if n == 0 || n > spec.order.len() as u64 || n > spec.slots.len() as u64 {
        return false;
    }
    for i in 0..n {
        let term = spec.order[i as usize];
        if term.field as u64 != i || matches!(term.coll, Collation::Unknown) {
            return false;
        }
    }
    true
}

pub fn debt_push_owned_key(v: &OwnedVal, coll: Collation, out: &mut Bytes) -> bool {
    if matches!(coll, Collation::Unknown) {
        return false;
    }
    let bytes = match v {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
    if bytes.len() as u64 > DEBT_KEY_MAX_BYTES
        || out.len() as u64 + 9 + bytes.len() as u64 > DEBT_KEY_MAX_BYTES
    {
        return false;
    }
    let buf = Buf {
        row: bytes,
        lits: b"",
        agg: b"",
    };
    append_key(owned_ref(v, 0, BytesIn::Row), buf, coll, out);
    true
}

/// Compare parent key terms under `spec.order`'s actual lookup collation rather
/// than the column declaration, matching `foreign_missing` even when an implicit
/// PRIMARY KEY overrides its column's collation.
pub fn debt_same_parent_key(
    spec: &TreeSpec,
    key: &ParentKey,
    old: &WriteRow,
    next: &WriteRow,
) -> bool {
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        return old.id == next.id;
    }
    let n = key.pairs.len() as u64;
    if !debt_spec_can_key(spec, n) {
        return false;
    }
    for i in 0..n {
        let coll = spec.order[i as usize].coll;
        match key.pairs[i as usize].parent {
            Target::Rowid => {
                if old.id != next.id {
                    return false;
                }
            }
            Target::Column(col) => {
                let ci = col.raw as u64;
                if ci >= old.vals.len() as u64 || ci >= next.vals.len() as u64 {
                    return false;
                }
                if !matches!(
                    compare_owned(
                        &old.vals[col.raw as usize],
                        &next.vals[col.raw as usize],
                        coll
                    ),
                    Ordering::Equal
                ) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn debt_encode_parent(
    spec: &TreeSpec,
    key: &ParentKey,
    rk: RuleKey,
    row: &WriteRow,
    out: &mut Bytes,
) -> bool {
    debt_append_rule_tag(DEBT_TAG_KEY, rk, out);
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        out.push_bytes(&(row.id as u64).to_le_bytes());
        return true;
    }
    let n = key.pairs.len() as u64;
    if !debt_spec_can_key(spec, n) {
        return false;
    }
    for i in 0..n {
        let coll = spec.order[i as usize].coll;
        match key.pairs[i as usize].parent {
            Target::Rowid => {
                if !debt_push_owned_key(&OwnedVal::Int(row.id), coll, out) {
                    return false;
                }
            }
            Target::Column(col) => {
                if col.raw as u64 >= row.vals.len() as u64 {
                    return false;
                }
                if !debt_push_owned_key(&row.vals[col.raw as usize], coll, out) {
                    return false;
                }
            }
        }
    }
    true
}

pub fn debt_encode_child(
    cat: &Catalog,
    rule: &ReferenceRule,
    rk: RuleKey,
    child: &WriteRow,
    out: &mut Bytes,
) -> DebtKeyKind {
    let Some(key) = &rule.resolved else {
        return DebtKeyKind::Unindexed;
    };
    let t = &cat.schema.tables[rule.owner.raw as usize];
    let spec = &cat.trees[key.tree.raw as usize];
    debt_append_rule_tag(DEBT_TAG_KEY, rk, out);
    if matches!(spec.kind, TreeKind::Rowids(_)) {
        let v = reference_value(t, child, key.pairs[0].child);
        let OwnedVal::Int(id) = coerce_rowid(v) else {
            return DebtKeyKind::Unmatchable;
        };
        out.push_bytes(&(id as u64).to_le_bytes());
        return DebtKeyKind::Keyed;
    }
    let n = key.pairs.len() as u64;
    if !debt_spec_can_key(spec, n) {
        return DebtKeyKind::Unindexed;
    }
    for i in 0..n {
        let op = reference_operand(t, child, key.pairs[i as usize]);
        if !debt_push_owned_key(&op, spec.order[i as usize].coll, out) {
            return DebtKeyKind::Unindexed;
        }
    }
    DebtKeyKind::Keyed
}

pub fn debt_hint_rule_slot(r: &mut DebtRepair, rk_tag: &[u8]) -> Option<u64> {
    if let Some(pos) = r.hint_slots.index_of_slice_opt(rk_tag) {
        return Some(r.hint_slots.values[pos as usize]);
    }
    let cost = DEBT_ENTRY_OVERHEAD + rk_tag.len() as u64;
    if cost > DEBT_HINT_MAX_BYTES - r.hint_bytes {
        r.full = true;
        return None;
    }
    r.hint_bytes += cost;
    let slot = r.hint_vals.len() as u64;
    r.hint_slots.insert(own_bytes(rk_tag), slot);
    r.hint_vals.push(0);
    Some(slot)
}

/// Record a parent-side write for deferred reconciliation, skipping rules with
/// no live obligations and non-key parent updates in O(1).
pub fn note_parent_repair(
    cat: &Catalog,
    rule: &ReferenceRule,
    key: &ParentKey,
    old: &Option<WriteRow>,
    next: &WriteRow,
    state: &mut RuleState,
) -> Result<(), Error> {
    if state.log.live.len() == 0 {
        return Ok(());
    }
    let need_full = !state.log.repair_idx.is_empty()
        && ((state.defer_all && state.log.repair_idx[0].override_seen)
            || state.log.repair_idx[0].seen_epoch != Some(cat.epoch));
    if need_full {
        if !state.repair {
            {
                let hash_key = state.log.hash_key;
                debt_repair_clear_hints(&mut state.log.repair_idx[0], false, hash_key)
            };
            state.repair = true;
        }
        state.log.repair_idx[0].full = true;
        return Ok(());
    }
    let rk = rule_key(cat, rule)?;
    let mut rbuf = Bytes::with_capacity(13);
    debt_append_rule_tag(DEBT_TAG_RULE, rk, &mut rbuf);
    let live_for_rule = debt_rule_count(&state.log, &rbuf[1..13]);
    if live_for_rule == 0 {
        return Ok(());
    }
    let spec = &cat.trees[key.tree.raw as usize];
    if let Some(prev) = old
        && debt_same_parent_key(spec, key, prev, next)
    {
        return Ok(());
    }
    if !state.repair {
        debt_repair_ensure(&mut state.log);
        {
            let hash_key = state.log.hash_key;
            debt_repair_clear_hints(&mut state.log.repair_idx[0], false, hash_key)
        };
        state.log.repair_idx[0].targeted = true;
        state.repair = true;
    }
    if state.log.repair_idx.is_empty()
        || !state.log.repair_idx[0].targeted
        || state.log.repair_idx[0].full
    {
        return Ok(());
    }
    let Some(rslot) = debt_hint_rule_slot(&mut state.log.repair_idx[0], &rbuf) else {
        return Ok(());
    };
    if state.log.repair_idx[0].hint_vals[rslot as usize] == DEBT_RULE_PROMOTED {
        return Ok(());
    }
    let mut kbuf = Bytes::with_capacity(32);
    if !debt_encode_parent(spec, key, rk, next, &mut kbuf) {
        state.log.repair_idx[0].hint_vals[rslot as usize] = DEBT_RULE_PROMOTED;
        return Ok(());
    }
    if state.log.repair_idx[0]
        .hint_slots
        .index_of_slice_opt(&kbuf)
        .is_some()
    {
        return Ok(());
    }
    let kcost = DEBT_ENTRY_OVERHEAD + kbuf.len() as u64;
    let next_hits = state.log.repair_idx[0].hint_vals[rslot as usize] + 1;
    if kcost > DEBT_HINT_MAX_BYTES - state.log.repair_idx[0].hint_bytes
        || (next_hits >= live_for_rule && next_hits >= 16)
    {
        state.log.repair_idx[0].hint_vals[rslot as usize] = DEBT_RULE_PROMOTED;
        return Ok(());
    }
    state.log.repair_idx[0].hint_vals[rslot as usize] = next_hits;
    state.log.repair_idx[0].hint_bytes += kcost;
    let kslot = state.log.repair_idx[0].hint_vals.len() as u64;
    state.log.repair_idx[0].hint_slots.insert(kbuf, kslot);
    state.log.repair_idx[0].hint_vals.push(0);
    Ok(())
}

pub fn debt_index_push(r: &mut DebtRepair, key: &[u8], at: u64) -> bool {
    if let Some(pos) = r.index_map.index_of_slice_opt(key) {
        if 8 > DEBT_INDEX_MAX_BYTES - r.index_bytes {
            return false;
        }
        r.index_buckets[r.index_map.values[pos as usize] as usize].push(at);
        r.index_bytes += 8;
        return true;
    }
    let cost = DEBT_ENTRY_OVERHEAD + key.len() as u64;
    if cost > DEBT_INDEX_MAX_BYTES - r.index_bytes {
        return false;
    }
    let bi = r.index_buckets.len() as u64;
    r.index_map.insert(own_bytes(key), bi);
    r.index_buckets.push(vec![at]);
    r.index_bytes += cost;
    true
}

pub fn debt_index_one(
    p: &mut Pager,
    cat: &Catalog,
    objects: &SqlObjects,
    v: &Violation,
    at: u64,
    d: &mut Decode,
    kbuf: &mut Bytes,
    rbuf: &mut Bytes,
    r: &mut DebtRepair,
) -> Result<(), Error> {
    r.index_scans += 1;
    let rule = rule_by_key(objects, v.rule)?;
    let row_opt = current_child(p, cat, rule.owner, &v.child, d)?;
    let is_orphan = match &row_opt {
        None => true,
        Some(row) => exempt(rule, row),
    };
    if is_orphan {
        if 8 > DEBT_INDEX_MAX_BYTES - r.index_bytes {
            r.index_overflow = true;
            return Ok(());
        }
        r.index_orphans.push(at);
        r.index_bytes += 8;
        r.index_entries += 1;
        return Ok(());
    }
    let Some(row) = &row_opt else {
        return Err(Error::Corrupt);
    };
    let kind = debt_encode_child(cat, rule, v.rule, row, kbuf);
    if matches!(kind, DebtKeyKind::Unmatchable) {
        return Ok(());
    }
    debt_append_rule_tag(DEBT_TAG_RULE, v.rule, rbuf);
    if !debt_index_push(r, rbuf, at) {
        r.index_overflow = true;
        return Ok(());
    }
    if !matches!(kind, DebtKeyKind::Keyed) {
        rbuf[0] = DEBT_TAG_UNINDEXED;
    }
    let ok = if matches!(kind, DebtKeyKind::Keyed) {
        debt_index_push(r, kbuf, at)
    } else {
        debt_index_push(r, rbuf, at)
    };
    if !ok {
        r.index_overflow = true;
        return Ok(());
    }
    r.index_entries += 1;
    Ok(())
}

pub fn debt_index_mark_overflow(
    r: &mut DebtRepair,
    epoch: Epoch,
    changes_len: u64,
    live_len: u64,
    hash_key: SipKey,
) {
    debt_repair_clear_index(r, true, hash_key);
    r.index_valid = true;
    r.index_overflow = true;
    r.index_epoch = Some(epoch);
    r.index_built_at = changes_len;
    r.index_cursor = changes_len;
    r.index_entries = live_len;
}

pub fn debt_index_needs_rebuild(r: &DebtRepair, epoch: Epoch, live_len: u64) -> bool {
    !r.index_valid || r.index_epoch != Some(epoch) || r.index_entries > live_len * 2 + 64
}

pub fn debt_index_sync(
    p: &mut Pager,
    cat: &Catalog,
    objects: &SqlObjects,
    log: &ConstraintLog,
    r: &mut DebtRepair,
    d: &mut Decode,
) -> Result<bool, Error> {
    let target_len = log.changes.len() as u64;
    let live_len = log.live.len();
    let need_rebuild = debt_index_needs_rebuild(r, cat.epoch, live_len);
    if !need_rebuild && r.index_overflow {
        return Ok(false);
    }
    let mut kbuf = Bytes::with_capacity(32);
    let mut rbuf = Bytes::with_capacity(13);
    if need_rebuild {
        debt_repair_clear_index(r, false, log.hash_key);
        for &at in log.live.values.iter() {
            if at >= target_len {
                return Err(Error::Corrupt);
            }
            let DebtDelta::Open(v) = &log.changes[at as usize] else {
                return Err(Error::Corrupt);
            };
            debt_index_one(p, cat, objects, v, at, d, &mut kbuf, &mut rbuf, r)?;
            if r.index_overflow {
                debt_index_mark_overflow(r, cat.epoch, target_len, live_len, log.hash_key);
                return Ok(false);
            }
        }
        r.index_valid = true;
        r.index_epoch = Some(cat.epoch);
        r.index_built_at = target_len;
        r.index_cursor = target_len;
        return Ok(true);
    }
    while r.index_cursor < target_len {
        let at = r.index_cursor;
        if log.delta_live[at as usize] {
            let DebtDelta::Open(v) = &log.changes[at as usize] else {
                return Err(Error::Corrupt);
            };
            debt_index_one(p, cat, objects, v, at, d, &mut kbuf, &mut rbuf, r)?;
            if r.index_overflow {
                debt_index_mark_overflow(r, cat.epoch, target_len, live_len, log.hash_key);
                return Ok(false);
            }
        } else if matches!(log.changes[at as usize], DebtDelta::Open(_)) {
            r.index_built_at = target_len;
        }
        r.index_cursor = at + 1;
    }
    Ok(true)
}

pub fn debt_append_bucket(r: &DebtRepair, live: &[bool], key: &[u8], out: &mut Vec<u64>) {
    let Some(pos) = r.index_map.index_of_slice_opt(key) else {
        return;
    };
    let bi = r.index_map.values[pos as usize];
    for &at in r.index_buckets[bi as usize].iter() {
        if at < live.len() as u64 && live[at as usize] {
            out.push(at);
        }
    }
}

pub fn debt_collect_candidates(r: &DebtRepair, live: &[bool], out: &mut Vec<u64>) {
    for &at in r.index_orphans.iter() {
        if at < live.len() as u64 && live[at as usize] {
            out.push(at);
        }
    }
    let mut probe = Bytes::with_capacity(13);
    let keys = &r.hint_slots.keys;
    let vals = &r.hint_slots.values;
    for i in 0..keys.len() as u64 {
        let k = &keys[i as usize];
        if k.len() < 13 {
            continue;
        }
        let tag = k[0];
        if tag == DEBT_TAG_RULE {
            if r.hint_vals[vals[i as usize] as usize] == DEBT_RULE_PROMOTED {
                debt_append_bucket(r, live, k, out);
            } else {
                probe.clear();
                probe.push_byte(DEBT_TAG_UNINDEXED);
                probe.push_bytes(&k[1..13]);
                debt_append_bucket(r, live, &probe, out);
            }
        } else if tag == DEBT_TAG_KEY {
            probe.clear();
            probe.push_byte(DEBT_TAG_RULE);
            probe.push_bytes(&k[1..13]);
            if let Some(rpos) = r.hint_slots.index_of_slice_opt(&probe)
                && r.hint_vals[vals[rpos as usize] as usize] == DEBT_RULE_PROMOTED
            {
                continue;
            }
            debt_append_bucket(r, live, k, out);
        }
    }
}

pub fn debt_promoted_live(r: &DebtRepair) -> u64 {
    let mut total = 0u64;
    let keys = &r.hint_slots.keys;
    let vals = &r.hint_slots.values;
    for i in 0..keys.len() as u64 {
        let k = &keys[i as usize];
        if k.len() == 13
            && k[0] == DEBT_TAG_RULE
            && r.hint_vals[vals[i as usize] as usize] == DEBT_RULE_PROMOTED
            && let Some(rpos) = r.rule_slots.index_of_slice_opt(&k[1..13])
        {
            let rslot = r.rule_slots.values[rpos as usize];
            total += r.rule_counts[rslot as usize];
        }
    }
    total
}

pub fn reconcile_check_at(
    p: &mut Pager,
    cat: &Catalog,
    objects: &SqlObjects,
    facts: &Evidence,
    at: u64,
    state: &mut RuleState,
    d: &mut Decode,
) -> Result<(), Error> {
    if at >= state.log.delta_live.len() as u64 || !state.log.delta_live[at as usize] {
        return Ok(());
    }
    let overridden = match &state.log.changes[at as usize] {
        DebtDelta::Open(v) => v.overridden,
        DebtDelta::Resolve(_) => return Err(Error::Corrupt),
    };
    if overridden && !state.defer_all {
        debt_repair_ensure(&mut state.log);
        state.log.repair_idx[0].override_seen = true;
        return Ok(());
    }
    state.log.repair_checks += 1;
    let DebtDelta::Open(v) = &state.log.changes[at as usize] else {
        return Err(Error::Corrupt);
    };
    let rule = rule_by_key(objects, v.rule)?;
    if let Some(row) = current_child(p, cat, rule.owner, &v.child, d)?
        && foreign_missing(p, cat, rule, &row, facts, d, true)?
    {
        return Ok(());
    }
    let item = copy_violation(v);
    resolve_debt(&mut state.log, item)
}

/// A parent write can pay multiple outstanding obligations, including in
/// a self-referential multi-row INSERT. Fold those repairs once per SQL
/// statement, not once per written row. Every resolution is rollbackable.
pub fn reconcile_debt(
    p: &mut Pager,
    cat: &Catalog,
    facts: &Evidence,
    state: &mut RuleState,
) -> Result<(), Error> {
    if !state.repair {
        return Ok(());
    }
    state.repair = false;
    if !debt_meta_ok(&state.log) {
        return Err(Error::Corrupt);
    }
    let live_len = state.log.live.len();
    if live_len == 0 {
        debt_repair_reset(&mut state.log);
        return Ok(());
    }
    let Some(objects) = &cat.objects else {
        return Err(Error::Corrupt);
    };
    let mut d = decode_new();
    let mut do_full = state.log.repair_idx.is_empty();
    let mut candidates: Vec<u64> = Vec::new();
    if !do_full {
        let mut rvec = std::mem::take(&mut state.log.repair_idx);
        let run = 'try_2: {
            if !rvec[0].targeted
                || rvec[0].full
                || (state.defer_all && rvec[0].override_seen)
                || rvec[0].seen_epoch != Some(cat.epoch)
                || (debt_index_needs_rebuild(&rvec[0], cat.epoch, live_len)
                    && debt_promoted_live(&rvec[0]) * 2 >= live_len)
            {
                do_full = true;
            } else if match debt_index_sync(p, cat, objects, &state.log, &mut rvec[0], &mut d) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            } {
                debt_collect_candidates(&rvec[0], &state.log.delta_live, &mut candidates);
            } else {
                do_full = true;
            }
            Ok(())
        };
        debt_repair_clear_hints(&mut rvec[0], false, state.log.hash_key);
        if let Err(e) = run {
            debt_repair_clear_index(&mut rvec[0], true, state.log.hash_key);
            state.log.repair_idx = rvec;
            return Err(e);
        }
        state.log.repair_idx = rvec;
    }
    if do_full {
        for &i in state.log.live.values.iter() {
            candidates.push(i);
        }
    }
    for &at in candidates.iter() {
        reconcile_check_at(p, cat, objects, facts, at, state, &mut d)?;
    }
    if do_full && !state.log.repair_idx.is_empty() {
        if state.log.live.len() > 0 {
            state.log.repair_idx[0].seen_epoch = Some(cat.epoch);
        }
        if state.defer_all {
            state.log.repair_idx[0].override_seen = false;
        }
    };
    Ok(())
}
