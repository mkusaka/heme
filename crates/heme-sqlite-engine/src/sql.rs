pub mod bind;
pub mod clauses;
pub mod eval;
pub mod expr;
pub mod lexer;
pub mod nested;
pub mod parameters;
pub mod slots;
pub use bind::*;
pub use clauses::*;
pub use eval::*;
pub use expr::*;
pub use lexer::*;
pub use nested::*;
pub use parameters::*;
pub use slots::*;

use crate::*;

// The SQL front end: a zero-copy lexer and a Pratt expression parser for the SELECT
// subset this engine executes, plus the `CREATE TABLE`/`CREATE INDEX` DDL reader.
// Expressions live in one flat arena indexed by `ExprId`, never boxed.
pub const CMP_EQ: u8 = 10;

pub const CMP_NE: u8 = 11;

pub const CMP_LT: u8 = 12;

pub const CMP_LE: u8 = 13;

pub const CMP_GT: u8 = 14;

pub const CMP_GE: u8 = 15;

pub const BIN_AND: u8 = 20;

pub const BIN_OR: u8 = 21;

/// The pseudo-column index that names the rowid in a folded comparison.
pub const ROWID_COL: u32 = 0xffff_ffff;

pub const NO_TRIGGER_OUTER_COL: u32 = 0xffff_fffe;

pub const CMP_IS: u8 = 16;

pub const CMP_IS_NOT: u8 = 17;

pub const ROW_OP_BETWEEN: u8 = 240;

pub const ROW_OP_CASE: u8 = 241;

pub const ROW_OP_ASSIGN: u8 = 242;

pub const OP_CONCAT: u8 = 6;

pub const OP_SHL: u8 = 7;

pub const OP_SHR: u8 = 8;

pub const OP_AND: u8 = 9;

pub const OP_OR: u8 = 18;

pub const OP_ARROW: u8 = 22;

pub const OP_ARROW2: u8 = 23;

pub const MAX_EXPR_DEPTH: u32 = 96;

pub const MAX_STORED_READ_TOKENS: u64 = 8_192;

// Portability ceilings matching compat/sqlite3_shim.c (SQLITE_LIMIT_FUNCTION_ARG,
// SQLITE_LIMIT_COLUMN) and tested 127-limit SQLite builds; upstream SQLite raised
// the default SQLITE_MAX_FUNCTION_ARG from 127 to 1000 in 3.48.0.
pub const MAX_CALL_ARGS: u64 = 127;

pub const MAX_CALL_ORDER_TERMS: u64 = 2_000;

/// A typed handle into a query's expression arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExprId {
    pub raw: u32,
}

pub fn expr_id(raw: u64) -> ExprId {
    ExprId { raw: raw as u32 }
}

/// Marks an unnegated numeric `.Lit` node whose first unary `-` needs special
/// folding, disambiguated by `Val`: `.Int(std.i64.MIN)` is hex
/// `0x8000000000000000`, `.Real(+0.0)` is a positive-zero float literal, and
/// `.Real(9223372036854775808.0)` is decimal `9223372036854775808`.
pub const EXPR_HINT_NEG_LIT: u8 = 1;

pub const EXPR_HINT_STRIP_DECL_COLL: u8 = 2;

pub const EXPR_HINT_QUOTED: u8 = 4;

pub const EXPR_HINT_BET_TRUE: u8 = 8;

pub const EXPR_HINT_BET_FALSE: u8 = 16;

pub const EXPR_HINT_EMPTY_IN_SUB: u8 = 32;

pub const EXPR_HINT_SCALAR_SUB: u8 = 64;

pub const EXPR_HINT_LIFTED_IN: u8 = 128;

/// JSON subtype provenance for a materialized `.Lit` node:
/// - `Tvf`: TVF `.value` column or a scalar subquery preserving its subtype.
/// - `Fn`: pinned non-deterministic guard evaluating to `JsonText` with subtype capability.
/// - `FnPlain`: pinned guard with subtype capability that yielded a non-JSON value on this row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonLit {
    None,
    Tvf,
    Fn,
    FnPlain,
}

/// One expression node; `Col` holds a resolved table column index.
#[derive(Clone, Copy, Debug)]
pub struct ExprNode {
    pub kind: ExprKind,
    pub qualifier: Option<StrSpan>,
    /// Trigger `NEW`/`OLD` slot (or `ROWID_COL`), or `NO_TRIGGER_OUTER_COL`.
    /// Kept right after `qualifier` so `ExprNode` stays 72 bytes (`48 + 12 + 4 + 8`).
    pub outer_col: u32,
    pub in_main: bool,
    pub no_alias: bool,
    pub from_outer: bool,
    pub hint: u8,
    pub json_lit: JsonLit,
    pub affinity: Affinity,
    pub register_coll: Option<Collation>,
    pub collate: Option<Collation>,
}

/// The expression forms this engine evaluates.
#[derive(Clone, Copy, Debug)]
pub enum ExprKind {
    Lit(Val),
    Extension(u32),
    Col(u32),
    Rowid,
    Star,
    Neg(ExprId),
    Not(ExprId),
    Bin(ExprBin),
    CmpCol(CmpCol),
    And(ExprId, ExprId),
    Or(ExprId, ExprId),
    IsNull(BoolArg),
    InList(InList),
    SetTest(SetTest),
    Between(BetweenArg),
    Like(LikeArg),
    Alias(ExprId),
    Truth(bool),
    Positive(ExprId),
    Agg(u32),
    Win(u32),
    Call(Call),
    Name(StrSpan),
}

/// A binary comparison or arithmetic node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExprBin {
    pub op: u8,
    pub lhs: ExprId,
    pub rhs: ExprId,
}

/// A comparison of one column against a constant, folded at bind time.
#[derive(Clone, Copy, Debug)]
pub struct CmpCol {
    pub col: u32,
    pub op: u8,
    pub lit: Val,
    pub aff: Affinity,
    pub coll: Collation,
}

/// `operand IS [NOT] NULL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoolArg {
    pub operand: ExprId,
    pub negated: bool,
}

/// `operand [NOT] IN (first..first+count)` over `Query.args`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InList {
    pub operand: ExprId,
    pub first: u32,
    pub count: u32,
    pub negated: bool,
}

/// `operand [NOT] BETWEEN lo AND hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BetweenArg {
    pub operand: ExprId,
    pub lo: ExprId,
    pub hi: ExprId,
    pub negated: bool,
}

/// `operand [NOT] LIKE pattern`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LikeArg {
    pub operand: ExprId,
    pub pattern: ExprId,
    pub escape: Option<ExprId>,
    pub negated: bool,
    pub fast_mode: u8,
    pub fast_p0: u16,
    pub fast_len: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    Count,
    Sum,
    Min,
    Max,
    Avg,
    Total,
    Concat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AggArg {
    pub func: Aggregate,
    pub arg: Option<ExprId>,
    pub separator: Option<ExprId>,
    pub filter: Option<ExprId>,
    pub distinct: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreFn {
    Substr,
    Instr,
    Replace,
    Trim,
    LTrim,
    RTrim,
    Round,
    Sign,
    Quote,
    Unhex,
    Zeroblob,
    Likely,
    Unlikely,
    Likelihood,
    Printf,
    Concat,
    ConcatWs,
    Glob,
    Like,
    Unicode,
    Random,
    RandomBlob,
    SqliteVersion,
    Soundex,
    Changes,
    TotalChanges,
    LastInsertRowid,
    FtsMatch,
    FtsCheck,
    Bm25,
    FtsBm25,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFn {
    Date,
    Time,
    Datetime,
    JulianDay,
    UnixEpoch,
    Strftime,
    Timediff,
    CurrentDate,
    CurrentTime,
    CurrentTimestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonFn {
    Json,
    JsonValid,
    JsonType,
    JsonExtract,
    JsonArray,
    JsonObject,
    JsonArrayLength,
    JsonQuote,
    JsonSet,
    JsonInsert,
    JsonReplace,
    JsonRemove,
    JsonPatch,
    JsonErrorPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathFn {
    Acos,
    Acosh,
    Asin,
    Asinh,
    Atan,
    Atan2,
    Atanh,
    Ceil,
    Cos,
    Cosh,
    Degrees,
    Exp,
    Floor,
    Ln,
    Log,
    Log10,
    Log2,
    Mod,
    Pi,
    Pow,
    Radians,
    Sin,
    Sinh,
    Sqrt,
    Tan,
    Tanh,
    Trunc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Abs,
    Length,
    Octets,
    TypeOf,
    Lower,
    Upper,
    Hex,
    Coalesce,
    NullIf,
    If,
    SearchedCase,
    SimpleCase,
    Cast(Affinity),
    Char,
    BitNot,
    Least,
    Greatest,
    Core(CoreFn),
    Date(DateFn),
    Json(JsonFn),
    Math(MathFn),
}

#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub func: Scalar,
    pub first: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    First,
    Inner,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullPlacement {
    Native,
    First,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TvfKind {
    None,
    JsonEach,
    JsonTree,
}

#[derive(Clone, Debug)]
pub enum IndexHint {
    Auto,
    Table,
    Force(Str),
}

#[derive(Clone, Debug)]
pub struct Source {
    pub tvf_kind: TvfKind,
    pub tvf_args: Vec<ExprId>,
    pub tvf_lateral: bool,
    pub tvf_need_json: bool,
    pub tvf_need_root: bool,
    pub base: Option<u64>,
    pub uses: Vec<SlotUse>,
    pub values: Vec<OwnedVal>,
    pub hint: IndexHint,
    pub in_main: bool,
    pub is_main_table: bool,
    pub is_base_table: bool,
    pub after_with: bool,
    pub cross: bool,
    pub name: Str,
    pub alias: Option<Str>,
    pub sql: Str,
    pub join: JoinKind,
    pub on: Option<ExprId>,
    pub using_cols: Vec<Str>,
}

#[derive(Clone, Debug)]
pub struct CommonTable {
    pub name: Str,
    pub columns: Vec<Str>,
    pub sql: Str,
    pub base: Option<u64>,
    pub definition: Str,
    pub body_at: u32,
}

/// Lexical scope of non-trigger column references inside a subquery or aggregate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeRef {
    Empty,
    Local,
    Outer,
    Mixed,
}

#[derive(Clone, Copy, Debug)]
pub enum SubqueryKind {
    ScalarValue,
    Exists,
    Membership(ExprId, bool),
}

#[derive(Clone, Debug)]
pub struct Subquery {
    pub sql: Str,
    pub base: Option<u64>,
    pub probe: ExprId,
    pub target: ExprId,
    pub kind: SubqueryKind,
    pub after_with: bool,
    pub uses: Vec<SlotUse>,
    pub values: Vec<OwnedVal>,
    pub row_first: u32,
    pub row_count: u32,
    pub row_op: u8,
    pub row_swapped: bool,
    pub row_pair: u8,
    pub row_arms: u32,
    pub row_at: u32,
    pub per_row: bool,
    pub empty_in: bool,
    pub scope_ref: ScopeRef,
}

/// Computed bottom-up in expression order. A parent cannot refer to a later node.
#[derive(Clone, Copy, Debug)]
pub struct ExprFacts {
    pub aff: Affinity,
    pub declared: Option<Collation>,
    pub explicit: Option<Collation>,
    /// SQLite `EP_Collate`: set when a node or descendant carries `COLLATE`,
    /// even if `explicit` is `.None` (e.g. a tuple with a collation-less element 0).
    pub ep_collate: bool,
    pub depth: u32,
    pub aggregate: bool,
    pub window: bool,
    pub need: u64,
}

/// A byte span into the query text (for unresolved identifiers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrSpan {
    pub off: u32,
    pub len: u32,
}

/// One projected column.
#[derive(Clone, Debug)]
pub struct ProjCol {
    pub expr: ExprId,
    pub alias: Option<Str>,
    pub is_star: bool,
    pub label: Str,
}

/// One `ORDER BY` term. `ord` is the 1-based select-list position when the term was
/// written as a bare integer (SQLite's `ORDER BY 1`), resolved once stars expand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderKey {
    pub expr: ExprId,
    pub desc: bool,
    pub nulls: NullPlacement,
    pub is_ord: bool,
    pub ord: i64,
    pub ord_at: u32,
}

/// A `GROUP BY` term that was written as a bare integer, parallel to `group_by`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ordinal {
    pub is_ord: bool,
    pub n: i64,
    pub at: u32,
}

/// A column's parsed `DEFAULT`, materialized into `Query.lits` at bind time so a row
/// written before `ALTER TABLE ADD COLUMN` reads its declared value.
#[derive(Clone, Copy, Debug)]
pub struct ColDefault {
    pub col: u32,
    pub val: Val,
}

/// A parsed, unbound `SELECT`.
#[derive(Clone, Debug)]
pub struct OuterScope {
    pub name: Option<Str>,
    pub cols: Vec<ColSpec>,
    pub vals: Vec<OwnedVal>,
    pub rowid: i64,
    pub without_rowid: bool,
    pub rowid_null: bool,
    pub depth: u32,
    pub rowid_alias: Option<u32>,
    pub require_qualifier: bool,
    pub from_main: bool,
    pub parent_cols: Vec<u32>,
    pub track_table: Option<u32>,
    pub track_aliased: bool,
    pub track_cols: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct OuterTrackSite {
    pub expr: u32,
    pub table: u32,
    pub col: Option<u32>,
    pub aliased: bool,
}

#[derive(Clone, Debug)]
pub struct Query {
    pub outer: Option<OuterScope>,
    pub outer_extra: Vec<OuterScope>,
    pub uses_outer: bool,
    pub min_non_trig_depth: u32,
    pub min_outer_depth: u32,
    pub has_per_row_sub: bool,
    /// True for derived-table and CTE bodies whose bare/qualified column
    /// projections keep their written names (e.g. `rowid`/`oid`/`_rowid_`)
    /// rather than renaming to an INTEGER PRIMARY KEY column.
    pub derived: bool,
    pub has_empty_in_sub: bool,
    /// True when a `LIMIT`/`OFFSET` arena (or validated trigger subquery) calls a non-`INNOCUOUS` function.
    pub has_untrusted: bool,
    pub outer_refs: Vec<(u32, u32)>,
    pub per_row_need_cols: Vec<bool>,
    pub outer_track: Vec<OuterTrackSite>,
    pub sites: Vec<TokenSite>,
    pub operands: Vec<Operand>,
    pub syntax_ints: Vec<u32>,
    pub dup_coll_exprs: Vec<u32>,
    pub bounds: Vec<LimitPlan>,
    pub stepped: bool,
    pub exprs: Vec<ExprNode>,
    pub args: Vec<ExprId>,
    pub facts: Vec<ExprFacts>,
    pub lits: Vec<u8>,
    pub cols: Vec<ProjCol>,
    pub sources: Vec<Source>,
    pub arms: Vec<Arm>,
    pub ctes: Vec<CommonTable>,
    pub subqueries: Vec<Subquery>,
    pub sets: Vec<Membership>,
    pub value_rows: Vec<Vec<ExprId>>,
    pub values_no_merge_from: u64,
    pub projected: u64,
    /// Only populated for exactly one occurrence across the statement,
    /// including LIMIT and OFFSET which use their own expression arenas.
    pub parameter: Option<ExprId>,
    pub filter: Option<ExprId>,
    pub defer_filter: Option<ExprId>,
    pub defer_key_err: bool,
    pub group_by: Vec<ExprId>,
    pub group_ord: Vec<Ordinal>,
    pub having: Option<ExprId>,
    pub order: Vec<OrderKey>,
    pub limit: Option<u64>,
    pub offset: u64,
    pub bad_limit: Option<u64>,
    pub bad_limit_zero: bool,
    pub has_limit: bool,
    pub has_offset: bool,
    pub skip_proj: u64,
    pub union_one: UnionOne,
    pub distinct: bool,
    pub row_order: Option<bool>,
    pub needs_sample: bool,
    pub agg_args: Vec<AggArg>,
    pub windows: Vec<WinExpr>,
    pub window_defs: Vec<WinDef>,
    pub win_parts: Vec<ExprId>,
    pub win_orders: Vec<OrderKey>,
    /// The physical slots (`slot + 1` of the highest) a row must hold as contiguous
    /// bytes: every column a filter, sort key, group key, HAVING term or aggregate
    /// argument reads whole. A bare projected column is not here: it is written
    /// straight from its overflow chain when it does not fit the leaf page.
    pub need_cmp: u64,
    pub resident: Vec<bool>,
    /// Physical slots whose only non-streamed uses are direct `length(col)` calls,
    /// so overflowing BLOB payloads can stay unread and answer from the header.
    pub blob_len_only: Vec<bool>,
    pub need: u64,
    pub has_agg: bool,
    pub has_ordered_agg: bool,
    pub stream: bool,
    pub defaults: Vec<ColDefault>,
    pub sql: SqlState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxUse {
    Direct,
    SchemaExpr,
    StoredRead,
    StoredDefault,
    Track,
}

/// The parse cursor: tokens over the source bytes plus the current position.
#[derive(Debug)]
pub struct Parser<'a> {
    pub b: &'a [u8],
    pub toks: Vec<Token>,
    pub params: &'a [OwnedVal],
    pub pos: u64,
    pub depth: u32,
    pub parameter_uses: u64,
    pub syntax: SyntaxUse,
    pub slots: Option<SlotSource<'a>>,
    pub seen_with: bool,
}

impl Parser<'_> {
    #[inline]
    pub fn peek(&self) -> Token {
        if self.pos >= self.toks.len() as u64 {
            return Token {
                kind: TK_END,
                off: self.b.len() as u64,
                len: 0,
            };
        }
        self.toks[self.pos as usize]
    }
}

impl Parser<'_> {
    #[inline]
    pub fn peek_at(&self, k: u64) -> Token {
        let i: u64 = self.pos + k;
        if i >= self.toks.len() as u64 {
            return Token {
                kind: TK_END,
                off: self.b.len() as u64,
                len: 0,
            };
        }
        self.toks[i as usize]
    }
}

impl Parser<'_> {
    #[inline]
    pub fn word(&self, w: &str) -> bool {
        tok_is(self.b, self.peek(), w)
    }
}

impl Parser<'_> {
    #[inline]
    pub fn word_at(&self, k: u64, w: &str) -> bool {
        tok_is(self.b, self.peek_at(k), w)
    }
}

impl Parser<'_> {
    #[inline]
    pub fn punct(&self, c: u8) -> bool {
        tok_punct(self.b, self.peek(), c)
    }
}

impl Parser<'_> {
    #[inline]
    pub fn take(&mut self) -> Token {
        let t = self.peek();
        if self.pos < self.toks.len() as u64 {
            self.pos += 1;
        }
        t
    }
}

impl Parser<'_> {
    pub fn expect_punct(&mut self, c: u8) -> Result<(), Error> {
        let t = self.peek();
        if !tok_punct(self.b, t, c) {
            return Err(Error::Sql(t.off));
        }
        self.pos += 1;
        Ok(())
    }
}

pub fn push_node(q: &mut Query, kind: ExprKind) -> ExprId {
    q.exprs.push(ExprNode {
        kind,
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
    expr_id(q.exprs.len() as u64 - 1)
}

pub fn intern(q: &mut Query, text: &str) -> StrSpan {
    let start = q.lits.len() as u64;
    q.lits.extend_from_slice(text.as_bytes());
    StrSpan {
        off: start as u32,
        len: text.len() as u64 as u32,
    }
}

pub fn unprec(op: u8) -> u8 {
    match op {
        CMP_EQ => 4,
        CMP_NE => 4,
        CMP_LT => 5,
        CMP_LE => 5,
        CMP_GT => 5,
        CMP_GE => 5,
        OP_SHL | OP_SHR | OP_AND | OP_OR => 6,
        OP_ADD | OP_SUB => 7,
        OP_MUL | OP_DIV | OP_MOD => 8,
        OP_CONCAT | OP_ARROW | OP_ARROW2 => 9,
        BIN_AND => 2,
        BIN_OR => 1,
        _ => 0,
    }
}

pub fn punct_op(b: &[u8], t: Token) -> u8 {
    if t.kind != TK_PUNCT {
        return 0;
    }
    let c = b[t.off as usize];
    if t.len == 1 {
        if c == b'=' {
            return CMP_EQ;
        }
        if c == b'<' {
            return CMP_LT;
        }
        if c == b'>' {
            return CMP_GT;
        }
        if c == b'+' {
            return OP_ADD;
        }
        if c == b'-' {
            return OP_SUB;
        }
        if c == b'*' {
            return OP_MUL;
        }
        if c == b'/' {
            return OP_DIV;
        }
        if c == b'%' {
            return OP_MOD;
        }
        if c == b'&' {
            return OP_AND;
        }
        if c == b'|' {
            return OP_OR;
        }
    } else if t.len == 2 {
        if c == b'|' && b[(t.off + 1) as usize] == b'|' {
            return OP_CONCAT;
        }
        if c == b'<' && b[(t.off + 1) as usize] == b'<' {
            return OP_SHL;
        }
        if c == b'>' && b[(t.off + 1) as usize] == b'>' {
            return OP_SHR;
        }
        if c == b'=' && b[(t.off + 1) as usize] == b'=' {
            return CMP_EQ;
        }
        if c == b'<' && b[(t.off + 1) as usize] == b'=' {
            return CMP_LE;
        }
        if c == b'>' && b[(t.off + 1) as usize] == b'=' {
            return CMP_GE;
        }
        if c == b'!' && b[(t.off + 1) as usize] == b'=' {
            return CMP_NE;
        }
        if c == b'<' && b[(t.off + 1) as usize] == b'>' {
            return CMP_NE;
        }
        if c == b'-' && b[(t.off + 1) as usize] == b'>' {
            return OP_ARROW;
        }
    } else if t.len == 3
        && c == b'-'
        && b[(t.off + 1) as usize] == b'>'
        && b[(t.off + 2) as usize] == b'>'
    {
        return OP_ARROW2;
    }
    0
}

pub fn is_hex_token(b: &[u8], t: Token) -> bool {
    t.kind == TK_NUM
        && t.len > 2
        && b[t.off as usize] == b'0'
        && b[(t.off + 1) as usize].to_ascii_uppercase() == b'X'
}

/// Provenance of an unnegated numeric literal whose first unary `-` differs
/// from runtime negation, shared by expression parsing and `DEFAULT` constant
/// folding across parentheses and unary `+`: rejects hex `0x8000000000000000`,
/// folds decimal `9223372036854775808` to `INTEGER` (`std.i64.MIN`), and folds
/// positive-zero float literals to `-0.0` without altering bound parameters,
/// other floats, or already-negated values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NegLit {
    Hex,
    Dec,
    PosZero,
}

/// Calls `literal_number` once on unsigned `TK_NUM` token `t` and classifies
/// special unary-minus provenance: `.Some(.Hex)` for `.Int(std.i64.MIN)` (only
/// reachable from hex because `TK_NUM` carries no sign), `.Some(.PosZero)` for
/// `.Real(+0.0)`, or `.Some(.Dec)` when a `.Real(9223372036854775808.0)`
/// candidate matches exact decimal spelling in `neg_int_min`.
pub fn literal_number_neg_lit(b: &[u8], t: Token) -> Option<(Val, Option<NegLit>)> {
    let Some(value) = literal_number(b, t) else {
        return None;
    };
    let neg_lit = match value {
        Val::Int(i) if i == i64::MIN => Some(NegLit::Hex),
        Val::Real(f) => {
            if f.to_bits() == 0 {
                Some(NegLit::PosZero)
            } else if f == 9223372036854775808.0 && neg_int_min(b, t).is_some() {
                Some(NegLit::Dec)
            } else {
                None
            }
        }
        _ => None,
    };
    Some((value, neg_lit))
}

/// Returns the unnegated numeric-literal provenance of `e` when `e` is an
/// uncollated literal (ignoring uncollated unary `+`) tagged by `parse_number`.
pub fn expr_neg_lit(q: &Query, e: ExprId) -> Option<NegLit> {
    let mut cur = e;
    let mut steps: u32 = 0;
    while steps < MAX_EXPR_DEPTH {
        let node = q.exprs[cur.raw as usize];
        if node.collate.is_some() {
            return None;
        }
        match node.kind {
            ExprKind::Positive(inner) => {
                cur = inner;
            }
            ExprKind::Lit(v) => {
                if (node.hint & EXPR_HINT_NEG_LIT) == 0 {
                    return None;
                }
                return match v {
                    Val::Int(i) if i == i64::MIN => Some(NegLit::Hex),
                    Val::Real(f) => {
                        if f.to_bits() == 0 {
                            Some(NegLit::PosZero)
                        } else if f == 9223372036854775808.0 {
                            Some(NegLit::Dec)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
            }
            _ => return None,
        }
        steps += 1;
    }
    None
}

pub fn parse_number(q: &mut Query, b: &[u8], t: Token) -> Result<ExprId, Error> {
    let Some((value, neg_lit)) = literal_number_neg_lit(b, t) else {
        return Err(Error::Sql(t.off));
    };
    let id = push_node(q, ExprKind::Lit(value));
    if neg_lit.is_some() {
        q.exprs[id.raw as usize].hint |= EXPR_HINT_NEG_LIT;
    }
    if let Val::Int(i) = value
        && i >= 0
        && i <= 2_147_483_647
    {
        let has_us = 'find_1: {
            for bi in t.off..(t.off + t.len) {
                if b[bi as usize] == b'_' {
                    break 'find_1 true;
                }
            }
            false
        };
        if !has_us {
            q.syntax_ints.push(id.raw);
        }
    }
    Ok(id)
}

/// -9223372036854775808 is the one integer literal SQLite parses as an INTEGER even
/// though its magnitude is one past i64::MAX; read as a REAL it would print differently.
pub fn neg_int_min(b: &[u8], t: Token) -> Option<i64> {
    let end: u64 = t.off + t.len;
    let mut i = t.off;
    while i < end {
        let c = b[i as usize];
        if !is_digit(c) && c != b'_' {
            return None;
        }
        i += 1;
    }
    let txt = numeric_spelling(b, t);
    let n: u64 = match parse_u64(&txt) {
        Ok(v) => v,
        Err(_) => return None,
    };
    if n == 9223372036854775808 {
        return Some(i64::MIN);
    }
    None
}

impl Parser<'_> {
    #[inline]
    pub fn consume(&mut self, name: &str) -> bool {
        if !self.word(name) {
            return false;
        }
        self.pos += 1;
        true
    }
}

impl Parser<'_> {
    pub fn expect(&mut self, name: &str) -> Result<(), Error> {
        if !self.consume(name) {
            return Err(Error::Sql(self.peek().off));
        };
        Ok(())
    }
}

impl Parser<'_> {
    pub fn ident(&mut self) -> Result<Str, Error> {
        let t = self.take();
        if !is_ident_token(t)
            || (self.syntax != SyntaxUse::Direct && ddl_word_in(self.b, t, &DDL_NAME_WORDS))
        {
            return Err(Error::Sql(t.off));
        }
        Ok(span_text(self.b, t))
    }
}

impl Parser<'_> {
    pub fn fragment(&self, start: u64) -> Str {
        if self.pos == 0 {
            return Str::new();
        }
        let mut end = self.peek().off;
        while end > start && is_space(self.b[(end - 1) as usize]) {
            end -= 1;
        }
        if end <= start {
            return Str::new();
        }
        bytes_to_str(&self.b[start as usize..end as usize]).unwrap_or_default()
    }
}

/// Keywords that may directly precede `(` when opening a parenthesized query or expression.
pub const OPEN_QUERY_WORDS: [&str; 33] = [
    "EXISTS",
    "IN",
    "SELECT",
    "DISTINCT",
    "ALL",
    "FROM",
    "JOIN",
    "ON",
    "WHERE",
    "HAVING",
    "AND",
    "OR",
    "NOT",
    "IS",
    "BETWEEN",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "LIKE",
    "GLOB",
    "MATCH",
    "REGEXP",
    "ESCAPE",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "VALUES",
    "BY",
    "LIMIT",
    "OFFSET",
    "AS",
    "RETURNING",
];

/// Tracks whether the next `(` can open a subquery/expression while scanning
/// raw tokens in [[Parser.nested]] and [[compound_tail]], so unquoted `with`
/// columns in calls, `CAST`, or `USING` do not set `Parser.seen_with`.
#[derive(Clone, Copy, Debug)]
pub struct WithScan {
    pub after_open: bool,
    pub can_open: bool,
}

impl Parser<'_> {
    pub fn with_starts_cte(&self) -> bool {
        if !self.word("WITH") {
            return false;
        }
        if self.word_at(1, "RECURSIVE") {
            return true;
        }
        let name = self.peek_at(1);
        if !is_ident_token(name) || self.word_at(1, "AS") {
            return false;
        }
        self.word_at(2, "AS") || paren_followed_by_word(self.b, &self.toks, self.pos + 2, "AS")
    }
}

pub fn with_scan_step(s: &mut WithScan, p: &mut Parser<'_>) {
    if p.seen_with {
        return;
    }
    let t = p.peek();
    if s.after_open && p.with_starts_cte() {
        p.seen_with = true;
        return;
    }
    s.after_open = false;
    if tok_punct(p.b, t, b'(') {
        s.after_open = s.can_open;
        s.can_open = true;
    } else {
        s.can_open = (t.kind == TK_PUNCT && !tok_punct(p.b, t, b')'))
            || ddl_word_in(p.b, t, &OPEN_QUERY_WORDS);
    }
}

impl Parser<'_> {
    /// Capture the exact source of a nested SELECT. Its own statement arena is
    /// prepared under the parent scope before the parent starts scanning.
    pub fn nested(&mut self) -> Result<Str, Error> {
        if !self.word("SELECT") && !self.word("WITH") && !self.word("VALUES") {
            return Err(Error::Unsupported);
        }
        let start = self.peek().off;
        let mut depth: u64 = 0;
        let mut scan = WithScan {
            after_open: true,
            can_open: true,
        };
        while self.pos < self.toks.len() as u64 {
            with_scan_step(&mut scan, self);
            if self.punct(b'(') {
                depth += 1;
            }
            if self.punct(b')') {
                if depth == 0 {
                    let sql = self.fragment(start);
                    self.pos += 1;
                    return Ok(sql);
                }
                depth -= 1;
            }
            self.pos += 1;
        }
        Err(Error::Sql(start))
    }
}

pub fn push_subquery(
    q: &mut Query,
    sql: Str,
    base: Option<u64>,
    kind: SubqueryKind,
    uses: Vec<SlotUse>,
    after_with: bool,
) -> ExprId {
    // A lifted outer reference must precede its consumer in the expression arena.
    let probe = push_node(q, ExprKind::Lit(Val::Null));
    let target = push_node(q, ExprKind::Lit(Val::Null));
    q.subqueries.push(Subquery {
        sql,
        base,
        probe,
        target,
        kind,
        after_with,
        uses,
        values: Vec::new(),
        row_first: 0,
        row_count: 0,
        row_op: 0,
        row_swapped: false,
        row_pair: 0,
        row_arms: 0,
        row_at: 0,
        per_row: false,
        empty_in: false,
        scope_ref: ScopeRef::Empty,
    });
    target
}

pub fn parse_nested(
    p: &mut Parser<'_>,
    q: &mut Query,
    kind: SubqueryKind,
) -> Result<ExprId, Error> {
    let base = {
        let off = p.peek().off;
        fragment_base(p, off)
    };
    let after_with = p.seen_with;
    let sql = p.nested()?;
    let mut uses: Vec<SlotUse> = Vec::new();
    if let Some(src) = p.slots {
        for &use_ in src.uses.iter() {
            uses.push(use_);
        }
    }
    Ok(push_subquery(q, sql, base, kind, uses, after_with))
}

pub fn aggregate_of(name: &str) -> Option<Aggregate> {
    if name_eq(name, "count") {
        return Some(Aggregate::Count);
    }
    if name_eq(name, "sum") {
        return Some(Aggregate::Sum);
    }
    if name_eq(name, "total") {
        return Some(Aggregate::Total);
    }
    if name_eq(name, "min") {
        return Some(Aggregate::Min);
    }
    if name_eq(name, "max") {
        return Some(Aggregate::Max);
    }
    if name_eq(name, "avg") {
        return Some(Aggregate::Avg);
    }
    if name_eq(name, "group_concat") {
        return Some(Aggregate::Concat);
    }
    None
}

/// Parses a trailing `ORDER BY` inside a function call, rejecting nested
/// aggregates/windows recorded in `q.agg_args` and `q.windows` by the live
/// parser (grammar-only `parse_stored_call` emits `.Lit(.Null)` and does not
/// record entries there) and, when `max_terms` is `.Some`, rejecting more
/// than `limit` terms with `.Sql`. Zero-argument calls pass `.None` because
/// SQLite discards their `ORDER BY` clause before enforcing `SQLITE_LIMIT_COLUMN`.
pub fn parse_agg_order_by(
    p: &mut Parser<'_>,
    q: &mut Query,
    max_terms: Option<u64>,
) -> Result<(), Error> {
    p.pos += 2;
    let aggs_before = q.agg_args.len() as u64;
    let wins_before = q.windows.len() as u64;
    let mut terms: u64 = 0;
    loop {
        if let Some(limit) = max_terms
            && terms >= limit
        {
            return Err(Error::Sql(p.peek().off));
        }
        terms += 1;
        let _ = parse_expr(p, q, 0)?;
        if p.word("DESC") || p.word("ASC") {
            p.pos += 1;
        }
        if p.consume("NULLS") && !p.consume("LAST") {
            p.expect("FIRST")?;
        }
        if p.punct(b',') {
            p.pos += 1;
        } else {
            break;
        }
    }
    if q.agg_args.len() as u64 != aggs_before || q.windows.len() as u64 != wins_before {
        return Err(Error::Sql(p.peek().off));
    };
    Ok(())
}

pub fn parse_aggregate(
    p: &mut Parser<'_>,
    q: &mut Query,
    func: Aggregate,
    require_sep: bool,
) -> Result<ExprId, Error> {
    let distinct = p.consume("DISTINCT");
    let all_kw = !distinct && p.consume("ALL");
    let mut arg: Option<ExprId> = None;
    let has_star = p.punct(b'*');
    let zero_arg_order = p.word("ORDER") && p.word_at(1, "BY");
    if has_star || p.punct(b')') || zero_arg_order {
        if !matches!(func, Aggregate::Count) || distinct || (all_kw && has_star) {
            return Err(Error::Sql(p.peek().off));
        }
        if has_star {
            p.pos += 1;
        }
    } else {
        let first = parse_expr(p, q, 0)?;
        if !distinct && p.punct(b',') && matches!(func, Aggregate::Min | Aggregate::Max) {
            let mut args: Vec<ExprId> = vec![first];
            while p.punct(b',') {
                if args.len() as u64 >= MAX_CALL_ARGS {
                    return Err(Error::ResourceLimit);
                }
                p.pos += 1;
                args.push(parse_expr(p, q, 0)?);
            }
            p.expect_punct(b')')?;
            if is_over_clause(p) {
                return Err(Error::Sql(p.peek().off));
            }
            return Ok(scalar_call(
                q,
                if matches!(func, Aggregate::Min) {
                    Scalar::Least
                } else {
                    Scalar::Greatest
                },
                args,
            ));
        }
        arg = Some(first);
    }
    let mut separator: Option<ExprId> = None;
    if matches!(func, Aggregate::Concat) && !distinct && p.punct(b',') {
        p.pos += 1;
        separator = Some(parse_expr(p, q, 0)?);
    }
    if require_sep && separator.is_none() {
        return Err(Error::Sql(p.peek().off));
    }
    let mut has_order = false;
    if !has_star && p.word("ORDER") && p.word_at(1, "BY") {
        let order_limit = if arg.is_some() {
            Some(MAX_CALL_ORDER_TERMS)
        } else {
            None
        };
        parse_agg_order_by(p, q, order_limit)?;
        has_order = true;
    }
    p.expect_punct(b')')?;
    let mut filter: Option<ExprId> = None;
    if p.consume("FILTER") {
        p.expect_punct(b'(')?;
        p.expect("WHERE")?;
        filter = Some(parse_expr(p, q, 0)?);
        p.expect_punct(b')')?;
    }
    let over_here = is_over_clause(p);
    if has_order {
        if arg.is_some() && over_here {
            return Err(Error::Sql(p.peek().off));
        }
        q.has_ordered_agg = true;
    }
    let spec = AggArg {
        func,
        arg,
        distinct,
        separator,
        filter,
    };
    if over_here {
        let over_at = p.peek().off;
        let (ref_name, wspec) = parse_over(p, q)?;
        if distinct && !has_order {
            return Err(Error::Sql(over_at));
        }
        return push_win_expr(
            q,
            WinExpr {
                func: WinFunc::Agg,
                agg: spec,
                ref_name,
                spec: wspec,
                at: over_at as u32,
                node: expr_id(0),
                arg0: None,
                arg1: None,
                arg2: None,
            },
        );
    }
    let index = q.agg_args.len() as u64 as u32;
    q.agg_args.push(spec);
    Ok(push_node(q, ExprKind::Agg(index)))
}

/// Arguments are appended together *after* parsing. Nested lists cannot
/// interleave their entries with a parent's IN list or function arguments.
pub fn arguments(p: &mut Parser<'_>, q: &mut Query) -> Result<Vec<ExprId>, Error> {
    let mut args: Vec<ExprId> = Vec::new();
    if !p.punct(b')') {
        loop {
            args.push(parse_expr(p, q, 0)?);
            if !p.punct(b',') {
                break;
            }
            p.pos += 1;
        }
    }
    p.expect_punct(b')')?;
    Ok(args)
}

pub fn scalar_call(q: &mut Query, func: Scalar, args: Vec<ExprId>) -> ExprId {
    let first = q.args.len() as u64 as u32;
    let count = args.len() as u64 as u32;
    heme_rt::append_move(&mut q.args, args);
    push_node(q, ExprKind::Call(Call { func, first, count }))
}

pub fn parse_case(p: &mut Parser<'_>, q: &mut Query) -> Result<ExprId, Error> {
    if !p.word("WHEN") && p.punct(b'(') {
        if let Some(close) = find_matching_rparen(p.b, &p.toks, p.pos)
            && close + 1 < p.toks.len() as u64
            && tok_is(p.b, p.toks[(close + 1) as usize], "WHEN")
            && paren_row_unwrap(p.b, &p.toks, p.pos).is_some()
        {
            let head = parse_row_tuple(p, q)?;
            let fp = head[0];
            let w0 = head.len() as u64 as u32;
            let mut packed = head;
            let (w, arms) = parse_row_case_arms(p, q, w0, &mut packed)?;
            let first = q.args.len() as u64 as u32;
            heme_rt::append_move(&mut q.args, packed);
            return Ok(push_row_test(q, fp, first, w, TestKind::RowCase(arms)));
        }
        let info = paren_subquery_info(p.b, &p.toks, p.pos);
        if info.multi == SUB_MULTI
            && info.after + 1 < p.toks.len() as u64
            && tok_is(p.b, p.toks[info.after as usize], "WHEN")
        {
            let winfo = paren_subquery_info(p.b, &p.toks, info.after + 1);
            if winfo.multi == SUB_ONE {
                return Err(Error::Sql(p.toks[(info.after + 1) as usize].off));
            }
            if winfo.multi >= SUB_STAR_WHERE {
                return Err(Error::Unsupported);
            }
        }
        if info.multi != SUB_NONE
            && info.after + 1 < p.toks.len() as u64
            && tok_is(p.b, p.toks[info.after as usize], "WHEN")
            && paren_row_unwrap(p.b, &p.toks, info.after + 1).is_some()
            && (info.multi == SUB_MULTI
                || paren_followed_by_word(p.b, &p.toks, info.after + 1, "THEN"))
        {
            let raw = parse_raw_sub(p, info.extra)?;
            let mut packed: Vec<ExprId> = Vec::new();
            let (w, arms) = parse_row_case_arms(p, q, 0, &mut packed)?;
            let fp = packed[0];
            let first = q.args.len() as u64 as u32;
            heme_rt::append_move(&mut q.args, packed);
            return Ok(push_row_sub(
                q,
                raw,
                fp,
                RowSubSpec {
                    first,
                    count: w,
                    op: ROW_OP_CASE,
                    arms,
                    negated: false,
                    swapped: false,
                    pair: 0,
                },
            ));
        }
    }
    let mut args: Vec<ExprId> = Vec::new();
    let mut func: Scalar = Scalar::SearchedCase;
    if !p.word("WHEN") {
        args.push(parse_expr(p, q, 0)?);
        func = Scalar::SimpleCase;
    }
    if !p.word("WHEN") {
        return Err(Error::Sql(p.peek().off));
    }
    while p.consume("WHEN") {
        args.push(parse_expr(p, q, 0)?);
        p.expect("THEN")?;
        args.push(parse_expr(p, q, 0)?);
    }
    if p.consume("ELSE") {
        args.push(parse_expr(p, q, 0)?);
    } else {
        args.push(push_node(q, ExprKind::Lit(Val::Null)));
    }
    p.expect("END")?;
    Ok(scalar_call(q, func, args))
}

pub fn parse_type_num(p: &mut Parser<'_>, out: &mut Str) -> Result<(), Error> {
    if p.punct(b'+') || p.punct(b'-') {
        let s = p.take();
        out.push_str(&raw_text(p.b, s));
    }
    let n = p.take();
    if n.kind != TK_NUM {
        return Err(Error::Sql(n.off));
    }
    out.push_str(&raw_text(p.b, n));
    Ok(())
}

pub fn type_word(p: &mut Parser<'_>) -> Result<Str, Error> {
    let t = p.peek();
    if p.syntax != SyntaxUse::Direct && ddl_word_in(p.b, t, &DDL_TYPE_WORDS) {
        return Err(Error::Sql(t.off));
    }
    p.ident()
}

pub fn parse_type_name(p: &mut Parser<'_>) -> Result<Str, Error> {
    let mut decl = type_word(p)?;
    while is_ident_token(p.peek()) {
        decl.push(' ');
        decl.push_str(&type_word(p)?);
    }
    if p.punct(b'(') {
        p.pos += 1;
        decl.push('(');
        parse_type_num(p, &mut decl)?;
        if p.punct(b',') {
            p.pos += 1;
            decl.push(',');
            parse_type_num(p, &mut decl)?;
        }
        p.expect_punct(b')')?;
        decl.push(')');
    }
    Ok(decl)
}

pub fn core_of(name: &str) -> Option<CoreFn> {
    if name_eq(name, "substr") || name_eq(name, "substring") {
        return Some(CoreFn::Substr);
    }
    if name_eq(name, "instr") {
        return Some(CoreFn::Instr);
    }
    if name_eq(name, "replace") {
        return Some(CoreFn::Replace);
    }
    if name_eq(name, "trim") {
        return Some(CoreFn::Trim);
    }
    if name_eq(name, "ltrim") {
        return Some(CoreFn::LTrim);
    }
    if name_eq(name, "rtrim") {
        return Some(CoreFn::RTrim);
    }
    if name_eq(name, "round") {
        return Some(CoreFn::Round);
    }
    if name_eq(name, "sign") {
        return Some(CoreFn::Sign);
    }
    if name_eq(name, "quote") {
        return Some(CoreFn::Quote);
    }
    if name_eq(name, "unhex") {
        return Some(CoreFn::Unhex);
    }
    if name_eq(name, "zeroblob") {
        return Some(CoreFn::Zeroblob);
    }
    if name_eq(name, "likely") {
        return Some(CoreFn::Likely);
    }
    if name_eq(name, "unlikely") {
        return Some(CoreFn::Unlikely);
    }
    if name_eq(name, "likelihood") {
        return Some(CoreFn::Likelihood);
    }
    if name_eq(name, "printf") || name_eq(name, "format") {
        return Some(CoreFn::Printf);
    }
    if name_eq(name, "concat") {
        return Some(CoreFn::Concat);
    }
    if name_eq(name, "concat_ws") {
        return Some(CoreFn::ConcatWs);
    }
    if name_eq(name, "glob") {
        return Some(CoreFn::Glob);
    }
    if name_eq(name, "like") {
        return Some(CoreFn::Like);
    }
    if name_eq(name, "unicode") {
        return Some(CoreFn::Unicode);
    }
    if name_eq(name, "random") {
        return Some(CoreFn::Random);
    }
    if name_eq(name, "randomblob") {
        return Some(CoreFn::RandomBlob);
    }
    if name_eq(name, "sqlite_version") {
        return Some(CoreFn::SqliteVersion);
    }
    if name_eq(name, "soundex") {
        return Some(CoreFn::Soundex);
    }
    if name_eq(name, "changes") {
        return Some(CoreFn::Changes);
    }
    if name_eq(name, "total_changes") {
        return Some(CoreFn::TotalChanges);
    }
    if name_eq(name, "last_insert_rowid") {
        return Some(CoreFn::LastInsertRowid);
    }
    if name_eq(name, "bm25") {
        return Some(CoreFn::Bm25);
    }
    None
}

pub fn core_arity(f: CoreFn, n: u64) -> bool {
    match f {
        CoreFn::Substr => n >= 2 && n <= 3,
        CoreFn::Instr | CoreFn::Glob | CoreFn::Likelihood => n == 2,
        CoreFn::Soundex => n == 1,
        CoreFn::Replace => n == 3,
        CoreFn::Trim | CoreFn::LTrim | CoreFn::RTrim | CoreFn::Round | CoreFn::Unhex => {
            n >= 1 && n <= 2
        }
        CoreFn::Like => n == 2 || n == 3,
        CoreFn::Sign
        | CoreFn::Quote
        | CoreFn::Zeroblob
        | CoreFn::Likely
        | CoreFn::Unlikely
        | CoreFn::Unicode
        | CoreFn::RandomBlob => n == 1,
        CoreFn::Printf => true,
        CoreFn::Concat => n >= 1,
        CoreFn::ConcatWs => n >= 2,
        CoreFn::Random
        | CoreFn::SqliteVersion
        | CoreFn::Changes
        | CoreFn::TotalChanges
        | CoreFn::LastInsertRowid => n == 0,
        CoreFn::FtsMatch => n == 2,
        CoreFn::FtsCheck => n == 3,
        CoreFn::Bm25 => true,
        CoreFn::FtsBm25 => n >= 1,
    }
}

pub fn date_of(name: &str) -> Option<DateFn> {
    if name_eq(name, "date") {
        return Some(DateFn::Date);
    }
    if name_eq(name, "time") {
        return Some(DateFn::Time);
    }
    if name_eq(name, "datetime") {
        return Some(DateFn::Datetime);
    }
    if name_eq(name, "julianday") {
        return Some(DateFn::JulianDay);
    }
    if name_eq(name, "unixepoch") {
        return Some(DateFn::UnixEpoch);
    }
    if name_eq(name, "strftime") {
        return Some(DateFn::Strftime);
    }
    if name_eq(name, "timediff") {
        return Some(DateFn::Timediff);
    }
    None
}
