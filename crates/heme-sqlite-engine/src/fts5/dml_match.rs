use crate::*;

// ---- DML application (INSERT & 'delete' command) ------------------------------
pub fn fts_val_text_bytes(v: &OwnedVal) -> Vec<u8> {
    match v {
        OwnedVal::Null => Vec::new(),
        OwnedVal::Text(b) => b.clone(),
        OwnedVal::Blob(b) => b.clone(),
        OwnedVal::Int(n) => {
            let mut buf = Bytes::with_capacity(24);
            push_i64_text(&mut buf, *n);
            buf
        }
        OwnedVal::Real(r) => {
            let mut buf = Bytes::with_capacity(32);
            fmt_real(*r, &mut buf);
            buf
        }
    }
}

pub fn fts_cmp_doc_tok(a: FtsDocTok, b: FtsDocTok) -> Ordering {
    match a.term.cmp(&b.term) {
        Ordering::Equal => match a.col.cmp(&b.col) {
            Ordering::Equal => a.pos.cmp(&b.pos),
            ord => ord,
        },
        ord => ord,
    }
}

pub fn fts_index_column(
    cfg: FtsTokenizer,
    raw: &[u8],
    col: u32,
    terms: &mut FtsTerms,
    occs: &mut Vec<FtsDocTok>,
    retained: &mut u64,
    bytes: &mut u64,
) -> Result<(), Error> {
    let mut tok: Vec<u8> = Vec::new();
    let mut at: u64 = 0;
    let mut pos: u32 = 0;
    while fts_next_token(cfg, raw, &mut at, &mut tok, retained)? {
        charge(retained, 40)?;
        let id = match terms.ids.index_of_slice_opt(&tok) {
            Some(i) => i,
            None => {
                *bytes += 12 + tok.len() as u64;
                terms.ids.put(tok.clone(), 0)
            }
        };
        occs.push(FtsDocTok {
            term: id as u32,
            col,
            pos,
        });
        pos += 1;
    }
    Ok(())
}

pub fn fts_build_doc_terms(
    tok_cfg: FtsTokenizer,
    rowid: i64,
    vals: &[OwnedVal],
    ncols: u64,
    terms: &mut FtsTerms,
    lens: &mut Vec<u64>,
) -> Result<u64, Error> {
    let mut occs: Vec<FtsDocTok> = Vec::new();
    let mut retained: u64 = 0;
    // Even a tokenless document changes the averages and must be flushed.
    let mut bytes: u64 = 1;
    for ci in 0..ncols {
        let start = occs.len() as u64;
        if ci < vals.len() as u64 {
            match &vals[ci as usize] {
                OwnedVal::Text(raw) | OwnedVal::Blob(raw) => fts_index_column(
                    tok_cfg,
                    raw,
                    ci as u32,
                    terms,
                    &mut occs,
                    &mut retained,
                    &mut bytes,
                )?,
                OwnedVal::Null => {}
                _ => fts_index_column(
                    tok_cfg,
                    &fts_val_text_bytes(&vals[ci as usize]),
                    ci as u32,
                    terms,
                    &mut occs,
                    &mut retained,
                    &mut bytes,
                )?,
            }
        }
        lens.push(occs.len() as u64 - start);
    }
    occs.sort_unstable_by(|a, b| fts_cmp_doc_tok(*a, *b));
    let mut i: u64 = 0;
    while i < occs.len() as u64 {
        let term = occs[i as usize].term;
        let start = terms.positions.len() as u64;
        let mut col: u32 = 0;
        let mut pos: u32 = 0;
        while i < occs.len() as u64 && occs[i as usize].term == term {
            let hit = occs[i as usize];
            if !terms.delete {
                if hit.col != col {
                    col = hit.col;
                    terms.positions.push_byte(1);
                    put_varint(&mut terms.positions, col as u64);
                    pos = 0;
                }
                put_varint(&mut terms.positions, (hit.pos - pos) as u64 + 2);
                pos = hit.pos;
            }
            i += 1;
        }
        let len = terms.positions.len() as u64 - start;
        charge(
            &mut retained,
            64 + terms.ids.keys[term as u64 as usize].len() as u64 + len,
        )?;
        terms.posts.push(FtsPosting {
            term,
            rowid,
            end: terms.positions.len() as u64 as u32,
        });
        bytes += 4 + len;
    }
    Ok(bytes)
}

pub fn fts_next_rowid_spec(p: &mut Pager, spec: &TreeSpec) -> Result<i64, Error> {
    let mut c = open_cursor(p, spec, VisibilityAt::Current, Direction::Desc);
    match first(p, spec, &mut c)? {
        None => Ok(1),
        Some(pos) => {
            let last = place_rowid(p, spec, &c, pos)?;
            if last == i64::MAX {
                return Err(Error::Full);
            }
            Ok(last + 1)
        }
    }
}

pub fn fts_next_rowid(p: &mut Pager, sh: &FtsShadows) -> Result<i64, Error> {
    let spec = match &sh.content {
        Some(cs) => cs,
        None => &sh.docsize,
    };
    fts_next_rowid_spec(p, spec)
}

pub fn fts_advance_facts(
    cat: &Catalog,
    sh: &FtsShadows,
    before_rev: Epoch,
    after_rev: Epoch,
    facts: &mut Evidence,
) {
    let content_ok = match sh.content_ti {
        Some(ci) => cat.tables[ci as usize].secondaries.is_empty(),
        None => true,
    };
    if content_ok
        && cat.tables[sh.data_ti as usize].secondaries.is_empty()
        && cat.tables[sh.idx_ti as usize].secondaries.is_empty()
        && cat.tables[sh.docsize_ti as usize].secondaries.is_empty()
        && cat.tables[sh.config_ti as usize].secondaries.is_empty()
    {
        mu_advance(facts, cat.epoch, before_rev, after_rev);
    }
}

pub fn fts_insert_row(
    p: &mut Pager,
    ft: &FtsTable,
    sh: &FtsShadows,
    row: &WriteRow,
    automatic: bool,
    avg: &mut FtsAvg,
    terms: &mut FtsTerms,
    tmp: &mut TreeWork,
) -> Result<(i64, u64), Error> {
    let ncols = ft.cols.len() as u64;
    let id = if automatic {
        fts_next_rowid(p, sh)?
    } else {
        row.id
    };
    if fts_rowid_exists(p, &sh.docsize, id, &mut tmp.decode)? {
        return Err(Error::Constraint);
    }
    if let Some(cs) = &sh.content
        && fts_rowid_exists(p, cs, id, &mut tmp.decode)?
    {
        return Err(Error::Constraint);
    }
    let mut lens = Vec::with_capacity(ncols as usize);
    let bytes = fts_build_doc_terms(ft.tokenizer, id, &row.vals, ncols, terms, &mut lens)?;
    if avg.n_row >= i64::MAX as u64 {
        return Err(Error::Full);
    }
    avg.n_row += 1;
    let mut ci: u64 = 0;
    while ci < ncols {
        if avg.sums[ci as usize] > u64::MAX - lens[ci as usize] {
            return Err(Error::Corrupt);
        }
        avg.sums[ci as usize] += lens[ci as usize];
        ci += 1;
    }
    let mut sz_buf = Bytes::new();
    for &l in lens.iter() {
        put_varint(&mut sz_buf, l);
    }
    if matches!(ft.content, FtsContent::ContentlessDelete) {
        let st = fts_read_struct(p, sh, &mut tmp.decode)?;
        if !st.is_v2 || st.origin_cntr == 0 {
            return Err(Error::Corrupt);
        }
        if st.origin_cntr > i64::MAX as u64 {
            return Err(Error::Full);
        }
        fts_add_docsize_cd(p, &sh.docsize, id, &sz_buf, st.origin_cntr as i64, tmp)?;
    } else {
        if let Some(cs) = &sh.content {
            fts_add_content_row(p, cs, id, &row.vals, ncols, tmp)?;
        }
        fts_add_blob(p, &sh.docsize, id, &sz_buf, tmp)?;
    }
    Ok((id, bytes))
}

/// Open the shadow tables and read averages once per pending batch.
fn fts_ensure_batch(
    p: &mut Pager,
    cat: &Catalog,
    fi: u64,
    kind: FtsBatchKind,
    pending: &mut FtsPending,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let delete = matches!(kind, FtsBatchKind::Delete);
    let b = &mut pending.prior;
    if b.setup.is_some() {
        if b.slot != fi || b.terms.delete != delete {
            return Err(Error::Corrupt);
        }
        return Ok(());
    }
    let ft = &cat.schema.fts[fi as usize];
    let sh = fts_open_shadows_cat(cat, ft)?;
    let cfg = fts_read_config(p, &sh, &mut tmp.decode)?;
    b.avg = fts_read_avg(p, &sh, ft.cols.len() as u64, &mut tmp.decode)?;
    b.slot = fi;
    b.setup = Some(Box::new(FtsSetup { sh, cfg }));
    b.terms.ids = SecureMap::with_key(p.hash_key);
    b.terms.delete = delete;
    Ok(())
}

/// Apply one `INSERT` (normal row insert, `'delete'`, or `'pgsz'` command) to an
/// FTS5 virtual table. Returns the rowid for counter updates (`0` for commands).
pub fn fts_apply_insert(
    p: &mut Pager,
    cat: &Catalog,
    fi: u64,
    pending: &mut FtsPending,
    row: &WriteRow,
    automatic: bool,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<i64, Error> {
    let ft = &cat.schema.fts[fi as usize];
    let ncols = ft.cols.len() as u64;
    let cmd = if ncols < row.vals.len() as u64 {
        row.vals[ncols as usize].clone()
    } else {
        OwnedVal::Null
    };
    if pending.batch == FtsBatchPhase::Active && matches!(cmd, OwnedVal::Null) {
        fts_ensure_batch(p, cat, fi, FtsBatchKind::Insert, pending, tmp)?;
        let Some(ctx_box) = &pending.prior.setup else {
            return Err(Error::Corrupt);
        };
        let ctx = &**ctx_box;
        let before = p.mutation;
        let (id, bytes) = fts_insert_row(
            p,
            ft,
            &ctx.sh,
            row,
            automatic,
            &mut pending.prior.avg,
            &mut pending.prior.terms,
            tmp,
        )?;
        fts_advance_facts(cat, &ctx.sh, before, p.mutation, facts);
        pending.prior.bytes += bytes;
        if pending.prior.bytes >= FTS_BATCH_BYTES {
            fts_spill(p, cat, pending, facts, tmp)?;
        }
        return Ok(id);
    }
    let sh = fts_open_shadows_cat(cat, ft)?;
    let cfg = fts_read_config(p, &sh, &mut tmp.decode)?;
    let before_rev = p.mutation;
    let rid: i64 = match &cmd {
        OwnedVal::Null => {
            let mut avg = fts_read_avg(p, &sh, ncols, &mut tmp.decode)?;
            let mut terms = FtsTerms {
                ids: SecureMap::with_key(p.hash_key),
                posts: Vec::new(),
                positions: Bytes::new(),
                delete: false,
            };
            let (id, _) = fts_insert_row(p, ft, &sh, row, automatic, &mut avg, &mut terms, tmp)?;
            fts_write_avg(p, &sh, &avg, tmp)?;
            fts_append_terms(p, &sh, cfg, &terms, tmp)?;
            id
        }
        OwnedVal::Text(cb) => {
            let cs = bytes_to_str(cb).unwrap_or_default();
            if name_eq(&cs, "pgsz") {
                if ncols + 1 >= row.vals.len() as u64 {
                    return Err(Error::Sql(0));
                }
                let OwnedVal::Int(v) = &row.vals[(ncols + 1) as usize] else {
                    return Err(Error::Sql(0));
                };
                if *v < FTS_MIN_PGSZ as i64 || *v > FTS_MAX_PGSZ as i64 {
                    return Err(Error::Sql(0));
                }
                let mut st = fts_read_struct(p, &sh, &mut tmp.decode)?;
                st.cookie = st.cookie.wrapping_add(1);
                fts_write_config_int(p, &sh, "pgsz", *v, tmp)?;
                fts_write_struct(p, &sh, &st, tmp)?;
                0
            } else if name_eq(&cs, "delete") {
                if matches!(
                    ft.content,
                    FtsContent::Normal | FtsContent::ContentlessDelete
                ) {
                    return Err(Error::Sql(0));
                }
                if !automatic {
                    let id = row.id;
                    if !fts_rowid_exists(p, &sh.docsize, id, &mut tmp.decode)? {
                        return Err(Error::Corrupt);
                    }
                    let mut lens = Vec::with_capacity(ncols as usize);
                    let mut terms = FtsTerms {
                        ids: SecureMap::with_key(p.hash_key),
                        delete: true,
                        posts: Vec::new(),
                        positions: Bytes::new(),
                    };
                    let _ = fts_build_doc_terms(
                        ft.tokenizer,
                        id,
                        &row.vals,
                        ncols,
                        &mut terms,
                        &mut lens,
                    )?;
                    let mut avg = fts_read_avg(p, &sh, ncols, &mut tmp.decode)?;
                    if avg.n_row < 1 {
                        return Err(Error::Corrupt);
                    }
                    let mut ci: u64 = 0;
                    while ci < ncols {
                        if avg.sums[ci as usize] < lens[ci as usize] {
                            return Err(Error::Corrupt);
                        }
                        avg.sums[ci as usize] -= lens[ci as usize];
                        ci += 1;
                    }
                    avg.n_row -= 1;
                    fts_del_rowid(p, &sh.docsize, id, tmp)?;
                    fts_write_avg(p, &sh, &avg, tmp)?;
                    fts_append_terms(p, &sh, cfg, &terms, tmp)?;
                }
                0
            } else {
                return Err(Error::Unsupported);
            }
        }
        _ => return Err(Error::Sql(0)),
    };
    fts_advance_facts(cat, &sh, before_rev, p.mutation, facts);
    Ok(rid)
}

/// Apply one `DELETE` by rowid to a default content-bearing or
/// `contentless_delete=1` FTS5 virtual table. Returns `true` if a row existed.
pub fn fts_apply_delete(
    p: &mut Pager,
    cat: &Catalog,
    fi: u64,
    pending: &mut FtsPending,
    id: i64,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let ft = &cat.schema.fts[fi as usize];
    if matches!(
        ft.content,
        FtsContent::External(_) | FtsContent::Contentless
    ) {
        return Err(Error::Sql(0));
    }
    if pending.batch == FtsBatchPhase::Active && matches!(ft.content, FtsContent::Normal) {
        fts_ensure_batch(p, cat, fi, FtsBatchKind::Delete, pending, tmp)?;
        let b = &mut pending.prior;
        let ctx = b.setup.as_ref().ok_or(Error::Corrupt)?;
        let cs = ctx.sh.content.as_ref().ok_or(Error::Corrupt)?;
        let before = p.mutation;
        let Some(bytes) = fts_delete_normal(p, ft, &ctx.sh, cs, id, &mut b.avg, &mut b.terms, tmp)?
        else {
            if b.bytes == 0 {
                *b = FtsBatch::default();
            }
            return Ok(false);
        };
        fts_advance_facts(cat, &ctx.sh, before, p.mutation, facts);
        b.bytes += bytes;
        if b.bytes >= FTS_BATCH_BYTES {
            fts_spill(p, cat, pending, facts, tmp)?;
        }
        return Ok(true);
    }
    let sh = fts_open_shadows_cat(cat, ft)?;
    let cfg = fts_read_config(p, &sh, &mut tmp.decode)?;
    let ncols = ft.cols.len() as u64;
    let before_rev = p.mutation;
    match ft.content {
        FtsContent::ContentlessDelete => {
            let Some((sz_raw, origin)) = fts_get_docsize_cd(p, &sh.docsize, id, &mut tmp.decode)?
            else {
                return Ok(false);
            };
            let mut avg = fts_read_avg(p, &sh, ncols, &mut tmp.decode)?;
            let b = &sz_raw;
            let mut at: u64 = 0;
            let mut ci: u64 = 0;
            while ci < ncols {
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (len_v, next) = varint(b, at)?;
                at = next;
                if avg.sums[ci as usize] < len_v {
                    return Err(Error::Corrupt);
                }
                avg.sums[ci as usize] -= len_v;
                ci += 1;
            }
            if at != b.len() as u64 {
                return Err(Error::Corrupt);
            }
            if origin != 0 {
                if origin < 0 {
                    return Err(Error::Corrupt);
                }
                if avg.n_row < 1 {
                    return Err(Error::Corrupt);
                }
                fts_contentless_delete_origin(p, &sh, cfg, origin as u64, id, tmp)?;
                avg.n_row -= 1;
            }
            fts_del_rowid(p, &sh.docsize, id, tmp)?;
            fts_write_avg(p, &sh, &avg, tmp)?;
        }
        FtsContent::Normal => {
            let Some(cs) = &sh.content else {
                return Err(Error::Corrupt);
            };
            let mut terms = FtsTerms {
                ids: SecureMap::with_key(p.hash_key),
                delete: true,
                posts: Vec::new(),
                positions: Bytes::new(),
            };
            let mut avg = fts_read_avg(p, &sh, ncols, &mut tmp.decode)?;
            if fts_delete_normal(p, ft, &sh, cs, id, &mut avg, &mut terms, tmp)?.is_none() {
                return Ok(false);
            };
            fts_write_avg(p, &sh, &avg, tmp)?;
            fts_append_terms(p, &sh, cfg, &terms, tmp)?;
        }
        _ => return Err(Error::Sql(0)),
    }
    fts_advance_facts(cat, &sh, before_rev, p.mutation, facts);
    Ok(true)
}

/// Remove one `.Normal` FTS5 row from `docsize` and `content`, recording its
/// delete postings and decrementing averages. Return the batch byte charge,
/// or `None` when the row is absent.
pub fn fts_delete_normal(
    p: &mut Pager,
    ft: &FtsTable,
    sh: &FtsShadows,
    cs: &TreeSpec,
    id: i64,
    avg: &mut FtsAvg,
    terms: &mut FtsTerms,
    tmp: &mut TreeWork,
) -> Result<Option<u64>, Error> {
    let ncols = ft.cols.len() as u64;
    let Some(vals) = fts_get_content_row(p, cs, id, ncols, &mut tmp.decode)? else {
        return Ok(None);
    };
    let mut lens = Vec::with_capacity(ncols as usize);
    let bytes = fts_build_doc_terms(ft.tokenizer, id, &vals, ncols, terms, &mut lens)?;
    if avg.n_row < 1 {
        return Err(Error::Corrupt);
    }
    for ci in 0..ncols {
        if avg.sums[ci as usize] < lens[ci as usize] {
            return Err(Error::Corrupt);
        }
        avg.sums[ci as usize] -= lens[ci as usize];
    }
    avg.n_row -= 1;
    fts_del_rowid(p, &sh.docsize, id, tmp)?;
    fts_del_rowid(p, cs, id, tmp)?;
    Ok(Some(bytes))
}

/// Reject `UPDATE` on non-content-bearing FTS5 tables (`content='...'`,
/// `content=''`, and `contentless_delete=1`).
pub fn fts_require_updatable(cat: &Catalog, id: ObjectRef) -> Result<(), Error> {
    if !matches!(
        cat.schema.fts[fts_slot(cat, id)? as usize].content,
        FtsContent::Normal
    ) {
        return Err(Error::Unsupported);
    };
    Ok(())
}

/// Apply one `UPDATE` to a content-bearing (`.Normal`) FTS5 virtual table by
/// deleting `old_id` and inserting `row` (ignoring writes to the hidden command
/// and `rank` columns, matching SQLite 3.55.0). Returns `true` if `old_id` existed.
pub fn fts_apply_update(
    p: &mut Pager,
    cat: &Catalog,
    ft: &FtsTable,
    old_id: i64,
    row: &WriteRow,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    if !matches!(ft.content, FtsContent::Normal) {
        return Err(Error::Unsupported);
    }
    let sh = fts_open_shadows_cat(cat, ft)?;
    let Some(cs) = &sh.content else {
        return Err(Error::Corrupt);
    };
    let cfg = fts_read_config(p, &sh, &mut tmp.decode)?;
    if row.id != old_id {
        if !fts_rowid_exists(p, cs, old_id, &mut tmp.decode)? {
            return Ok(false);
        }
        if fts_rowid_exists(p, &sh.docsize, row.id, &mut tmp.decode)?
            || fts_rowid_exists(p, cs, row.id, &mut tmp.decode)?
        {
            return Err(Error::Constraint);
        }
    }
    let before_rev = p.mutation;
    let mut del_terms = FtsTerms {
        ids: SecureMap::with_key(p.hash_key),
        delete: true,
        posts: Vec::new(),
        positions: Bytes::new(),
    };
    let mut avg = fts_read_avg(p, &sh, ft.cols.len() as u64, &mut tmp.decode)?;
    if fts_delete_normal(p, ft, &sh, cs, old_id, &mut avg, &mut del_terms, tmp)?.is_none() {
        return Ok(false);
    };
    let mut ins_terms = FtsTerms {
        ids: SecureMap::with_key(p.hash_key),
        posts: Vec::new(),
        positions: Bytes::new(),
        delete: false,
    };
    let _ = fts_insert_row(p, ft, &sh, row, false, &mut avg, &mut ins_terms, tmp)?;
    fts_write_avg(p, &sh, &avg, tmp)?;
    // Append deletes before inserts so same-rowid retained tokens stay live.
    fts_append_terms(p, &sh, cfg, &del_terms, tmp)?;
    fts_append_terms(p, &sh, cfg, &ins_terms, tmp)?;
    fts_advance_facts(cat, &sh, before_rev, p.mutation, facts);
    Ok(true)
}

// ---- MATCH query parser & evaluator -------------------------------------------
pub fn fts_is_q_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 12 || c == 11
}

pub fn fts_is_q_bare(c: u8) -> bool {
    (c >= b'a' && c <= b'z')
        || (c >= b'A' && c <= b'Z')
        || (c >= b'0' && c <= b'9')
        || c == b'_'
        || c == 26
        || c >= 0x80
}

#[derive(Clone, Copy, Debug)]
pub enum FtsGroupState {
    Start,
    EmptyOnly,
    HasTerm,
}

/// Parse an FTS5 `MATCH` query (quoted/bare space- or `AND`-separated terms with
/// optional trailing `*` prefix marker). Empty/malformed queries fail `Sql`;
/// `OR`/`NOT`/`NEAR` and unsupported syntax fail `Unsupported`.
pub fn fts_parse_match(
    tok_cfg: FtsTokenizer,
    raw: &[u8],
    retained: &mut u64,
) -> Result<(Vec<FtsPhrase>, bool), Error> {
    let mut phrases: Vec<FtsPhrase> = Vec::new();
    let mut group: FtsGroupState = FtsGroupState::Start;
    let mut force_empty = false;
    let mut i: u64 = 0;
    while i < raw.len() as u64 {
        while i < raw.len() as u64 && fts_is_q_space(raw[i as usize]) {
            i += 1;
        }
        if i >= raw.len() as u64 {
            break;
        }
        let c = raw[i as usize];
        if c == b'"' {
            i += 1;
            let mut inner: Vec<u8> = Vec::new();
            let mut closed = false;
            while i < raw.len() as u64 {
                if raw[i as usize] == b'"' {
                    if i + 1 < raw.len() as u64 && raw[(i + 1) as usize] == b'"' {
                        if *retained > MAX_RETAINED
                            || inner.len() as u64 >= MAX_RETAINED - *retained
                        {
                            return Err(Error::ResourceLimit);
                        }
                        inner.push(b'"');
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    if *retained > MAX_RETAINED || inner.len() as u64 >= MAX_RETAINED - *retained {
                        return Err(Error::ResourceLimit);
                    }
                    inner.push(raw[i as usize]);
                    i += 1;
                }
            }
            if !closed {
                return Err(Error::Sql(0));
            }
            while i < raw.len() as u64 && fts_is_q_space(raw[i as usize]) {
                i += 1;
            }
            let mut prefix = false;
            if i < raw.len() as u64 && raw[i as usize] == b'*' {
                prefix = true;
                i += 1;
            }
            let mut toks: Vec<Vec<u8>> = Vec::new();
            if !inner.is_empty() {
                fts_tokenize_with(tok_cfg, &inner, &mut toks, retained)?;
            }
            if !toks.is_empty() {
                charge(retained, 32)?;
                if *retained > MAX_RETAINED {
                    return Err(Error::ResourceLimit);
                }
                phrases.push(FtsPhrase {
                    tokens: toks,
                    prefix,
                });
                group = FtsGroupState::HasTerm;
            } else if matches!(group, FtsGroupState::Start) {
                group = FtsGroupState::EmptyOnly;
            }
        } else if c == b'*' {
            return Err(Error::Sql(0));
        } else if c == b'('
            || c == b')'
            || c == b'{'
            || c == b'}'
            || c == b'^'
            || c == b':'
            || c == b'+'
            || c == b'-'
        {
            return Err(Error::Unsupported);
        } else if fts_is_q_bare(c) {
            let start = i;
            while i < raw.len() as u64 && fts_is_q_bare(raw[i as usize]) {
                i += 1;
            }
            let word = &raw[start as usize..i as usize];
            while i < raw.len() as u64 && fts_is_q_space(raw[i as usize]) {
                i += 1;
            }
            let mut prefix = false;
            if i < raw.len() as u64 && raw[i as usize] == b'*' {
                prefix = true;
                i += 1;
            }
            let ws = bytes_to_str(word).unwrap_or_default();
            if ws == "AND" {
                if prefix || matches!(group, FtsGroupState::Start) {
                    return Err(Error::Sql(0));
                }
                if matches!(group, FtsGroupState::EmptyOnly) {
                    force_empty = true;
                }
                group = FtsGroupState::Start;
                continue;
            }
            if ws == "OR" || ws == "NOT" {
                if prefix {
                    return Err(Error::Sql(0));
                }
                return Err(Error::Unsupported);
            }
            if !prefix && ws == "NEAR" {
                return Err(Error::Unsupported);
            }
            let mut toks: Vec<Vec<u8>> = Vec::new();
            fts_tokenize_with(tok_cfg, word, &mut toks, retained)?;
            if !toks.is_empty() {
                charge(retained, 32)?;
                if *retained > MAX_RETAINED {
                    return Err(Error::ResourceLimit);
                }
                phrases.push(FtsPhrase {
                    tokens: toks,
                    prefix,
                });
                group = FtsGroupState::HasTerm;
            } else if matches!(group, FtsGroupState::Start) {
                group = FtsGroupState::EmptyOnly;
            }
        } else {
            return Err(Error::Sql(0));
        }
    }
    if matches!(group, FtsGroupState::Start) {
        return Err(Error::Sql(0));
    }
    Ok((
        phrases,
        force_empty || matches!(group, FtsGroupState::EmptyOnly),
    ))
}

pub fn fts_cmp_hit(a: &FtsTokenHit, b: &FtsTokenHit) -> Ordering {
    a.rowid.cmp(&b.rowid)
}

pub fn fts_cmp_u64(a: u64, b: u64) -> Ordering {
    a.cmp(&b)
}

pub fn fts_lookup_token(
    p: &mut Pager,
    sh: &FtsShadows,
    segs: &[FtsSeg],
    key: &[u8],
    is_prefix: bool,
    col_filter: Option<u32>,
    want_pos: bool,
    d: &mut Decode,
) -> Result<Vec<FtsTokenHit>, Error> {
    let keep_pos = want_pos || col_filter.is_some();
    let mut raw: Vec<FtsRawPosting> = Vec::new();
    let mut retained: u64 = 0;
    let mut si: u64 = 0;
    while si < segs.len() as u64 {
        fts_scan_segment(
            p,
            sh,
            segs[si as usize],
            si as u32,
            key,
            is_prefix,
            keep_pos,
            &mut retained,
            &mut raw,
            d,
        )?;
        si += 1;
    }
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    raw.sort_by(|a, b| fts_cmp_raw(a, b));
    let mut hits: Vec<FtsTokenHit> = Vec::new();
    let mut has_prev = false;
    let mut prev_term: Vec<u8> = Vec::new();
    let mut prev_rowid: i64 = 0;
    for r in raw {
        let same_key = has_prev
            && r.rowid == prev_rowid
            && matches!(cmp_bytes(&r.term, &prev_term), Ordering::Equal);
        if same_key {
            continue;
        }
        has_prev = true;
        prev_term = r.term;
        prev_rowid = r.rowid;
        // In FTS5 v4, bit 0 marks an override/delete of older segments; an entry
        // is live whenever its position list is non-empty (e.g. merged UPDATEs).
        if !r.has_pos {
            continue;
        }
        let mut positions: Vec<u64> = Vec::new();
        if keep_pos {
            let ok = fts_decode_poslist(
                &r.poslist,
                col_filter,
                want_pos,
                &mut retained,
                &mut positions,
            )?;
            if !ok {
                continue;
            }
        }
        charge(&mut retained, 48)?;
        if retained > MAX_RETAINED {
            return Err(Error::ResourceLimit);
        }
        hits.push(FtsTokenHit {
            rowid: r.rowid,
            positions,
        });
    }
    if hits.len() <= 1 {
        return Ok(hits);
    }
    hits.sort_by(|a, b| fts_cmp_hit(a, b));
    let mut merged: Vec<FtsTokenHit> = Vec::new();
    for h in hits {
        if !merged.is_empty() && merged[merged.len() - 1].rowid == h.rowid {
            if want_pos {
                for &ps in h.positions.iter() {
                    let last = merged.len() - 1;
                    merged[last].positions.push(ps);
                }
            }
        } else {
            merged.push(h);
        }
    }
    if want_pos {
        let mut mi: u64 = 0;
        while mi < merged.len() as u64 {
            merged[mi as usize]
                .positions
                .sort_by(|a, b| fts_cmp_u64(*a, *b));
            mi += 1;
        }
    }
    Ok(merged)
}

pub fn fts_eval_phrase_hits(
    p: &mut Pager,
    sh: &FtsShadows,
    segs: &[FtsSeg],
    phrase: &FtsPhrase,
    col_filter: Option<u32>,
    mode: FtsPhraseMode,
    d: &mut Decode,
) -> Result<Vec<FtsTokenHit>, Error> {
    let m = phrase.tokens.len() as u64;
    if m == 0 {
        return Ok(Vec::new());
    }
    let want_pos = m > 1 || matches!(mode, FtsPhraseMode::Positions);
    let mut cur = fts_lookup_token(
        p,
        sh,
        segs,
        &phrase.tokens[0],
        m == 1 && phrase.prefix,
        col_filter,
        want_pos,
        d,
    )?;
    let mut ti: u64 = 1;
    while ti < m && !cur.is_empty() {
        let is_pref = ti + 1 == m && phrase.prefix;
        let nxt = fts_lookup_token(
            p,
            sh,
            segs,
            &phrase.tokens[ti as usize],
            is_pref,
            col_filter,
            true,
            d,
        )?;
        let mut joined: Vec<FtsTokenHit> = Vec::new();
        let mut keep_ret: u64 = 0;
        let mut a: u64 = 0;
        let mut b: u64 = 0;
        while a < cur.len() as u64 && b < nxt.len() as u64 {
            if cur[a as usize].rowid < nxt[b as usize].rowid {
                a += 1;
            } else if cur[a as usize].rowid > nxt[b as usize].rowid {
                b += 1;
            } else {
                let mut keep: Vec<u64> = Vec::new();
                let npos = &nxt[b as usize].positions;
                for &sp in cur[a as usize].positions.iter() {
                    let col = sp >> 32u64;
                    let ps = sp & 0xffff_ffff;
                    if ps < 0xffff_ffff {
                        let want = (col << 32u64) | (ps + 1);
                        if npos.binary_search(&want).is_ok() {
                            charge(&mut keep_ret, 8)?;
                            keep.push(want);
                        }
                    }
                }
                if !keep.is_empty() {
                    joined.push(FtsTokenHit {
                        rowid: cur[a as usize].rowid,
                        positions: keep,
                    });
                }
                a += 1;
                b += 1;
            }
        }
        cur = joined;
        ti += 1;
    }
    Ok(cur)
}

pub fn fts_intersect_ids(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i: u64 = 0;
    let mut j: u64 = 0;
    while i < a.len() as u64 && j < b.len() as u64 {
        if a[i as usize] < b[j as usize] {
            i += 1;
        } else if a[i as usize] > b[j as usize] {
            j += 1;
        } else {
            out.push(a[i as usize]);
            i += 1;
            j += 1;
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub enum CursorStep {
    Next,
    SkipTerm,
}

/// Check `other_bytes + hold + tomb_ret <= MAX_RETAINED` and return `(base, budget)`
/// where `base = other_bytes + hold` and `budget = base + tomb_ret`.
pub fn cursor_step_budget(other_bytes: u64, hold: u64, tomb_ret: u64) -> Result<(u64, u64), Error> {
    let mut base = 0u64;
    charge(&mut base, other_bytes)?;
    charge(&mut base, hold)?;
    let mut budget = base;
    charge(&mut budget, tomb_ret)?;
    Ok((base, budget))
}

/// Advance or skip one cursor while keeping `cursor_bytes` and `tomb_ret` exact
/// without rescanning sibling cursors.
pub fn step_bounded_cursor(
    p: &mut Pager,
    sh: &FtsShadows,
    sc: &mut FtsSegCursor,
    bound: TermBound<'_>,
    pos_mode: PoslistMode,
    step: CursorStep,
    hold: u64,
    cursor_bytes: &mut u64,
    tomb_ret: &mut u64,
    d: &mut Decode,
) -> Result<(), Error> {
    let other = *cursor_bytes - fts_sc_bytes(sc);
    let (base, mut budget) = cursor_step_budget(other, hold, *tomb_ret)?;
    match step {
        CursorStep::Next => fts_sc_next(p, sh, sc, bound, pos_mode, &mut budget, d)?,
        CursorStep::SkipTerm => skip_segment_term(p, sh, sc, bound, pos_mode, &mut budget, d)?,
    }
    let next_tomb = budget - base;
    let next_self = fts_sc_bytes(sc);
    let mut used = budget;
    charge(&mut used, next_self)?;
    *tomb_ret = next_tomb;
    *cursor_bytes = other + next_self;
    Ok(())
}

/// Merge `pending` into the sorted, distinct `best` vector, keeping at most
/// the `cap` smallest rowids. `live_bytes` counts all currently retained
/// memory, including `best` and `pending` before deduplication.
pub fn merge_pending_ids(
    best: &mut Vec<i64>,
    pending: &mut Vec<i64>,
    cap: u64,
    live_bytes: u64,
) -> Result<(), Error> {
    if pending.is_empty() {
        return Ok(());
    }
    let drop_buf = pending.len() > 8_192;
    pending.sort_unstable();
    pending.dedup();
    if best.is_empty() {
        if pending.len() as u64 > cap {
            pending.truncate(cap as usize);
        }
        if !drop_buf || pending.len() as u64 > pending.capacity() as u64 / 2 {
            *best = std::mem::take(pending);
            return Ok(());
        }
    }
    let limit = if best.len() as u64 >= cap || pending.len() as u64 >= cap - best.len() as u64 {
        cap
    } else {
        best.len() as u64 + pending.len() as u64
    };
    if limit > MAX_RETAINED / 8 {
        return Err(Error::ResourceLimit);
    }
    let mut used = 0u64;
    charge(&mut used, live_bytes)?;
    charge(&mut used, limit * 8)?;
    let mut merged = Vec::with_capacity(limit as usize);
    let mut i = 0u64;
    let mut j = 0u64;
    while (merged.len() as u64) < cap && (i < best.len() as u64 || j < pending.len() as u64) {
        let next = if i < best.len() as u64
            && (j >= pending.len() as u64 || best[i as usize] <= pending[j as usize])
        {
            let v = best[i as usize];
            i += 1;
            v
        } else {
            let v = pending[j as usize];
            j += 1;
            v
        };
        if merged.is_empty() || merged[merged.len() - 1] != next {
            merged.push(next);
        }
    }
    *best = merged;
    if drop_buf {
        *pending = Vec::new();
        Ok(())
    } else {
        pending.clear();
        Ok(())
    }
}

/// Stream the smallest `cap` live matching rowids for a single exact or prefix
/// token across `segs` (ordered newest first), stopping once no remaining
/// posting can beat the current `cap`-th rowid.
pub fn lookup_token_bounded(
    p: &mut Pager,
    sh: &FtsShadows,
    segs: &[FtsSeg],
    bound: TermBound<'_>,
    col_filter: Option<u32>,
    preds: &[FtsRowidPred],
    cap: u64,
    base_retained: u64,
    d: &mut Decode,
) -> Result<Vec<i64>, Error> {
    if cap == 0 {
        return Ok(Vec::new());
    }
    let (lo, hi) = if !preds.is_empty() {
        let Some(bounds) = fts_preds_bounds(preds) else {
            return Ok(Vec::new());
        };
        bounds
    } else {
        (i64::MIN, i64::MAX)
    };
    let _ = cursor_step_budget(0, base_retained, 0)?;
    let pos_mode = if col_filter.is_some() {
        PoslistMode::Keep
    } else {
        PoslistMode::Skip
    };
    let mut tomb_ret = 0u64;
    // Live cursor buffers plus Vec<FtsSegCursor> backing-capacity growth.
    let mut cursor_bytes = 0u64;
    let cursor_elem = std::mem::size_of::<FtsSegCursor>() as u64;
    let mut cursors: Vec<FtsSegCursor> = Vec::new();
    let mut si = 0u64;
    while si < segs.len() as u64 {
        let (base, mut budget) = cursor_step_budget(cursor_bytes, base_retained, tomb_ret)?;
        let sc = fts_sc_open(
            p,
            sh,
            segs[si as usize],
            si as u32,
            bound,
            pos_mode,
            &mut budget,
            d,
        )?;
        tomb_ret = budget - base;
        if !sc.done {
            let sc_bytes = fts_sc_bytes(&sc);
            let cap0 = cursors.capacity() as u64;
            let Some(grow) = vec_grow_delta_bytes(cursors.len() as u64, cap0, 1, cursor_elem)
            else {
                return Err(Error::ResourceLimit);
            };
            let mut used = budget;
            charge(&mut used, sc_bytes)?;
            charge(&mut used, grow)?;
            cursors.push(sc);
            cursor_bytes += sc_bytes + vec_cap_delta(cap0, cursors.capacity() as u64, cursor_elem);
        }
        si += 1;
    }
    let mut best: Vec<i64> = Vec::new();
    let mut pending: Vec<i64> = Vec::new();
    let mut unused_pos: Vec<u64> = Vec::new();
    loop {
        let mut pick: Option<u64> = None;
        let mut ci = 0u64;
        while ci < cursors.len() as u64 {
            if !cursors[ci as usize].done {
                match pick {
                    None => {
                        pick = Some(ci);
                    }
                    Some(bi) => {
                        if fts_sc_better(&cursors[ci as usize], &cursors[bi as usize]) {
                            pick = Some(ci);
                        }
                    }
                }
            }
            ci += 1;
        }
        let Some(bi) = pick else {
            break;
        };
        let win_rowid = cursors[bi as usize].rowid;
        let ids_bytes = (best.len() as u64 + pending.len() as u64) * 8;
        let past_cap = best.len() as u64 == cap && win_rowid >= best[(cap - 1) as usize];
        if past_cap || win_rowid > hi {
            if matches!(bound, TermBound::Exact(_)) {
                break;
            }
            let skip_term = cursors[bi as usize].cur_term.clone();
            let mut hold = 0u64;
            charge(&mut hold, base_retained)?;
            charge(&mut hold, ids_bytes)?;
            charge(&mut hold, skip_term.len() as u64)?;
            let mut oi = 0u64;
            while oi < cursors.len() as u64 {
                if !cursors[oi as usize].done
                    && matches!(
                        cmp_bytes(&cursors[oi as usize].cur_term, &skip_term),
                        Ordering::Equal
                    )
                {
                    step_bounded_cursor(
                        p,
                        sh,
                        &mut cursors[oi as usize],
                        bound,
                        pos_mode,
                        CursorStep::SkipTerm,
                        hold,
                        &mut cursor_bytes,
                        &mut tomb_ret,
                        d,
                    )?;
                }
                oi += 1;
            }
            continue;
        }
        let mut live = cursors[bi as usize].has_pos && win_rowid >= lo;
        if live && col_filter.is_some() {
            let mut pos_ret = 0u64;
            live = fts_decode_poslist(
                &cursors[bi as usize].poslist,
                col_filter,
                false,
                &mut pos_ret,
                &mut unused_pos,
            )?;
        }
        if live && !preds.is_empty() {
            live = fts_rowid_matches_preds(win_rowid, preds);
        }
        if live {
            let (_, mut used) = cursor_step_budget(cursor_bytes, base_retained, tomb_ret)?;
            charge(&mut used, ids_bytes)?;
            charge(&mut used, 8)?;
            if matches!(bound, TermBound::Exact(_)) {
                best.push(win_rowid);
                if best.len() as u64 == cap {
                    break;
                }
            } else {
                pending.push(win_rowid);
                if pending.len() as u64 >= cap {
                    merge_pending_ids(&mut best, &mut pending, cap, used)?;
                }
            }
        }
        let win_term = cursors[bi as usize].cur_term.clone();
        let mut hold = 0u64;
        charge(&mut hold, base_retained)?;
        charge(&mut hold, (best.len() as u64 + pending.len() as u64) * 8)?;
        charge(&mut hold, win_term.len() as u64)?;
        step_bounded_cursor(
            p,
            sh,
            &mut cursors[bi as usize],
            bound,
            pos_mode,
            CursorStep::Next,
            hold,
            &mut cursor_bytes,
            &mut tomb_ret,
            d,
        )?;
        let mut oi = 0u64;
        while oi < cursors.len() as u64 {
            if oi != bi
                && !cursors[oi as usize].done
                && cursors[oi as usize].rowid == win_rowid
                && matches!(
                    cmp_bytes(&cursors[oi as usize].cur_term, &win_term),
                    Ordering::Equal
                )
            {
                step_bounded_cursor(
                    p,
                    sh,
                    &mut cursors[oi as usize],
                    bound,
                    pos_mode,
                    CursorStep::Next,
                    hold,
                    &mut cursor_bytes,
                    &mut tomb_ret,
                    d,
                )?;
            }
            oi += 1;
        }
    }
    if !pending.is_empty() {
        let (_, mut end_used) = cursor_step_budget(cursor_bytes, base_retained, tomb_ret)?;
        charge(
            &mut end_used,
            (best.len() as u64 + pending.len() as u64) * 8,
        )?;
        merge_pending_ids(&mut best, &mut pending, cap, end_used)?;
    }
    Ok(best)
}

pub fn fts_empty_match() -> FtsMatchResult {
    FtsMatchResult {
        ids: Vec::new(),
        bm25: None,
        bm25_retained: 0,
    }
}

/// Evaluate all `MATCH` constraints in one pass. In `.Positions` mode, the
/// bounded `asc_cap` shortcut is skipped so every phrase records its full,
/// untruncated `n_hit` document frequency before any `LIMIT` or rowid slice.
pub fn fts_eval_constraints(
    p: &mut Pager,
    s: &Schema,
    ft: &FtsTable,
    constraints: &[FtsConstraint],
    queries: &[Vec<u8>],
    base_retained: u64,
    preds: &[FtsRowidPred],
    asc_cap: Option<u64>,
    mode: FtsPhraseMode,
) -> Result<FtsMatchResult, Error> {
    let sh = fts_open_shadows_read(p, s, ft)?;
    let mut d = decode_new();
    let _ = fts_read_config(p, &sh, &mut d)?;
    // Parse every distinct query once under one shared retention budget so syntax/unsupported
    // errors still surface on empty indexes without multiplying memory across repeated MATCH terms.
    let mut retained = base_retained;
    let mut parsed_map = vec![None; queries.len()];
    let mut parsed_pool: Vec<(Vec<FtsPhrase>, bool)> = Vec::new();
    let mut empty_all = false;
    for &con in constraints.iter() {
        if con.query_idx >= queries.len() as u64 {
            return Err(Error::Corrupt);
        }
        let slot: u64 = match parsed_map[con.query_idx as usize] {
            Some(idx) => idx,
            None => {
                let (phrases, is_empty) = fts_parse_match(
                    ft.tokenizer,
                    &queries[con.query_idx as usize],
                    &mut retained,
                )?;
                let idx = parsed_pool.len() as u64;
                parsed_pool.push((phrases, is_empty));
                parsed_map[con.query_idx as usize] = Some(idx);
                idx
            }
        };
        if parsed_pool[slot as usize].1 {
            empty_all = true;
        }
    }
    if empty_all {
        return Ok(fts_empty_match());
    }
    let st = fts_read_struct(p, &sh, &mut d)?;
    if matches!(ft.content, FtsContent::ContentlessDelete) && !st.is_v2 {
        return Err(Error::Corrupt);
    }
    let mut segs: Vec<FtsSeg> = Vec::new();
    for lvl in st.levels.iter() {
        let mut k = lvl.segs.len() as u64;
        while k > 0 {
            k -= 1;
            let seg = lvl.segs[k as usize];
            if seg.pgno_first != 0 && seg.pgno_first <= seg.pgno_last {
                segs.push(seg);
            }
        }
    }
    if segs.is_empty() {
        return Ok(fts_empty_match());
    }
    if matches!(mode, FtsPhraseMode::Rowids)
        && let Some(cap) = asc_cap
        && constraints.len() == 1
    {
        let con = constraints[0];
        let Some(slot) = parsed_map[con.query_idx as usize] else {
            return Err(Error::Corrupt);
        };
        if parsed_pool[slot as usize].0.len() == 1
            && parsed_pool[slot as usize].0[0].tokens.len() == 1
        {
            let phrase = &parsed_pool[slot as usize].0[0];
            let key = &phrase.tokens[0];
            let bound = if phrase.prefix {
                TermBound::Prefix(key)
            } else {
                TermBound::Exact(key)
            };
            let ids = lookup_token_bounded(
                p,
                &sh,
                &segs,
                bound,
                con.col_filter,
                preds,
                cap,
                retained,
                &mut d,
            )?;
            return Ok(FtsMatchResult {
                ids,
                bm25: None,
                bm25_retained: 0,
            });
        }
    }
    let ncols = ft.cols.len() as u64;
    let mut acc: Option<Vec<i64>> = None;
    let mut acc_bytes: u64 = 0;
    let mut scored: Vec<Bm25Phrase> = Vec::new();
    let mut bm25_retained: u64 = 0;
    for &con in constraints.iter() {
        let Some(slot) = parsed_map[con.query_idx as usize] else {
            return Err(Error::Corrupt);
        };
        for phrase in parsed_pool[slot as usize].0.iter() {
            let hits = fts_eval_phrase_hits(p, &sh, &segs, phrase, con.col_filter, mode, &mut d)?;
            if hits.is_empty() {
                return Ok(fts_empty_match());
            }
            if matches!(mode, FtsPhraseMode::Positions) {
                let mut step_live = retained;
                charge(&mut step_live, checked_mul_retained(hits.len() as u64, 8)?)?;
                if let Some(prev) = &acc {
                    charge(
                        &mut step_live,
                        checked_mul_retained((prev.len() as u64).min(hits.len() as u64), 8)?,
                    )?;
                }
            }
            let mut ids = Vec::with_capacity(hits.len());
            for h in hits.iter() {
                ids.push(h.rowid);
            }
            let next_ids = match acc {
                None => ids,
                Some(prev) => fts_intersect_ids(&prev, &ids),
            };
            if next_ids.is_empty() {
                return Ok(fts_empty_match());
            }
            if matches!(mode, FtsPhraseMode::Positions) {
                let next_bytes = checked_mul_retained(next_ids.len() as u64, 8)?;
                retained -= acc_bytes;
                charge(&mut retained, next_bytes)?;
                acc_bytes = next_bytes;
                let before_bm = retained;
                charge(&mut retained, 64)?;
                let packed =
                    compact_phrase_hits(&hits, &next_ids, ncols, con.repeats, &mut retained)?;
                bm25_retained += retained - before_bm;
                scored.push(packed);
            }
            acc = Some(next_ids);
        }
    }
    let bm25 = if matches!(mode, FtsPhraseMode::Positions) {
        Some(Bm25Index { phrases: scored })
    } else {
        None
    };
    Ok(FtsMatchResult {
        ids: acc.unwrap_or_default(),
        bm25,
        bm25_retained,
    })
}

// ---- Query planning & source materialization ----------------------------------
pub fn fts_neutralize_expr(q: &mut Query, e: ExprId, depth: u32) {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return;
    }
    let node = q.exprs[e.raw as usize];
    match node.kind {
        ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Alias(a) | ExprKind::Positive(a) => {
            fts_neutralize_expr(q, a, depth + 1)
        }
        ExprKind::Bin(bn) => {
            fts_neutralize_expr(q, bn.lhs, depth + 1);
            fts_neutralize_expr(q, bn.rhs, depth + 1);
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            fts_neutralize_expr(q, a, depth + 1);
            fts_neutralize_expr(q, b, depth + 1);
        }
        ExprKind::IsNull(ba) => fts_neutralize_expr(q, ba.operand, depth + 1),
        ExprKind::Between(bt) => {
            fts_neutralize_expr(q, bt.operand, depth + 1);
            fts_neutralize_expr(q, bt.lo, depth + 1);
            fts_neutralize_expr(q, bt.hi, depth + 1);
        }
        ExprKind::Like(lk) => {
            fts_neutralize_expr(q, lk.operand, depth + 1);
            fts_neutralize_expr(q, lk.pattern, depth + 1);
            if let Some(es) = lk.escape {
                fts_neutralize_expr(q, es, depth + 1);
            }
        }
        ExprKind::InList(il) => {
            fts_neutralize_expr(q, il.operand, depth + 1);
            let mut k: u64 = 0;
            while k < il.count as u64 {
                {
                    let e = q.args[(il.first as u64 + k) as usize];
                    fts_neutralize_expr(q, e, depth + 1)
                };
                k += 1;
            }
        }
        ExprKind::Call(c) => {
            let mut k: u64 = 0;
            while k < c.count as u64 {
                {
                    let e = q.args[(c.first as u64 + k) as usize];
                    fts_neutralize_expr(q, e, depth + 1)
                };
                k += 1;
            }
        }
        _ => {}
    }
    q.exprs[e.raw as usize].kind = ExprKind::Truth(true);
    q.exprs[e.raw as usize].qualifier = None;
}

pub fn fts_query_has_match(q: &Query) -> bool {
    for &node in q.exprs.iter() {
        if let ExprKind::Call(c) = node.kind
            && matches!(c.func, Scalar::Core(CoreFn::FtsMatch))
        {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FtsPhraseMode {
    Rowids,
    Positions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FtsTargetScope {
    Any,
    MainOnly,
}

#[derive(Debug)]
pub struct FtsMatchResult {
    pub ids: Vec<i64>,
    pub bm25: Option<Bm25Index>,
    pub bm25_retained: u64,
}

#[derive(Debug)]
pub struct FtsSrcCols {
    pub names: Vec<Str>,
    pub has_rowid: bool,
    pub is_fts: bool,
    pub is_main: bool,
}

pub fn fts_is_magic_rowid(name: &str) -> bool {
    name_eq(name, "rowid") || name_eq(name, "_rowid_") || name_eq(name, "oid")
}

pub fn fts_visible_col_names(
    p: &mut Pager,
    s: &Schema,
    env: &mut Scope<'_>,
    src: &Source,
    depth: u64,
) -> Option<FtsSrcCols> {
    if src.sql.is_empty()
        && matches!(src.tvf_kind, TvfKind::None)
        && (src.in_main || lookup_cte(env, &src.name).is_none())
    {
        if name_eq(&src.name, "sqlite_schema") || name_eq(&src.name, "sqlite_master") {
            let mut names: Vec<Str> = Vec::new();
            for c in schema_columns().iter() {
                if matches!(c.visibility, Visibility::Visible) {
                    names.push(c.name.to_text());
                }
            }
            return Some(FtsSrcCols {
                names,
                has_rowid: true,
                is_fts: false,
                is_main: true,
            });
        }
        if let Some(ti) = s.table_index(&src.name) {
            let mut names: Vec<Str> = Vec::new();
            for c in s.tables[ti as usize].cols.iter() {
                if matches!(c.visibility, Visibility::Visible) {
                    names.push(c.name.to_text());
                }
            }
            return Some(FtsSrcCols {
                names,
                has_rowid: !s.tables[ti as usize].without_rowid,
                is_fts: false,
                is_main: true,
            });
        }
        if let Some(fi) = s.fts_index(&src.name) {
            let mut names: Vec<Str> = vec![s.fts[fi as usize].name.to_text()];
            for cname in s.fts[fi as usize].cols.iter() {
                names.push(cname.to_text());
            }
            return Some(FtsSrcCols {
                names,
                has_rowid: true,
                is_fts: true,
                is_main: true,
            });
        }
    }
    if let Some((cols, is_main)) = describe_source_cols(p, s, env, src, depth) {
        let mut names: Vec<Str> = Vec::new();
        let mut has_rowid = false;
        for c in cols.iter() {
            if matches!(c.visibility, Visibility::Rowid) {
                has_rowid = true;
            } else if !matches!(c.visibility, Visibility::Internal) {
                names.push(c.name.to_text());
            }
        }
        return Some(FtsSrcCols {
            names,
            has_rowid,
            is_fts: false,
            is_main,
        });
    }
    None
}

/// Resolve an FTS5 target name (hidden table-name column or declared column)
/// across `q.sources[0..vis_end]`, skipping right-hand `USING` columns for
/// unqualified lookups (matching `lower_using`) and failing with
/// `Error.Ambiguous` when more than one visible source exposes `name`.
/// Returns `(plan_index, column_index)` when the unique match is an FTS5
/// source, or `.None` otherwise.
pub fn fts_resolve_target(
    q: &Query,
    s: &Schema,
    fts_srcs: &[(u64, u64)],
    src_cols: &[Option<FtsSrcCols>],
    vis_end: u64,
    name: &str,
    qual: &Option<Str>,
    scope: FtsTargetScope,
) -> Result<Option<(u64, Option<u32>)>, Error> {
    let mut hit_si: Option<u64> = None;
    let mut hit_pi: Option<u64> = None;
    let mut hit_col: Option<u32> = None;
    let limit = vis_end.min(q.sources.len() as u64);
    for si in 0..limit {
        let src = &q.sources[si as usize];
        if let Some(qs) = qual
            && !qualifier_matches(src, qs)
        {
            continue;
        }
        if qual.is_none() {
            let merged = 'find_1: {
                for uc in src.using_cols.iter() {
                    if name_eq(uc, name) {
                        break 'find_1 true;
                    }
                }
                false
            };
            if merged {
                continue;
            }
        }
        let mut fts_pi: Option<u64> = None;
        for pi in 0..fts_srcs.len() as u64 {
            if fts_srcs[pi as usize].0 == si {
                fts_pi = Some(pi);
                break;
            }
        }
        if let Some(pi) = fts_pi {
            let ft = &s.fts[fts_srcs[pi as usize].1 as usize];
            let mut matched = false;
            let mut col_opt: Option<u32> = None;
            if name_eq(name, &ft.name) {
                matched = true;
            } else {
                for ci in 0..ft.cols.len() as u64 {
                    if name_eq(name, &ft.cols[ci as usize]) {
                        matched = true;
                        col_opt = Some(ci as u32);
                        break;
                    }
                }
            }
            if matched {
                if hit_si.is_some() {
                    return Err(Error::Ambiguous);
                }
                hit_si = Some(si);
                hit_pi = Some(pi);
                hit_col = col_opt;
            }
        } else if si < src_cols.len() as u64
            && let Some(sc) = &src_cols[si as usize]
        {
            if matches!(scope, FtsTargetScope::MainOnly) && !sc.is_main {
                continue;
            }
            let found = 'find_2: {
                for cname in sc.names.iter() {
                    if name_eq(name, cname) {
                        break 'find_2 true;
                    }
                }
                false
            };
            if found {
                if hit_si.is_some() {
                    return Err(Error::Ambiguous);
                }
                hit_si = Some(si);
                hit_pi = None;
                hit_col = None;
            }
        }
    }
    match hit_pi {
        Some(pi) => Ok(Some((pi, hit_col))),
        None => Ok(None),
    }
}

pub fn fts_inner_has_col(
    q: &Query,
    src_cols: &[Option<FtsSrcCols>],
    name: &str,
    qual: Option<StrSpan>,
    allow_rowid: bool,
) -> bool {
    let qstr = match qual {
        Some(qs) => Some(span_str(&q.lits, qs)),
        None => None,
    };
    let magic = allow_rowid && fts_is_magic_rowid(name);
    let is_rank = name_eq(name, "rank");
    let mut si: u64 = 0;
    while si < q.sources.len() as u64 && si < src_cols.len() as u64 {
        if let Some(qs) = &qstr
            && !qualifier_matches(&q.sources[si as usize], qs)
        {
            si += 1;
            continue;
        }
        if let Some(sc) = &src_cols[si as usize] {
            if (magic && sc.has_rowid) || (is_rank && sc.is_fts) {
                return true;
            }
            for cname in sc.names.iter() {
                if name_eq(name, cname) {
                    return true;
                }
            }
        }
        si += 1;
    }
    false
}

pub fn fts_expr_has_bad_rhs(
    q: &Query,
    src_cols: &[Option<FtsSrcCols>],
    e: ExprId,
    depth: u32,
    used_outer: &mut bool,
    min_non_trig: &mut u32,
    min_outer_depth: &mut u32,
    outer_refs: &mut Vec<(u32, u32)>,
    outer_track: &mut Vec<OuterTrackSite>,
) -> Result<bool, Error> {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return Ok(true);
    }
    let node = q.exprs[e.raw as usize];
    if (node.hint & EXPR_HINT_SCALAR_SUB) != 0 || find_sub_by_target(q, e).is_some() {
        return Ok(true);
    }
    match node.kind {
        ExprKind::Lit(_) | ExprKind::Truth(_) | ExprKind::Extension(_) => Ok(false),
        ExprKind::Name(span) => {
            let name = span_str(&q.lits, span);
            let trig_qual = is_trigger_qual(q, node.qualifier, node.in_main);
            if fts_inner_has_col(q, src_cols, &name, node.qualifier, !trig_qual) {
                return Ok(true);
            }
            if let Some(m) = outer_match_depth(q, &name, node.qualifier, node.in_main)? {
                if trig_qual && !m.from_trigger {
                    if m.implicit_rowid
                        || (is_rowid_alias(&name)
                            && fts_inner_has_col(q, src_cols, &name, node.qualifier, true))
                    {
                        return Err(Error::Ambiguous);
                    }
                    if fts_inner_has_col(q, src_cols, &name, node.qualifier, true) {
                        return Ok(true);
                    }
                }
                *used_outer = true;
                if !m.from_trigger && m.depth < *min_non_trig {
                    *min_non_trig = m.depth;
                }
                if m.depth < *min_outer_depth {
                    *min_outer_depth = m.depth;
                }
                if m.parent_col != u32::MAX {
                    outer_refs.push((m.depth, m.parent_col));
                }
                if !q.sites.is_empty()
                    && let Some(ti) = m.track_table
                {
                    outer_track.push(OuterTrackSite {
                        expr: e.raw,
                        table: ti,
                        col: m.track_col,
                        aliased: m.track_aliased,
                    });
                }
                return Ok(false);
            }
            if trig_qual
                && is_rowid_alias(&name)
                && fts_inner_has_col(q, src_cols, &name, node.qualifier, true)
            {
                return Err(Error::Ambiguous);
            }
            if node.qualifier.is_none()
                && !node.in_main
                && (node.hint & EXPR_HINT_QUOTED) == 0
                && (name_eq(&name, "true") || name_eq(&name, "false"))
            {
                return Ok(false);
            }
            Ok(true)
        }
        ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Alias(a) | ExprKind::Positive(a) => {
            fts_expr_has_bad_rhs(
                q,
                src_cols,
                a,
                depth + 1,
                used_outer,
                min_non_trig,
                min_outer_depth,
                outer_refs,
                outer_track,
            )
        }
        ExprKind::Bin(bn) => Ok(fts_expr_has_bad_rhs(
            q,
            src_cols,
            bn.lhs,
            depth + 1,
            used_outer,
            min_non_trig,
            min_outer_depth,
            outer_refs,
            outer_track,
        )? || fts_expr_has_bad_rhs(
            q,
            src_cols,
            bn.rhs,
            depth + 1,
            used_outer,
            min_non_trig,
            min_outer_depth,
            outer_refs,
            outer_track,
        )?),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => Ok(fts_expr_has_bad_rhs(
            q,
            src_cols,
            a,
            depth + 1,
            used_outer,
            min_non_trig,
            min_outer_depth,
            outer_refs,
            outer_track,
        )? || fts_expr_has_bad_rhs(
            q,
            src_cols,
            b,
            depth + 1,
            used_outer,
            min_non_trig,
            min_outer_depth,
            outer_refs,
            outer_track,
        )?),
        ExprKind::IsNull(ba) => fts_expr_has_bad_rhs(
            q,
            src_cols,
            ba.operand,
            depth + 1,
            used_outer,
            min_non_trig,
            min_outer_depth,
            outer_refs,
            outer_track,
        ),
        ExprKind::Call(c) => {
            if matches!(c.func, Scalar::Core(CoreFn::FtsMatch)) {
                return Ok(true);
            }
            let mut k: u64 = 0;
            while k < c.count as u64 {
                if fts_expr_has_bad_rhs(
                    q,
                    src_cols,
                    q.args[(c.first as u64 + k) as usize],
                    depth + 1,
                    used_outer,
                    min_non_trig,
                    min_outer_depth,
                    outer_refs,
                    outer_track,
                )? {
                    return Ok(true);
                }
                k += 1;
            }
            Ok(false)
        }
        _ => Ok(true),
    }
}

pub fn fts_intern_query_bytes(
    bytes: &[u8],
    lit_key: Option<(u32, u32)>,
    queries: &mut Vec<Vec<u8>>,
    lit_cache: &mut Vec<(u32, u32, u64)>,
    retained: &mut u64,
    limit: u64,
) -> Result<u64, Error> {
    let mut qi: u64 = 0;
    while qi < queries.len() as u64 {
        if queries[qi as usize].len() == bytes.len() && bytes_eq(&queries[qi as usize], bytes) {
            if let Some((off, len)) = lit_key {
                lit_cache.push((off, len, qi));
            }
            return Ok(qi);
        }
        qi += 1;
    }
    charge(retained, 32)?;
    charge(retained, bytes.len() as u64)?;
    if *retained > limit {
        return Err(Error::ResourceLimit);
    }
    let mut b = Bytes::with_capacity(bytes.len());
    b.push_bytes(bytes);
    let idx = queries.len() as u64;
    queries.push(b);
    if let Some((off, len)) = lit_key {
        lit_cache.push((off, len, idx));
    }
    Ok(idx)
}

pub fn fts_intern_val(
    v: Val,
    buf: Buf<'_>,
    allow_lit_cache: bool,
    queries: &mut Vec<Vec<u8>>,
    lit_cache: &mut Vec<(u32, u32, u64)>,
    retained: &mut u64,
    limit: u64,
) -> Result<u64, Error> {
    match v {
        Val::Null => Err(Error::Sql(0)),
        Val::LitText { off, len } | Val::LitBlob { off, len } => {
            if allow_lit_cache {
                for &entry in lit_cache.iter() {
                    if entry.0 == off && entry.1 == len {
                        return Ok(entry.2);
                    }
                }
                return fts_intern_query_bytes(
                    val_bytes(v, buf),
                    Some((off, len)),
                    queries,
                    lit_cache,
                    retained,
                    limit,
                );
            }
            fts_intern_query_bytes(val_bytes(v, buf), None, queries, lit_cache, retained, limit)
        }
        Val::Text { .. }
        | Val::Blob { .. }
        | Val::AggText { .. }
        | Val::JsonText { .. }
        | Val::AggBlob { .. } => {
            fts_intern_query_bytes(val_bytes(v, buf), None, queries, lit_cache, retained, limit)
        }
        Val::Int(_) | Val::Real(_) => {
            let vb = fts_val_text_bytes(&owned_of(v, buf));
            fts_intern_query_bytes(&vb, None, queries, lit_cache, retained, limit)
        }
    }
}

pub fn fts_eval_rhs(
    q: &Query,
    src_cols: &[Option<FtsSrcCols>],
    rhs: ExprId,
    used_outer: &mut bool,
    min_non_trig: &mut u32,
    min_outer_depth: &mut u32,
    outer_refs: &mut Vec<(u32, u32)>,
    outer_track: &mut Vec<OuterTrackSite>,
    queries: &mut Vec<Vec<u8>>,
    lit_cache: &mut Vec<(u32, u32, u64)>,
    retained: &mut u64,
    limit: u64,
    used_nondet: &mut bool,
) -> Result<u64, Error> {
    if rhs.raw as u64 >= q.exprs.len() as u64 {
        return Err(Error::Corrupt);
    }
    let mut rhs_uses_outer = false;
    if fts_expr_has_bad_rhs(
        q,
        src_cols,
        rhs,
        0,
        &mut rhs_uses_outer,
        min_non_trig,
        min_outer_depth,
        outer_refs,
        outer_track,
    )? {
        return Err(Error::Unsupported);
    }
    if rhs_uses_outer {
        *used_outer = true;
    }
    let node = q.exprs[rhs.raw as usize];
    if let ExprKind::Lit(lv) = node.kind {
        let buf = Buf {
            row: b"",
            lits: &q.lits,
            agg: b"",
        };
        fts_intern_val(lv, buf, true, queries, lit_cache, retained, limit)
    } else {
        let mut eq = empty_query();
        eq.exprs = q.exprs.clone();
        eq.args = q.args.clone();
        eq.lits = q.lits.clone();
        let mut outer_charge: u64 = 0;
        let result: Result<_, Error> = (|| {
            if rhs_uses_outer {
                let ob = outer_pair_bytes(&q.outer, &q.outer_extra);
                if ob > limit || *retained > limit - ob {
                    return Err(Error::ResourceLimit);
                }
                *retained += ob;
                outer_charge = ob;
                eq.outer = q.outer.clone();
                eq.outer_extra = q.outer_extra.clone();
            }
            eq.sql = q.sql;
            // Replace unrelated nodes outside `rhs` so `bind_query` doesn't trip on table columns.
            let mut reach = vec![false; eq.exprs.len()];
            let mut stack: Vec<u64> = vec![rhs.raw as u64];
            while !stack.is_empty() {
                let Ok(idx) = stack.pop().ok_or(NotFound {}) else {
                    break;
                };
                if idx >= reach.len() as u64 || reach[idx as usize] {
                    continue;
                }
                reach[idx as usize] = true;
                match eq.exprs[idx as usize].kind {
                    ExprKind::Neg(a)
                    | ExprKind::Not(a)
                    | ExprKind::Alias(a)
                    | ExprKind::Positive(a) => stack.push(a.raw as u64),
                    ExprKind::Bin(bn) => {
                        stack.push(bn.lhs.raw as u64);
                        stack.push(bn.rhs.raw as u64);
                    }
                    ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                        stack.push(a.raw as u64);
                        stack.push(b.raw as u64);
                    }
                    ExprKind::IsNull(ba) => stack.push(ba.operand.raw as u64),
                    ExprKind::Call(c) => {
                        let mut k: u64 = 0;
                        while k < c.count as u64 {
                            stack.push(eq.args[(c.first as u64 + k) as usize].raw as u64);
                            k += 1;
                        }
                    }
                    _ => {}
                }
            }
            let mut ri: u64 = 0;
            while ri < reach.len() as u64 {
                if !reach[ri as usize] {
                    eq.exprs[ri as usize].kind = ExprKind::Truth(true);
                    eq.exprs[ri as usize].qualifier = None;
                }
                ri += 1;
            }
            eq.cols.push(ProjCol {
                expr: rhs,
                alias: None,
                is_star: false,
                label: Str::new(),
            });
            eq.projected = eq.exprs.len() as u64;
            let empty_t = TableRef {
                cols: &[],
                rowid_alias: None,
                root: 0,
                without_rowid: false,
                generated: None,
            };
            bind_query(&mut eq, empty_t)?;
            if !*used_nondet && query_exprs_nondet(&eq) {
                *used_nondet = true;
            }
            eq.outer = None;
            eq.outer_extra = Vec::new();
            *retained -= outer_charge;
            outer_charge = 0;
            let mut tmp = Bytes::new();
            let empty_vals: &[Val] = &[];
            let row = RowView {
                table: empty_t,
                payload: b"",
                types: &[],
                offsets: &[],
                values: empty_vals,
                aggs: empty_vals,
                rowid: 0,
                sql: eq.sql,
                wins: None,
                missing: false,
            };
            let ev = eval_expr(&eq, &row, rhs, &mut tmp)?;
            let buf = Buf {
                row: b"",
                lits: &eq.lits,
                agg: &tmp,
            };
            fts_intern_val(ev, buf, false, queries, lit_cache, retained, limit)
        })();
        *retained -= outer_charge;
        result
    }
}

pub fn fts_collect_and_matches(
    q: &mut Query,
    s: &Schema,
    fts_srcs: &[(u64, u64)],
    src_cols: &[Option<FtsSrcCols>],
    owner_src: Option<u64>,
    describe: bool,
    e: ExprId,
    depth: u32,
    plans: &mut Vec<FtsSourcePlan>,
    queries: &mut Vec<Vec<u8>>,
    lit_cache: &mut Vec<(u32, u32, u64)>,
    retained: &mut u64,
    limit: u64,
    used_nondet: &mut bool,
) -> Result<(), Error> {
    if depth >= MAX_EXPR_DEPTH || e.raw as u64 >= q.exprs.len() as u64 {
        return Ok(());
    }
    let node = q.exprs[e.raw as usize];
    match node.kind {
        ExprKind::And(a, b) => {
            fts_collect_and_matches(
                q,
                s,
                fts_srcs,
                src_cols,
                owner_src,
                describe,
                a,
                depth + 1,
                plans,
                queries,
                lit_cache,
                retained,
                limit,
                used_nondet,
            )?;
            fts_collect_and_matches(
                q,
                s,
                fts_srcs,
                src_cols,
                owner_src,
                describe,
                b,
                depth + 1,
                plans,
                queries,
                lit_cache,
                retained,
                limit,
                used_nondet,
            )?;
            Ok(())
        }
        ExprKind::Alias(inner) => {
            fts_collect_and_matches(
                q,
                s,
                fts_srcs,
                src_cols,
                owner_src,
                describe,
                inner,
                depth + 1,
                plans,
                queries,
                lit_cache,
                retained,
                limit,
                used_nondet,
            )?;
            Ok(())
        }
        ExprKind::Call(c) => {
            if !matches!(c.func, Scalar::Core(CoreFn::FtsMatch)) || c.count != 2 {
                return Ok(());
            }
            let lhs = q.args[c.first as u64 as usize];
            let rhs = q.args[(c.first as u64 + 1) as usize];
            let lnode = q.exprs[lhs.raw as usize];
            let ExprKind::Name(span) = lnode.kind else {
                return Ok(());
            };
            let name = span_str(&q.lits, span);
            let qual = match lnode.qualifier {
                Some(qs) => Some(span_str(&q.lits, qs)),
                None => None,
            };
            // Resolve against all visible sources first (including earlier ON-clause
            // sources, CTEs, derived tables, and views) before applying placement rules.
            let vis_end = match owner_src {
                Some(osi) => osi + 1,
                None => q.sources.len() as u64,
            };
            let target_scope = if lnode.in_main {
                FtsTargetScope::MainOnly
            } else {
                FtsTargetScope::Any
            };
            let Some((chosen, hit_col)) = fts_resolve_target(
                q,
                s,
                fts_srcs,
                src_cols,
                vis_end,
                &name,
                &qual,
                target_scope,
            )?
            else {
                return Ok(());
            };
            let chosen_si = fts_srcs[chosen as usize].0;
            if let Some(want_si) = owner_src
                && chosen_si != want_si
            {
                return Ok(());
            }
            let mut used_outer = false;
            let mut min_non_trig = u32::MAX;
            let mut min_outer_depth = u32::MAX;
            let mut orefs: Vec<(u32, u32)> = Vec::new();
            let mut otrack: Vec<OuterTrackSite> = Vec::new();
            if describe {
                if fts_expr_has_bad_rhs(
                    q,
                    src_cols,
                    rhs,
                    0,
                    &mut used_outer,
                    &mut min_non_trig,
                    &mut min_outer_depth,
                    &mut orefs,
                    &mut otrack,
                )? {
                    return Err(Error::Unsupported);
                }
            } else {
                let qidx = fts_eval_rhs(
                    q,
                    src_cols,
                    rhs,
                    &mut used_outer,
                    &mut min_non_trig,
                    &mut min_outer_depth,
                    &mut orefs,
                    &mut otrack,
                    queries,
                    lit_cache,
                    retained,
                    limit,
                    used_nondet,
                )?;
                let mut dup_idx: Option<u64> = None;
                for ci in 0..plans[chosen as usize].constraints.len() as u64 {
                    let existing = plans[chosen as usize].constraints[ci as usize];
                    let same_col = match (existing.col_filter, hit_col) {
                        (None, None) => true,
                        (Some(a), Some(b)) => a == b,
                        _ => false,
                    };
                    if same_col && existing.query_idx == qidx {
                        dup_idx = Some(ci);
                        break;
                    }
                }
                match dup_idx {
                    Some(ci) => {
                        let prev = plans[chosen as usize].constraints[ci as usize].repeats;
                        if prev == u64::MAX {
                            return Err(Error::ResourceLimit);
                        }
                        plans[chosen as usize].constraints[ci as usize].repeats = prev + 1;
                    }
                    None => plans[chosen as usize].constraints.push(FtsConstraint {
                        col_filter: hit_col,
                        query_idx: qidx,
                        repeats: 1,
                    }),
                }
            }
            if used_outer {
                q.uses_outer = true;
                if min_non_trig < q.min_non_trig_depth {
                    q.min_non_trig_depth = min_non_trig;
                }
                if min_outer_depth < q.min_outer_depth {
                    q.min_outer_depth = min_outer_depth;
                }
                for &r in orefs.iter() {
                    q.outer_refs.push(r);
                }
                for &ot in otrack.iter() {
                    q.outer_track.push(ot);
                }
            }
            fts_neutralize_expr(q, lhs, 0);
            fts_neutralize_expr(q, rhs, 0);
            if owner_src.is_none() && matches!(q.sources[chosen_si as usize].join, JoinKind::Left) {
                let qlabel = match &q.sources[chosen_si as usize].alias {
                    Some(a) => a.to_text(),
                    None => q.sources[chosen_si as usize].name.to_text(),
                };
                let qoff = q.lits.len() as u64 as u32;
                q.lits.extend_from_slice(qlabel.as_bytes());
                let qspan = StrSpan {
                    off: qoff,
                    len: qlabel.len() as u64 as u32,
                };
                let roff = q.lits.len() as u64 as u32;
                q.lits.extend_from_slice(b"rowid");
                let rspan = StrSpan { off: roff, len: 5 };
                q.exprs[lhs.raw as usize].kind = ExprKind::Name(rspan);
                q.exprs[lhs.raw as usize].qualifier = Some(qspan);
                q.exprs[lhs.raw as usize].in_main = true;
                q.exprs[e.raw as usize].kind = ExprKind::IsNull(BoolArg {
                    operand: lhs,
                    negated: true,
                });
                q.exprs[e.raw as usize].qualifier = None;
                Ok(())
            } else {
                q.exprs[e.raw as usize].kind = ExprKind::Truth(true);
                q.exprs[e.raw as usize].qualifier = None;
                Ok(())
            }
        }
        _ => Ok(()),
    }
}
