//! `apps/bjq/query.blood`.
use crate::*;

/// The kinds of failure bjq can report.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FaultKind {
    Usage,
    Compile(u64),
    Runtime,
    Parse,
    Io,
    Output,
    Halt,
    Cut(u64),
}

/// What bjq refuses: a usage mistake (exit 2), a query it cannot compile (3), a runtime error
/// such as indexing a number (5), input that is not JSON (5), or a file it cannot read (2). The
/// message is written to stderr; only the code is part of jq's contract.
#[derive(Clone, Debug)]
pub struct Fault {
    pub kind: FaultKind,
    pub msg: Str,
    pub path: Str,
}

pub(crate) fn usage() -> Fault {
    Fault {
        kind: FaultKind::Usage,
        msg: Str::new(),
        path: Str::new(),
    }
}

/// A usage error that names what was wrong (`unknown flag '--foo'`), so the line says what to fix.
pub(crate) fn usage_detail(msg: &str) -> Fault {
    Fault {
        kind: FaultKind::Usage,
        msg: rt::owned(&msg),
        path: Str::new(),
    }
}

pub(crate) fn compile(msg: &str) -> Fault {
    Fault {
        kind: FaultKind::Compile(1),
        msg: rt::owned(&msg),
        path: Str::new(),
    }
}

pub(crate) fn runtime(msg: &str) -> Fault {
    Fault {
        kind: FaultKind::Runtime,
        msg: rt::owned(&msg),
        path: Str::new(),
    }
}

pub(crate) fn parse_fault(msg: &str) -> Fault {
    Fault {
        kind: FaultKind::Parse,
        msg: rt::owned(&msg),
        path: Str::new(),
    }
}

pub(crate) fn io(path: &str, kind: &str) -> Fault {
    Fault {
        kind: FaultKind::Io,
        msg: rt::owned(&kind),
        path: rt::owned(&path),
    }
}

pub(crate) fn cut(counter: u64) -> Fault {
    Fault {
        kind: FaultKind::Cut(counter),
        msg: Str::new(),
        path: Str::new(),
    }
}

impl Fault {
    /// The exit code jq answers for each kind of failure.
    pub fn code(&self) -> u8 {
        match self.kind {
            FaultKind::Usage => 2,
            FaultKind::Compile(_) => 3,
            FaultKind::Runtime | FaultKind::Cut(..) => 5,
            FaultKind::Parse => 5,
            FaultKind::Io | FaultKind::Output => 2,
            // `halt` and `halt_error(code)` carry their exit status in `msg` (see `halt_fault`).
            FaultKind::Halt => halt_code_of(&self.msg),
        }
    }
}

/// The exit status a `FaultKind.Halt` fault carries: jq's `halt` is 0 and `halt_error` is 5
/// unless the query named another.
pub(crate) fn halt_code_of(text: &str) -> u8 {
    let mut v: u64 = 0;
    if text.is_empty() {
        return 0;
    }
    for i in 0..text.len() as u64 {
        let c: u8 = text.as_bytes()[i as usize];
        if c < b'0' || c > b'9' {
            return 0;
        }
        v = v * 10 + (c - 48) as u64;
    }
    if v > 255 { 255 } else { v as u8 }
}

/// The fault `halt`/`halt_error` raises: not a runtime error, so `try`/`?` never catch it.
pub(crate) fn halt_fault(code: &str) -> Fault {
    Fault {
        kind: FaultKind::Halt,
        msg: rt::owned(&code),
        path: Str::new(),
    }
}

impl Fault {
    /// The line bjq writes to stderr for `f`.
    pub fn text(&self) -> Str {
        match self.kind {
            FaultKind::Usage => {
                if self.msg.is_empty() {
                    Str::lit("hjq: usage error, try --help")
                } else {
                    rt::text(&[&"hjq: ", &self.msg, &"; try --help"])
                }
            }
            FaultKind::Compile(count) => {
                let unit: &str = if count == 1 { "error" } else { "errors" };
                rt::text(&[
                    &"jq: error: ",
                    &self.msg,
                    &self.path,
                    &"\njq: ",
                    &count,
                    &" compile ",
                    &unit,
                ])
            }
            FaultKind::Runtime => rt::str_concat("hjq: error: ", &self.msg),
            FaultKind::Parse => rt::str_concat("jq: parse error: ", &self.msg),
            FaultKind::Io => rt::text(&[
                &"jq: error: Could not open file ",
                &self.path,
                &": ",
                &self.msg,
            ]),
            FaultKind::Output => rt::text(&[&"jq: error: writing output failed: ", &self.msg]),
            FaultKind::Halt | FaultKind::Cut(..) => Str::new(),
        }
    }
}

/// A compiled query: its nodes in one vector, children named by `NodeId`, the `--arg`
/// bindings its `$name`s read, the user functions its `def`s declare, and the lexical frame
/// chain `as`/`reduce`/`foreach` and user-function calls build at run time.
#[derive(Debug)]
pub(crate) struct Ast {
    pub(crate) root: NodeId,
    pub(crate) flow: Vec<Flow>,
    pub(crate) origins: Vec<ReadOrigin>,
    /// Conservative per-node table: true when evaluating node i can read its input dot.
    pub(crate) reads_dot: Vec<bool>,
    /// For each Binary node i, whether it compares two reads of the same location (Eq/Ne).
    pub(crate) same_read_eq: Vec<bool>,
    pub(crate) effects: bool,
    pub(crate) nodes: Vec<Node>,
    pub(crate) vars: Vec<Var>,
    pub(crate) funcs: Vec<Func>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) binds: Vec<Value>,
    /// One `Fold` per in-flight streamed `foreach` accumulator: the state it carries between
    /// items. They live here rather than in `binds` so a step moves the state out and back in
    /// place instead of copying the accumulator every item.
    pub(crate) folds: Vec<Fold>,
    /// The `Value` each in-flight `error(v)` threw, innermost last: `catch` pops the one its
    /// `try` caught so the handler sees jq's typed payload, not a stringified message.
    pub(crate) error_values: Vec<Value>,
    /// Monotonic token for active `try`/`?` boundaries in `eval_stage_limited`, so a fault from a
    /// downstream pipe stage (`(1)? | error("boom")`) passes through `try` untouched.
    pub(crate) try_seq: u64,
    pub(crate) label_seq: u64,
    pub(crate) try_escape: Option<u64>,
    /// Per-level truthy latch for streamed `a // b` in `eval_stage_limited`.
    pub(crate) alt_seen: Vec<bool>,
    /// One counter per in-flight streamed `skip(n; f)`: how many outputs it has seen, so the
    /// step that drops the first `n` keeps no state of its own.
    pub(crate) counters: Vec<u64>,
    /// How deep user calls may nest before a typed fault: the process stack's real budget.
    pub(crate) max_depth: u64,
    /// Branching operands consume stack separately from function calls.
    pub(crate) products: u64,
    /// Monotone upper bound on the nesting depth of live values in this query.
    pub(crate) max_depth_ub: u64,
    pub(crate) cur: u64,
    pub(crate) depth: u64,
    pub(crate) path_borrows: u64,
    /// Only a recording host retains diagnostics.
    pub(crate) diag: Vec<Str>,
    pub(crate) site: InputSite,
    pub(crate) feeds: Vec<InputFeed>,
    pub(crate) events: Vec<EventState>,
    pub(crate) path_targets: Vec<PathTarget>,
    pub(crate) path_ops: Vec<PathOpFrame>,
    pub(crate) pat_keys: Vec<PatKeyFrame>,
    pub(crate) bind_memo: Vec<BindMemo>,
    pub(crate) regex_cache: Vec<Vec<RegexCacheEntry>>,
    pub(crate) program_origin: Str,
    pub(crate) libraries: Vec<LibraryEntry>,
}

#[derive(Debug)]
pub(crate) struct BindMemo {
    pub(crate) frame: u64,
    pub(crate) op: Builtin,
    pub(crate) value: Value,
}

/// One user `def`: its parameters and the body they scope.
#[derive(Debug)]
pub(crate) struct Func {
    pub(crate) name: Str,
    pub(crate) params: Vec<Param>,
    pub(crate) body: NodeId,
    pub(crate) has_call_param: bool,
}

/// Every formal is a filter. A `$x` formal additionally binds each value
/// of that filter before the function body runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParamKind {
    Val(u64),
    Filter,
}

#[derive(Debug)]
pub(crate) struct Param {
    pub(crate) name: Str,
    pub(crate) kind: ParamKind,
}

/// One runtime environment frame: the lexically enclosing frame, the values this frame binds,
/// and the argument filters it holds, one per formal parameter.
#[derive(Debug)]
pub(crate) struct Frame {
    pub(crate) parent: u64,
    pub(crate) vars: Vec<Value>,
    pub(crate) funcs: Vec<FuncVal>,
}

/// A closure: a body node and the frame it was written in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FuncVal {
    pub(crate) body: NodeId,
    pub(crate) env: u64,
}

/// A lexical scope. Only `Def` is erased after name resolution.
#[derive(Debug)]
pub(crate) enum Scope {
    Label(Str),
    Bind(Vec<Binding>),
    Call(u64),
    Def(u64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NodeId {
    pub(crate) raw: u64,
}

/// One `--arg`/`--argjson` binding, in command-line order.
#[derive(Debug)]
pub(crate) struct Var {
    pub(crate) name: Str,
    pub(crate) value: Value,
}

/// One member of an object constructor (`{name}` shorthand lowers to `Node.Field`).
#[derive(Debug)]
pub(crate) struct Entry {
    pub(crate) key: Key,
    pub(crate) value: NodeId,
}

#[derive(Debug)]
pub(crate) enum Key {
    Name(Str),
    Expr(NodeId),
}

/// One name a pattern binds and the slot it takes inside its frame.
#[derive(Debug)]
pub(crate) struct Binding {
    pub(crate) name: Str,
    pub(crate) slot: u64,
}

/// A destructuring pattern after `as`, `reduce` or `foreach`: `$x`, `[$a, $b]`, or
/// `{key: $v, $b}` (whose shorthand reads the member named like the variable).
#[derive(Debug)]
pub(crate) enum Pattern {
    Var(u64),
    Array(Vec<Pattern>),
    Object(Vec<PatField>),
    Choice { arms: Vec<Pattern>, width: u64 },
}
impl rt::deep::Hollow for Pattern {
    #[inline]
    fn hollow() -> Pattern {
        Pattern::Var(rt::deep::Hollow::hollow())
    }
}
impl rt::deep::Deep for Pattern {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            Pattern::Array(y0_0) => !y0_0.is_empty(),
            Pattern::Object(y0_0) => !y0_0.is_empty(),
            Pattern::Choice { arms: y0_0, .. } => !y0_0.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Pattern>>) {
        match self {
            Pattern::Array(y0_0) => {
                rt::deep::free_list(y0_0, todo);
            }
            Pattern::Object(y0_0) => {
                for x1 in (*y0_0).iter_mut() {
                    rt::deep::free_one(&mut (*x1).pat, todo);
                }
            }
            Pattern::Choice { arms: y0_0, .. } => {
                rt::deep::free_list(y0_0, todo);
            }
            _ => {}
        }
    }
}
impl Drop for Pattern {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}

#[derive(Debug)]
pub(crate) struct PatField {
    pub(crate) key: Key,
    pub(crate) pat: Pattern,
}

/// The assignment forms of jq: `=` replaces every path with each right-hand value, `|=` updates
/// each path with the first value of its filter (deleting it on `empty`), and the rest combine
/// the path's value with a right-hand value.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AssignOp {
    Set,
    Update,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Alt,
}

/// The `@name` formatters.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Formatter {
    Text,
    Json,
    Html,
    Uri,
    Csv,
    Tsv,
    Sh,
    Base64,
    Base64d,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Alt,
}

#[derive(Debug)]
pub(crate) enum Node {
    FreshLabel,
    Identity,
    Recurse,
    Field {
        name: Str,
        optional: bool,
    },
    Index {
        index: i64,
        optional: bool,
    },
    Slice {
        from: Option<SliceBound>,
        to: Option<SliceBound>,
        optional: bool,
    },
    DynIndex {
        target: NodeId,
        key: NodeId,
        optional: bool,
    },
    DynSlice {
        target: NodeId,
        from: Option<NodeId>,
        to: Option<NodeId>,
        optional: bool,
    },
    Iterate(bool),
    Pipe {
        left: NodeId,
        right: NodeId,
    },
    Comma {
        left: NodeId,
        right: NodeId,
    },
    Literal(Value),
    Array(Option<NodeId>),
    Object(Vec<Entry>),
    Regex(RegexCall),
    Call {
        op: Builtin,
        arg: Option<NodeId>,
    },
    Call2 {
        op: Builtin,
        a: NodeId,
        b: NodeId,
    },
    Call3 {
        op: Builtin,
        a: NodeId,
        b: NodeId,
        c: NodeId,
    },
    Call4 {
        op: Builtin,
        a: NodeId,
        b: NodeId,
        c: NodeId,
        d: NodeId,
    },
    Binary {
        op: BinOp,
        left: NodeId,
        right: NodeId,
    },
    Negate(NodeId),
    If {
        cond: NodeId,
        then: NodeId,
        els: NodeId,
    },
    Var(u64),
    EnvVar {
        levels: u64,
        slot: u64,
    },
    CallUser {
        func: u64,
        holder: u64,
        args: Vec<NodeId>,
    },
    CallParam {
        func: u64,
        holder: u64,
        slot: u64,
    },
    Try {
        body: NodeId,
        handler: Option<NodeId>,
    },
    Bind {
        expr: NodeId,
        pattern: Pattern,
        body: NodeId,
    },
    Reduce {
        expr: NodeId,
        pattern: Pattern,
        init: NodeId,
        update: NodeId,
    },
    Foreach {
        expr: NodeId,
        pattern: Pattern,
        init: NodeId,
        update: NodeId,
        extract: Option<NodeId>,
    },
    Assign {
        path: NodeId,
        op: AssignOp,
        rhs: NodeId,
    },
    Del(NodeId),
}

/// How many parens, brackets, braces, calls, `if`s, `try`s, interpolations, and unary minuses
/// may nest: deeper queries are refused (exit 3) rather than overflowing the stack. Flat chains
/// (commas, pipes, binary operators, field steps, `elif` branches) evaluate iteratively and do
/// not spend this budget.
pub(crate) const MAX_QUERY_DEPTH: u64 = 64;

/// How many container-constructor steps (`[...]`/`{...}`) may be compiled in one query, matching
/// jq 1.7's program complexity protection so `1 | [.] | [.] | ...` cannot build a stack-blowing
/// nested `Value` tree.
pub(crate) const MAX_WRAP_NODES: u64 = 512;

/// Builtin dispatch tags. `Spec` supplies the arities and declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Input,
    Inputs,
    InputFilename,
    InputLineNumber,
    Env,
    GetJqOrigin,
    GetProgOrigin,
    GetSearchList,
    Modulemeta,
    Localtime,
    Strflocaltime,
    Format,
    Path,
    Select,
    Map,
    MapValues,
    Has,
    In,
    Contains,
    Inside,
    Startswith,
    Endswith,
    Split,
    Join,
    GroupBy,
    SortBy,
    UniqueBy,
    MinBy,
    MaxBy,
    First,
    Last,
    Length,
    Utf8bytelength,
    Keys,
    Values,
    Type,
    Not,
    Empty,
    Sort,
    Unique,
    Reverse,
    Min,
    Max,
    Add,
    Tostring,
    Tonumber,
    Tojson,
    Fromjson,
    KeysUnsorted,
    AsciiDowncase,
    AsciiUpcase,
    ToEntries,
    FromEntries,
    Walk,
    Transpose,
    Combinations,
    Bsearch,
    Indices,
    Index,
    Rindex,
    Ltrimstr,
    Rtrimstr,
    Fromdate,
    Fromdateiso8601,
    Todate,
    Todateiso8601,
    Nth,
    Limit,
    Isempty,
    Until,
    While,
    Repeat,
    Range,
    Error,
    Test,
    Match,
    Capture,
    Sub,
    Gsub,
    Scan,
    Splits,
    Abs,
    Floor,
    Ceil,
    Round,
    Explode,
    Implode,
    Trim,
    Ltrim,
    Rtrim,
    Any,
    All,
    Flatten,
    WithEntries,
    Arrays,
    Objects,
    Iterables,
    Booleans,
    Numbers,
    Normals,
    Finites,
    Strings,
    Nulls,
    Scalars,
    InStream,
    IndexStream,
    JoinIndex,
    Pick,
    Recurse,
    RecurseDown,
    Getpath,
    Setpath,
    Delpaths,
    LeafPaths,
    Paths,
    Builtins,
    Skip,
    Nan,
    Infinite,
    Isnan,
    Isinfinite,
    Isfinite,
    Isnormal,
    Fabs,
    Trunc,
    Sqrt,
    Cbrt,
    Pow,
    Log,
    Log2,
    Log10,
    Exp,
    Exp2,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Hypot,
    Fmax,
    Fmin,
    Fmod,
    Debug,
    Stderr,
    Halt,
    HaltError,
    Now,
    Gmtime,
    Mktime,
    Strftime,
    Strptime,
    LgammaR,
    Modf,
    Frexp,
    Ldexp,
    Significand,
    Scalbln,
    Scalb,
    Rint,
    Nexttoward,
    Nextafter,
    Nearbyint,
    Logb,
    Log1p,
    Lgamma,
    Gamma,
    Fma,
    Fdim,
    Expm1,
    Exp10,
    Erfc,
    Erf,
    Drem,
    Copysign,
    Yn,
    Jn,
    Y1,
    Y0,
    Tgamma,
    Tanh,
    Sinh,
    Remainder,
    J1,
    J0,
    Cosh,
    Atanh,
    Asinh,
    Acosh,
    Del,
    TruncateStream,
    Fromstream,
    Tostream,
    HaveDecnum,
    HaveLiteralNumbers,
    Toboolean,
    Trimstr,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub(crate) kind: Builtin,
    pub(crate) arity: u64,
}

/// Public signatures, in jq 1.8.1/1.8.2 definition order. Keep the legacy aliases // kaizen:allow-compat
/// callable without advertising them in `builtins`.
pub(crate) const BUILTINS: [Spec; 226] = [
    Spec {
        kind: Builtin::HaveLiteralNumbers,
        arity: 0,
    },
    Spec {
        kind: Builtin::HaveDecnum,
        arity: 0,
    },
    Spec {
        kind: Builtin::InputLineNumber,
        arity: 0,
    },
    Spec {
        kind: Builtin::InputFilename,
        arity: 0,
    },
    Spec {
        kind: Builtin::Now,
        arity: 0,
    },
    Spec {
        kind: Builtin::Localtime,
        arity: 0,
    },
    Spec {
        kind: Builtin::Gmtime,
        arity: 0,
    },
    Spec {
        kind: Builtin::Mktime,
        arity: 0,
    },
    Spec {
        kind: Builtin::Strflocaltime,
        arity: 1,
    },
    Spec {
        kind: Builtin::Strftime,
        arity: 1,
    },
    Spec {
        kind: Builtin::Strptime,
        arity: 1,
    },
    Spec {
        kind: Builtin::Stderr,
        arity: 0,
    },
    Spec {
        kind: Builtin::Debug,
        arity: 0,
    },
    Spec {
        kind: Builtin::Input,
        arity: 0,
    },
    Spec {
        kind: Builtin::Modulemeta,
        arity: 0,
    },
    Spec {
        kind: Builtin::GetJqOrigin,
        arity: 0,
    },
    Spec {
        kind: Builtin::GetProgOrigin,
        arity: 0,
    },
    Spec {
        kind: Builtin::GetSearchList,
        arity: 0,
    },
    Spec {
        kind: Builtin::HaltError,
        arity: 1,
    },
    Spec {
        kind: Builtin::Halt,
        arity: 0,
    },
    Spec {
        kind: Builtin::Env,
        arity: 0,
    },
    Spec {
        kind: Builtin::Format,
        arity: 1,
    },
    Spec {
        kind: Builtin::Error,
        arity: 0,
    },
    Spec {
        kind: Builtin::Max,
        arity: 0,
    },
    Spec {
        kind: Builtin::Min,
        arity: 0,
    },
    Spec {
        kind: Builtin::Bsearch,
        arity: 1,
    },
    Spec {
        kind: Builtin::Unique,
        arity: 0,
    },
    Spec {
        kind: Builtin::Sort,
        arity: 0,
    },
    Spec {
        kind: Builtin::Nan,
        arity: 0,
    },
    Spec {
        kind: Builtin::Infinite,
        arity: 0,
    },
    Spec {
        kind: Builtin::Isnormal,
        arity: 0,
    },
    Spec {
        kind: Builtin::Isnan,
        arity: 0,
    },
    Spec {
        kind: Builtin::Isinfinite,
        arity: 0,
    },
    Spec {
        kind: Builtin::Type,
        arity: 0,
    },
    Spec {
        kind: Builtin::Utf8bytelength,
        arity: 0,
    },
    Spec {
        kind: Builtin::Length,
        arity: 0,
    },
    Spec {
        kind: Builtin::Contains,
        arity: 1,
    },
    Spec {
        kind: Builtin::Has,
        arity: 1,
    },
    Spec {
        kind: Builtin::Delpaths,
        arity: 1,
    },
    Spec {
        kind: Builtin::Getpath,
        arity: 1,
    },
    Spec {
        kind: Builtin::Setpath,
        arity: 2,
    },
    Spec {
        kind: Builtin::Rtrim,
        arity: 0,
    },
    Spec {
        kind: Builtin::Ltrim,
        arity: 0,
    },
    Spec {
        kind: Builtin::Trim,
        arity: 0,
    },
    Spec {
        kind: Builtin::Implode,
        arity: 0,
    },
    Spec {
        kind: Builtin::Explode,
        arity: 0,
    },
    Spec {
        kind: Builtin::Split,
        arity: 1,
    },
    Spec {
        kind: Builtin::Endswith,
        arity: 1,
    },
    Spec {
        kind: Builtin::Startswith,
        arity: 1,
    },
    Spec {
        kind: Builtin::KeysUnsorted,
        arity: 0,
    },
    Spec {
        kind: Builtin::Keys,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tostring,
        arity: 0,
    },
    Spec {
        kind: Builtin::Toboolean,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tonumber,
        arity: 0,
    },
    Spec {
        kind: Builtin::Fromjson,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tojson,
        arity: 0,
    },
    Spec {
        kind: Builtin::LgammaR,
        arity: 0,
    },
    Spec {
        kind: Builtin::Frexp,
        arity: 0,
    },
    Spec {
        kind: Builtin::Modf,
        arity: 0,
    },
    Spec {
        kind: Builtin::Ldexp,
        arity: 2,
    },
    Spec {
        kind: Builtin::Trunc,
        arity: 0,
    },
    Spec {
        kind: Builtin::Significand,
        arity: 0,
    },
    Spec {
        kind: Builtin::Scalbln,
        arity: 2,
    },
    Spec {
        kind: Builtin::Scalb,
        arity: 2,
    },
    Spec {
        kind: Builtin::Round,
        arity: 0,
    },
    Spec {
        kind: Builtin::Rint,
        arity: 0,
    },
    Spec {
        kind: Builtin::Nexttoward,
        arity: 2,
    },
    Spec {
        kind: Builtin::Nextafter,
        arity: 2,
    },
    Spec {
        kind: Builtin::Nearbyint,
        arity: 0,
    },
    Spec {
        kind: Builtin::Logb,
        arity: 0,
    },
    Spec {
        kind: Builtin::Log1p,
        arity: 0,
    },
    Spec {
        kind: Builtin::Lgamma,
        arity: 0,
    },
    Spec {
        kind: Builtin::Gamma,
        arity: 0,
    },
    Spec {
        kind: Builtin::Fmod,
        arity: 2,
    },
    Spec {
        kind: Builtin::Fmin,
        arity: 2,
    },
    Spec {
        kind: Builtin::Fmax,
        arity: 2,
    },
    Spec {
        kind: Builtin::Fma,
        arity: 3,
    },
    Spec {
        kind: Builtin::Fdim,
        arity: 2,
    },
    Spec {
        kind: Builtin::Fabs,
        arity: 0,
    },
    Spec {
        kind: Builtin::Expm1,
        arity: 0,
    },
    Spec {
        kind: Builtin::Exp10,
        arity: 0,
    },
    Spec {
        kind: Builtin::Erfc,
        arity: 0,
    },
    Spec {
        kind: Builtin::Erf,
        arity: 0,
    },
    Spec {
        kind: Builtin::Drem,
        arity: 2,
    },
    Spec {
        kind: Builtin::Copysign,
        arity: 2,
    },
    Spec {
        kind: Builtin::Ceil,
        arity: 0,
    },
    Spec {
        kind: Builtin::Yn,
        arity: 2,
    },
    Spec {
        kind: Builtin::Jn,
        arity: 2,
    },
    Spec {
        kind: Builtin::Y1,
        arity: 0,
    },
    Spec {
        kind: Builtin::Y0,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tgamma,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tanh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Tan,
        arity: 0,
    },
    Spec {
        kind: Builtin::Sqrt,
        arity: 0,
    },
    Spec {
        kind: Builtin::Sinh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Sin,
        arity: 0,
    },
    Spec {
        kind: Builtin::Remainder,
        arity: 2,
    },
    Spec {
        kind: Builtin::Pow,
        arity: 2,
    },
    Spec {
        kind: Builtin::Log2,
        arity: 0,
    },
    Spec {
        kind: Builtin::Log10,
        arity: 0,
    },
    Spec {
        kind: Builtin::Log,
        arity: 0,
    },
    Spec {
        kind: Builtin::J1,
        arity: 0,
    },
    Spec {
        kind: Builtin::J0,
        arity: 0,
    },
    Spec {
        kind: Builtin::Hypot,
        arity: 2,
    },
    Spec {
        kind: Builtin::Floor,
        arity: 0,
    },
    Spec {
        kind: Builtin::Exp2,
        arity: 0,
    },
    Spec {
        kind: Builtin::Exp,
        arity: 0,
    },
    Spec {
        kind: Builtin::Cosh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Cos,
        arity: 0,
    },
    Spec {
        kind: Builtin::Cbrt,
        arity: 0,
    },
    Spec {
        kind: Builtin::Atanh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Atan2,
        arity: 2,
    },
    Spec {
        kind: Builtin::Atan,
        arity: 0,
    },
    Spec {
        kind: Builtin::Asinh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Asin,
        arity: 0,
    },
    Spec {
        kind: Builtin::Acosh,
        arity: 0,
    },
    Spec {
        kind: Builtin::Acos,
        arity: 0,
    },
    Spec {
        kind: Builtin::Empty,
        arity: 0,
    },
    Spec {
        kind: Builtin::Not,
        arity: 0,
    },
    Spec {
        kind: Builtin::Path,
        arity: 1,
    },
    Spec {
        kind: Builtin::Last,
        arity: 1,
    },
    Spec {
        kind: Builtin::Range,
        arity: 2,
    },
    Spec {
        kind: Builtin::HaltError,
        arity: 0,
    },
    Spec {
        kind: Builtin::Error,
        arity: 1,
    },
    Spec {
        kind: Builtin::Map,
        arity: 1,
    },
    Spec {
        kind: Builtin::Select,
        arity: 1,
    },
    Spec {
        kind: Builtin::SortBy,
        arity: 1,
    },
    Spec {
        kind: Builtin::GroupBy,
        arity: 1,
    },
    Spec {
        kind: Builtin::UniqueBy,
        arity: 1,
    },
    Spec {
        kind: Builtin::MaxBy,
        arity: 1,
    },
    Spec {
        kind: Builtin::MinBy,
        arity: 1,
    },
    Spec {
        kind: Builtin::Add,
        arity: 1,
    },
    Spec {
        kind: Builtin::Add,
        arity: 0,
    },
    Spec {
        kind: Builtin::Del,
        arity: 1,
    },
    Spec {
        kind: Builtin::Abs,
        arity: 0,
    },
    Spec {
        kind: Builtin::MapValues,
        arity: 1,
    },
    Spec {
        kind: Builtin::Recurse,
        arity: 1,
    },
    Spec {
        kind: Builtin::Recurse,
        arity: 2,
    },
    Spec {
        kind: Builtin::Recurse,
        arity: 0,
    },
    Spec {
        kind: Builtin::ToEntries,
        arity: 0,
    },
    Spec {
        kind: Builtin::FromEntries,
        arity: 0,
    },
    Spec {
        kind: Builtin::WithEntries,
        arity: 1,
    },
    Spec {
        kind: Builtin::Reverse,
        arity: 0,
    },
    Spec {
        kind: Builtin::Indices,
        arity: 1,
    },
    Spec {
        kind: Builtin::Index,
        arity: 1,
    },
    Spec {
        kind: Builtin::Rindex,
        arity: 1,
    },
    Spec {
        kind: Builtin::Paths,
        arity: 0,
    },
    Spec {
        kind: Builtin::Paths,
        arity: 1,
    },
    Spec {
        kind: Builtin::Isfinite,
        arity: 0,
    },
    Spec {
        kind: Builtin::Arrays,
        arity: 0,
    },
    Spec {
        kind: Builtin::Objects,
        arity: 0,
    },
    Spec {
        kind: Builtin::Iterables,
        arity: 0,
    },
    Spec {
        kind: Builtin::Booleans,
        arity: 0,
    },
    Spec {
        kind: Builtin::Numbers,
        arity: 0,
    },
    Spec {
        kind: Builtin::Normals,
        arity: 0,
    },
    Spec {
        kind: Builtin::Finites,
        arity: 0,
    },
    Spec {
        kind: Builtin::Strings,
        arity: 0,
    },
    Spec {
        kind: Builtin::Nulls,
        arity: 0,
    },
    Spec {
        kind: Builtin::Values,
        arity: 0,
    },
    Spec {
        kind: Builtin::Scalars,
        arity: 0,
    },
    Spec {
        kind: Builtin::Join,
        arity: 1,
    },
    Spec {
        kind: Builtin::Flatten,
        arity: 1,
    },
    Spec {
        kind: Builtin::Flatten,
        arity: 0,
    },
    Spec {
        kind: Builtin::Range,
        arity: 1,
    },
    Spec {
        kind: Builtin::Fromdateiso8601,
        arity: 0,
    },
    Spec {
        kind: Builtin::Todateiso8601,
        arity: 0,
    },
    Spec {
        kind: Builtin::Fromdate,
        arity: 0,
    },
    Spec {
        kind: Builtin::Todate,
        arity: 0,
    },
    Spec {
        kind: Builtin::Ltrimstr,
        arity: 1,
    },
    Spec {
        kind: Builtin::Rtrimstr,
        arity: 1,
    },
    Spec {
        kind: Builtin::Trimstr,
        arity: 1,
    },
    Spec {
        kind: Builtin::Match,
        arity: 2,
    },
    Spec {
        kind: Builtin::Match,
        arity: 1,
    },
    Spec {
        kind: Builtin::Test,
        arity: 2,
    },
    Spec {
        kind: Builtin::Test,
        arity: 1,
    },
    Spec {
        kind: Builtin::Capture,
        arity: 2,
    },
    Spec {
        kind: Builtin::Capture,
        arity: 1,
    },
    Spec {
        kind: Builtin::Scan,
        arity: 2,
    },
    Spec {
        kind: Builtin::Scan,
        arity: 1,
    },
    Spec {
        kind: Builtin::Splits,
        arity: 2,
    },
    Spec {
        kind: Builtin::Splits,
        arity: 1,
    },
    Spec {
        kind: Builtin::Split,
        arity: 2,
    },
    Spec {
        kind: Builtin::Sub,
        arity: 3,
    },
    Spec {
        kind: Builtin::Sub,
        arity: 2,
    },
    Spec {
        kind: Builtin::Gsub,
        arity: 3,
    },
    Spec {
        kind: Builtin::Gsub,
        arity: 2,
    },
    Spec {
        kind: Builtin::While,
        arity: 2,
    },
    Spec {
        kind: Builtin::Until,
        arity: 2,
    },
    Spec {
        kind: Builtin::Limit,
        arity: 2,
    },
    Spec {
        kind: Builtin::Skip,
        arity: 2,
    },
    Spec {
        kind: Builtin::Range,
        arity: 3,
    },
    Spec {
        kind: Builtin::First,
        arity: 1,
    },
    Spec {
        kind: Builtin::Isempty,
        arity: 1,
    },
    Spec {
        kind: Builtin::All,
        arity: 2,
    },
    Spec {
        kind: Builtin::Any,
        arity: 2,
    },
    Spec {
        kind: Builtin::All,
        arity: 1,
    },
    Spec {
        kind: Builtin::Any,
        arity: 1,
    },
    Spec {
        kind: Builtin::All,
        arity: 0,
    },
    Spec {
        kind: Builtin::Any,
        arity: 0,
    },
    Spec {
        kind: Builtin::Nth,
        arity: 2,
    },
    Spec {
        kind: Builtin::First,
        arity: 0,
    },
    Spec {
        kind: Builtin::Last,
        arity: 0,
    },
    Spec {
        kind: Builtin::Nth,
        arity: 1,
    },
    Spec {
        kind: Builtin::Combinations,
        arity: 0,
    },
    Spec {
        kind: Builtin::Combinations,
        arity: 1,
    },
    Spec {
        kind: Builtin::Transpose,
        arity: 0,
    },
    Spec {
        kind: Builtin::In,
        arity: 1,
    },
    Spec {
        kind: Builtin::Inside,
        arity: 1,
    },
    Spec {
        kind: Builtin::Repeat,
        arity: 1,
    },
    Spec {
        kind: Builtin::Inputs,
        arity: 0,
    },
    Spec {
        kind: Builtin::AsciiDowncase,
        arity: 0,
    },
    Spec {
        kind: Builtin::AsciiUpcase,
        arity: 0,
    },
    Spec {
        kind: Builtin::TruncateStream,
        arity: 1,
    },
    Spec {
        kind: Builtin::Fromstream,
        arity: 1,
    },
    Spec {
        kind: Builtin::Tostream,
        arity: 0,
    },
    Spec {
        kind: Builtin::Walk,
        arity: 1,
    },
    Spec {
        kind: Builtin::Pick,
        arity: 1,
    },
    Spec {
        kind: Builtin::Debug,
        arity: 1,
    },
    Spec {
        kind: Builtin::IndexStream,
        arity: 2,
    },
    Spec {
        kind: Builtin::IndexStream,
        arity: 1,
    },
    Spec {
        kind: Builtin::JoinIndex,
        arity: 2,
    },
    Spec {
        kind: Builtin::JoinIndex,
        arity: 3,
    },
    Spec {
        kind: Builtin::JoinIndex,
        arity: 4,
    },
    Spec {
        kind: Builtin::InStream,
        arity: 1,
    },
    Spec {
        kind: Builtin::InStream,
        arity: 2,
    },
    Spec {
        kind: Builtin::Builtins,
        arity: 0,
    },
];

pub(crate) const EXTENSIONS: [Spec; 2] = [
    Spec {
        kind: Builtin::LeafPaths,
        arity: 0,
    },
    Spec {
        kind: Builtin::RecurseDown,
        arity: 0,
    },
];

pub(crate) fn find_builtin(name: &str, count: u64) -> Option<Builtin> {
    for &spec in BUILTINS.iter() {
        if spec.arity == count && builtin_name(spec.kind) == *name {
            return Some(spec.kind);
        }
    }
    for &spec in EXTENSIONS.iter() {
        if spec.arity == count && builtin_name(spec.kind) == *name {
            return Some(spec.kind);
        }
    }
    None
}

/// The source spelling of a builtin. `std.Name` derives snake_case, which cannot say jq's
/// upper-case SQL-ish names, so this one table states those three.
pub(crate) fn builtin_name(kind: Builtin) -> Str {
    if matches!(kind, Builtin::InStream) {
        Str::lit("IN")
    } else if matches!(kind, Builtin::IndexStream) {
        Str::lit("INDEX")
    } else if matches!(kind, Builtin::JoinIndex) {
        Str::lit("JOIN")
    } else {
        Str::from(kind.name())
    }
}
