use crate::*;

pub const ADMIT_INDEX_MIN: u64 = 16;

pub const ADMIT_NONE: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoLoc {
    pub ti: u64,
    pub ji: u64,
}

pub const AUTO_DUP: AutoLoc = AutoLoc {
    ti: u64::MAX,
    ji: u64::MAX,
};

/// ASCII-uppercase folding matching `name_eq` (`upper` per byte). Returns a clone without building
/// a fresh buffer when `s` already has no ASCII lowercase letters.
pub fn admit_fold_name(s: &str) -> String {
    let has_lower = 'find_1: {
        for i in 0u64..s.len() as u64 {
            let b = s.as_bytes()[i as usize];
            if b >= 97 && b <= 122 {
                break 'find_1 true;
            }
        }
        false
    };
    if !has_lower {
        return s.to_string();
    }
    let mut buf = Vec::with_capacity(s.len());
    for i in 0u64..s.len() as u64 {
        buf.push(s.as_bytes()[i as usize].to_ascii_uppercase());
    }
    bytes_to_str(&buf).unwrap_or_else(|_| s.to_string())
}

pub fn admit_class_key(table: TableId, column: ColumnId) -> u64 {
    ((table.raw as u64) << 32u64) | column.raw as u64
}

pub fn admit_build_table_index(tables: &[Table], hash_key: SipKey) -> SecureMap<String, u64> {
    if (tables.len() as u64) < ADMIT_INDEX_MIN {
        return SecureMap::with_key(hash_key);
    }
    let mut idx = SecureMap::with_key_and_capacity(hash_key, tables.len() as u64);
    for i in 0u64..tables.len() as u64 {
        let k = admit_fold_name(&tables[i as usize].name);
        if !idx.contains(&k) {
            idx.insert(k, i);
        }
    }
    idx
}

pub fn admit_find_table(schema: &Schema, idx: &SecureMap<String, u64>, name: &str) -> Option<u64> {
    if !idx.is_empty() {
        idx.get_cloned(&admit_fold_name(name))
    } else {
        schema.table_index(name)
    }
}

pub fn admit_build_class_index(base: &[Classes], hash_key: SipKey) -> SecureMap<u64, u64> {
    if (base.len() as u64) < ADMIT_INDEX_MIN {
        return SecureMap::with_key(hash_key);
    }
    let mut idx = SecureMap::with_key_and_capacity(hash_key, base.len() as u64);
    for i in 0u64..base.len() as u64 {
        let k = admit_class_key(base[i as usize].table, base[i as usize].column);
        if !idx.contains(&k) {
            idx.insert(k, i);
        }
    }
    idx
}

pub fn admit_find_class(
    base: &[Classes],
    idx: &SecureMap<u64, u64>,
    table: TableId,
    column: ColumnId,
) -> Option<u64> {
    if !idx.is_empty() {
        return idx.get_cloned(&admit_class_key(table, column));
    }
    for i in 0u64..base.len() as u64 {
        if base[i as usize].table == table && base[i as usize].column == column {
            return Some(i);
        }
    }
    None
}

pub fn admit_lookup_owner(
    defs: &[WriteDef],
    def_idx: &SecureMap<String, u64>,
    use_idx: bool,
    name: &str,
) -> Option<u64> {
    if use_idx {
        def_idx.get_cloned(&admit_fold_name(name))
    } else {
        admit_owner(defs, name)
    }
}

pub fn admit_has_fts_name(
    fts: &[FtsTable],
    fts_set: &SecureMap<String, ()>,
    use_idx: bool,
    name: &str,
) -> bool {
    if use_idx {
        return fts_set.contains(&admit_fold_name(name));
    }
    for ft in fts.iter() {
        if name_eq(&ft.name, name) {
            return true;
        }
    }
    false
}

pub fn admit_has_index_name(
    indexes: &[DbIndex],
    idx_set: &SecureMap<String, ()>,
    use_idx: bool,
    name: &str,
) -> bool {
    if use_idx {
        return idx_set.contains(&admit_fold_name(name));
    }
    for ix in indexes.iter() {
        if name_eq(&ix.name, name) {
            return true;
        }
    }
    false
}

/// Builds a folded-name -> `AutoLoc` map over all remaining `autos` across `defs`. Any name
/// appearing more than once maps to `AUTO_DUP` so lookup fails `Corrupt`, matching the linear scan.
pub fn admit_build_auto_index(defs: &[WriteDef], hash_key: SipKey) -> SecureMap<String, AutoLoc> {
    let mut m = SecureMap::with_key(hash_key);
    for i in 0u64..defs.len() as u64 {
        for j in 0u64..defs[i as usize].autos.len() as u64 {
            let k = admit_fold_name(&defs[i as usize].autos[j as usize].name);
            if m.contains(&k) {
                m.insert(k, AUTO_DUP);
            } else {
                m.insert(k, AutoLoc { ti: i, ji: j });
            }
        }
    }
    m
}

pub fn admit_take_auto(
    defs: &mut Vec<WriteDef>,
    auto_idx: &mut SecureMap<String, AutoLoc>,
    use_idx: bool,
    ti: u64,
    name: &str,
) -> Result<DbIndex, Error> {
    if use_idx {
        let k = admit_fold_name(name);
        let Some(loc) = auto_idx.get_cloned(&k) else {
            return Err(Error::Unsupported);
        };
        if loc.ti != ti || loc == AUTO_DUP {
            return Err(Error::Corrupt);
        }
        let _ = auto_idx.remove(&k);
        let removed =
            swap_remove_at(&mut defs[ti as usize].autos, loc.ji).map_err(|_| Error::Corrupt)?;
        if loc.ji < defs[ti as usize].autos.len() as u64 {
            let sk = admit_fold_name(&defs[ti as usize].autos[loc.ji as usize].name);
            if let Some(sl) = auto_idx.get_cloned(&sk)
                && sl != AUTO_DUP
            {
                auto_idx.insert(sk, AutoLoc { ti, ji: loc.ji });
            }
        }
        return Ok(removed);
    }
    let mut at: Option<u64> = None;
    for i in 0u64..defs.len() as u64 {
        for j in 0u64..defs[i as usize].autos.len() as u64 {
            if name_eq(&defs[i as usize].autos[j as usize].name, name) {
                if i != ti || at.is_some() {
                    return Err(Error::Corrupt);
                }
                at = Some(j);
            }
        }
    }
    let Some(j) = at else {
        return Err(Error::Unsupported);
    };
    swap_remove_at(&mut defs[ti as usize].autos, j).map_err(|_| Error::Corrupt)
}

/// Groups index ordinals `0..indexes.len` by owning table ordinal (first matching ASCII-folded name)
/// into intrusive singly-linked lists preserving ascending schema order.
pub fn admit_group_indexes_by_table_with_key(
    defs: &[WriteDef],
    indexes: &[DbIndex],
    hash_key: SipKey,
) -> (Vec<u64>, Vec<u64>) {
    let mut by_name = SecureMap::with_key_and_capacity(hash_key, defs.len() as u64);
    for ti in 0u64..defs.len() as u64 {
        let k = admit_fold_name(&defs[ti as usize].table.name);
        if !by_name.contains(&k) {
            by_name.insert(k, ti);
        }
    }
    let mut head = vec![ADMIT_NONE; defs.len()];
    let mut tail = vec![ADMIT_NONE; defs.len()];
    let mut next = vec![ADMIT_NONE; indexes.len()];
    for ii in 0u64..indexes.len() as u64 {
        if let Some(ti) = by_name.get_cloned(&admit_fold_name(&indexes[ii as usize].table)) {
            let prev = tail[ti as usize];
            if prev == ADMIT_NONE {
                head[ti as usize] = ii;
            } else {
                next[prev as usize] = ii;
            }
            tail[ti as usize] = ii;
        }
    }
    (head, next)
}

pub fn writer_attach_index(
    p: &Pager,
    def: &WriteDef,
    indexes: &mut Vec<DbIndex>,
    ii: u64,
    trees: &mut Vec<TreeSpec>,
    secondaries: &mut Vec<TreeId>,
) -> Result<(), Error> {
    let ix = &indexes[ii as usize];
    let unique = if ix.unique {
        UniquePrefix::Terms(ix.layout.keys.len() as u64 as u32)
    } else {
        UniquePrefix::None
    };
    let id = TreeId {
        raw: trees.len() as u64 as u32,
    };
    let layout = primary_layout(def, ix);
    let pred = if !ix.predicate.is_empty() {
        Some(bind_partial_expr(&def.table, &ix.predicate)?)
    } else {
        None
    };
    trees.push(secondary_spec(
        &def.table,
        &layout.keys,
        unique,
        IndexId { raw: ii as u32 },
        id,
        catalog_root(p, ix.root)?,
        &pred,
    ));
    indexes[ii as usize].layout = layout;
    secondaries.push(id);
    Ok(())
}
