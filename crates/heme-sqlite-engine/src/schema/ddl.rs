use crate::*;

// The write side of the catalog: strict CREATE TABLE / CREATE INDEX metadata.
// Nothing here touches a page; it validates one statement and describes the rows the
// writer must materialize, so a malformed or unsupported definition never reaches disk.
//
// write_table reuses parse_create_table for the physical column description, but
// parses every constraint itself: defaults must be literals, collations must be known,
// and generated columns, AUTOINCREMENT and partial or expression indexes
// are refused instead of being approximated.
/// STRICT distinguishes BLOB from ANY even though both have blob affinity.
#[derive(Clone, Copy, Debug)]
pub enum StrictClass {
    Int,
    Real,
    Text,
    Blob,
    Any,
}

/// SQLite's on-disk STRICT rule for one stored serial. NULL is a NOT NULL
/// question, and REAL also holds an integral value stored as an integer.
pub fn strict_admits(c: StrictClass, ty: u64) -> bool {
    if ty == 0 {
        return true;
    }
    match c {
        StrictClass::Int => serial_is_int(ty),
        StrictClass::Real => serial_is_int(ty) || ty == 7,
        StrictClass::Text => serial_is_text(ty),
        StrictClass::Blob => serial_is_blob(ty),
        StrictClass::Any => true,
    }
}

/// Everything a CREATE TABLE statement defines for the writer.
#[derive(Clone, Debug)]
pub struct WriteDef {
    /// The table as it will be stored: root page 0, canonical SQL, parsed columns.
    pub table: Table,
    /// One entry per declared column: it may never hold NULL.
    pub required: Vec<bool>,
    /// Empty for an ordinary table; otherwise one class per declared column.
    pub strict: Vec<StrictClass>,
    /// CHECK expressions with the keyword and outer parentheses removed, in order.
    pub checks: Vec<Str>,
    /// The primary key's index columns in physical order, empty for a rowid alias.
    pub primary: Vec<IndexKey>,
    pub primary_index: Option<u64>,
    /// Automatic indexes in sqlite_autoindex_<table>_<n> order; SQL text is empty.
    pub autos: Vec<DbIndex>,
    pub has_references: bool,
}

/// A parsed name with its optional schema qualifier (both raw tokens).
#[derive(Clone, Copy, Debug)]
pub struct DdlName {
    pub schema: Option<Token>,
    pub name: Token,
}

/// One column's facts that the write layer must know before the physical ColSpec.
#[derive(Debug)]
pub struct ColDdl {
    pub name: Str,
    pub at: u64,
    pub not_null: bool,
    pub coll: Collation,
}

/// One PRIMARY KEY or UNIQUE constraint in statement order.
#[derive(Debug)]
pub struct KeyDef {
    pub primary: bool,
    /// A column constraint is written after its column; a table constraint is not.
    pub column_level: bool,
    pub at: u64,
    pub parts: Vec<KeyPart>,
}

/// One indexed column inside a table constraint.
#[derive(Clone, Copy, Debug)]
pub struct KeyPart {
    pub column: u64,
    pub coll: Option<Collation>,
    pub desc: bool,
    pub autoincrement: bool,
}

/// The uniqueness signature SQLite compares when it folds duplicate indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySig {
    pub column: u32,
    pub coll: Collation,
}

/// An index the statement creates (or the embedded WITHOUT ROWID primary tree).
#[derive(Debug)]
pub struct LiveIndex {
    pub sig: Vec<KeySig>,
    pub full: Vec<IndexKey>,
    pub auto: bool,
    pub number: u64,
    pub primary: bool,
}

/// A token cursor over one statement; at always advances through the raw bytes.
#[derive(Clone, Copy, Debug)]
pub struct Ddl<'a> {
    pub b: &'a [u8],
    pub at: u64,
}

impl Ddl<'_> {
    pub fn peek(self) -> Token {
        lex_at(self.b, self.at)
    }
}

impl Ddl<'_> {
    pub fn take(&mut self) -> Token {
        let t = self.peek();
        self.at = tok_after(t);
        t
    }
}

impl Ddl<'_> {
    pub fn is_word(self, word: &str) -> bool {
        tok_is(self.b, self.peek(), word)
    }
}

impl Ddl<'_> {
    pub fn punct(self, c: u8) -> bool {
        tok_punct(self.b, self.peek(), c)
    }
}

impl Ddl<'_> {
    pub fn accept(&mut self, word: &str) -> bool {
        if !self.is_word(word) {
            return false;
        }
        self.take();
        true
    }
}

impl Ddl<'_> {
    pub fn expect(&mut self, word: &str) -> Result<(), Error> {
        let t = self.peek();
        if !tok_is(self.b, t, word) {
            return Err(Error::Sql(t.off));
        }
        let _ = self.take();
        Ok(())
    }
}

impl Ddl<'_> {
    pub fn take_name(&mut self) -> Result<Token, Error> {
        let t = self.peek();
        if !is_ident_token(t) && t.kind != TK_STR {
            return Err(Error::Sql(t.off));
        }
        if t.kind == TK_IDENT && ddl_word_in(self.b, t, &DDL_NAME_WORDS) {
            return Err(Error::Sql(t.off));
        }
        self.take();
        Ok(t)
    }
}

pub fn ddl_qualified(d: &mut Ddl<'_>) -> Result<DdlName, Error> {
    let first = d.take_name()?;
    if !d.punct(b'.') {
        return Ok(DdlName {
            schema: None,
            name: first,
        });
    }
    d.take();
    let second = d.take_name()?;
    Ok(DdlName {
        schema: Some(first),
        name: second,
    })
}

pub fn ddl_if_clause(d: &mut Ddl<'_>, create: bool) -> Result<(), Error> {
    if !d.accept("IF") {
        return Ok(());
    }
    if create {
        d.expect("NOT")?;
    } else if d.is_word("NOT") {
        return Err(Error::Sql(d.peek().off));
    }
    d.expect("EXISTS")
}

/// Words SQLite refuses in an unquoted object, column or constraint name.
pub const DDL_NAME_WORDS: [&str; 58] = [
    "INDEX",
    "ESCAPE",
    "CHECK",
    "FOREIGN",
    "ADD",
    "AS",
    "SELECT",
    "TABLE",
    "THEN",
    "DEFERRABLE",
    "ELSE",
    "DELETE",
    "OR",
    "ISNULL",
    "INTERSECT",
    "NOTNULL",
    "NOT",
    "NULL",
    "EXCEPT",
    "TRANSACTION",
    "ON",
    "ALTER",
    "EXISTS",
    "CONSTRAINT",
    "INTO",
    "SET",
    "HAVING",
    "REFERENCES",
    "UNIQUE",
    "BETWEEN",
    "NOTHING",
    "GROUP",
    "DEFAULT",
    "CASE",
    "COLLATE",
    "CREATE",
    "JOIN",
    "INSERT",
    "DISTINCT",
    "IS",
    "UPDATE",
    "VALUES",
    "WHEN",
    "WHERE",
    "AND",
    "DROP",
    "AUTOINCREMENT",
    "TO",
    "IN",
    "COMMIT",
    "FROM",
    "LIMIT",
    "ORDER",
    "RETURNING",
    "UNION",
    "USING",
    "ALL",
    "PRIMARY",
];

/// Words SQLite refuses in an unquoted declared type.
pub const DDL_TYPE_WORDS: [&str; 64] = [
    "DEFERRABLE",
    "INDEXED",
    "INDEX",
    "ESCAPE",
    "CHECK",
    "FOREIGN",
    "ADD",
    "AS",
    "SELECT",
    "TABLE",
    "LEFT",
    "THEN",
    "ELSE",
    "DELETE",
    "OR",
    "ISNULL",
    "INTERSECT",
    "NOTNULL",
    "NOT",
    "EXCEPT",
    "TRANSACTION",
    "ON",
    "NATURAL",
    "ALTER",
    "EXISTS",
    "CONSTRAINT",
    "INTO",
    "SET",
    "HAVING",
    "INNER",
    "REFERENCES",
    "OUTER",
    "BETWEEN",
    "NOTHING",
    "GROUP",
    "DEFAULT",
    "CASE",
    "COLLATE",
    "CREATE",
    "JOIN",
    "INSERT",
    "DISTINCT",
    "IS",
    "UPDATE",
    "VALUES",
    "WHEN",
    "WHERE",
    "AND",
    "DROP",
    "AUTOINCREMENT",
    "TO",
    "IN",
    "COMMIT",
    "CROSS",
    "FROM",
    "FULL",
    "LIMIT",
    "ORDER",
    "RETURNING",
    "RIGHT",
    "UNION",
    "USING",
    "ALL",
    "PRIMARY",
];

pub fn ddl_word_in(b: &[u8], t: Token, words: &[&str]) -> bool {
    if t.kind != TK_IDENT {
        return false;
    }
    for word in words.iter() {
        if tok_is(b, t, word) {
            return true;
        }
    }
    false
}

pub fn ddl_reserved(name: &str, at: u64) -> Result<(), Error> {
    if admit_prefix(name, "SQLITE_") {
        return Err(Error::Sql(at));
    };
    Ok(())
}

/// True for SQLite's built-in schema catalog table names.
pub fn is_schema_table(name: &str) -> bool {
    name_eq(name, "sqlite_schema") || name_eq(name, "sqlite_master")
}

pub const STAT_TABLES: [&str; 4] = [
    "sqlite_stat1",
    "sqlite_stat2",
    "sqlite_stat3",
    "sqlite_stat4",
];

/// True for SQLite's ANALYZE statistics tables (sqlite_stat1 through sqlite_stat4).
pub fn is_stat_table(name: &str) -> bool {
    for stat_name in STAT_TABLES.iter() {
        if name_eq(name, stat_name) {
            return true;
        }
    }
    false
}

pub fn ddl_col_constraint_start(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "CONSTRAINT")
        || tok_is(b, t, "PRIMARY")
        || tok_is(b, t, "NOT")
        || tok_is(b, t, "NULL")
        || tok_is(b, t, "UNIQUE")
        || tok_is(b, t, "CHECK")
        || tok_is(b, t, "DEFAULT")
        || tok_is(b, t, "COLLATE")
        || tok_is(b, t, "REFERENCES")
        || tok_is(b, t, "GENERATED")
        || tok_is(b, t, "AS")
        || tok_is(b, t, "FOREIGN")
}

pub fn ddl_table_constraint_start(b: &[u8], t: Token) -> bool {
    tok_is(b, t, "CONSTRAINT")
        || tok_is(b, t, "PRIMARY")
        || tok_is(b, t, "UNIQUE")
        || tok_is(b, t, "CHECK")
        || tok_is(b, t, "FOREIGN")
}

pub fn ddl_slice(b: &[u8], from: u64, to: u64) -> Result<Str, Error> {
    let mut end = to;
    while end > from && is_space(b[(end - 1) as usize]) {
        end -= 1;
    }
    Ok(match bytes_to_str(&b[from as usize..end as usize]) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(Error::Sql(from)),
    })
}

pub fn ddl_canonical(prefix: &str, raw_name: &str, rest: &[u8]) -> Result<Str, Error> {
    let mut out = Str::with_capacity(prefix.len() + raw_name.len() + rest.len() + 1);
    out.push_str(prefix);
    out.push_str(raw_name);
    out.push_str(&ddl_slice(rest, 0, rest.len() as u64)?);
    Ok(out)
}

pub fn ddl_finish(b: &[u8], at: u64) -> Result<(), Error> {
    let t = lex_at(b, at);
    let p: u64 = if tok_punct(b, t, b';') {
        tok_after(t)
    } else {
        at
    };
    let e = lex_at(b, p);
    if e.kind != TK_END {
        return Err(Error::Sql(e.off));
    };
    Ok(())
}

pub fn ddl_end_segment(b: &[u8], at: u64, to: u64) -> Result<(), Error> {
    let t = lex_at(b, at);
    if t.kind != TK_END && t.off < to {
        return Err(Error::Sql(t.off));
    };
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictMode {
    AbortOnly,
    AnyValid,
}

pub fn ddl_conflict(d: &mut Ddl<'_>, to: u64, conflicts: ConflictMode) -> Result<(), Error> {
    if d.peek().off >= to || !d.is_word("ON") {
        return Ok(());
    }
    d.take();
    d.expect("CONFLICT")?;
    let t = d.peek();
    if t.kind == TK_END || tok_after(t) > to {
        return Err(Error::Sql(t.off));
    }
    let is_valid = tok_is(d.b, t, "ROLLBACK")
        || tok_is(d.b, t, "ABORT")
        || tok_is(d.b, t, "FAIL")
        || tok_is(d.b, t, "IGNORE")
        || tok_is(d.b, t, "REPLACE");
    if !is_valid {
        return Err(Error::Sql(t.off));
    }
    if !tok_is(d.b, t, "ABORT") && matches!(conflicts, ConflictMode::AbortOnly) {
        return Err(Error::Unsupported);
    }
    let _ = d.take();
    Ok(())
}

pub fn ddl_type_args(b: &[u8], open: u64, close: u64) -> bool {
    let items = split_items(b, open + 1, close);
    if items.is_empty() || items.len() > 2 {
        return false;
    }
    for &item in items.iter() {
        let t = lex_at(b, item.0);
        let p: u64 = if tok_punct(b, t, b'+') || tok_punct(b, t, b'-') {
            tok_after(t)
        } else {
            item.0
        };
        let n = lex_at(b, p);
        if n.kind != TK_NUM {
            return false;
        }
        if tok_after(n) > item.1 {
            return false;
        }
        let nx = lex_at(b, tok_after(n));
        if nx.kind != TK_END && nx.off < item.1 {
            return false;
        }
    }
    true
}

/// Consumes a declared type: name+ [(signed-number [, signed-number])].
pub fn ddl_type(b: &[u8], from: u64, to: u64) -> Result<u64, Error> {
    let mut p = from;
    let mut names: u64 = 0;
    while p < to {
        let t = lex_at(b, p);
        if t.kind == TK_END || t.off >= to {
            break;
        }
        if t.kind == TK_BAD || tok_after(t) > to {
            return Err(Error::Sql(t.off));
        }
        if ddl_col_constraint_start(b, t) {
            break;
        }
        if t.kind == TK_IDENT || t.kind == TK_QUOTED || t.kind == TK_STR {
            if t.kind == TK_IDENT && ddl_word_in(b, t, &DDL_TYPE_WORDS) {
                return Err(Error::Sql(t.off));
            }
            names += 1;
            p = tok_after(t);
            if p > to {
                return Err(Error::Sql(t.off));
            }
            continue;
        }
        if tok_punct(b, t, b'(') {
            if names == 0 {
                return Err(Error::Sql(t.off));
            }
            let close = find_close_paren(b, t.off);
            if close >= to || close >= b.len() as u64 {
                return Err(Error::Sql(t.off));
            }
            if !ddl_type_args(b, t.off, close) {
                return Err(Error::Sql(t.off));
            }
            p = close + 1;
            if p < to {
                let nx = lex_at(b, p);
                if nx.kind == TK_END || nx.off >= to {
                    return Ok(p);
                }
                if nx.kind == TK_BAD || tok_after(nx) > to || !ddl_col_constraint_start(b, nx) {
                    return Err(Error::Sql(nx.off));
                }
            }
            return Ok(p);
        }
        return Err(Error::Sql(t.off));
    }
    if names == 0 {
        return Err(Error::Sql(from));
    }
    Ok(p)
}

/// Returns a parenthesized CHECK or GENERATED expression's text and the offset just past ')'.
pub fn ddl_check(b: &[u8], open: Token, to: u64) -> Result<(Str, u64), Error> {
    let close = find_close_paren(b, open.off);
    if close >= to || close >= b.len() as u64 {
        return Err(Error::Sql(open.off));
    }
    let close_t = lex_at(b, close);
    if !tok_punct(b, close_t, b')') {
        return Err(Error::Sql(open.off));
    }
    let mut meaningful: u64 = 0;
    let mut p: u64 = open.off + 1;
    while p < close {
        let t = lex_at(b, p);
        if t.kind == TK_END || t.off >= close {
            break;
        }
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        meaningful += 1;
        p = tok_after(t);
    }
    if meaningful == 0 {
        return Err(Error::Sql(open.off));
    }
    let raw = raw_text(
        b,
        Token {
            kind: TK_IDENT,
            off: open.off + 1,
            len: close - open.off - 1,
        },
    );
    Ok((raw.trim_ascii().to_text(), close + 1))
}

pub fn ddl_col_index(cols: &[ColDdl], name: &str) -> Option<u64> {
    let mut i: u64 = 0;
    while i < cols.len() as u64 {
        if name_eq(&cols[i as usize].name, name) {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub fn ddl_col_index_in(cols: &[ColDdl], col_idx: &SecureMap<Str, u64>, name: &str) -> Option<u64> {
    if col_idx.len() != 0 {
        col_idx.get_cloned(&admit_fold_name(name))
    } else {
        ddl_col_index(cols, name)
    }
}

/// Parses a table constraint's indexed-column list; plain columns only.
pub fn ddl_key_parts_in(
    b: &[u8],
    open: u64,
    close: u64,
    cols: &[ColDdl],
    col_idx: &SecureMap<Str, u64>,
    allow_auto: bool,
) -> Result<Vec<KeyPart>, Error> {
    let mut parts: Vec<KeyPart> = Vec::new();
    let items = split_items(b, open + 1, close);
    if items.is_empty() || items.len() > 2_000 {
        return Err(Error::Unsupported);
    }
    for &item in items.iter() {
        let part = plain_key(b, item, allow_auto)?;
        let Some(column) = ddl_col_index_in(cols, col_idx, &span_text(b, part.field)) else {
            return Err(Error::Sql(part.field.off));
        };
        parts.push(KeyPart {
            column,
            coll: part.coll,
            desc: part.desc,
            autoincrement: part.autoincrement,
        });
    }
    Ok(parts)
}

/// Parses one column definition and appends its facts, keys and checks.
pub fn ddl_column(
    b: &[u8],
    from: u64,
    to: u64,
    column: u64,
    mode: DefaultExprMode,
    conflicts: ConflictMode,
    cols: &mut Vec<ColDdl>,
    keys: &mut Vec<KeyDef>,
    checks: &mut Vec<Str>,
    sites: &mut DefinitionSites,
) -> Result<(), Error> {
    let mut d = Ddl { b, at: from };
    let name_tok = d.take_name()?;
    if tok_after(name_tok) > to {
        return Err(Error::Sql(name_tok.off));
    }
    let name = span_text(b, name_tok);
    let mut col = ColDdl {
        name,
        at: name_tok.off,
        not_null: false,
        coll: Collation::Binary,
    };
    let mut named: Option<Token> = None;
    let mut start = d.at;
    let mut seen = false;
    while d.at < to {
        let t = d.peek();
        if t.kind == TK_END || t.off >= to {
            break;
        }
        if t.kind == TK_BAD || tok_after(t) > to {
            return Err(Error::Sql(t.off));
        }
        if !seen && !ddl_col_constraint_start(b, t) {
            d.at = ddl_type(b, d.at, to)?;
            continue;
        }
        if named.is_none() {
            start = d.at;
        }
        seen = true;
        if tok_is(b, t, "CONSTRAINT") {
            d.take();
            let cn = d.take_name()?;
            named = Some(cn);
            if tok_after(cn) > to {
                return Err(Error::Sql(cn.off));
            }
            let next = d.peek();
            if !ddl_col_constraint_start(b, next) || tok_is(b, next, "CONSTRAINT") {
                return Err(Error::Sql(next.off));
            }
            continue;
        }
        d.take();
        if tok_is(b, t, "PRIMARY") {
            let key = d.peek();
            if !tok_is(b, key, "KEY") || tok_after(key) > to {
                return Err(Error::Sql(key.off));
            }
            d.take();
            let mut desc = false;
            if d.is_word("DESC") {
                d.take();
                desc = true;
            } else if d.is_word("ASC") {
                d.take();
            }
            ddl_conflict(&mut d, to, conflicts)?;
            if d.is_word("AUTOINCREMENT") {
                if desc {
                    return Err(Error::Sql(d.peek().off));
                }
                d.take();
            }
            let part = KeyPart {
                column,
                coll: None,
                desc,
                autoincrement: false,
            };
            keys.push(KeyDef {
                primary: true,
                column_level: true,
                at: t.off,
                parts: vec![part],
            });
        } else if tok_is(b, t, "NOT") {
            d.expect("NULL")?;
            ddl_conflict(&mut d, to, conflicts)?;
            col.not_null = true;
        } else if tok_is(b, t, "NULL") {
            ddl_conflict(&mut d, to, conflicts)?;
        } else if tok_is(b, t, "UNIQUE") {
            ddl_conflict(&mut d, to, conflicts)?;
            let part = KeyPart {
                column,
                coll: None,
                desc: false,
                autoincrement: false,
            };
            keys.push(KeyDef {
                primary: false,
                column_level: true,
                at: t.off,
                parts: vec![part],
            });
        } else if tok_is(b, t, "CHECK") {
            let open = d.peek();
            if !tok_punct(b, open, b'(') || tok_after(open) > to {
                return Err(Error::Sql(open.off));
            }
            let (text, next) = ddl_check(b, open, to)?;
            checks.push(text);
            d.at = next;
        } else if tok_is(b, t, "DEFAULT") {
            let first = d.peek();
            let paren = tok_punct(b, first, b'(');
            if !paren && (tok_punct(b, first, b'+') || tok_punct(b, first, b'-')) {
                let arg = lex_at(b, tok_after(first));
                if arg.kind != TK_NUM && !tok_is(b, arg, "NULL") {
                    return Err(Error::Unsupported);
                }
            }
            let (value, next) = parse_default(b, d.at, to, 0);
            if let Dflt::Blob(hex) = &value {
                let mut bytes: Vec<u8> = Vec::new();
                let _ = decode_blob(&mut bytes, hex, first.off)?;
            } else if let Dflt::Expr(expr) = &value {
                // Under .Strict (CREATE TABLE and ALTER TABLE ADD COLUMN), validate
                // every DEFAULT occurrence eagerly so malformed or shadowed earlier
                // defaults (e.g. `DEFAULT (uuid() + ) DEFAULT 1`) can never be stored.
                // Under .DeferUnsupported (opening an existing SQLite file), check
                // structural SQLite validity on every occurrence (rejecting syntax
                // errors, column/rowid refs, subqueries, parameters, windows, and
                // aggregate FILTER clauses) while deferring unevaluable calls to `ss_default_exprs`.
                if mode == DefaultExprMode::Strict {
                    let _ = bind_default_expr(expr)?;
                } else {
                    validate_stored_default_expr(expr)?;
                }
            }
            if matches!(value, Dflt::Unsupported) || next <= d.at || next > to {
                if paren {
                    return Err(Error::Sql(first.off));
                }
                return Err(Error::Unsupported);
            }
            d.at = next;
            let nx = d.peek();
            if nx.kind != TK_END && nx.off < to && !ddl_col_constraint_start(b, nx) {
                return Err(Error::Sql(nx.off));
            }
        } else if tok_is(b, t, "COLLATE") {
            let n = d.take_name()?;
            let c = collation(&span_text(b, n));
            if matches!(c, Collation::Unknown) {
                return Err(Error::Unsupported);
            }
            col.coll = c;
        } else if tok_is(b, t, "REFERENCES") {
            let clause = ddl_reference(
                &mut d,
                to,
                vec![ColumnId { raw: column as u32 }],
                Vec::new(),
            )?;
            sites.references.push(clause);
        } else if tok_is(b, t, "GENERATED") || tok_is(b, t, "AS") {
            if tok_is(b, t, "GENERATED") {
                if d.is_word("ALWAYS") {
                    d.take();
                }
                d.expect("AS")?;
            }
            let open = d.peek();
            if !tok_punct(b, open, b'(') || tok_after(open) > to {
                return Err(Error::Sql(open.off));
            }
            let (_, next) = ddl_check(b, open, to)?;
            d.at = next;
            if d.is_word("STORED") || d.is_word("VIRTUAL") {
                let _ = d.take();
            }
        } else if tok_is(b, t, "FOREIGN") {
            return Err(Error::Sql(t.off));
        } else {
            return Err(Error::Sql(t.off));
        }
        if sites.collect {
            let following = d.peek();
            let next = if following.off < to {
                following.off
            } else {
                to
            };
            sites.rules.push(RuleSite {
                column: Some(column),
                name: named,
                keyword: t,
                start,
                end: d.at,
                next,
                to,
            });
        }
        named = None;
    }
    ddl_end_segment(b, d.at, to)?;
    cols.push(col);
    Ok(())
}

pub fn ddl_table_key_in(
    b: &[u8],
    d: &mut Ddl<'_>,
    cols: &[ColDdl],
    col_idx: &SecureMap<Str, u64>,
    to: u64,
    at: u64,
    primary: bool,
    conflicts: ConflictMode,
) -> Result<KeyDef, Error> {
    let open = d.peek();
    if !tok_punct(b, open, b'(') || tok_after(open) > to {
        return Err(Error::Sql(open.off));
    }
    let close = find_close_paren(b, open.off);
    if close >= to || close >= b.len() as u64 {
        return Err(Error::Sql(open.off));
    }
    if !tok_punct(b, lex_at(b, close), b')') {
        return Err(Error::Sql(open.off));
    }
    let parts = ddl_key_parts_in(b, open.off, close, cols, col_idx, primary)?;
    d.at = close + 1;
    ddl_conflict(d, to, conflicts)?;
    if primary && d.is_word("AUTOINCREMENT") {
        return Err(Error::Sql(d.peek().off));
    }
    ddl_end_segment(b, d.at, to)?;
    Ok(KeyDef {
        primary,
        column_level: false,
        at,
        parts,
    })
}

/// Parses one table constraint (PRIMARY KEY, UNIQUE or CHECK) and appends it.
pub fn ddl_table_constraint(
    b: &[u8],
    from: u64,
    to: u64,
    cols: &[ColDdl],
    keys: &mut Vec<KeyDef>,
    checks: &mut Vec<Str>,
    sites: &mut DefinitionSites,
) -> Result<(), Error> {
    let empty = SecureMap::with_key(default_hash_key());
    ddl_table_constraint_in(
        b,
        from,
        to,
        cols,
        &empty,
        ConflictMode::AbortOnly,
        keys,
        checks,
        sites,
    )
}

pub fn ddl_table_constraint_in(
    b: &[u8],
    from: u64,
    to: u64,
    cols: &[ColDdl],
    col_idx: &SecureMap<Str, u64>,
    conflicts: ConflictMode,
    keys: &mut Vec<KeyDef>,
    checks: &mut Vec<Str>,
    sites: &mut DefinitionSites,
) -> Result<(), Error> {
    let mut d = Ddl { b, at: from };
    let mut named: Option<Token> = None;
    if d.is_word("CONSTRAINT") {
        d.take();
        let cn = d.take_name()?;
        named = Some(cn);
        if tok_after(cn) > to {
            return Err(Error::Sql(cn.off));
        }
    }
    let kw = d.peek();
    if tok_is(b, kw, "PRIMARY") {
        d.take();
        d.expect("KEY")?;
        keys.push(ddl_table_key_in(
            b, &mut d, cols, col_idx, to, kw.off, true, conflicts,
        )?);
    } else if tok_is(b, kw, "UNIQUE") {
        d.take();
        keys.push(ddl_table_key_in(
            b, &mut d, cols, col_idx, to, kw.off, false, conflicts,
        )?);
    } else if tok_is(b, kw, "CHECK") {
        d.take();
        let open = d.peek();
        if !tok_punct(b, open, b'(') || tok_after(open) > to {
            return Err(Error::Sql(open.off));
        }
        let (text, next) = ddl_check(b, open, to)?;
        checks.push(text);
        d.at = next;
        ddl_conflict(&mut d, to, conflicts)?;
        ddl_end_segment(b, d.at, to)?;
    } else if tok_is(b, kw, "FOREIGN") {
        d.take();
        d.expect("KEY")?;
        let parts = reference_names(&mut d)?;
        let mut columns: Vec<ColumnId> = Vec::new();
        for &part in parts.iter() {
            let Some(i) = ddl_col_index_in(cols, col_idx, &span_text(b, part)) else {
                return Err(Error::Sql(part.off));
            };
            columns.push(ColumnId { raw: i as u32 });
        }
        d.expect("REFERENCES")?;
        let clause = ddl_reference(&mut d, to, columns, parts)?;
        sites.references.push(clause);
        ddl_end_segment(b, d.at, to)?;
    } else {
        return Err(Error::Sql(kw.off));
    }
    if sites.collect {
        sites.rules.push(RuleSite {
            column: None,
            name: named,
            keyword: kw,
            start: from,
            end: d.at,
            next: to,
            to,
        });
    };
    Ok(())
}

pub fn ddl_sig_eq(a: &[KeySig], b: &[KeySig]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i: u64 = 0;
    while i < a.len() as u64 {
        if a[i as usize].column != b[i as usize].column || a[i as usize].coll != b[i as usize].coll
        {
            return false;
        }
        i += 1;
    }
    true
}

pub fn ddl_auto_name(table: &str, n: u64) -> Str {
    let mut out = Str::with_capacity(17 + table.len() + 8);
    out.push_str("sqlite_autoindex_");
    out.push_str(table);
    out.push('_');
    out.push_str(&n.to_text());
    out
}

/// Builds the automatic-index set. A later primary key absorbs an identical earlier
/// unique index (keeping its name, number and sort order); a duplicate unique is
/// dropped; a WITHOUT ROWID primary key occupies a number but stores no index row.
pub fn ddl_sig_key(sig: &[KeySig]) -> Str {
    let mut out = Str::with_capacity((sig.len() as u64 * 6) as usize);
    for &part in sig.iter() {
        out.push_str(&(part.column as u64).to_text());
        out.push_str(
            &(match part.coll {
                Collation::Binary => Str::lit("b,"),
                Collation::NoCase => Str::lit("n,"),
                Collation::RTrim => Str::lit("r,"),
                Collation::Unknown => Str::lit("u,"),
            }),
        );
    }
    out
}

pub fn ddl_autos(
    keys: &[KeyDef],
    specs: &[ColSpec],
    table: &str,
    alias: Option<u64>,
    without_rowid: bool,
    hash_key: SipKey,
    out: &mut Vec<DbIndex>,
) -> (Vec<IndexKey>, Option<u64>) {
    let mut lives: Vec<LiveIndex> = Vec::new();
    let use_map = keys.len() > 16;
    // keys.len() is not bounded by segs.len() <= 16_384: ddl_column appends one entry per repeated inline UNIQUE (bounded instead by MAX_SQL_BYTES); cap initial capacity and let SecureMap grow on demand.
    let sig_cap: u64 = if keys.len() > 2_048 {
        2_048
    } else {
        keys.len() as u64
    };
    let mut sig_idx = if use_map {
        SecureMap::with_key_and_capacity(hash_key, sig_cap)
    } else {
        SecureMap::with_key(hash_key)
    };
    let mut next: u64 = 0;
    let mut ki: u64 = 0;
    while ki < keys.len() as u64 {
        let kd = &keys[ki as usize];
        let mut full: Vec<IndexKey> = Vec::new();
        let mut sig: Vec<KeySig> = Vec::new();
        for &part in kd.parts.iter() {
            let coll = match part.coll {
                Some(c) => c,
                None => specs[part.column as usize].coll,
            };
            full.push(IndexKey {
                column: part.column as u32,
                coll,
                desc: part.desc,
            });
            sig.push(KeySig {
                column: part.column as u32,
                coll,
            });
        }
        let sig_k = if use_map {
            ddl_sig_key(&sig)
        } else {
            Str::new()
        };
        let found = if use_map {
            sig_idx.get_cloned(&sig_k)
        } else {
            let mut f: Option<u64> = None;
            let mut li: u64 = 0;
            while li < lives.len() as u64 {
                if ddl_sig_eq(&lives[li as usize].sig, &sig) {
                    f = Some(li);
                    break;
                }
                li += 1;
            }
            f
        };
        if kd.primary {
            if let Some(_a) = alias {
                // INTEGER PRIMARY KEY is the rowid itself: no index, no number.
            } else if let Some(m) = found {
                let mi = m;
                lives[mi as usize].primary = true;
                if without_rowid {
                    lives[mi as usize].auto = false;
                }
            } else {
                next += 1;
                let live = LiveIndex {
                    sig,
                    full,
                    auto: !without_rowid,
                    number: next,
                    primary: true,
                };
                if use_map {
                    sig_idx.insert(sig_k, lives.len() as u64);
                }
                lives.push(live);
            }
        } else if found.is_none() {
            next += 1;
            if use_map {
                sig_idx.insert(sig_k, lives.len() as u64);
            }
            lives.push(LiveIndex {
                sig,
                full,
                auto: true,
                number: next,
                primary: false,
            });
        }
        ki += 1;
    }
    let mut primary: Vec<IndexKey> = Vec::new();
    let mut number: Option<u64> = None;
    for live in lives.iter() {
        if live.primary {
            number = Some(live.number);
            for &key in live.full.iter() {
                if !without_rowid || key_slot(&primary, key).is_none() {
                    primary.push(key);
                }
            }
        }
        if live.auto {
            out.push(ddl_auto_index(table, live));
        }
    }
    (primary, number)
}

pub fn ddl_auto_index(table: &str, live: &LiveIndex) -> DbIndex {
    let ix_keys = live.full.clone();
    DbIndex {
        name: ddl_auto_name(table, live.number),
        table: table.to_text(),
        root: 0,
        unique: true,
        layout: IndexLayout {
            arity: ix_keys.len() as u64,
            keys: ix_keys,
        },
        sql: Str::new(),
        predicate: Str::new(),
    }
}

pub fn ddl_strict_type(decl: &str, at: u64) -> Result<StrictClass, Error> {
    let t = decl.trim_ascii();
    if name_eq(t, "INT") || name_eq(t, "INTEGER") {
        return Ok(StrictClass::Int);
    }
    if name_eq(t, "REAL") {
        return Ok(StrictClass::Real);
    }
    if name_eq(t, "TEXT") {
        return Ok(StrictClass::Text);
    }
    if name_eq(t, "BLOB") {
        return Ok(StrictClass::Blob);
    }
    if name_eq(t, "ANY") {
        return Ok(StrictClass::Any);
    }
    Err(Error::Sql(at))
}

/// Parses and validates CREATE TABLE [IF NOT EXISTS] [main.]name (...) (rejecting TEMP/TEMPORARY).
/// Delegates with the all-zero `default_hash_key()`; keyed callers use `write_table_with_key`.
pub fn write_table(sql: &str) -> Result<WriteDef, Error> {
    write_table_with_key(sql, default_hash_key())
}

/// Parses and validates CREATE TABLE [IF NOT EXISTS] [main.]name (...) using `key` for its keyed parse maps (rejecting TEMP/TEMPORARY).
pub fn write_table_with_key(sql: &str, key: SipKey) -> Result<WriteDef, Error> {
    write_table_with_key_mode(sql, key, DefaultExprMode::Strict)
}

pub fn write_table_with_key_mode(
    sql: &str,
    key: SipKey,
    mode: DefaultExprMode,
) -> Result<WriteDef, Error> {
    let mut sites = DefinitionSites {
        references: Vec::new(),
        collect: false,
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    table_definition_with_key_mode(sql, &mut sites, key, mode)
}

/// Parses a stored CREATE TABLE for read-only metadata, allowing valid non-ABORT
/// ON CONFLICT clauses alongside deferred DEFAULT expressions.
pub fn read_table_with_key(sql: &str, key: SipKey) -> Result<WriteDef, Error> {
    let mut sites = DefinitionSites {
        references: Vec::new(),
        collect: false,
        table: None,
        close: 0,
        segments: Vec::new(),
        rules: Vec::new(),
    };
    table_definition_with_key_in(
        sql,
        &mut sites,
        key,
        DefaultExprMode::DeferUnsupported,
        ConflictMode::AnyValid,
    )
}

pub fn table_definition_with_key_mode(
    sql: &str,
    sites: &mut DefinitionSites,
    hash_key: SipKey,
    mode: DefaultExprMode,
) -> Result<WriteDef, Error> {
    table_definition_with_key_in(sql, sites, hash_key, mode, ConflictMode::AbortOnly)
}

pub fn table_definition_with_key_in(
    sql: &str,
    sites: &mut DefinitionSites,
    hash_key: SipKey,
    mode: DefaultExprMode,
    conflicts: ConflictMode,
) -> Result<WriteDef, Error> {
    let b = sql.as_bytes();
    if sql.is_empty() {
        return Err(Error::Sql(0));
    }
    if sql.len() as u64 > MAX_SQL_BYTES {
        return Err(Error::Unsupported);
    }
    let mut d = Ddl { b, at: 0 };
    d.expect("CREATE")?;
    if d.is_word("TEMP") || d.is_word("TEMPORARY") {
        return Err(Error::Unsupported);
    }
    d.expect("TABLE")?;
    ddl_if_clause(&mut d, true)?;
    let q = ddl_qualified(&mut d)?;
    if let Some(s) = q.schema
        && !name_eq(&span_text(b, s), "main")
    {
        return Err(Error::Unsupported);
    }
    let name = span_text(b, q.name);
    // .DeferUnsupported is restricted to parsing already-stored schema rows;
    // new CREATE TABLE DDL runs under .Strict and still rejects sqlite_stat*.
    let allow_internal = name_eq(&name, "sqlite_sequence")
        || (matches!(mode, DefaultExprMode::DeferUnsupported) && is_stat_table(&name));
    if !allow_internal {
        ddl_reserved(&name, q.name.off)?;
    }
    let after_name = tok_after(q.name);
    if d.is_word("AS") {
        return Err(Error::Unsupported);
    }
    let open_t = d.peek();
    if !tok_punct(b, open_t, b'(') {
        return Err(Error::Sql(open_t.off));
    }
    let open = open_t.off;
    let (close, segs) = match split_paren_items(b, open, 16_384) {
        ParenScan::Items { close, items } => (close, items),
        ParenScan::TooMany(_) => return Err(Error::Unsupported),
        ParenScan::Unclosed => return Err(Error::Sql(open)),
    };
    if segs.is_empty() {
        return Err(Error::Sql(open));
    }
    let mut cols: Vec<ColDdl> = Vec::new();
    let mut keys: Vec<KeyDef> = Vec::new();
    let mut checks: Vec<Str> = Vec::new();
    let mut seen_table = false;
    let mut col_idx = SecureMap::with_key(hash_key);
    let mut si: u64 = 0;
    while si < segs.len() as u64 {
        let from = segs[si as usize].0;
        let to = segs[si as usize].1;
        let start = lex_at(b, from);
        if start.kind == TK_END || start.kind == TK_BAD || start.off >= to {
            return Err(Error::Sql(if start.kind == TK_END {
                from
            } else {
                start.off
            }));
        }
        if ddl_table_constraint_start(b, start) {
            // Loop invariant: cols.len() <= 2_000 from here on.
            if !seen_table && cols.len() >= 16 {
                col_idx = SecureMap::with_key_and_capacity(hash_key, cols.len() as u64);
                for ci in 0..cols.len() as u64 {
                    let k = admit_fold_name(&cols[ci as usize].name);
                    if !col_idx.contains(&k) {
                        col_idx.insert(k, ci);
                    }
                }
            }
            seen_table = true;
            ddl_table_constraint_in(
                b,
                from,
                to,
                &cols,
                &col_idx,
                conflicts,
                &mut keys,
                &mut checks,
                sites,
            )?;
        } else {
            if seen_table {
                return Err(Error::Sql(start.off));
            }
            {
                let column = cols.len() as u64;
                ddl_column(
                    b,
                    from,
                    to,
                    column,
                    mode,
                    conflicts,
                    &mut cols,
                    &mut keys,
                    &mut checks,
                    sites,
                )
            }?;
            if cols.len() > 2_000 {
                return Err(Error::Unsupported);
            }
        }
        si += 1;
    }
    if sites.collect {
        sites.table = Some(q.name);
        sites.close = close;
        sites.segments = segs;
    }
    if cols.is_empty() {
        return Err(Error::Sql(open));
    }
    d.at = close + 1;
    let mut without_rowid = false;
    let mut strict = false;
    let mut without_at = close;
    let mut have_opt = false;
    loop {
        let t = d.peek();
        if t.kind == TK_END || tok_punct(b, t, b';') {
            break;
        }
        if have_opt {
            if !d.punct(b',') {
                return Err(Error::Sql(t.off));
            }
            d.take();
        }
        let opt_at = d.peek().off;
        if d.accept("WITHOUT") {
            without_at = opt_at;
            d.expect("ROWID")?;
            without_rowid = true;
        } else if d.accept("STRICT") {
            strict = true;
        } else {
            return Err(Error::Sql(opt_at));
        }
        have_opt = true;
    }
    let rest_end = d.at;
    ddl_finish(b, d.at)?;
    let mut pk: Option<u64> = None;
    let mut pk_count: u64 = 0;
    let mut ki: u64 = 0;
    while ki < keys.len() as u64 {
        if keys[ki as usize].primary {
            pk_count += 1;
            if pk_count == 2 {
                return Err(Error::Sql(keys[ki as usize].at));
            }
            pk = Some(ki);
        }
        ki += 1;
    }
    if without_rowid && pk.is_none() {
        return Err(Error::Sql(without_at));
    }
    if cols.len() >= 16 {
        let mut dup_idx = SecureMap::with_key_and_capacity(hash_key, cols.len() as u64);
        let mut best_i = u64::MAX;
        let mut best_at: u64 = 0;
        for j in 0..cols.len() as u64 {
            let k = admit_fold_name(&cols[j as usize].name);
            if let Some(pi) = dup_idx.get_cloned(&k) {
                if pi < best_i {
                    best_i = pi;
                    best_at = cols[j as usize].at;
                }
            } else {
                dup_idx.insert(k, j);
            }
        }
        if best_i != u64::MAX {
            return Err(Error::Sql(best_at));
        }
    } else {
        let mut i: u64 = 0;
        while i < cols.len() as u64 {
            let mut j: u64 = i + 1;
            while j < cols.len() as u64 {
                if name_eq(&cols[i as usize].name, &cols[j as usize].name) {
                    return Err(Error::Sql(cols[j as usize].at));
                }
                j += 1;
            }
            i += 1;
        }
    }
    let canonical = ddl_canonical(
        "CREATE TABLE ",
        &raw_text(b, q.name),
        &b[after_name as usize..rest_end as usize],
    )?;
    let mut specs = parse_create_table(&canonical);
    if specs.len() != cols.len() {
        return Err(Error::Sql(open));
    }
    for si in 0..specs.len() as u64 {
        if !name_eq(&specs[si as usize].name, &cols[si as usize].name) {
            return Err(Error::Sql(cols[si as usize].at));
        }
    }
    let mut alias: Option<u64> = None;
    if let Some(p) = pk
        && keys[p as usize].parts.len() == 1
    {
        let part = keys[p as usize].parts[0];
        if decl_eq_integer(&specs[part.column as usize].decl)
            && !(keys[p as usize].column_level && part.desc)
        {
            // SQLite first treats this as a rowid alias. Conversion to
            // WITHOUT ROWID creates its primary index after all UNIQUEs.
            if without_rowid {
                let mut deferred = remove_at(&mut keys, p).map_err(|_| Error::Corrupt)?;
                // Reconstructed as an index on the bare alias column.
                deferred.parts[0].coll = None;
                keys.push(deferred);
            } else {
                alias = Some(part.column);
            }
        }
    }
    let mut is_pk = vec![false; cols.len()];
    for kd in keys.iter() {
        if kd.primary {
            for &part in kd.parts.iter() {
                is_pk[part.column as usize] = true;
            }
        }
    }
    let mut classes: Vec<StrictClass> = Vec::new();
    for si in 0..specs.len() as u64 {
        let member = si;
        specs[si as usize].pk = is_pk[member as usize];
        specs[si as usize].integer_pk = false;
        if let Some(a) = alias
            && a == member
        {
            specs[si as usize].integer_pk = true;
        }
        if strict {
            let class = ddl_strict_type(&specs[si as usize].decl, cols[si as usize].at)?;
            if matches!(class, StrictClass::Any) {
                specs[si as usize].affinity = Affinity::Blob;
            }
            classes.push(class);
        }
    }
    let mut required: Vec<bool> = Vec::new();
    for si in 0..cols.len() as u64 {
        let member = si;
        let mut is_alias = false;
        if let Some(a) = alias
            && a == member
        {
            is_alias = true;
        }
        let req = cols[si as usize].not_null
            || (is_pk[member as usize] && !is_alias && (without_rowid || strict));
        required.push(req);
    }
    let mut rowid_alias: Option<u32> = None;
    if let Some(a) = alias {
        rowid_alias = Some(a as u32);
    }
    let mut autoinc: Option<u32> = None;
    let mut plain_cols: u64 = 0;
    for si in 0..specs.len() as u64 {
        if !specs[si as usize].generated {
            plain_cols += 1;
        }
    }
    if plain_cols == 0 {
        return Err(Error::Sql(open));
    }
    for si in 0..specs.len() as u64 {
        if specs[si as usize].generated {
            if !matches!(specs[si as usize].dflt, Dflt::None) {
                return Err(Error::Sql(cols[si as usize].at));
            }
            if specs[si as usize].pk {
                return Err(Error::Sql(cols[si as usize].at));
            }
            if specs[si as usize].generated_expr.is_empty() {
                return Err(Error::Sql(cols[si as usize].at));
            }
        }
        if specs[si as usize].autoincrement {
            if without_rowid
                || specs[si as usize].generated
                || !(specs[si as usize].pk
                    && alias == Some(si)
                    && decl_eq_integer(&specs[si as usize].decl))
            {
                return Err(Error::Sql(cols[si as usize].at));
            }
            if autoinc.is_some() {
                return Err(Error::Sql(cols[si as usize].at));
            }
            autoinc = Some(si as u32);
        }
    }
    let mut autos: Vec<DbIndex> = Vec::new();
    let (primary, primary_index) = ddl_autos(
        &keys,
        &specs,
        &name,
        alias,
        without_rowid,
        hash_key,
        &mut autos,
    );
    let mut table = Table {
        name,
        root: 0,
        sql: canonical,
        cols: specs,
        rowid_alias,
        without_rowid,
        autoincrement: autoinc,
        cluster: None,
        generated: Vec::new(),
        generated_order: Vec::new(),
    };
    populate_generated(&mut table)?;
    Ok(WriteDef {
        table,
        required,
        strict: classes,
        checks,
        primary,
        primary_index,
        autos,
        has_references: !sites.references.is_empty(),
    })
}

/// Parses and validates CREATE [UNIQUE] INDEX [IF NOT EXISTS] [main.]name ON table (...) [WHERE predicate].
/// Expression index keys are refused (only table columns with optional COLLATE and ASC/DESC are accepted).
/// Partial-index `WHERE` predicates are accepted when non-empty and validated by `bind_partial_expr`
/// (a single scalar expression over `table`; qualified columns and `rowid` are permitted, while
/// parameters, subqueries, aggregates, window functions, non-deterministic functions (including
/// date/time calls with literal `'now'`, `'localtime'`, `'utc'`, or `'subsec'` arguments;
/// non-literal date/time arguments are not statically rejected), unbalanced parentheses, and trailing
/// `LIMIT`/`OFFSET` clauses are refused),
/// stored in `DbIndex.predicate`, and maintained on writes. The planner uses a partial index only for
/// explicit `INDEXED BY` on a direct single-table query whose `WHERE` syntactically implies its predicate.
pub fn write_index(sql: &str, table: &Table) -> Result<DbIndex, Error> {
    let b = sql.as_bytes();
    if sql.is_empty() {
        return Err(Error::Sql(0));
    }
    if sql.len() as u64 > MAX_SQL_BYTES {
        return Err(Error::Unsupported);
    }
    let mut d = Ddl { b, at: 0 };
    d.expect("CREATE")?;
    if d.is_word("TEMP") || d.is_word("TEMPORARY") {
        return Err(Error::Unsupported);
    }
    let unique = d.accept("UNIQUE");
    d.expect("INDEX")?;
    ddl_if_clause(&mut d, true)?;
    let q = ddl_qualified(&mut d)?;
    if let Some(s) = q.schema
        && !name_eq(&span_text(b, s), "main")
    {
        return Err(Error::Unsupported);
    }
    let name = span_text(b, q.name);
    ddl_reserved(&name, q.name.off)?;
    let after_name = tok_after(q.name);
    d.expect("ON")?;
    let on = d.take_name()?;
    if !name_eq(&span_text(b, on), &table.name) {
        return Err(Error::Sql(on.off));
    }
    if d.punct(b'.') {
        return Err(Error::Sql(d.peek().off));
    }
    let open = d.peek();
    if !tok_punct(b, open, b'(') {
        return Err(Error::Sql(open.off));
    }
    let (close, items) = match split_paren_items(b, open.off, 2_000) {
        ParenScan::Items { close, items } => (close, items),
        ParenScan::TooMany(_) => return Err(Error::Unsupported),
        ParenScan::Unclosed => return Err(Error::Sql(open.off)),
    };
    if items.is_empty() {
        return Err(Error::Unsupported);
    }
    let mut keys: Vec<IndexKey> = Vec::new();
    for &item in items.iter() {
        let mut kd = Ddl { b, at: item.0 };
        let t = kd.peek();
        if !index_column_token(b, t) || tok_after(t) > item.1 {
            return Err(Error::Unsupported);
        }
        let Some(ci) = table.col_index(&span_text(b, t)) else {
            // This may be a function or a literal, not a broken column reference.
            // SQLite can store a double-quoted string when no column matches.
            if tok_punct(b, lex_at(b, tok_after(t)), b'(')
                || tok_is(b, t, "TRUE")
                || tok_is(b, t, "FALSE")
                || (t.kind == TK_QUOTED && b[t.off as usize] == b'"')
            {
                return Err(Error::Unsupported);
            }
            return Err(Error::Sql(t.off));
        };
        kd.take();
        let mut coll = table.cols[ci as usize].coll;
        if kd.is_word("COLLATE") {
            kd.take();
            let n = kd.take_name()?;
            let c = collation(&span_text(b, n));
            if matches!(c, Collation::Unknown) {
                return Err(Error::Unsupported);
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
            return Err(Error::Unsupported);
        }
        keys.push(IndexKey {
            column: ci as u32,
            coll,
            desc,
        });
    }
    let mut rest_end: u64 = close + 1;
    let mut after = Ddl { b, at: rest_end };
    let mut predicate = Str::new();
    if after.is_word("WHERE") {
        let w = after.take();
        let p_at = tok_after(w);
        let p_end = sql_extent(b, p_at)?.end;
        if p_at >= p_end {
            return Err(Error::Sql(p_at));
        }
        predicate = raw_text(
            b,
            Token {
                kind: TK_IDENT,
                off: p_at,
                len: p_end - p_at,
            },
        )
        .trim_ascii()
        .to_text();
        if predicate.is_empty() {
            return Err(Error::Sql(p_at));
        }
        rest_end = p_end;
    }
    ddl_finish(b, rest_end)?;
    if !predicate.is_empty() {
        let _ = bind_partial_expr(table, &predicate)?;
    }
    let prefix = if unique {
        Str::lit("CREATE UNIQUE INDEX ")
    } else {
        Str::lit("CREATE INDEX ")
    };
    let canonical = ddl_canonical(
        &prefix,
        &raw_text(b, q.name),
        &b[after_name as usize..rest_end as usize],
    )?;
    Ok(DbIndex {
        name,
        table: table.name.to_text(),
        root: 0,
        unique,
        layout: IndexLayout {
            arity: keys.len() as u64,
            keys,
        },
        sql: canonical,
        predicate,
    })
}

/// The object name a CREATE [UNIQUE] TABLE|INDEX or DROP TABLE|INDEX statement acts on.
/// IF NOT EXISTS and IF EXISTS are accepted, and any schema qualifier is returned past.
/// Rejects DROP TABLE targeting sqlite_master/sqlite_schema (unqualified, main, or temp)
/// or sqlite_temp_master/sqlite_temp_schema (unqualified or temp).
pub fn ddl_name(sql: &str) -> Result<Str, Error> {
    let b = sql.as_bytes();
    if sql.is_empty() {
        return Err(Error::Sql(0));
    }
    if sql.len() as u64 > MAX_SQL_BYTES {
        return Err(Error::Unsupported);
    }
    let mut d = Ddl { b, at: 0 };
    let verb = d.peek();
    if tok_is(b, verb, "CREATE") {
        d.take();
        if d.is_word("TEMP") || d.is_word("TEMPORARY") {
            d.take();
            if d.is_word("INDEX") {
                return Err(Error::Sql(d.peek().off));
            }
        }
        let mut kind = false;
        if d.accept("UNIQUE") {
            d.expect("INDEX")?;
            kind = true;
        } else if d.is_word("TABLE") || d.is_word("INDEX") {
            if d.is_word("INDEX") {
                kind = true;
            }
            d.take();
        } else {
            return Err(Error::Unsupported);
        }
        ddl_if_clause(&mut d, true)?;
        let q = ddl_qualified(&mut d)?;
        let name = span_text(b, q.name);
        let after = d.peek();
        if kind {
            if !tok_is(b, after, "ON") {
                return Err(Error::Sql(after.off));
            }
        } else if !tok_punct(b, after, b'(') && !tok_is(b, after, "AS") {
            return Err(Error::Sql(after.off));
        }
        return Ok(name);
    }
    if tok_is(b, verb, "DROP") {
        d.take();
        let is_table = d.is_word("TABLE");
        if !is_table && !d.is_word("INDEX") {
            return Err(Error::Unsupported);
        }
        d.take();
        ddl_if_clause(&mut d, false)?;
        let q = ddl_qualified(&mut d)?;
        ddl_finish(b, d.at)?;
        let name = span_text(b, q.name);
        if is_table {
            let schema = match q.schema {
                Some(s) => Some(span_text(b, s)),
                None => None,
            };
            let is_main = match &schema {
                None => true,
                Some(s) => name_eq(s, "main"),
            };
            let is_temp = match &schema {
                None => true,
                Some(s) => name_eq(s, "temp"),
            };
            if ((is_main || is_temp)
                && (name_eq(&name, "sqlite_master") || name_eq(&name, "sqlite_schema")))
                || (is_temp
                    && (name_eq(&name, "sqlite_temp_master")
                        || name_eq(&name, "sqlite_temp_schema")))
            {
                return Err(Error::Sql(q.name.off));
            }
        }
        return Ok(name);
    }
    Err(Error::Unsupported)
}
