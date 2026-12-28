use crate::*;

// ORM-facing PRAGMA schema introspection. Reports follow SQLite's column
// order, filtering and index ordering, including implicit WITHOUT ROWID keys.
pub fn coll_text(c: Collation) -> Str {
    match c {
        Collation::NoCase => Str::lit("NOCASE"),
        Collation::RTrim => Str::lit("RTRIM"),
        _ => Str::lit("BINARY"),
    }
}

pub fn index_where_sql(sql: &str) -> bool {
    if sql.is_empty() {
        return false;
    }
    let b = sql.as_bytes();
    let open: u64 = match find_open_paren(b, 0) {
        Some(v) => v,
        None => return false,
    };
    let close = find_close_paren(b, open);
    if close >= b.len() as u64 {
        return false;
    }
    let after = lex_at(b, close + 1);
    tok_is(b, after, "WHERE")
}

pub fn strip_outer_parens(s: &str) -> Str {
    let t = s.trim_ascii();
    let b = t.as_bytes();
    if b.len() < 2 || b[0] != b'(' || b[b.len() - 1] != b')' {
        return t.to_text();
    }
    if find_close_paren(b, 0) != b.len() as u64 - 1 {
        return t.to_text();
    }
    let inner = &t[1..(t.len() as u64 - 1) as usize];
    inner.trim_ascii().to_text()
}

pub fn fallback_default(c: &ColSpec) -> OwnedVal {
    match &c.dflt {
        Dflt::None => OwnedVal::Null,
        Dflt::Null => ss_text("NULL"),
        Dflt::Text(s) => ss_text(&heme_rt::text(&[
            &"'",
            &heme_rt::text::replace(s, "'", "''"),
            &"'",
        ])),
        Dflt::Blob(hex) => ss_text(&heme_rt::text(&[&"x'", &hex, &"'"])),
        Dflt::CurrentDate => ss_text("CURRENT_DATE"),
        Dflt::CurrentTime => ss_text("CURRENT_TIME"),
        Dflt::CurrentTimestamp => ss_text("CURRENT_TIMESTAMP"),
        Dflt::Int(n) => {
            let mut b = Bytes::with_capacity(24);
            push_i64_text(&mut b, *n);
            ss_text(&bytes_to_str(&b).unwrap_or_default())
        }
        Dflt::Real(f) => {
            let mut b = Bytes::with_capacity(32);
            fmt_real(*f, &mut b);
            ss_text(&bytes_to_str(&b).unwrap_or_default())
        }
        Dflt::Expr(e) => ss_text(e),
        Dflt::Unsupported => OwnedVal::Null,
    }
}

pub fn default_value(c: &ColSpec) -> OwnedVal {
    if matches!(c.dflt, Dflt::None) {
        return OwnedVal::Null;
    }
    if let Some(text) = &c.dflt_text {
        return ss_text(&strip_outer_parens(text));
    }
    fallback_default(c)
}

pub fn table_def_for_with_key(t: &Table, hash_key: SipKey) -> Option<WriteDef> {
    write_table_with_key_mode(&t.sql, hash_key, DefaultExprMode::DeferUnsupported).ok()
}

pub fn table_pk_ord(t: &Table, def: &Option<WriteDef>, ci: u64) -> i64 {
    if let Some(d) = def {
        let w = d;
        if let Some(a) = w.table.rowid_alias {
            return if a as u64 == ci { 1 } else { 0 };
        }
        for i in 0..w.primary.len() as u64 {
            if w.primary[i as usize].column as u64 == ci {
                return (i + 1) as i64;
            }
        }
        return 0;
    }
    if let Some(a) = t.rowid_alias {
        return if a as u64 == ci { 1 } else { 0 };
    }
    if let Some(k) = &t.cluster {
        for i in 0..k.terms.len() as u64 {
            if k.terms[i as usize].column as u64 == ci {
                return (i + 1) as i64;
            }
        }
    }
    0
}

pub fn table_notnull(t: &Table, def: &Option<WriteDef>, ci: u64) -> bool {
    if let Some(d) = def
        && ci < d.required.len() as u64
    {
        return d.required[ci as usize];
    }
    let c = &t.cols[ci as usize];
    if c.not_null {
        return true;
    }
    if c.pk && t.without_rowid {
        return true;
    }
    false
}

pub fn table_hidden(c: &ColSpec) -> i64 {
    if c.generated_virtual {
        return 2;
    }
    if c.generated {
        return 3;
    }
    0
}

pub fn view_type_overrides(cat: &Catalog, view: &CommonTable, count: u64) -> Vec<Str> {
    if count == 0 {
        return Vec::new();
    }
    let q = match parse_select(&view.sql) {
        Ok(v) => v,
        Err(Error::Io) => return Vec::new(),
        Err(Error::Truncated) => return Vec::new(),
        Err(Error::Corrupt) => return Vec::new(),
        Err(Error::InvalidHeader) => return Vec::new(),
        Err(Error::Unsupported) => return Vec::new(),
        Err(Error::Sql(..)) => return Vec::new(),
        Err(Error::NotFound) => return Vec::new(),
        Err(Error::Usage) => return Vec::new(),
        Err(Error::Ambiguous) => return Vec::new(),
        Err(Error::IntegerOverflow) => return Vec::new(),
        Err(Error::ResourceLimit) => return Vec::new(),
        Err(Error::Full) => return Vec::new(),
        Err(Error::BrokenPipe) => return Vec::new(),
        Err(Error::Busy) => return Vec::new(),
        Err(Error::Constraint) => return Vec::new(),
        Err(Error::Mismatch) => return Vec::new(),
        Err(Error::Transaction) => return Vec::new(),
    };
    if !q.arms.is_empty() || q.sources.len() != 1 {
        return Vec::new();
    }
    let src = &q.sources[0];
    if !src.sql.is_empty() || !matches!(src.tvf_kind, TvfKind::None) {
        return Vec::new();
    }
    let Some(ti) = cat.schema.table_index(&src.name) else {
        return Vec::new();
    };
    let tcols = &cat.schema.tables[ti as usize].cols;
    let mut out = Vec::with_capacity(count as usize);
    for col in q.cols.iter() {
        if out.len() as u64 >= count {
            break;
        }
        let node = q.exprs[col.expr.raw as usize];
        if col.is_star || matches!(node.kind, ExprKind::Star) {
            if let Some(qspan) = node.qualifier
                && !qualifier_matches(src, &span_str(&q.lits, qspan))
            {
                return out;
            }
            for tc in tcols.iter() {
                if matches!(tc.visibility, Visibility::Rowid) {
                    continue;
                }
                out.push(tc.decl.to_text());
                if out.len() as u64 >= count {
                    break;
                }
            }
        } else {
            let mut decl = Str::new();
            if let ExprKind::Name(span) = node.kind {
                let qok = match node.qualifier {
                    Some(qspan) => qualifier_matches(src, &span_str(&q.lits, qspan)),
                    None => true,
                };
                if qok
                    && let Some(ci) =
                        cat.schema.tables[ti as usize].col_index(&span_str(&q.lits, span))
                {
                    decl = tcols[ci as usize].decl.to_text();
                }
            }
            out.push(decl);
        }
    }
    out
}

pub fn intro_view_info(
    p: &mut Pager,
    cat: &Catalog,
    view: &CommonTable,
    xinfo: bool,
    r: &mut Relation,
) -> Result<(), Error> {
    let q = parse_select(&heme_rt::text(&[
        &"SELECT * FROM ",
        &quoted_name(&view.name),
    ]))?;
    let mut fragments: Vec<ReadFragment> = Vec::new();
    let cols = describe_read(p, &cat.schema, &q, &[], &mut fragments)?;
    let overrides = view_type_overrides(cat, view, cols.len() as u64);
    for i in 0..cols.len() as u64 {
        let c = &cols[i as usize];
        let decl = if i < overrides.len() as u64 {
            overrides[i as usize].clone()
        } else {
            Str::new()
        };
        let mut vals: Vec<OwnedVal> = vec![
            OwnedVal::Int(i as i64),
            ss_text(&c.name),
            ss_text(&decl),
            OwnedVal::Int(0),
            OwnedVal::Null,
            OwnedVal::Int(0),
        ];
        if xinfo {
            vals.push(OwnedVal::Int(0));
        }
        report_row(r, vals)?;
    }
    Ok(())
}

pub fn intro_table_info(
    p: &mut Pager,
    cat: &Catalog,
    name: &str,
    xinfo: bool,
    r: &mut Relation,
) -> Result<(), Error> {
    if let Some(ti) = cat.schema.table_index(name) {
        let t = &cat.schema.tables[ti as usize];
        let def = table_def_for_with_key(t, cat.schema.hash_key);
        let mut cid = 0u64;
        for i in 0..t.cols.len() as u64 {
            let c = &t.cols[i as usize];
            if c.generated && !xinfo {
                continue;
            }
            let notnull: i64 = if table_notnull(t, &def, i) { 1 } else { 0 };
            let mut vals: Vec<OwnedVal> = vec![
                OwnedVal::Int(cid as i64),
                ss_text(&c.name),
                ss_text(&c.decl),
                OwnedVal::Int(notnull),
                default_value(c),
                OwnedVal::Int(table_pk_ord(t, &def, i)),
            ];
            if xinfo {
                vals.push(OwnedVal::Int(table_hidden(c)));
            }
            report_row(r, vals)?;
            cid += 1;
        }
        return Ok(());
    }
    if name_eq(name, "sqlite_schema") || name_eq(name, "sqlite_master") {
        let cols = schema_columns();
        for i in 0..cols.len() as u64 {
            let c = &cols[i as usize];
            let mut vals: Vec<OwnedVal> = vec![
                OwnedVal::Int(i as i64),
                ss_text(&c.name),
                ss_text(&c.decl),
                OwnedVal::Int(0),
                OwnedVal::Null,
                OwnedVal::Int(0),
            ];
            if xinfo {
                vals.push(OwnedVal::Int(0));
            }
            report_row(r, vals)?;
        }
        return Ok(());
    }
    if let Some(fi) = cat.schema.fts_index(name) {
        let ft = &cat.schema.fts[fi as usize];
        let mut cid = 0u64;
        for cname in ft.cols.iter() {
            let mut vals: Vec<OwnedVal> = vec![
                OwnedVal::Int(cid as i64),
                ss_text(cname),
                ss_text(""),
                OwnedVal::Int(0),
                OwnedVal::Null,
                OwnedVal::Int(0),
            ];
            if xinfo {
                vals.push(OwnedVal::Int(0));
            }
            report_row(r, vals)?;
            cid += 1;
        }
        if xinfo {
            report_row(
                r,
                vec![
                    OwnedVal::Int(cid as i64),
                    ss_text(&ft.name),
                    ss_text("BLOB"),
                    OwnedVal::Int(0),
                    OwnedVal::Null,
                    OwnedVal::Int(0),
                    OwnedVal::Int(1),
                ],
            )?;
            report_row(
                r,
                vec![
                    OwnedVal::Int((cid + 1) as i64),
                    ss_text("rank"),
                    ss_text(""),
                    OwnedVal::Int(0),
                    OwnedVal::Null,
                    OwnedVal::Int(0),
                    OwnedVal::Int(1),
                ],
            )?;
        }
        return Ok(());
    }
    let Some(vi) = cat.schema.view_index(name) else {
        return Ok(());
    };
    intro_view_info(p, cat, &cat.schema.views[vi as usize], xinfo, r)
}

#[derive(Clone, Copy, Debug)]
pub struct IndexTermInfo {
    pub cid: i64,
    pub desc: bool,
    pub coll: Collation,
}

pub fn simple_index_term(
    t: &Table,
    b: &[u8],
    item: (u64, u64),
) -> Result<Option<IndexTermInfo>, Error> {
    let mut kd = Ddl { b, at: item.0 };
    let tok = kd.peek();
    if !index_column_token(b, tok) || tok_after(tok) > item.1 {
        return Ok(None);
    }
    let Some(ci) = t.col_index(&span_text(b, tok)) else {
        return Ok(None);
    };
    kd.take();
    let mut coll = t.cols[ci as usize].coll;
    if kd.is_word("COLLATE") {
        kd.take();
        let n = kd.take_name()?;
        let c = collation(&span_text(b, n));
        if matches!(c, Collation::Unknown) {
            return Ok(None);
        }
        coll = c;
    }
    let mut desc = false;
    if kd.is_word("DESC") {
        kd.take();
        desc = true;
    } else if kd.is_word("ASC") {
        kd.take();
    }
    let rest = kd.peek();
    if rest.kind != TK_END && rest.off < item.1 {
        return Ok(None);
    }
    Ok(Some(IndexTermInfo {
        cid: ci as i64,
        desc,
        coll,
    }))
}

pub fn sql_index_terms(t: &Table, sql: &str) -> Result<Vec<IndexTermInfo>, Error> {
    let mut out: Vec<IndexTermInfo> = Vec::new();
    let b = sql.as_bytes();
    let open: u64 = match find_open_paren(b, 0) {
        Some(v) => v,
        None => return Ok(out),
    };
    let close = find_close_paren(b, open);
    if close >= b.len() as u64 {
        return Ok(out);
    }
    for &item in split_items(b, open + 1, close).iter() {
        let parsed = simple_index_term(t, b, item)?;
        if let Some(term) = parsed {
            out.push(term);
            continue;
        }
        let mut desc = false;
        let mut at = item.0;
        while at < item.1 {
            let tok = lex_at(b, at);
            if tok_is(b, tok, "DESC") {
                desc = true;
            }
            at = tok_after(tok);
        }
        out.push(IndexTermInfo {
            cid: -2,
            desc,
            coll: Collation::Binary,
        });
    }
    Ok(out)
}

pub fn layout_terms(_t: &Table, keys: &[IndexKey]) -> Vec<IndexTermInfo> {
    let mut out: Vec<IndexTermInfo> = Vec::new();
    for &k in keys.iter() {
        out.push(IndexTermInfo {
            cid: k.column as i64,
            desc: k.desc,
            coll: k.coll,
        });
    }
    out
}

pub fn auto_declared_count(cat: &Catalog, t: &Table, ix: &DbIndex) -> u64 {
    let def = table_def_for_with_key(t, cat.schema.hash_key);
    if let Some(d) = &def {
        for auto in d.autos.iter() {
            if name_eq(&auto.name, &ix.name) {
                return auto.layout.keys.len() as u64;
            }
        }
    }
    ix.layout.keys.len() as u64
}

/// Terms for PRAGMA index_xinfo / index_info in storage key order.
/// Returns (terms, key flags, is without rowid, owning table slot).
pub fn intro_index_terms(
    cat: &Catalog,
    name: &str,
) -> Result<(Vec<IndexTermInfo>, Vec<bool>, bool, Option<u64>), Error> {
    let mut keys: Vec<IndexTermInfo> = Vec::new();
    let mut flags: Vec<bool> = Vec::new();
    for i in 0..cat.schema.tables.len() as u64 {
        let t = &cat.schema.tables[i as usize];
        for j in 0..cat.schema.indexes.len() as u64 {
            let ix = &cat.schema.indexes[j as usize];
            if !name_eq(&ix.name, name) || !name_eq(&ix.table, &t.name) {
                continue;
            }
            let declared = if !ix.sql.is_empty() {
                sql_index_terms(t, &ix.sql)?
            } else {
                let layout = layout_terms(t, &ix.layout.keys);
                let n = auto_declared_count(cat, t, ix);
                if n < layout.len() as u64 {
                    let mut cut: Vec<IndexTermInfo> = Vec::new();
                    for k in 0..n {
                        cut.push(layout[k as usize]);
                    }
                    cut
                } else {
                    layout
                }
            };
            if t.without_rowid {
                let full = if !ix.sql.is_empty() {
                    if !ix.layout.keys.is_empty() {
                        layout_terms(t, &ix.layout.keys)
                    } else {
                        declared.clone()
                    }
                } else {
                    layout_terms(t, &ix.layout.keys)
                };
                for &k in full.iter() {
                    keys.push(k);
                    flags.push(keys.len() as u64 - 1 < declared.len() as u64);
                }
            } else {
                for &k in declared.iter() {
                    keys.push(k);
                    flags.push(true);
                }
            }
            return Ok((keys, flags, t.without_rowid, Some(i)));
        }
    }
    // WITHOUT ROWID primary key is not a sqlite_schema index row.
    for i in 0..cat.schema.tables.len() as u64 {
        let t = &cat.schema.tables[i as usize];
        if !t.without_rowid {
            continue;
        }
        let def = table_def_for_with_key(t, cat.schema.hash_key);
        let Some(w) = &def else {
            continue;
        };
        let Some(n) = w.primary_index else {
            continue;
        };
        if !name_eq(name, &ddl_auto_name(&t.name, n)) {
            continue;
        }
        for &k in w.primary.iter() {
            keys.push(IndexTermInfo {
                cid: k.column as i64,
                desc: k.desc,
                coll: k.coll,
            });
            flags.push(true);
        }
        for ci in 0..t.cols.len() as u64 {
            let c = &t.cols[ci as usize];
            if c.generated_virtual {
                continue;
            }
            let already = 'find_1: {
                for &k in w.primary.iter() {
                    if k.column as u64 == ci {
                        break 'find_1 true;
                    }
                }
                false
            };
            if already {
                continue;
            }
            keys.push(IndexTermInfo {
                cid: ci as i64,
                desc: false,
                coll: c.coll,
            });
            flags.push(false);
        }
        return Ok((keys, flags, true, Some(i)));
    }
    Ok((keys, flags, false, None))
}

pub fn aux_rowid_term() -> IndexTermInfo {
    IndexTermInfo {
        cid: -1,
        desc: false,
        coll: Collation::Binary,
    }
}

pub fn intro_index_rows(
    cat: &Catalog,
    name: &str,
    xinfo: bool,
    r: &mut Relation,
) -> Result<(), Error> {
    let (terms, flags, without, owner) = intro_index_terms(cat, name)?;
    if terms.is_empty() {
        return Ok(());
    }
    let mut all = terms;
    let mut all_flags = flags;
    if !without {
        all.push(aux_rowid_term());
        all_flags.push(false);
    }
    let mut seq = 0u64;
    for i in 0..all.len() as u64 {
        if !xinfo && !all_flags[i as usize] {
            continue;
        }
        let term = all[i as usize];
        let name_val = if term.cid >= 0
            && let Some(oi) = owner
        {
            let t = &cat.schema.tables[oi as usize];
            if (term.cid as u64) < t.cols.len() as u64 {
                ss_text(&t.cols[term.cid as u64 as usize].name)
            } else {
                OwnedVal::Null
            }
        } else {
            OwnedVal::Null
        };
        if xinfo {
            report_row(
                r,
                vec![
                    OwnedVal::Int(seq as i64),
                    OwnedVal::Int(term.cid),
                    name_val,
                    OwnedVal::Int(if term.desc { 1 } else { 0 }),
                    ss_text(&coll_text(term.coll)),
                    OwnedVal::Int(if all_flags[i as usize] { 1 } else { 0 }),
                ],
            )?;
        } else {
            report_row(
                r,
                vec![OwnedVal::Int(seq as i64), OwnedVal::Int(term.cid), name_val],
            )?;
        }
        seq += 1;
    }
    Ok(())
}

pub fn auto_index_ordinal(table_name: &str, index_name: &str) -> Option<u64> {
    let prefix = heme_rt::text(&[&"sqlite_autoindex_", &table_name, &"_"]);
    if index_name.len() <= prefix.len() || !admit_prefix(index_name, &prefix) {
        return None;
    }
    let rest = &index_name[prefix.len()..index_name.len()];
    let mut n: u64 = 0;
    let mut i: u64 = 0;
    while i < rest.len() as u64 {
        let c = rest.as_bytes()[i as usize];
        if !is_digit(c) {
            return None;
        }
        let d = (c - b'0') as u64;
        if n > (u64::MAX - d) / 10 {
            return None;
        }
        n = n * 10 + d;
        i += 1;
    }
    Some(n)
}

pub fn intro_index_list(cat: &Catalog, name: &str, r: &mut Relation) -> Result<(), Error> {
    let Some(ti) = cat.schema.table_index(name) else {
        return Ok(());
    };
    let t = &cat.schema.tables[ti as usize];
    let def = table_def_for_with_key(t, cat.schema.hash_key);
    let primary_n = if let Some(d) = &def {
        d.primary_index
    } else {
        None
    };
    let mut seq = 0u64;
    let mut pk_emitted = false;
    let count = cat.schema.indexes.len() as u64;
    let mut at = count;
    while at > 0 {
        at -= 1;
        let ix = &cat.schema.indexes[at as usize];
        if !name_eq(&ix.table, &t.name) {
            continue;
        }
        if t.without_rowid
            && ix.sql.is_empty()
            && !pk_emitted
            && let Some(pn) = primary_n
        {
            let ord = auto_index_ordinal(&t.name, &ix.name).unwrap_or(0);
            if pn > ord {
                let synthetic_name = ddl_auto_name(&t.name, pn);
                report_row(
                    r,
                    vec![
                        OwnedVal::Int(seq as i64),
                        ss_text(&synthetic_name),
                        OwnedVal::Int(1),
                        ss_text("pk"),
                        OwnedVal::Int(0),
                    ],
                )?;
                seq += 1;
                pk_emitted = true;
            }
        }
        let origin = if !ix.sql.is_empty() {
            Str::lit("c")
        } else if let Some(n) = primary_n
            && name_eq(&ix.name, &ddl_auto_name(&t.name, n))
        {
            Str::lit("pk")
        } else {
            Str::lit("u")
        };
        push_index_list_row(r, seq, ix, &origin)?;
        seq += 1;
    }
    if t.without_rowid
        && !pk_emitted
        && let Some(n) = primary_n
    {
        let synthetic_name = ddl_auto_name(&t.name, n);
        report_row(
            r,
            vec![
                OwnedVal::Int(seq as i64),
                ss_text(&synthetic_name),
                OwnedVal::Int(1),
                ss_text("pk"),
                OwnedVal::Int(0),
            ],
        )?;
    };
    Ok(())
}

pub fn push_index_list_row(
    r: &mut Relation,
    seq: u64,
    ix: &DbIndex,
    origin: &str,
) -> Result<(), Error> {
    report_row(
        r,
        vec![
            OwnedVal::Int(seq as i64),
            ss_text(&ix.name),
            OwnedVal::Int(if ix.unique { 1 } else { 0 }),
            ss_text(origin),
            OwnedVal::Int(if index_where_sql(&ix.sql) { 1 } else { 0 }),
        ],
    )
}

pub fn main_file_path(p: &Pager) -> Str {
    if p.files.path.is_empty() || name_eq(&p.files.path, ":memory:") || is_virtual(p) {
        return Str::new();
    }
    p.files.path.to_text()
}

pub fn introspection_report(
    s: &mut Session,
    op: &PragmaOp,
    labels: bool,
    out: &mut Output,
) -> Result<(), Error> {
    fresh_catalog(s)?;
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    let mut r = relation();
    match op {
        PragmaOp::TableInfo(name) => {
            if let Some(n) = name {
                intro_table_info(&mut s.pager, cat, n, false, &mut r)?;
            }
        }
        PragmaOp::TableXInfo(name) => {
            if let Some(n) = name {
                intro_table_info(&mut s.pager, cat, n, true, &mut r)?;
            }
        }
        PragmaOp::IndexList(name) => {
            if let Some(n) = name {
                intro_index_list(cat, n, &mut r)?;
            }
        }
        PragmaOp::IndexInfo(name) => {
            if let Some(n) = name {
                intro_index_rows(cat, n, false, &mut r)?;
            }
        }
        PragmaOp::IndexXInfo(name) => {
            if let Some(n) = name {
                intro_index_rows(cat, n, true, &mut r)?;
            }
        }
        PragmaOp::DatabaseList => {
            report_row(
                &mut r,
                vec![
                    OwnedVal::Int(0),
                    ss_text("main"),
                    ss_text(&main_file_path(&s.pager)),
                ],
            )?;
        }
        PragmaOp::IntegrityCheck => {
            let mut tw = tree_work();
            let mut clean = true;
            let mut a = Admission {
                claims: Claims { count: 0 },
            };
            let run = 'try_2: {
                if !matches!(current_head(&s.pager).extent, Extent::Virtual)
                    && page_count(&s.pager) > 0
                    && (match proof_walk_live(&mut s.pager, &mut a, &schema_tree()) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
                    .is_none()
                {
                    clean = false;
                    match report_row(&mut r, vec![ss_text("corruption in table sqlite_schema")]) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
                for ti in 0..cat.schema.tables.len() as u64 {
                    let tid = TableId { raw: ti as u32 };
                    let t = &cat.schema.tables[ti as usize];
                    if t.without_rowid {
                        let Some(cluster) = &t.cluster else {
                            break 'try_2 Err(Error::Unsupported);
                        };
                        if !cluster.ordered || cluster.terms.is_empty() {
                            break 'try_2 Err(Error::Unsupported);
                        }
                        for &k in cluster.terms.iter() {
                            if matches!(k.coll, Collation::Unknown) {
                                break 'try_2 Err(Error::Unsupported);
                            }
                        }
                    }
                    let primary = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
                    if (match proof_walk_live(&mut s.pager, &mut a, primary) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    })
                    .is_none()
                    {
                        clean = false;
                        match report_row(
                            &mut r,
                            vec![ss_text(&heme_rt::text(&[&"corruption in table ", &t.name]))],
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        continue;
                    }
                    for &tree in cat.tables[ti as usize].secondaries.iter() {
                        let spec = &cat.trees[tree.raw as usize];
                        let TreeKind::Secondary(ix) = spec.kind else {
                            break 'try_2 Err(Error::Corrupt);
                        };
                        let ix_def = &cat.schema.indexes[ix.raw as usize];
                        if ix_def.layout.keys.is_empty()
                            || ix_def.layout.keys.len() as u64 != ix_def.layout.arity
                        {
                            break 'try_2 Err(Error::Unsupported);
                        }
                        for &k in ix_def.layout.keys.iter() {
                            if matches!(k.coll, Collation::Unknown) {
                                break 'try_2 Err(Error::Unsupported);
                            }
                        }
                        let ix_name = &ix_def.name;
                        let Some(ix_entries) = (match proof_walk_live(&mut s.pager, &mut a, spec) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }) else {
                            clean = false;
                            match report_row(
                                &mut r,
                                vec![ss_text(&heme_rt::text(&[
                                    &"corruption in index ",
                                    &ix_name,
                                ]))],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            };
                            continue;
                        };
                        let ok = match 'try_3: {
                            match mu_certify_verified(
                                &mut s.pager,
                                cat,
                                tid,
                                spec,
                                ix_entries,
                                &mut tw,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(true)
                        } {
                            Ok(v) => v,
                            Err(Error::Corrupt) => false,
                            Err(e) => break 'try_2 Err(e),
                        };
                        if !ok {
                            clean = false;
                            match report_row(
                                &mut r,
                                vec![ss_text(&heme_rt::text(&[
                                    &"wrong # of entries in index ",
                                    &ix_name,
                                ]))],
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            };
                        }
                    }
                }
                if clean {
                    match report_row(&mut r, vec![ss_text("ok")]) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }
                }
                Ok(())
            };
            if let Err(fe) = finish_claims(&mut s.pager.work, &mut a.claims) {
                s.pager.phase = Phase::Poisoned;
                if let Err(e) = run {
                    return Err(e);
                }
                return Err(fe);
            }
            if let Err(e) = run {
                return Err(e);
            }
        }
        _ => {}
    }
    if matches!(out.destination, Destination::Typed) {
        let cursor = read_cursor(&s.pager, &cat.schema, empty_query(), r)?;
        s.reading.push(cursor);
        Ok(())
    } else {
        let rows = r.rows;
        for row in rows {
            pragma_output(op, row.vals.clone(), labels && row.ord == 0, out)?;
        }
        Ok(())
    }
}
