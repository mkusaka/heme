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

/// ASCII-uppercase folding matching `name_eq` (`upper` per byte).
pub fn admit_fold_name(s: &str) -> Str {
    let has_lower = 'find_1: {
        for i in 0u64..s.len() as u64 {
            let b = s.as_bytes()[i as usize];
            if b >= 97 && b <= 122 {
                break 'find_1 true;
            }
        }
        false
    };
    if has_lower {
        let mut buf = Vec::with_capacity(s.len());
        for i in 0..s.len() as u64 {
            buf.push(s.as_bytes()[i as usize].to_ascii_uppercase());
        }
        if let Ok(folded) = str_from_utf8(&buf) {
            return folded;
        }
    }
    // Copy into a fresh owned string instead of `s.clone()` so callers inserting
    // the folded key into a local `SecureMap` keep their `str` inputs transient.
    let mut out = Str::with_capacity(s.len());
    out.push_str(s);
    out
}

pub fn admit_class_key(table: TableId, column: ColumnId) -> u64 {
    ((table.raw as u64) << 32u64) | column.raw as u64
}

pub fn admit_build_table_index(tables: &[Table], hash_key: SipKey) -> SecureMap<Str, u64> {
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

pub fn admit_find_table(schema: &Schema, idx: &SecureMap<Str, u64>, name: &str) -> Option<u64> {
    if idx.len() != 0 {
        idx.get_cloned(&admit_fold_name(name))
    } else {
        schema.table_index(name)
    }
}

pub fn admit_build_class_index(
    base_len: u64,
    hash_key: SipKey,
    mut key_at: impl FnMut(u64) -> u64,
) -> SecureMap<u64, u64> {
    if base_len < ADMIT_INDEX_MIN {
        return SecureMap::with_key(hash_key);
    }
    let mut idx = SecureMap::with_key_and_capacity(hash_key, base_len);
    for i in 0..base_len {
        let k = key_at(i);
        if !idx.contains(&k) {
            idx.insert(k, i);
        }
    }
    idx
}

pub fn admit_find_class(
    base_len: u64,
    idx: &SecureMap<u64, u64>,
    want: u64,
    mut key_at: impl FnMut(u64) -> u64,
) -> Option<u64> {
    if idx.len() != 0 {
        return idx.get_cloned(&want);
    }
    for i in 0..base_len {
        if key_at(i) == want {
            return Some(i);
        }
    }
    None
}

pub fn admit_lookup_owner(
    defs: &[WriteDef],
    def_idx: &SecureMap<Str, u64>,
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
    fts_set: &SecureMap<Str, ()>,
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
    idx_set: &SecureMap<Str, ()>,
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
pub fn admit_build_auto_index(defs: &[WriteDef], hash_key: SipKey) -> SecureMap<Str, AutoLoc> {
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
    auto_idx: &mut SecureMap<Str, AutoLoc>,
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

/// Build the compiled `TreeSpec` and physical `IndexLayout` for one secondary
/// index on `table` (passing the clustered PK terms for `WITHOUT ROWID`).
pub fn writer_index_spec(
    p: &Pager,
    table: &Table,
    primary: &[IndexKey],
    ix: &DbIndex,
    ii: u64,
    id: TreeId,
) -> Result<(TreeSpec, IndexLayout), Error> {
    let unique = if ix.unique {
        UniquePrefix::Terms(ix.layout.keys.len() as u64 as u32)
    } else {
        UniquePrefix::None
    };
    let keys = if table.without_rowid {
        clustered_keys(primary, ix)
    } else {
        ix.layout.keys.clone()
    };
    let layout = IndexLayout {
        arity: keys.len() as u64,
        keys,
    };
    let pred = if !ix.predicate.is_empty() {
        Some(bind_partial_expr(table, &ix.predicate)?)
    } else {
        None
    };
    let root = catalog_root(p, ix.root)?;
    let spec = secondary_spec(
        table,
        &layout.keys,
        unique,
        IndexId { raw: ii as u32 },
        id,
        root,
        &pred,
    );
    Ok((spec, layout))
}

pub fn writer_attach_index(
    p: &Pager,
    def: &WriteDef,
    indexes: &mut Vec<DbIndex>,
    ii: u64,
    trees: &mut Vec<TreeSpec>,
    secondaries: &mut Vec<TreeId>,
) -> Result<(), Error> {
    let id = TreeId {
        raw: trees.len() as u64 as u32,
    };
    let (spec, layout) =
        writer_index_spec(p, &def.table, &def.primary, &indexes[ii as usize], ii, id)?;
    trees.push(spec);
    indexes[ii as usize].layout = layout;
    secondaries.push(id);
    Ok(())
}
