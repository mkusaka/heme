pub mod alter;
pub mod alter_rows;
pub mod catalog;
pub mod ddl;
pub mod fk;
pub mod generated;
pub mod introspect;
pub mod name_sites;
pub mod rename;
pub mod views;
pub use alter::*;
pub use alter_rows::*;
pub use catalog::*;
pub use ddl::*;
pub use fk::*;
pub use generated::*;
pub use introspect::*;
pub use name_sites::*;
pub use rename::*;
pub use views::*;

use crate::*;

// The schema: `sqlite_schema` is an ordinary table rooted at page 1, whose rows name
// every table and index. DDL text is parsed here into columns, affinities and the
// `INTEGER PRIMARY KEY` rowid alias.
/// A column's declared `DEFAULT` literal. SQLite stores added columns lazily: a row
/// written before `ALTER TABLE ADD COLUMN` has fewer record fields, and the missing
/// trailing columns read back as this literal, never as NULL.
#[derive(Clone, Debug)]
pub enum Dflt {
    None,
    Null,
    Int(i64),
    Real(f64),
    Text(Str),
    Blob(Str),
    CurrentDate,
    CurrentTime,
    CurrentTimestamp,
    /// A parenthesized default expression (`DEFAULT (unixepoch())`, `DEFAULT (1 + 2)`),
    /// evaluated once per inserted row. Short-row reads still fail `Unsupported`
    /// (SQLite forbids adding non-constant defaults to non-empty tables; constant
    /// expression forms such as `DEFAULT (CAST(...))` on non-empty ALTER are not folded yet).
    Expr(Str),
    /// A default this reader cannot evaluate; reading a short row for the column
    /// fails `Unsupported` instead of inventing a value.
    Unsupported,
}

#[inline]
pub fn dflt_short_unsupported(d: &Dflt) -> bool {
    matches!(d, Dflt::Expr(_) | Dflt::Unsupported)
}

#[inline]
pub fn dflt_is_dynamic(d: &Dflt) -> bool {
    matches!(
        d,
        Dflt::CurrentDate
            | Dflt::CurrentTime
            | Dflt::CurrentTimestamp
            | Dflt::Expr(_)
            | Dflt::Unsupported
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Merged,
    Rowid,
    Hidden,
    MergedHidden,
    Internal,
}

/// One column definition parsed out of `CREATE TABLE`.
#[derive(Clone, Debug)]
pub struct ColSpec {
    pub name: Str,
    pub decl: Str,
    pub affinity: Affinity,
    pub coll: Collation,
    pub has_coll: bool,
    pub source: u32,
    pub visibility: Visibility,
    pub pk: bool,
    pub integer_pk: bool,
    pub not_null: bool,
    /// This column's physical record slot, or -1 for a VIRTUAL generated column,
    /// which is computed on read and never stored.
    pub slot: i64,
    pub dflt: Dflt,
    /// The original default literal text as written, for PRAGMA table_info.
    pub dflt_text: Option<Str>,
    /// True for any generated column; generated_virtual is one of its kinds.
    pub generated: bool,
    /// The expression text inside the generated column's parentheses.
    pub generated_expr: Str,
    pub generated_virtual: bool,
    /// True for an INTEGER PRIMARY KEY AUTOINCREMENT column.
    pub autoincrement: bool,
    /// True for the `value` column of `json_each`/`json_tree` (containers carry JSON subtype when `atom` at +2 is NULL).
    pub is_json_tvf_val: bool,
}

pub fn is_constraint_start(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "PRIMARY")
        || tok_is(b, t, "NOT")
        || tok_is(b, t, "NULL")
        || tok_is(b, t, "UNIQUE")
        || tok_is(b, t, "CHECK")
        || tok_is(b, t, "DEFAULT")
        || tok_is(b, t, "COLLATE")
        || tok_is(b, t, "REFERENCES")
        || tok_is(b, t, "GENERATED")
        || tok_is(b, t, "AS")
        || tok_is(b, t, "CONSTRAINT")
}

pub fn find_open_paren(b: &[u8], from: u64) -> Option<u64> {
    let mut at = from;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if tok_punct(b, t, b'(') {
            return Some(t.off);
        }
        at = tok_after(t);
    }
    None
}

pub fn find_close_paren(b: &[u8], open: u64) -> u64 {
    let mut depth: u64 = 1;
    let mut at: u64 = open + 1;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if tok_punct(b, t, b'(') {
            depth += 1;
        }
        if tok_punct(b, t, b')') {
            depth -= 1;
            if depth == 0 {
                return t.off;
            }
        }
        at = tok_after(t);
    }
    b.len() as u64
}

/// Result of scanning a parenthesized comma-separated list in one lexer pass.
#[derive(Debug)]
pub enum ParenScan {
    /// Matching `)` found at `close` with at most `max_items` top-level item spans.
    Items { close: u64, items: Vec<(u64, u64)> },
    /// Matching `)` found at `close`, exceeding `max_items` top-level items (spans discarded).
    TooMany(u64),
    /// End of input reached before the matching `)`.
    Unclosed,
}

/// Scans a parenthesized list starting at `open` (`'('`) in one lexer pass, retaining at most
/// `max_items` spans so malformed or unclosed comma-dense SQL cannot amplify span allocations.
/// Once `max_items` is exceeded, retained spans are dropped and scanning continues to find `)`.
pub fn split_paren_items(b: &[u8], open: u64, max_items: u64) -> ParenScan {
    let mut items: Vec<(u64, u64)> = Vec::new();
    let mut overflow = max_items == 0;
    let mut depth: u64 = 1;
    let mut at: u64 = open + 1;
    let mut start = at;
    while at < b.len() as u64 {
        let t = lex_at(b, at);
        if t.kind == TK_PUNCT && t.len == 1 {
            let c = b[t.off as usize];
            if c == b'(' {
                depth += 1;
            } else if c == b')' {
                depth -= 1;
                if depth == 0 {
                    if overflow {
                        return ParenScan::TooMany(t.off);
                    }
                    items.push((start, t.off));
                    return ParenScan::Items {
                        close: t.off,
                        items,
                    };
                }
            } else if c == b',' && depth == 1 && !overflow {
                if items.len() as u64 + 1 < max_items {
                    items.push((start, t.off));
                    start = tok_after(t);
                } else {
                    items = Vec::new();
                    overflow = true;
                }
            }
        }
        at = tok_after(t);
    }
    ParenScan::Unclosed
}

/// A comma in a string, identifier, comment or nested expression never splits a slot.
pub fn split_items(b: &[u8], from: u64, to: u64) -> Vec<(u64, u64)> {
    let mut segs: Vec<(u64, u64)> = Vec::new();
    let mut at = from;
    let mut start = from;
    while at < to {
        let t = lex_at(b, at);
        if tok_punct(b, t, b',') {
            segs.push((start, t.off));
            start = tok_after(t);
        }
        at = if tok_punct(b, t, b'(') {
            find_close_paren(b, t.off) + 1
        } else {
            tok_after(t)
        };
    }
    segs.push((start, to));
    segs
}

/// Parses the column list of a CREATE TABLE statement, mapping every declared column
/// to its physical record slot: a VIRTUAL generated column is computed, never stored,
/// so the columns after it live one slot earlier than their declared position.
pub fn parse_create_table(sql: &str) -> Vec<ColSpec> {
    let mut primary: Vec<IndexKey> = Vec::new();
    table_columns(sql, &mut primary)
}

/// Keep the *physical* terms, including a repeated column with another
/// collation. A single slot number per declared column loses this information.
pub fn table_columns(sql: &str, primary: &mut Vec<IndexKey>) -> Vec<ColSpec> {
    table_columns_with_options(sql, primary).0
}

/// Parses a `CREATE TABLE` column list and its trailing options while scanning the outer
/// parenthesized body once for `)` and top-level commas.
pub fn table_columns_with_options(
    sql: &str,
    primary: &mut Vec<IndexKey>,
) -> (Vec<ColSpec>, TableOptions) {
    let empty_opts = TableOptions {
        without_rowid: false,
        strict: false,
    };
    let mut cols: Vec<ColSpec> = Vec::new();
    let b = sql.as_bytes();
    let Some(open) = find_open_paren(b, 0) else {
        return (cols, empty_opts);
    };
    let (close, segs) = match split_paren_items(b, open, 32_767) {
        ParenScan::Items { close, items } => (close, items),
        ParenScan::TooMany(close) => return (Vec::new(), table_options_after(b, close + 1)),
        ParenScan::Unclosed => return (Vec::new(), empty_opts),
    };
    let opts = table_options_after(b, close + 1);
    let mut stored: i64 = 0;
    let mut has_constraint = false;
    let mut si: u64 = 0;
    while si < segs.len() as u64 {
        let start = lex_at(b, segs[si as usize].0);
        if ddl_table_constraint_start(b, start) {
            has_constraint = true;
            si += 1;
            continue;
        }
        let mut desc = false;
        match parse_column_def(b, segs[si as usize].0, segs[si as usize].1, &mut desc) {
            Some(c0) => {
                if c0.pk {
                    if !primary.is_empty() || c0.generated {
                        return (Vec::new(), opts);
                    }
                    primary.push(IndexKey {
                        column: cols.len() as u64 as u32,
                        coll: c0.coll,
                        desc,
                    });
                }
                let mut c = c0;
                if c.generated_virtual {
                    c.slot = -1;
                } else {
                    c.slot = stored;
                    stored += 1;
                }
                cols.push(c);
            }
            None => return (Vec::new(), opts),
        }
        si += 1;
    }
    // A table-level key can reorder the physical record. WITHOUT ROWID
    // stores the declared primary key first, followed by the other stored
    // columns in declaration order. A virtual column occupies no field.
    let keyed = opts.without_rowid;
    if has_constraint {
        for &seg in segs.iter() {
            let Some(names) = table_pk(b, seg.0, seg.1) else {
                continue;
            };
            if !primary.is_empty() || names.is_empty() {
                return (Vec::new(), opts);
            }
            for &part in names.iter() {
                let name = span_text(b, part.field);
                let found = 'find_1: {
                    for i in 0..cols.len() as u64 {
                        if !name_eq(&cols[i as usize].name, &name) {
                            continue;
                        }
                        if cols[i as usize].generated {
                            return (Vec::new(), opts);
                        }
                        let integer = names.len() == 1 && decl_eq_integer(&cols[i as usize].decl);
                        // The single INTEGER alias is converted back to a clustered
                        // index using the column collation, not the PK override.
                        let coll = if integer {
                            cols[i as usize].coll
                        } else {
                            part.coll.unwrap_or(cols[i as usize].coll)
                        };
                        if keyed && matches!(coll, Collation::Unknown) {
                            return (Vec::new(), opts);
                        }
                        let key = IndexKey {
                            column: i as u32,
                            coll,
                            desc: part.desc,
                        };
                        if key_slot(primary, key).is_none() {
                            primary.push(key);
                        }
                        cols[i as usize].pk = true;
                        cols[i as usize].integer_pk = integer;
                        if part.autoincrement {
                            cols[i as usize].autoincrement = true;
                        }
                        break 'find_1 true;
                    }
                    false
                };
                if !found {
                    return (Vec::new(), opts);
                }
            }
        }
    }
    if keyed {
        if primary.is_empty() {
            return (Vec::new(), opts);
        }
        let mut slot: i64 = 0;
        for &key in primary.iter() {
            cols[key.column as usize].integer_pk = false;
            cols[key.column as usize].slot = slot;
            slot += 1;
        }
        for col in cols.iter_mut() {
            if !col.pk && !col.generated_virtual {
                col.slot = slot;
                slot += 1;
            }
        }
    }
    (cols, opts)
}

#[derive(Clone, Copy, Debug)]
pub struct KeyName {
    pub field: Token,
    pub coll: Option<Collation>,
    pub desc: bool,
    pub autoincrement: bool,
}

/// PRIMARY KEY and UNIQUE allow redundant parentheses around a column
/// (including its COLLATE). Not a general expression: consume the entire
/// term. ASC/DESC must be outermost. Never treat an expression as an alias.
pub fn plain_key(b: &[u8], item: (u64, u64), allow_auto: bool) -> Result<KeyName, Error> {
    let mut d = Ddl { b, at: item.0 };
    let mut depth = 0u64;
    while d.punct(b'(') {
        d.take();
        depth += 1;
    }
    let field = d.peek();
    if (!is_ident_token(field) && field.kind != TK_STR) || tok_after(field) > item.1 {
        return Err(Error::Unsupported);
    }
    let _ = d.take_name()?;
    if field.kind == TK_IDENT {
        stored_reference(b, field, false)?;
    }
    let mut coll: Option<Collation> = None;
    loop {
        if d.accept("COLLATE") {
            let token = d.take_name()?;
            if tok_after(token) > item.1 {
                return Err(Error::Unsupported);
            }
            let c = collation(&span_text(b, token));
            if matches!(c, Collation::Unknown) {
                return Err(Error::Unsupported);
            }
            coll = Some(c);
        } else if depth > 0 && d.punct(b')') && d.peek().off < item.1 {
            d.take();
            depth -= 1;
        } else {
            break;
        }
    }
    if depth != 0 {
        return Err(Error::Unsupported);
    }
    let desc = d.accept("DESC");
    if !desc {
        let _ = d.accept("ASC");
    }
    let autoincrement = allow_auto && d.accept("AUTOINCREMENT");
    if autoincrement && desc {
        return Err(Error::Sql(d.peek().off));
    }
    if !allow_auto && d.is_word("AUTOINCREMENT") {
        return Err(Error::Sql(d.peek().off));
    }
    if d.peek().off < item.1 {
        return Err(Error::Unsupported);
    }
    Ok(KeyName {
        field,
        coll,
        desc,
        autoincrement,
    })
}

/// Distinguish an absent constraint from one whose layout we cannot map.
pub fn table_pk(b: &[u8], from: u64, to: u64) -> Option<Vec<KeyName>> {
    let mut t = lex_at(b, from);
    if tok_is(b, t, "CONSTRAINT") {
        let name = lex_at(b, tok_after(t));
        t = lex_at(b, tok_after(name));
    }
    if !tok_is(b, t, "PRIMARY") || tok_after(t) > to {
        return None;
    }
    let key = lex_at(b, tok_after(t));
    if !tok_is(b, key, "KEY") {
        return Some(Vec::new());
    }
    let open = lex_at(b, tok_after(key));
    if !tok_punct(b, open, b'(') {
        return Some(Vec::new());
    }
    let items = match split_paren_items(b, open.off, 32_767) {
        ParenScan::Items { close, items } => {
            if close >= to {
                return Some(Vec::new());
            }
            items
        }
        ParenScan::TooMany(close) => {
            if close >= to {
                return Some(Vec::new());
            }
            split_items(b, open.off + 1, close)
        }
        ParenScan::Unclosed => return Some(Vec::new()),
    };
    let mut names: Vec<KeyName> = Vec::new();
    for &item in items.iter() {
        let Ok(part) = plain_key(b, item, true) else {
            return Some(Vec::new());
        };
        names.push(part);
    }
    Some(names)
}

/// A column consumes a physical slot unless its generated expression is VIRTUAL.
/// A syntax error is not a table constraint: the entire layout becomes ineligible.
pub fn parse_column_def(b: &[u8], from: u64, to: u64, desc: &mut bool) -> Option<ColSpec> {
    let first = lex_at(b, from);
    if (!is_ident_token(first) && first.kind != TK_STR) || tok_after(first) > to {
        return None;
    }
    let name = span_text(b, first);
    let mut decl = Str::new();
    let mut in_decl = true;
    let mut pk = false;
    let mut generated = false;
    let mut generated_virtual = false;
    let mut generated_expr = Str::new();
    let mut autoincrement = false;
    let mut not_null = false;
    let mut dflt: Dflt = Dflt::None;
    let mut dflt_text: Option<Str> = None;
    let mut coll: Collation = Collation::Binary;
    let mut at = tok_after(first);
    while at < to {
        let t = lex_at(b, at);
        if tok_after(t) > to {
            break;
        }
        if t.kind == TK_BAD || t.kind == TK_END {
            return None;
        }
        at = tok_after(t);
        if is_constraint_start(b, t) {
            in_decl = false;
        }
        if tok_punct(b, t, b'(') {
            let cl = find_close_paren(b, t.off);
            if cl >= to {
                return None;
            }
            if in_decl {
                decl.push_str(&raw_text(
                    b,
                    Token {
                        kind: TK_IDENT,
                        off: t.off,
                        len: cl + 1 - t.off,
                    },
                ));
            }
            at = cl + 1;
        } else if in_decl {
            if !decl.is_empty() {
                decl.push(' ');
            }
            decl.push_str(&span_text(b, t));
        } else if tok_is(b, t, "SET") && tok_is(b, lex_at(b, at), "DEFAULT") {
            // The action is not a DEFAULT constraint on the child column.
            at = tok_after(lex_at(b, at));
        } else if tok_is(b, t, "DEFAULT") {
            let start_at = at;
            let (value, next) = parse_default(b, at, to, 0);
            if next <= at || next > to {
                return None;
            }
            dflt = value;
            dflt_text = Some(
                raw_text(
                    b,
                    Token {
                        kind: TK_IDENT,
                        off: start_at,
                        len: next - start_at,
                    },
                )
                .trim_ascii()
                .to_text(),
            );
            at = next;
        } else if tok_is(b, t, "PRIMARY") {
            let key = lex_at(b, at);
            if !tok_is(b, key, "KEY") || tok_after(key) > to {
                return None;
            }
            pk = true;
            at = tok_after(key);
            let dir = lex_at(b, at);
            if tok_is(b, dir, "DESC") {
                *desc = true;
                at = tok_after(dir);
            } else if tok_is(b, dir, "ASC") {
                at = tok_after(dir);
            }
            if tok_is(b, lex_at(b, at), "ON") {
                let conflict = lex_at(b, tok_after(lex_at(b, at)));
                if tok_is(b, conflict, "CONFLICT") {
                    let action = lex_at(b, tok_after(conflict));
                    if action.kind == TK_END || tok_after(action) > to {
                        return None;
                    }
                    at = tok_after(action);
                }
            }
            if tok_is(b, lex_at(b, at), "AUTOINCREMENT") {
                if *desc {
                    return None;
                }
                autoincrement = true;
                at = tok_after(lex_at(b, at));
            }
        } else if tok_is(b, t, "COLLATE") {
            let c = lex_at(b, at);
            if tok_after(c) > to {
                return None;
            }
            coll = collation(&span_text(b, c));
            at = tok_after(c);
        } else if tok_is(b, t, "NOT") {
            let next = lex_at(b, at);
            if tok_is(b, next, "NULL") {
                not_null = true;
                at = tok_after(next);
            }
        } else if tok_is(b, t, "GENERATED") || tok_is(b, t, "AS") {
            if tok_is(b, t, "GENERATED") {
                if tok_is(b, lex_at(b, at), "ALWAYS") {
                    at = tok_after(lex_at(b, at));
                }
                let as_tok = lex_at(b, at);
                if !tok_is(b, as_tok, "AS") || tok_after(as_tok) > to {
                    return None;
                }
                at = tok_after(as_tok);
            }
            let nx = lex_at(b, at);
            if !tok_punct(b, nx, b'(') || tok_after(nx) > to {
                return None;
            }
            let cl = find_close_paren(b, nx.off);
            if cl >= to {
                return None;
            }
            generated = true;
            generated_expr = raw_text(
                b,
                Token {
                    kind: TK_IDENT,
                    off: nx.off + 1,
                    len: cl - nx.off - 1,
                },
            )
            .trim_ascii()
            .to_text();
            at = cl + 1;
            generated_virtual = true;
            let kind = lex_at(b, at);
            if tok_is(b, kind, "STORED") {
                generated_virtual = false;
                at = tok_after(kind);
            } else if tok_is(b, kind, "VIRTUAL") {
                at = tok_after(kind);
            }
        }
    }
    let aff = affinity_of(decl.as_bytes());
    let integer_pk = pk && !*desc && decl_eq_integer(&decl);
    Some(ColSpec {
        name,
        decl,
        affinity: aff,
        pk,
        integer_pk,
        not_null,
        slot: 0,
        dflt,
        dflt_text,
        generated,
        generated_expr,
        generated_virtual,
        autoincrement,
        coll,
        has_coll: true,
        source: 0,
        visibility: Visibility::Visible,
        is_json_tvf_val: false,
    })
}

/// Single negation rule for direct and parenthesized `DEFAULT` constants.
/// Returns `.Unsupported` for unnegated hex `2^63` (returned directly for a
/// bare `DEFAULT -0x8000000000000000`; only an enclosing `DEFAULT (...)` falls
/// through to `.Expr` and `expr_neg_lit` for `.Sql`), folds unnegated decimal
/// `2^63` to `std.i64.MIN` and unnegated positive-zero float literals to
/// `-0.0`, promotes an already-negated `std.i64.MIN` to `REAL`, and uses
/// `0.0 - f` otherwise so repeated negation of zero yields `+0.0`.
pub fn negate_default(value: &Dflt, neg_lit: Option<NegLit>) -> Dflt {
    match neg_lit {
        Some(NegLit::Hex) => return Dflt::Unsupported,
        Some(NegLit::Dec) => return Dflt::Int(i64::MIN),
        Some(NegLit::PosZero) => return Dflt::Real(-0.0),
        None => {}
    }
    match value {
        Dflt::Int(n) => {
            if *n == i64::MIN {
                Dflt::Real(9223372036854775808.0)
            } else {
                Dflt::Int(0 - *n)
            }
        }
        Dflt::Real(f) => Dflt::Real(0.0 - *f),
        Dflt::Null => Dflt::Null,
        _ => Dflt::Unsupported,
    }
}

pub fn default_token(b: &[u8], t: Token, sign: u8, depth: u64) -> (Dflt, Option<NegLit>) {
    if t.kind == TK_STR {
        return (
            if sign == b'-' {
                Dflt::Unsupported
            } else {
                Dflt::Text(span_text(b, t))
            },
            None,
        );
    }
    if t.kind == TK_QUOTED {
        return (
            if depth == 0 && sign == 0 {
                Dflt::Text(span_text(b, t))
            } else {
                Dflt::Unsupported
            },
            None,
        );
    }
    if t.kind == TK_NUM {
        let Some((v, neg_lit)) = literal_number_neg_lit(b, t) else {
            return (Dflt::Unsupported, None);
        };
        let unsigned = match v {
            Val::Int(i) => Dflt::Int(i),
            Val::Real(f) => Dflt::Real(f),
            _ => return (Dflt::Unsupported, None),
        };
        if sign == b'-' {
            return (negate_default(&unsigned, neg_lit), None);
        }
        return (unsigned, neg_lit);
    }
    if t.kind == TK_IDENT {
        if tok_is(b, t, "NULL") {
            return (Dflt::Null, None);
        }
        if sign == b'-' {
            return (Dflt::Unsupported, None);
        }
        if tok_is(b, t, "TRUE") {
            return (Dflt::Int(1), None);
        }
        if tok_is(b, t, "FALSE") {
            return (Dflt::Int(0), None);
        }
        if tok_is(b, t, "CURRENT_DATE") {
            return (Dflt::CurrentDate, None);
        }
        if tok_is(b, t, "CURRENT_TIME") {
            return (Dflt::CurrentTime, None);
        }
        if tok_is(b, t, "CURRENT_TIMESTAMP") {
            return (Dflt::CurrentTimestamp, None);
        }
    }
    (Dflt::Unsupported, None)
}

/// Parsed `DEFAULT` value with its end offset and `Option<NegLit>` for an
/// unnegated literal needing special unary-minus folding in `negate_default`.
#[derive(Debug)]
pub struct ParsedDefault {
    pub value: Dflt,
    pub next: u64,
    pub neg_lit: Option<NegLit>,
}

pub fn parse_default_inner(b: &[u8], at: u64, to: u64, depth: u64) -> ParsedDefault {
    if depth >= 32 {
        return ParsedDefault {
            value: Dflt::Unsupported,
            next: to,
            neg_lit: None,
        };
    }
    let t = lex_at(b, at);
    if t.kind == TK_END || tok_after(t) > to {
        return ParsedDefault {
            value: Dflt::Unsupported,
            next: at,
            neg_lit: None,
        };
    }
    if t.kind == TK_BLOB {
        return ParsedDefault {
            value: Dflt::Blob(span_text(b, t)),
            next: tok_after(t),
            neg_lit: None,
        };
    }
    let mut sign: u8 = 0;
    let mut lit_tok = t;
    let mut next = tok_after(t);
    if t.kind == TK_PUNCT && (b[t.off as usize] == b'-' || b[t.off as usize] == b'+') {
        sign = b[t.off as usize];
        lit_tok = lex_at(b, next);
        if lit_tok.kind == TK_END || tok_after(lit_tok) > to {
            return ParsedDefault {
                value: Dflt::Unsupported,
                next,
                neg_lit: None,
            };
        }
        next = tok_after(lit_tok);
    }
    if lit_tok.kind == TK_PUNCT && b[lit_tok.off as usize] == b'(' {
        // SQLite syntax rejects an unparenthesized sign before `(` (e.g. `DEFAULT -(1)`).
        if depth == 0 && sign != 0 {
            return ParsedDefault {
                value: Dflt::Unsupported,
                next,
                neg_lit: None,
            };
        }
        let close = find_close_paren(b, lit_tok.off);
        if close >= to {
            return ParsedDefault {
                value: Dflt::Unsupported,
                next: close,
                neg_lit: None,
            };
        }
        let inner = parse_default_inner(b, lit_tok.off + 1, close, depth + 1);
        let after = lex_at(b, inner.next);
        let single_const = !matches!(inner.value, Dflt::Unsupported | Dflt::Expr(_))
            && (after.kind == TK_END || tok_after(after) > close);
        if single_const {
            if sign == b'-' {
                let value = negate_default(&inner.value, inner.neg_lit);
                return ParsedDefault {
                    value,
                    next: close + 1,
                    neg_lit: None,
                };
            }
            return ParsedDefault {
                value: inner.value,
                next: close + 1,
                neg_lit: inner.neg_lit,
            };
        }
        if depth == 0 {
            let expr = raw_text(
                b,
                Token {
                    kind: TK_IDENT,
                    off: lit_tok.off + 1,
                    len: close - lit_tok.off - 1,
                },
            );
            let expr = expr.trim_ascii();
            if expr.is_empty() {
                return ParsedDefault {
                    value: Dflt::Unsupported,
                    next: close + 1,
                    neg_lit: None,
                };
            }
            return ParsedDefault {
                value: Dflt::Expr(expr.to_text()),
                next: close + 1,
                neg_lit: None,
            };
        }
        return ParsedDefault {
            value: Dflt::Unsupported,
            next: close + 1,
            neg_lit: None,
        };
    }
    let (value, neg_lit) = default_token(b, lit_tok, sign, depth);
    // An unparenthesized bare default is a string, not a column
    // reference; SQL clock keywords already resolved in `default_token`.
    if matches!(value, Dflt::Unsupported)
        && depth == 0
        && sign == 0
        && lit_tok.kind == TK_IDENT
        && !ddl_word_in(b, lit_tok, &DDL_NAME_WORDS)
        && (!ddl_word_in(b, lit_tok, &DDL_TYPE_WORDS) || tok_is(b, lit_tok, "INDEXED"))
    {
        return ParsedDefault {
            value: Dflt::Text(raw_text(b, lit_tok)),
            next,
            neg_lit: None,
        };
    }
    ParsedDefault {
        value,
        next,
        neg_lit,
    }
}

/// Parses the value after DEFAULT: NULL, a signed INTEGER or REAL, a string, an
/// x'..' blob, a parenthesized constant, or a parenthesized SQL expression
/// (`Dflt.Expr`). Returns the value and the offset just past it. Top-level
/// callers pass `depth = 0`.
pub fn parse_default(b: &[u8], at: u64, to: u64, depth: u64) -> (Dflt, u64) {
    let parsed = parse_default_inner(b, at, to, depth);
    (parsed.value, parsed.next)
}

pub fn decl_eq_integer(decl: &str) -> bool {
    let t = decl.trim_ascii();
    if t.len() != 7 {
        return false;
    }
    tok_is(
        t.as_bytes(),
        Token {
            kind: TK_IDENT,
            off: 0,
            len: 7,
        },
        "INTEGER",
    )
}

/// An ordered search is legal only after every position, direction and
/// comparison rule is known. A complete expression index can still be visited
/// in full using its arity. A partial index cannot enumerate the table.
#[derive(Clone, Copy, Debug)]
pub struct IndexKey {
    pub column: u32,
    pub coll: Collation,
    pub desc: bool,
}

#[derive(Clone, Debug)]
pub struct IndexLayout {
    pub arity: u64,
    pub keys: Vec<IndexKey>,
}

/// A bare NULL is a constant even if the table declares "null". Neither
/// it nor a reserved expression head proves a column key. TRUE and FALSE
/// are different: a declared column can shadow either. Keep writer and
/// read-only search eligibility on this same lexical gate.
pub fn index_column_token(b: &[u8], token: Token) -> bool {
    if !is_ident_token(token) {
        return false;
    }
    token.kind != TK_IDENT || stored_reference(b, token, false).is_ok()
}

pub fn index_key(t: &Table, b: &[u8], seg: (u64, u64), descending: bool) -> Option<IndexKey> {
    let col = lex_at(b, seg.0);
    if !index_column_token(b, col) || tok_after(col) > seg.1 {
        return None;
    }
    let Some(ci) = t.col_index(&span_text(b, col)) else {
        return None;
    };
    let mut tail = lex_at(b, tok_after(col));
    let mut coll = t.cols[ci as usize].coll;
    if tok_is(b, tail, "COLLATE") {
        let name = lex_at(b, tok_after(tail));
        if !is_ident_token(name) || tok_after(name) > seg.1 {
            return None;
        }
        coll = collation(&span_text(b, name));
        tail = lex_at(b, tok_after(name));
    }
    if matches!(coll, Collation::Unknown) {
        return None;
    }
    let desc = tok_is(b, tail, "DESC");
    if desc || tok_is(b, tail, "ASC") {
        tail = lex_at(b, tok_after(tail));
    }
    if tail.off < seg.1 {
        return None;
    }
    Some(IndexKey {
        column: ci as u32,
        coll,
        desc: descending && desc,
    })
}

// SQLite's isDupColumn compares column and collation, never direction.
// The same rule governs primary deduplication, suffix storage and lookup.
pub fn key_slot(keys: &[IndexKey], key: IndexKey) -> Option<u64> {
    for j in 0..keys.len() as u64 {
        if keys[j as usize].column == key.column && keys[j as usize].coll == key.coll {
            return Some(j);
        }
    }
    None
}

// A WITHOUT ROWID secondary entry ends in those primary-key columns
// not already present with the same collation.
pub fn secondary_keys(def: &WriteDef, ix: &DbIndex) -> Vec<IndexKey> {
    if !def.table.without_rowid {
        return ix.layout.keys.clone();
    }
    clustered_keys(&def.primary, ix)
}

pub fn clustered_keys(primary: &[IndexKey], ix: &DbIndex) -> Vec<IndexKey> {
    let mut keys: Vec<IndexKey> = Vec::new();
    keys.extend_from_slice(&ix.layout.keys);
    for &pk in primary.iter() {
        // CREATE INDEX inherits DESC. The implicit UNIQUE index
        // built as part of CREATE TABLE instead uses ASC suffixes
        // (SQLite ticket bba7b69f9849b5bf).
        if key_slot(&ix.layout.keys, pk).is_none() {
            keys.push(IndexKey {
                column: pk.column,
                coll: pk.coll,
                desc: !ix.sql.is_empty() && pk.desc,
            });
        }
    }
    keys
}

/// Clears `DESC` flags on schema formats below 4, where SQLite stores every
/// index and clustered primary-key term in ascending physical order.
pub fn normalize_desc(keys: &mut Vec<IndexKey>, format: u32) {
    if format >= 4 {
        return;
    }
    for key in keys.iter_mut() {
        key.desc = false;
    }
}

pub fn primary_layout(def: &WriteDef, ix: &DbIndex) -> IndexLayout {
    let keys = secondary_keys(def, ix);
    IndexLayout {
        arity: keys.len() as u64,
        keys,
    }
}

#[derive(Debug)]
pub enum CachedDef {
    Unparsed,
    Failed,
    Ready(WriteDef),
}

pub fn ensure_table_def(
    sql: &str,
    count: u64,
    ti: u64,
    defs: &mut Vec<CachedDef>,
    hash_key: SipKey,
) {
    if defs.is_empty() {
        for _ in 0..count {
            defs.push(CachedDef::Unparsed);
        }
    }
    if matches!(defs[ti as usize], CachedDef::Unparsed) {
        defs[ti as usize] = if let Ok(def) = read_table_with_key(sql, hash_key) {
            CachedDef::Ready(def)
        } else {
            CachedDef::Failed
        };
    }
}

/// Computes an index's physical key layout together with its partial-index `WHERE` predicate text,
/// scanning an explicit rowid-table `CREATE INDEX` column list once for `)` and commas.
pub fn index_layout(
    s: &Schema,
    ix: &DbIndex,
    format: u32,
    defs: &mut Vec<CachedDef>,
) -> (IndexLayout, Str) {
    let skip = IndexLayout {
        arity: 0,
        keys: Vec::new(),
    };
    let Some(ti) = s.table_index(&ix.table) else {
        return (skip, index_predicate_text(&ix.sql));
    };
    let t = &s.tables[ti as usize];
    if ix.sql.is_empty() {
        ensure_table_def(&t.sql, s.tables.len() as u64, ti, defs, s.hash_key);
        let CachedDef::Ready(def) = &defs[ti as usize] else {
            return (skip, Str::new());
        };
        for auto in def.autos.iter() {
            if name_eq(&auto.name, &ix.name) {
                let mut layout = primary_layout(def, auto);
                normalize_desc(&mut layout.keys, format);
                return (layout, Str::new());
            }
        }
        return (skip, Str::new());
    }
    if t.without_rowid {
        let pred = index_predicate_text(&ix.sql);
        // Only bind explicit indexes with a proved locator suffix. In
        // particular, never treat a partial index as a full scan.
        let Some(pk) = &t.cluster else {
            return (skip, pred);
        };
        if !pk.ordered {
            return (skip, pred);
        }
        let Ok(explicit) = write_index(&ix.sql, t) else {
            return (skip, pred);
        };
        if !name_eq(&ix.name, &explicit.name) {
            return (skip, pred);
        }
        for &k in explicit.layout.keys.iter() {
            if matches!(k.coll, Collation::Unknown) {
                return (skip, pred);
            }
        }
        let mut keys = clustered_keys(&pk.terms, &explicit);
        normalize_desc(&mut keys, format);
        return (
            IndexLayout {
                arity: keys.len() as u64,
                keys,
            },
            pred,
        );
    }
    let b = ix.sql.as_bytes();
    let Some(open) = find_open_paren(b, 0) else {
        return (skip, Str::new());
    };
    let (close, items) = match split_paren_items(b, open, 32_767) {
        ParenScan::Items { close, items } => (close, items),
        ParenScan::TooMany(close) => {
            let after = lex_at(b, close + 1);
            let pred = if tok_is(b, after, "WHERE") {
                index_predicate_after_where(b, after)
            } else {
                Str::new()
            };
            return (skip, pred);
        }
        ParenScan::Unclosed => return (skip, Str::new()),
    };
    let after = lex_at(b, close + 1);
    let is_where = tok_is(b, after, "WHERE");
    let pred = if is_where {
        index_predicate_after_where(b, after)
    } else {
        Str::new()
    };
    if after.kind != TK_END && !is_where {
        return (skip, pred);
    }
    let mut keys: Vec<IndexKey> = Vec::new();
    for &item in items.iter() {
        let Some(key) = index_key(t, b, item, format >= 4) else {
            return (
                IndexLayout {
                    arity: items.len() as u64,
                    keys: Vec::new(),
                },
                pred,
            );
        };
        keys.push(key);
    }
    (
        IndexLayout {
            arity: items.len() as u64,
            keys,
        },
        pred,
    )
}

/// Trailing `CREATE TABLE` options scanned once past the closing `)`.
#[derive(Clone, Copy, Debug)]
pub struct TableOptions {
    pub without_rowid: bool,
    pub strict: bool,
}

/// Scans trailing `CREATE TABLE` options starting at `from` (just past the closing `)`).
pub fn table_options_after(sql: &[u8], from: u64) -> TableOptions {
    let mut opts = TableOptions {
        without_rowid: false,
        strict: false,
    };
    let mut at = from;
    while at < sql.len() as u64 {
        let t = lex_at(sql, at);
        if tok_is(sql, t, "WITHOUT") {
            opts.without_rowid = true;
        } else if tok_is(sql, t, "STRICT") {
            opts.strict = true;
        }
        at = tok_after(t);
    }
    opts
}

pub fn table_option(sql: &[u8], name: &str) -> bool {
    let Some(open) = find_open_paren(sql, 0) else {
        return false;
    };
    let mut at: u64 = find_close_paren(sql, open) + 1;
    while at < sql.len() as u64 {
        let t = lex_at(sql, at);
        if tok_is(sql, t, name) {
            return true;
        }
        at = tok_after(t);
    }
    false
}

// --- schema objects --------------------------------------------------------
/// Separate field positions from permission to use a key for ordered
/// lookup. An earlier identical UNIQUE can supply its own directions.
#[derive(Clone, Debug)]
pub struct ClusterKey {
    pub terms: Vec<IndexKey>,
    pub number: Option<u64>,
    pub ordered: bool,
}

pub fn simple_cluster(sql: &[u8], keys: &[IndexKey], format: u32) -> bool {
    if format != 4 || keys.is_empty() {
        return false;
    }
    for &key in keys.iter() {
        if matches!(key.coll, Collation::Unknown) {
            return false;
        }
    }
    let mut at = 0u64;
    while at < sql.len() as u64 {
        let t = lex_at(sql, at);
        if tok_is(sql, t, "UNIQUE") || t.kind == TK_BAD {
            return false;
        }
        at = tok_after(t);
    }
    true
}

/// A compiled generated-column expression, evaluated against its table row.
#[derive(Clone, Debug)]
pub struct GenExpr {
    pub col: u32,
    /// Whether the expression reads a virtual column.
    pub nested: bool,
    pub query: Query,
}

/// A read-only table: its root page, its DDL, and its parsed columns.
#[derive(Clone, Debug)]
pub struct Table {
    pub name: Str,
    pub root: u32,
    pub sql: Str,
    pub cols: Vec<ColSpec>,
    pub rowid_alias: Option<u32>,
    pub without_rowid: bool,
    pub cluster: Option<ClusterKey>,
    /// Every generated column's bound expression, in declaration order.
    pub generated: Vec<GenExpr>,
    /// Generated columns in dependency order (dependencies first).
    pub generated_order: Vec<u32>,
    /// The INTEGER PRIMARY KEY AUTOINCREMENT column, if any.
    pub autoincrement: Option<u32>,
}

/// A secondary index: its root page and key columns by table index.
#[derive(Clone, Debug)]
pub struct DbIndex {
    pub name: Str,
    pub table: Str,
    pub root: u32,
    pub unique: bool,
    pub layout: IndexLayout,
    pub sql: Str,
    /// Partial index WHERE expression text, empty for a full index.
    pub predicate: Str,
}

/// Every table, index and view named by `sqlite_schema`.
#[derive(Clone, Debug)]
pub struct Schema {
    pub tables: Vec<Table>,
    pub indexes: Vec<DbIndex>,
    pub views: Vec<CommonTable>,
    pub fts: Vec<FtsTable>,
    pub hash_key: SipKey,
}

/// ASCII case-insensitive name equality (SQLite identifiers fold ASCII only).
pub fn name_eq(a: &str, b: &str) -> bool {
    text_eq_ci(a, b)
}

#[inline]
pub fn find_name<T>(items: &[T], mut matches: impl FnMut(&T) -> bool) -> Option<u64> {
    for i in 0..items.len() as u64 {
        if matches(&items[i as usize]) {
            return Some(i);
        }
    }
    None
}

impl Schema {
    /// Index of `name` among the schema's tables.
    pub fn table_index(&self, name: &str) -> Option<u64> {
        find_name(&self.tables, |t| name_eq(&t.name, name))
    }
}

impl Schema {
    /// Index of `name` among the schema's views.
    pub fn view_index(&self, name: &str) -> Option<u64> {
        find_name(&self.views, |v| name_eq(&v.name, name))
    }
}

impl Schema {
    pub fn fts_index(&self, name: &str) -> Option<u64> {
        find_name(&self.fts, |f| name_eq(&f.name, name))
    }
}

/// Parses `CREATE [TEMP|TEMPORARY] VIEW [IF NOT EXISTS] [schema.]name [(cols)] AS select`.
pub fn parse_create_view(sql: &str, fallback: &str) -> Option<CommonTable> {
    let b = sql.as_bytes();
    let mut d = Ddl { b, at: 0 };
    if !d.accept("CREATE") {
        return None;
    }
    let _ = d.accept("TEMP") || d.accept("TEMPORARY");
    if !d.accept("VIEW") {
        return None;
    }
    if ddl_if_clause(&mut d, true).is_err() {
        return None;
    }
    let vname = d.take();
    if !is_ident_token(vname) && vname.kind != TK_STR {
        return None;
    }
    if d.punct(b'.') {
        d.take();
        let v2 = d.take();
        if !is_ident_token(v2) && v2.kind != TK_STR {
            return None;
        }
    }
    let mut columns: Vec<Str> = Vec::new();
    if d.punct(b'(') {
        let open = d.take();
        let (close, items) = match split_paren_items(b, open.off, 32_767) {
            ParenScan::Items { close, items } => (close, items),
            ParenScan::TooMany(close) => (close, split_items(b, open.off + 1, close)),
            ParenScan::Unclosed => return None,
        };
        for &item in items.iter() {
            let col = lex_at(b, item.0);
            if (!is_ident_token(col) && col.kind != TK_STR)
                || lex_at(b, tok_after(col)).off < item.1
            {
                return None;
            }
            columns.push(span_text(b, col));
        }
        d.at = close + 1;
    }
    if !d.accept("AS") {
        return None;
    }
    let start = d.at;
    let mut end = b.len() as u64;
    while end > start && (is_space(b[(end - 1) as usize]) || b[(end - 1) as usize] == b';') {
        end -= 1;
    }
    if end <= start {
        return None;
    }
    let body = bytes_to_str(&b[start as usize..end as usize]).unwrap_or_default();
    if body.is_empty() {
        return None;
    }
    Some(CommonTable {
        name: fallback.to_text(),
        columns,
        sql: body,
        base: None,
        definition: Str::new(),
        body_at: 0,
    })
}

impl Table {
    /// Index of `name` among a table's columns.
    pub fn col_index(&self, name: &str) -> Option<u64> {
        find_name(&self.cols, |c| name_eq(&c.name, name))
    }
}

// --- reading sqlite_schema -------------------------------------------------
/// Local and overflow bytes share one range reader with streaming output. Never
/// reserve space based on an unchecked record size read from the file.
pub fn assemble_upto(
    p: &mut Pager,
    page: &[u8],
    payload_off: u64,
    total: u64,
    local: u64,
    upto: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    if local > total || upto > total || total > reachable_pages(p) * usable(p) {
        return Err(Error::Corrupt);
    }
    if !span_ok(page, payload_off, local) {
        return Err(Error::Corrupt);
    }
    if upto > MAX_BUFFERED_RECORD {
        return Err(Error::Unsupported);
    }
    out.clear();
    out.push_bytes(&page[payload_off as usize..(payload_off + local) as usize]);
    if upto <= local {
        return Ok(());
    }
    let mut link = be32(page, payload_off + local)?;
    let mut pos = local;
    let mut run = 0i32;
    let g = p.pool.geometry;
    while pos < upto {
        if link < 2 {
            return Err(Error::Corrupt);
        }
        let id = page_id(g, link as u64, page_count(p))?;
        let hit = fetch(
            p,
            id,
            VisibilityAt::Current,
            ReadHint::Chain(run, upto - pos),
        )?;
        let overflow = page_view(p, hit)?;
        let next = be32(overflow, 0)?;
        let end = total.min(pos + g.usable - 4);
        if link == next || (end == total) != (next == 0) {
            return Err(Error::Corrupt);
        }
        out.push_bytes(&overflow[4..(4 + end.min(upto) - pos) as usize]);
        run = if next > link && next - link <= 2 {
            (next - link) as i32
        } else if link > next && link - next <= 2 {
            0 - (link - next) as i32
        } else {
            0
        };
        link = next;
        pos = end;
    }
    Ok(())
}

pub fn decode_owned(payload: &[u8], need: u64, row: &mut Vec<OwnedVal>) -> Result<(), Error> {
    let mut rec = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    rec_fill(payload, need, &mut rec)?;
    let mut i: u64 = 0;
    while i < rec.types.len() as u64 {
        let v = rec_val(payload, &rec, i)?;
        row.push(owned_of(
            v,
            Buf {
                row: payload,
                lits: b"",
                agg: b"",
            },
        ));
        i += 1;
    }
    Ok(())
}

/// Collects every row of a table b-tree as owned values (schema bootstrap only).
/// Iterative on an explicit stack, with a depth cap and a visited-page cap, so a page
/// cycle fails `Corrupt` instead of recursing without end.
pub fn collect_rows(p: &mut Pager, pgno: u32, rows: &mut Vec<Vec<OwnedVal>>) -> Result<(), Error> {
    let mut ids: Vec<i64> = Vec::new();
    let _ = collect_physical(p, pgno, false, &mut ids, rows)?;
    Ok(())
}

pub fn collect_physical(
    p: &mut Pager,
    pgno: u32,
    with_ids: bool,
    ids: &mut Vec<i64>,
    rows: &mut Vec<Vec<OwnedVal>>,
) -> Result<u64, Error> {
    let mut c = TableCursor::open(p, pgno, false);
    let mut pagebuf = Bytes::with_capacity(page_size(p) as usize);
    let mut rowbuf = Bytes::with_capacity(page_size(p) as usize);
    let mut size: u64 = 0;
    while let Some(h) = c.next(p, &mut pagebuf)? {
        let page = &pagebuf[..usable(p) as usize];
        for i in 0..h.count {
            let cell = c.cell(page, h, i)?;
            if with_ids {
                ids.push(cell.rowid);
            }
            size += cell.total + 128;
            if size > MAX_BUFFERED_RECORD {
                return Err(Error::Unsupported);
            }
            let mut row: Vec<OwnedVal> = Vec::new();
            if cell.local == cell.total {
                decode_owned(
                    &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
                    8,
                    &mut row,
                )?;
            } else {
                assemble_upto(
                    p,
                    page,
                    cell.payload_off,
                    cell.total,
                    cell.local,
                    cell.total,
                    &mut rowbuf,
                )?;
                decode_owned(&rowbuf, 8, &mut row)?;
            }
            rows.push(row);
        }
    }
    Ok(size)
}

pub fn text_field(row: &[OwnedVal], i: u64) -> Result<Str, Error> {
    if i >= row.len() as u64 {
        return Err(Error::Corrupt);
    }
    if let OwnedVal::Text(s) = &row[i as usize] {
        return Ok(match bytes_to_str(s) {
            Ok(v) => v,
            Err(Malformed { .. }) => return Err(Error::Corrupt),
        });
    }
    if i == 4 && matches!(row[i as usize], OwnedVal::Null) {
        return Ok(Str::new());
    }
    Err(Error::Corrupt)
}

/// A schema int field as a page number: out-of-range values become 0 (never truncated).
pub fn u32_of_i64(n: i64) -> u32 {
    if n < 0 || n > 4294967295 {
        return 0;
    }
    n as u32
}

pub fn int_field(row: &[OwnedVal], i: u64) -> u32 {
    if i >= row.len() as u64 {
        return 0;
    }
    match &row[i as usize] {
        OwnedVal::Int(n) => u32_of_i64(*n),
        OwnedVal::Real(_) => 0,
        _ => 0,
    }
}

/// Reads `sqlite_schema` from page 1 and parses every table and index definition.
pub fn load_schema(p: &mut Pager) -> Result<Schema, Error> {
    let mut defs: Vec<CachedDef> = Vec::new();
    load_schema_with(p, &mut defs, default_hash_key())
}

pub fn load_schema_with(
    p: &mut Pager,
    defs: &mut Vec<CachedDef>,
    hash_key: SipKey,
) -> Result<Schema, Error> {
    let mut rows: Vec<Vec<OwnedVal>> = Vec::new();
    collect_rows(p, 1, &mut rows)?;
    let mut s = Schema {
        tables: Vec::new(),
        indexes: Vec::new(),
        views: Vec::new(),
        hash_key,
        fts: Vec::new(),
    };
    let mut i: u64 = 0;
    while i < rows.len() as u64 {
        let kind = text_field(&rows[i as usize], 0)?;
        let name = text_field(&rows[i as usize], 1)?;
        let tbl = text_field(&rows[i as usize], 2)?;
        let root = int_field(&rows[i as usize], 3);
        let sql = text_field(&rows[i as usize], 4)?;
        let is_virtual = starts_create_virtual(sql.as_bytes());
        if is_virtual
            && name_eq(&kind, "table")
            && root == 0
            && let Ok(ft) = fts_parse_ddl(&sql)
            && name_eq(&name, &ft.name)
        {
            s.fts.push(ft);
        }
        if (!sql.is_empty() || name_eq(&kind, "index")) && !is_virtual {
            if name_eq(&kind, "table") {
                let mut primary: Vec<IndexKey> = Vec::new();
                let (mut cols, opts) = table_columns_with_options(&sql, &mut primary);
                let without_rowid = opts.without_rowid;
                if opts.strict {
                    for col in cols.iter_mut() {
                        if name_eq(&col.decl, "ANY") {
                            col.affinity = Affinity::Blob;
                        }
                    }
                }
                let mut alias: Option<u32> = None;
                if !without_rowid {
                    let mut ci: u64 = 0;
                    while ci < cols.len() as u64 {
                        if cols[ci as usize].integer_pk {
                            match alias {
                                None => {
                                    alias = Some(ci as u32);
                                }
                                Some(_) => {}
                            }
                        }
                        ci += 1;
                    }
                }
                let mut cluster: Option<ClusterKey> = None;
                if without_rowid && !cols.is_empty() {
                    let fmt = header(p).schema_format;
                    if let Ok(def) = read_table_with_key(&sql, hash_key) {
                        let mut terms = def.primary.clone();
                        normalize_desc(&mut terms, fmt);
                        cluster = Some(ClusterKey {
                            terms,
                            number: def.primary_index,
                            ordered: true,
                        });
                    } else {
                        let ordered = simple_cluster(sql.as_bytes(), &primary, fmt);
                        cluster = Some(ClusterKey {
                            terms: primary,
                            number: None,
                            ordered,
                        });
                    }
                }
                let mut auto: Option<u32> = None;
                if !without_rowid {
                    for ci in 0..cols.len() as u64 {
                        if cols[ci as usize].autoincrement && cols[ci as usize].integer_pk {
                            auto = Some(ci as u32);
                        }
                    }
                }
                let mut table = Table {
                    name,
                    root,
                    sql,
                    cols,
                    rowid_alias: alias,
                    without_rowid,
                    cluster,
                    autoincrement: auto,
                    generated: Vec::new(),
                    generated_order: Vec::new(),
                };
                populate_generated(&mut table)?;
                s.tables.push(table);
            } else if name_eq(&kind, "index") {
                let unique = sql.is_empty() || starts_create_unique(&sql);
                s.indexes.push(DbIndex {
                    name,
                    table: tbl,
                    root,
                    unique,
                    layout: IndexLayout {
                        arity: 0,
                        keys: Vec::new(),
                    },
                    sql,
                    predicate: Str::new(),
                });
            } else if name_eq(&kind, "view") {
                if !matches!(rows[i as usize][3], OwnedVal::Int(0)) {
                    return Err(Error::Corrupt);
                }
                if let Some(v) = parse_create_view(&sql, &name) {
                    s.views.push(v);
                }
            }
        }
        i += 1;
    }
    for j in 0..s.indexes.len() as u64 {
        let (layout, pred) =
            index_layout(&s, &s.indexes[j as usize], header(p).schema_format, defs);
        s.indexes[j as usize].layout = layout;
        s.indexes[j as usize].predicate = pred;
    }
    Ok(s)
}

pub fn create_has(b: &[u8], word: &str) -> bool {
    let first = lex_at(b, 0);
    tok_is(b, first, "CREATE") && tok_is(b, lex_at(b, tok_after(first)), word)
}

pub fn starts_create_virtual(b: &[u8]) -> bool {
    create_has(b, "VIRTUAL")
}

pub fn starts_create_unique(sql: &str) -> bool {
    create_has(sql.as_bytes(), "UNIQUE")
}

/// Slices the trimmed predicate text following a `WHERE` token in a `CREATE INDEX` statement.
pub fn index_predicate_after_where(b: &[u8], where_tok: Token) -> Str {
    let start = tok_after(where_tok);
    let end: u64 = if !b.is_empty() && b[b.len() - 1] == b';' {
        b.len() as u64 - 1
    } else {
        b.len() as u64
    };
    if start > end {
        return Str::new();
    }
    raw_text(
        b,
        Token {
            kind: TK_IDENT,
            off: start,
            len: end - start,
        },
    )
    .trim_ascii()
    .to_text()
}

/// The WHERE predicate text of a partial index SQL statement, or empty.
pub fn index_predicate_text(sql: &str) -> Str {
    let b = sql.as_bytes();
    let Some(open) = find_open_paren(b, 0) else {
        return Str::new();
    };
    let close = find_close_paren(b, open);
    if close >= b.len() as u64 {
        return Str::new();
    }
    let at = lex_at(b, close + 1);
    if !tok_is(b, at, "WHERE") {
        return Str::new();
    }
    index_predicate_after_where(b, at)
}
