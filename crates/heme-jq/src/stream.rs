//! `apps/bjq/stream.blood`.
use crate::*;

/// How much input to read at a time.
pub(crate) const IN_CHUNK: u64 = 65536;

/// RFC 8259 JSON whitespace: space, tab, LF, CR (not vertical tab or form feed).
#[inline(always)]
pub(crate) fn is_json_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\n' || c == b'\r'
}

#[inline(always)]
pub(crate) fn skip_json_space(data: &[u8], at: u64) -> u64 {
    rt::json::skip_ws(data, at)
}

/// Staging chunk buffer and incremental `std.json.Framer` for one stream.
/// `pump` drains `buf` completely and clears it on every call so streaming stays O(1) memory;
/// `framer` carries only the active in-flight value across chunk boundaries.
#[derive(Debug)]
pub struct Cursor {
    pub rows: ArrayPhase,
    pub bom: u64,
    pub buf: Bytes,
    pub framer: Framer,
    pub fallback: Fallback,
    /// How many bytes at the front of `buf` are a leading UTF-8 BOM `pump` must not frame.
    pub skip: u64,
    /// The line and column of the chunk's first byte, counted like jq: lines from 1, columns in
    /// bytes from 1. The framer's own [[std.json.Framer.stream_offset]] turns an error
    /// offset into a place in the input.
    pub line: u64,
    pub col: u64,
}

impl Cursor {
    /// A cursor with the ordinary JSON reader depth limit.
    pub fn new() -> Cursor {
        Cursor::with_depth(MAX_DOCUMENT_DEPTH)
    }
}

/// jq limits parser stack slots: an array takes one, and an object can
/// have a pending key above it. The last opening delimiter is checked
/// before its key is pushed. Up to this many containers always fit;
/// past that point the incremental reader counts the actual slots.
pub(crate) fn strict_container_limit(cap: u64) -> u64 {
    (cap.min(MAX_DOCUMENT_DEPTH) + 1) / 2
}

pub(crate) fn document_framer(cap: u64) -> Framer {
    rt::Framer::with_options(FramerOptions {
        max_depth: strict_container_limit(cap),
        max_value_bytes: None,
    })
}

impl Cursor {
    /// A streaming cursor with a parser slot budget of `depth_cap`.
    pub fn with_depth(depth_cap: u64) -> Cursor {
        Cursor {
            buf: Bytes::with_capacity(IN_CHUNK as usize),
            fallback: Fallback {
                reader: json_reader(JsonMode::Values, false, depth_cap),
                active: false,
                line: 1,
                col: 1,
            },
            framer: document_framer(depth_cap),
            skip: 0,
            line: 1,
            col: 1,
            rows: ArrayPhase::Outside,
            bom: 0,
        }
    }
}

/// The UTF-8 byte-order mark jq strips once, at the very start of the input.
pub(crate) const BOM_BYTES: [u8; 3] = [239, 187, 191];

/// `c.bom`: how many BOM bytes matched (0..3), [[BOM_DONE]] once the question is settled,
/// or [[BOM_BAD]] for a BOM prefix that the rest of the input did not complete.
pub(crate) const BOM_DONE: u64 = 3;

pub(crate) const BOM_BAD: u64 = 4;

/// Advances jq's leading UTF-8 BOM state (`0..3` matched prefix bytes, [[BOM_DONE]] once settled,
/// or [[BOM_BAD]] after a broken prefix) across `data[at..]`. Returns `false` while still waiting
/// for more bytes; a bare prefix ending at `eof` settles as empty, matching jq.
pub(crate) fn bom_step(
    data: &[u8],
    at: &mut u64,
    state: &mut u64,
    eof: bool,
) -> Result<bool, Fault> {
    if *state == BOM_DONE {
        return Ok(true);
    }
    if *state == BOM_BAD {
        return Err(parse_fault("Malformed BOM"));
    }
    let mut i: u64 = *at;
    while i < data.len() as u64 && *state < BOM_DONE {
        if data[i as usize] == BOM_BYTES[*state as usize] {
            *state = *state + 1;
            i = i + 1;
        } else {
            *state = if *state == 0 { BOM_DONE } else { BOM_BAD };
        }
    }
    *at = i;
    if *state == BOM_BAD {
        return Err(parse_fault("Malformed BOM"));
    }
    if *state == BOM_DONE {
        return Ok(true);
    }
    // End of input on a bare prefix ("\xef" or "\xef\xbb") is just an empty document, as in jq.
    if eof {
        *state = BOM_DONE;
        return Ok(true);
    }
    Ok(false)
}

/// Copies jq's BOM rule: one UTF-8 BOM at the very start of each file is
/// skipped, and a BOM prefix that is followed by anything else is a parse error. Answers whether
/// the buffer is ready to frame; `false` means "read more" and the bytes stay in `c.buf`.
pub(crate) fn bom_gate(c: &mut Cursor, eof: bool) -> Result<bool, Fault> {
    bom_step(&c.buf, &mut c.skip, &mut c.bom, eof)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ArrayPhase {
    Outside,
    First,
    Next,
    Scalar,
    Nested,
    Separator,
}

/// How `-s` (slurp) folds incoming documents without changing jq semantics; every document is
/// validated against RFC 8259 before stdout is flushed (invalid JSON aborts with exit 5).
#[derive(Debug)]
pub(crate) enum SlurpPlan {
    Hold,
    Collect,
    Best {
        arg: Option<NodeId>,
        which: End,
        rule: OrderRule,
        tail: Vec<NodeId>,
    },
    Groups {
        key: NodeId,
        project: Option<Summary>,
        tail: Vec<NodeId>,
    },
    Reduce {
        id: NodeId,
        tail: Vec<NodeId>,
    },
    Count {
        validate: Option<NodeId>,
        tail: Vec<NodeId>,
    },
    Nth {
        index: u64,
        tail: Vec<NodeId>,
    },
    Last(Vec<NodeId>),
    MapInto {
        map_steps: Vec<NodeId>,
        tail: Vec<NodeId>,
    },
    MapCount {
        map_steps: Vec<NodeId>,
        tail: Vec<NodeId>,
    },
}

pub(crate) fn copy_prefix_nodes(steps: &Vec<NodeId>, count: u64) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::with_capacity(count as usize);
    for i in 0..count {
        out.push_grown(steps[i as usize]);
    }
    out
}

/// Compiles a streaming fold plan for `-s` when the outer pipe begins with `length`, `.[k]`,
/// `first`/`last`, `map(f)`, or `[.[] | f...]`; returns `SlurpPlan.Hold` otherwise.
pub(crate) fn slurp_plan_of(ast: &Ast, root: NodeId) -> SlurpPlan {
    // A parse failure anywhere in the array must precede side effects.
    if ast.effects {
        return SlurpPlan::Hold;
    }
    let steps: Vec<NodeId> = flatten_pipe(ast, root);
    if steps.is_empty() {
        return SlurpPlan::Hold;
    }
    let top: u64 = steps.len() as u64 - 1;
    if is_length_call(ast, steps[top as usize]) {
        return SlurpPlan::Count {
            validate: None,
            tail: copy_prefix_nodes(&steps, top),
        };
    }
    match &ast.nodes[steps[top as usize].raw as usize] {
        Node::Call { op, arg } => {
            if matches!(
                *op,
                Builtin::Sort
                    | Builtin::SortBy
                    | Builtin::GroupBy
                    | Builtin::UniqueBy
                    | Builtin::Min
                    | Builtin::Max
                    | Builtin::MinBy
                    | Builtin::MaxBy
            ) {
                return order_plan(ast, &steps, top, *op, *arg);
            }
            if matches!(*op, Builtin::First) && matches!(*arg, None) {
                return SlurpPlan::Nth {
                    index: 0,
                    tail: copy_prefix_nodes(&steps, top),
                };
            }
            if matches!(*op, Builtin::Last) && matches!(*arg, None) {
                return SlurpPlan::Last(copy_prefix_nodes(&steps, top));
            }
        }
        Node::Reduce { expr, init, .. } => {
            if just_iterate(ast, *expr) && literal_initial(ast, *init) {
                return SlurpPlan::Reduce {
                    id: steps[top as usize],
                    tail: copy_prefix_nodes(&steps, top),
                };
            }
        }
        Node::Index { index, .. } => {
            if *index >= 0 {
                return SlurpPlan::Nth {
                    index: *index as u64,
                    tail: copy_prefix_nodes(&steps, top),
                };
            } else if *index == -1 {
                return SlurpPlan::Last(copy_prefix_nodes(&steps, top));
            }
        }
        _ => {}
    }
    let mapped: Option<Vec<NodeId>> = match &ast.nodes[steps[top as usize].raw as usize] {
        Node::Call {
            op: Builtin::Map,
            arg: Some(f),
        } => Some(flatten_pipe(ast, *f)),
        Node::Array(body) => match *body {
            Some(b) => {
                let inner: Vec<NodeId> = flatten_pipe(ast, b);
                if !inner.is_empty()
                    && matches!(
                        ast.nodes[inner[inner.len() - 1].raw as usize],
                        Node::Iterate(_)
                    )
                {
                    if inner.len() == 1 {
                        if top >= 1 && is_length_call(ast, steps[(top - 1) as usize]) {
                            return SlurpPlan::Count {
                                validate: None,
                                tail: copy_prefix_nodes(&steps, top - 1),
                            };
                        }
                        return SlurpPlan::Hold;
                    }
                    Some(copy_prefix_nodes(&inner, inner.len() as u64 - 1))
                } else {
                    None
                }
            }
            None => None,
        },
        _ => None,
    };
    match &mapped {
        Some(map_steps) => {
            if top >= 1 && is_length_call(ast, steps[(top - 1) as usize]) {
                let tail: Vec<NodeId> = copy_prefix_nodes(&steps, top - 1);
                if map_steps.is_empty() {
                    SlurpPlan::Count {
                        validate: None,
                        tail,
                    }
                } else {
                    SlurpPlan::MapCount {
                        map_steps: rt::clone_vec(map_steps),
                        tail,
                    }
                }
            } else {
                SlurpPlan::MapInto {
                    map_steps: rt::clone_vec(map_steps),
                    tail: copy_prefix_nodes(&steps, top),
                }
            }
        }
        None => SlurpPlan::Hold,
    }
}

pub(crate) fn just_iterate(ast: &Ast, id: NodeId) -> bool {
    let parts = flatten_pipe(ast, id);
    parts.len() == 1 && matches!(ast.nodes[parts[0].raw as usize], Node::Iterate(_))
}

/// Only a self-contained initializer may run before the enclosing array is complete.
pub(crate) fn literal_initial(ast: &Ast, id: NodeId) -> bool {
    match &ast.nodes[id.raw as usize] {
        Node::Literal(..) | Node::Var(..) | Node::Array(None) => true,
        Node::Object(entries) => entries.is_empty(),
        _ => false,
    }
}

pub(crate) fn ensure_fold(ast: &mut Ast, id: NodeId) -> Result<u64, Fault> {
    if !ast.folds.is_empty() {
        return Ok(0);
    }
    let Node::Reduce { init, .. } = ast.nodes[id.raw as usize] else {
        return Err(runtime("Invalid reduce"));
    };
    let mut initial = Vec::new();
    eval_into(ast, init, &Value::Null, &mut initial)?;
    begin_fold(ast, initial.pop().expect("pop of an empty buffer"))
}

/// What one run of the program carries while it reads, evaluates and writes.
#[derive(Debug)]
pub(crate) struct Ctx {
    pub ast: Ast,
    pub direct: DirectPlan,
    pub fmt: Format,
    pub style: EmitStyle,
    pub slurp: bool,
    pub slurp_plan: SlurpPlan,
    pub ordered: Ordered,
    pub row_fast: Option<FastPlan>,
    pub slurp_count: u64,
    pub slurp_max_depth: u64,
    pub slurp_all_shallow: bool,
    pub slurp_err: Option<Fault>,
    pub unbuffered: bool,
    /// How deep one document may nest before its reader would outrun this process's stack.
    pub depth_cap: u64,
    pub slots: Vec<Span>,
    pub dup: DupScratch,
    pub sel_seen: u64,
    pub sel_hits: u64,
    pub produced: bool,
    pub last_truthy: bool,
    pub last_failed: bool,
    pub held: Vec<Value>,
    pub last_doc: Bytes,
    pub out: Bytes,
}

pub(crate) fn slurp_fast_plan(ast: &Ast, plan: &SlurpPlan) -> Option<FastPlan> {
    match plan {
        SlurpPlan::MapInto { map_steps, .. } => {
            let fp = fast_plan_of_rev(
                ast,
                map_steps,
                Format {
                    compact: false,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                EmitStyle::Json,
                None,
            )?;
            if matches!(fp.emit, EmitKind::SingleField(_) | EmitKind::WholeObject)
                || matches!(fp.pred_root, Some(_))
            {
                Some(fp)
            } else {
                None
            }
        }
        SlurpPlan::MapCount { map_steps, .. } => fast_plan_of_rev(
            ast,
            map_steps,
            Format {
                compact: false,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
            EmitStyle::Json,
            None,
        ),
        SlurpPlan::Groups { key, project, .. } => {
            if let Some(p) = project
                && needs_last(p)
            {
                return None;
            }
            let fp = fast_plan_of(
                ast,
                *key,
                Format {
                    compact: false,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                EmitStyle::Json,
            )?;
            if matches!(fp.pred_root, None) && matches!(fp.emit, EmitKind::SingleField(_)) {
                Some(fp)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Output and input-framing modes for one run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunOptions {
    pub fmt: Format,
    pub style: EmitStyle,
    pub slurp: bool,
    pub unbuffered: bool,
    pub depth_cap: u64,
}

/// A document gets at most one direct byte plan. These plans write the
/// final layout; row projections instead produce values for a later fold.
#[derive(Debug)]
pub(crate) enum DirectPlan {
    General,
    Identity(bool),
    Fields(FastPlan),
    Array(ArrayFastPlan),
    Document(DocFast),
    EditPath(EditPathPlan),
    ByKey { plan: FastPlan, mode: ByMode },
}

pub(crate) fn direct_plan(ast: &Ast, opts: RunOptions) -> DirectPlan {
    let fmt = opts.fmt;
    if opts.slurp || fmt.zero || fmt.ascii || fmt.color || fmt.seq || fmt.tab || fmt.indent != 2 {
        return DirectPlan::General;
    }
    let root = ast.root;
    if is_identity_plan(ast, root) {
        return DirectPlan::Identity(false);
    }
    if is_entries_roundtrip(ast, root) {
        return DirectPlan::Identity(true);
    }
    if let Some(plan) = fast_plan_of(ast, root, fmt, opts.style) {
        return DirectPlan::Fields(plan);
    }
    if let Some(plan) = array_fast_plan_of(ast, root, fmt, opts.style) {
        if opts.unbuffered && matches!(plan.agg, ArrayAgg::Stream) {
            return DirectPlan::General;
        }
        return DirectPlan::Array(plan);
    }
    if let Some(plan) = doc_fast_of(ast, root, fmt) {
        if opts.unbuffered
            && (matches!(plan, DocFast::RecurseKind(_))
                || matches!(plan, DocFast::MapNum { wrap: false, .. }))
        {
            return DirectPlan::General;
        }
        return DirectPlan::Document(plan);
    }
    if let Some((plan, mode)) = by_key_plan_of(ast, root, fmt) {
        return DirectPlan::ByKey { plan, mode };
    }
    if let Some(plan) = edit_path_plan_of(ast, root, fmt) {
        return DirectPlan::EditPath(plan);
    }
    DirectPlan::General
}

pub(crate) fn make_ctx(ast: Ast, opts: RunOptions) -> Ctx {
    let slurp_plan = slurp_plan_of(&ast, ast.root);
    let row_fast = slurp_fast_plan(&ast, &slurp_plan);
    let direct = direct_plan(&ast, opts);
    let mut slots = match &direct {
        DirectPlan::Fields(plan) | DirectPlan::ByKey { plan, .. } => plan.slot_count,
        DirectPlan::Array(plan) => {
            if let Some(f) = &plan.elem {
                f.slot_count
            } else {
                0
            }
        }
        _ => 0,
    };
    if let Some(fp) = &row_fast
        && fp.slot_count > slots
    {
        slots = fp.slot_count;
    }
    Ctx {
        ast,
        direct,
        fmt: opts.fmt,
        style: opts.style,
        slurp: opts.slurp,
        slurp_plan,
        ordered: ordered_new(),
        row_fast,
        slurp_count: 0,
        slurp_err: None,
        unbuffered: opts.unbuffered,
        depth_cap: opts.depth_cap,
        slots: make_slots(slots),
        dup: make_dup_scratch(),
        produced: false,
        last_truthy: false,
        last_failed: false,
        held: Vec::new(),
        last_doc: Bytes::new(),
        out: Bytes::with_capacity(rt::io::STDOUT_BUFFER_BYTES as usize),
        slurp_max_depth: 0,
        slurp_all_shallow: true,
        sel_seen: 0,
        sel_hits: 0,
    }
}

pub(crate) fn flush(ctx: &mut Ctx) -> Result<(), Fault> {
    if !ctx.out.is_empty() {
        write_stdout(&ctx.out)?;
        ctx.out.clear();
    };
    Ok(())
}

/// All document writers commit here, after validating the complete value.
#[inline]
pub(crate) fn output_ready(ctx: &mut Ctx, is_true: bool) -> Result<(), Fault> {
    ctx.produced = true;
    ctx.last_truthy = is_true;
    if ctx.unbuffered || ctx.out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES {
        flush(ctx)?;
    };
    Ok(())
}

pub(crate) fn emit(ctx: &mut Ctx, v: &Value) -> Result<(), Fault> {
    {
        let f = ctx.fmt;
        let style = ctx.style;
        write_result(&mut ctx.out, v, f, style)
    }?;
    output_ready(ctx, truthy(v))
}

pub(crate) fn has_effects(nodes: &Vec<Node>) -> bool {
    for node in nodes.iter() {
        if matches!(
            node,
            Node::Call {
                op: Builtin::Debug
                    | Builtin::Stderr
                    | Builtin::Halt
                    | Builtin::HaltError
                    | Builtin::Now
                    | Builtin::Input
                    | Builtin::Inputs,
                ..
            }
        ) {
            return true;
        }
    }
    false
}

/// Streams a query's values straight through `ctx.out` to stdout as the walker produces them:
/// flushes every `std.io.STDOUT_BUFFER_BYTES` bytes so `EPIPE` stops `range(100000000) | head -n 1` at
/// once, and keeps every value produced before a mid-stream fault in `ctx.out`.
pub(crate) fn emit_pipeline(
    ctx: &mut Ctx,
    root: NodeId,
    input: &Value,
    conts: &Vec<Cont>,
) -> Result<(), Fault> {
    let out_buf: Bytes = std::mem::take(&mut ctx.out);
    ctx.out = Bytes::new();
    let mut sink: EvalSink = EvalSink {
        mode: SinkMode::Stdout,
        items: Vec::new(),
        fmt: ctx.fmt,
        style: ctx.style,
        unbuffered: ctx.unbuffered,
        produced: ctx.produced,
        last_truthy: ctx.last_truthy,
        count: 0,
        out: out_buf,
        track_count_depth: false,
        max_count_depth: 0,
        add_folds: Vec::new(),
    };
    let failed: Option<Fault> = match 'try_4: {
        match eval_stage_limited(&mut ctx.ast, root, conts, 0, input, None, &mut sink) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
    };
    ctx.produced = sink.produced;
    ctx.last_truthy = sink.last_truthy;
    ctx.out = sink.out;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// A mapped array and `-s map(...)` select rows with the same plan,
/// regardless of the output format used *after* the fold.
pub(crate) fn slurp_map_at(ctx: &mut Ctx, data: &[u8], at: u64) -> Option<u64> {
    if matches!(ctx.slurp_err, Some(_)) || data[at as usize] != b'{' {
        return None;
    }
    let Some(plan) = &ctx.row_fast else {
        return None;
    };
    if matches!(ctx.slurp_plan, SlurpPlan::Groups { .. }) {
        return fast_group_at(
            data,
            at,
            plan,
            &mut ctx.slots,
            &mut ctx.dup,
            &mut ctx.ordered,
        );
    }
    {
        let count_only = matches!(ctx.slurp_plan, SlurpPlan::MapCount { .. });
        fast_slurp_at(
            data,
            at,
            plan,
            &mut ctx.slots,
            &mut ctx.dup,
            count_only,
            &mut ctx.slurp_count,
            &mut ctx.held,
            &mut ctx.slurp_all_shallow,
        )
    }
}

/// std.json replaces isolated UTF-16 escapes. jq 1.8 only replaces a lone *low* half and rejects
/// any valid high surrogate (`\uD800..\uDBFF`) not immediately followed by a valid `\uDC00..\uDFFF`.
/// Check all four hex digits of both escapes so malformed `\uD80Z` stays a hex-character error
/// while `\uD800\uDC0Z` is flagged as an incomplete surrogate pair.
#[inline]
pub(crate) fn is_high_surrogate(cp: u32) -> bool {
    cp >= 0xd800 && cp <= 0xdbff
}

#[inline]
pub(crate) fn is_low_surrogate(cp: u32) -> bool {
    cp >= 0xdc00 && cp <= 0xdfff
}

#[inline]
pub(crate) fn is_surrogate(cp: u32) -> bool {
    cp >= 0xd800 && cp <= 0xdfff
}

/// Decodes a trailing `\uDC00..\uDFFF` escape at `data[at]` and combines it with high surrogate
/// `hi` into its supplementary scalar, or returns `None` when absent, truncated, non-hex, or not
/// a low surrogate.
#[inline]
pub(crate) fn decode_surrogate_pair(hi: u32, data: &[u8], at: u64) -> Option<u32> {
    if at > data.len() as u64
        || data.len() as u64 - at < 6
        || data[at as usize] != b'\\'
        || data[(at + 1) as usize] != b'u'
    {
        return None;
    }
    let Some(lo) = rt::json::decode_hex4(data, at + 2) else {
        return None;
    };
    if !is_low_surrogate(lo) {
        return None;
    }
    Some(0x10000 + ((hi - 0xd800) << 10u32) + (lo - 0xdc00))
}

pub(crate) fn bad_pair(data: &[u8]) -> Option<u64> {
    let mut i: u64 = 0;
    while i < data.len() as u64 {
        i = rt::bytes::find_byte(data, i, data.len() as u64, b'\\');
        if i + 6 > data.len() as u64 {
            break;
        }
        if data[(i + 1) as usize] == b'u'
            && let Some(hi) = rt::json::decode_hex4(data, i + 2)
            && is_high_surrogate(hi)
        {
            let next = i + 6;
            if matches!(decode_surrogate_pair(hi, data, next), None) {
                return Some(next);
            }
            i = next + 6;
            continue;
        }
        i += 2;
    }
    None
}

pub(crate) const PAIR_ERROR: &str = "Invalid \\uXXXX\\uXXXX surrogate pair escape";

pub(crate) fn decode_document_strict(doc: &[u8], cap: u64) -> Result<(Value, bool), Fault> {
    Ok(
        match decode_value_bytes_strict_depth(doc, strict_container_limit(cap)) {
            Ok(v) => v,
            Err(Bad { .. }) => (loose_single(doc, cap)?, false),
        },
    )
}

pub(crate) fn decode_document(doc: &[u8], cap: u64) -> Result<Value, Fault> {
    if bad_pair(doc).is_some() {
        return loose_single(doc, cap);
    }
    let (v, _) = decode_document_strict(doc, cap)?;
    Ok(v)
}

/// All sources use the same delivery rule. Generators write through the live sink once:
/// faults retain the prefix, and neither a diagnostic nor a read can happen twice on retry.
/// A single-result query can consume its input and edit its containers in place.
pub(crate) fn run_value(ctx: &mut Ctx, input: Value) -> Result<(), Fault> {
    run_value_checked(ctx, input, false)
}

pub(crate) fn run_value_checked(ctx: &mut Ctx, input: Value, shallow: bool) -> Result<(), Fault> {
    let root = ctx.ast.root;
    let decoded = if shallow {
        input
    } else {
        check_owned_depth_tracked(&mut ctx.ast, input, MAX_TREE_DEPTH)?
    };
    if multiple(&ctx.ast.flow, root) {
        emit_pipeline(ctx, root, &decoded, &Vec::new())
    } else {
        let mut results = Vec::new();
        eval_owned_into(&mut ctx.ast, root, decoded, &mut results)?;
        for i in 0..results.len() as u64 {
            emit(ctx, &results[i as usize])?;
        }
        Ok(())
    }
}

/// Evaluates one document and writes what the query makes of it, or holds it for `-s`.
pub(crate) fn document(ctx: &mut Ctx, doc: &[u8], try_fast: bool) -> Result<(), Fault> {
    let bad_surr: bool = !doc.is_empty() && bad_pair(doc).is_some();
    if try_fast
        && !doc.is_empty()
        && !bad_surr
        && rt::bytes::find_byte(doc, 0, doc.len() as u64, 127) == doc.len() as u64
    {
        if ctx.slurp {
            if let Some(end) = slurp_map_at(ctx, doc, 0) {
                if skip_json_space(doc, end) == doc.len() as u64 {
                    return Ok(());
                }
                return Err(parse_fault("invalid JSON"));
            }
        } else if matches!(direct_at(ctx, doc, 0, Boundary::Document)?, Some(_)) {
            return Ok(());
        }
    }
    let (value, shallow) = if bad_surr {
        (loose_single(doc, ctx.depth_cap)?, false)
    } else {
        decode_document_strict(doc, ctx.depth_cap)?
    };
    if ctx.slurp {
        slurp_feed_checked(ctx, value, shallow);
        return Ok(());
    }
    run_value_checked(ctx, value, shallow)
}

pub(crate) fn null_input(ctx: &mut Ctx) -> Result<(), Fault> {
    run_value(ctx, Value::Null)
}

/// Latch the first evaluation failure until the input closes. A later syntax
/// error invalidates the entire array, just as it would before a buffered fold.
pub(crate) fn slurp_feed(ctx: &mut Ctx, value: Value) {
    slurp_feed_checked(ctx, value, false);
}

pub(crate) fn slurp_feed_checked(ctx: &mut Ctx, value: Value, shallow: bool) {
    if matches!(ctx.slurp_err, Some(_)) {
        drop_value_iter(value);
        return;
    }
    if !shallow {
        ctx.slurp_all_shallow = false;
        observe_value_depth(&mut ctx.ast, &value);
    }
    if let Err(err) = 'try_7: {
        match &ctx.slurp_plan {
            SlurpPlan::Hold | SlurpPlan::Collect => ctx.held.push_grown(value),
            SlurpPlan::Best {
                arg, which, rule, ..
            } => match best_row(&mut ctx.ast, *arg, *which, *rule, value, &mut ctx.ordered) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            },
            SlurpPlan::Groups { key, project, .. } => {
                match group_row(&mut ctx.ast, *key, project, value, &mut ctx.ordered) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                }
            }
            SlurpPlan::Reduce { id, .. } => {
                let slot = match ensure_fold(&mut ctx.ast, *id) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                match reduce_row(&mut ctx.ast, *id, slot, value) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            SlurpPlan::Count { validate, .. } => {
                if let Some(id) = *validate {
                    let _ = match eval_count_unwrapped(&mut ctx.ast, id, &value) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
                ctx.slurp_count += 1;
            }
            SlurpPlan::Last(..) => {
                // A relaxed row is already decoded. A strict row only keeps
                // bytes and replaces this slot without parsing the row twice.
                ctx.last_doc.clear();
                truncate_vec_values_iter(&mut ctx.held, 0);
                ctx.held.push_grown(value);
                ctx.slurp_count += 1;
            }
            SlurpPlan::Nth { index, .. } => {
                if ctx.slurp_count == *index {
                    ctx.held.push_grown(value);
                }
                ctx.slurp_count += 1;
            }
            SlurpPlan::MapInto { map_steps, .. } => {
                ctx.slurp_all_shallow = false;
                match eval_pipe_steps_owned_into(&mut ctx.ast, map_steps, value, &mut ctx.held) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
            }
            SlurpPlan::MapCount { map_steps, .. } => {
                let (c, d) = match eval_pipe_steps_count_depth(&mut ctx.ast, map_steps, &value) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                ctx.slurp_count = match checked_count_add(ctx.slurp_count, c) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                if c > 0 && d > ctx.slurp_max_depth {
                    ctx.slurp_max_depth = d;
                }
            }
        }
        Ok(())
    } {
        truncate_vec_values_iter(&mut ctx.held, 0);
        ctx.ordered = ordered_new();
        ctx.ast.folds.truncate(0);
        ctx.slurp_err = Some(err);
    }
}

pub(crate) fn finish_slurp(ctx: &mut Ctx) -> Result<Value, Fault> {
    match ctx.slurp_plan {
        SlurpPlan::Hold | SlurpPlan::Collect | SlurpPlan::MapInto { .. } => {
            let items = std::mem::take(&mut ctx.held);
            ctx.held = Vec::new();
            if ctx.slurp_all_shallow {
                return Ok(list_of(items));
            }
            for i in 0..items.len() as u64 {
                observe_value_depth(&mut ctx.ast, &items[i as usize]);
            }
            guard_container_depth(&mut ctx.ast, list_of(items), 1)
        }
        SlurpPlan::Best { .. } => {
            if ctx.ordered.buckets.is_empty() {
                return Ok(Value::Null);
            }
            let best = ctx.ordered.buckets.pop().expect("pop of an empty buffer");
            Ok(best.first)
        }
        SlurpPlan::Groups { ref project, .. } => ordered_groups(&ctx.ordered, project),
        SlurpPlan::Reduce { id, .. } => {
            let slot = ensure_fold(&mut ctx.ast, id)?;
            let value = end_fold(&mut ctx.ast, slot)?;
            ctx.ast.folds.truncate(slot as usize);
            Ok(value)
        }
        SlurpPlan::Nth { .. } => Ok(ctx.held.pop().ok_or(NotFound {}).unwrap_or(Value::Null)),
        SlurpPlan::Last(..) => {
            if ctx.slurp_count == 0 {
                Ok(Value::Null)
            } else {
                Ok(match ctx.held.pop().ok_or(NotFound {}) {
                    Ok(v) => v,
                    Err(_) => decode_document(&ctx.last_doc, ctx.depth_cap)?,
                })
            }
        }
        SlurpPlan::Count { .. } => Ok(number_of(ctx.slurp_count as f64)),
        SlurpPlan::MapCount { .. } => {
            let _ = {
                let count = ctx.slurp_count;
                let max_elem_d = ctx.slurp_max_depth;
                finish_virtual_array_depth(&mut ctx.ast, count, max_elem_d)
            }?;
            if ctx.slurp_count <= EXACT_INT_MAX as u64 {
                Ok(number_of(ctx.slurp_count as f64))
            } else {
                Ok(Value::Number(Number {
                    text: u64_text(ctx.slurp_count),
                }))
            }
        }
    }
}

pub(crate) fn slurped(ctx: &mut Ctx) -> Result<(), Fault> {
    let pending = std::mem::take(&mut ctx.slurp_err);
    ctx.slurp_err = None;
    if let Some(err) = &pending {
        return Err(err.clone());
    }
    let all_shallow = ctx.slurp_all_shallow
        && matches!(
            ctx.slurp_plan,
            SlurpPlan::Hold
                | SlurpPlan::Collect
                | SlurpPlan::MapInto { .. }
                | SlurpPlan::Count { .. }
                | SlurpPlan::MapCount { .. }
        );
    let value = finish_slurp(ctx)?;
    let mut rest = match ctx.slurp_plan {
        SlurpPlan::Hold | SlurpPlan::Collect => {
            run_value_checked(ctx, value, all_shallow)?;
            return Ok(());
        }
        SlurpPlan::Reduce { ref tail, .. }
        | SlurpPlan::Best { ref tail, .. }
        | SlurpPlan::Groups { ref tail, .. }
        | SlurpPlan::Count { ref tail, .. }
        | SlurpPlan::Last(ref tail)
        | SlurpPlan::Nth { ref tail, .. }
        | SlurpPlan::MapInto { ref tail, .. }
        | SlurpPlan::MapCount { ref tail, .. } => rt::clone_vec(tail),
    };
    if rest.is_empty() {
        emit(ctx, &value)?;
        return Ok(());
    }
    let decoded = if all_shallow {
        value
    } else {
        check_owned_depth_tracked(&mut ctx.ast, value, MAX_TREE_DEPTH)?
    };
    // A generator after the fold can be unbounded, or fail after some output.
    // Start it only once, using the same live sink as an ordinary document.
    if multiple(&ctx.ast.flow, ctx.ast.root) {
        let start = rest.pop().expect("pop of an empty buffer");
        rest.reverse();
        let conts = conts_of(&ctx.ast, &rest);
        emit_pipeline(ctx, start, &decoded, &conts)
    } else {
        let mut out = Vec::new();
        eval_pipe_steps_owned_into(&mut ctx.ast, &rest, decoded, &mut out)?;
        for i in 0..out.len() as u64 {
            emit(ctx, &out[i as usize])?;
        }
        Ok(())
    }
}

/// Commit one top-level array only after its closing bracket. An evaluation
/// error is local to that document; syntax errors win over any pending result.
pub(crate) fn finish_rows(ctx: &mut Ctx) -> Result<(), Fault> {
    let prior = output_status(ctx);
    if let Err(err) = 'try_10: {
        match slurped(ctx) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        };
        ctx.last_failed = false;
        Ok(())
    } {
        if !matches!(err.kind, FaultKind::Runtime) {
            return Err(err.clone());
        }
        report_runtime(ctx, &err, prior)?;
    }
    ctx.slurp_count = 0;
    ctx.slurp_max_depth = 0;
    ctx.slurp_all_shallow = true;
    ctx.last_doc.clear();
    ctx.held = Vec::new();
    ctx.ordered = ordered_new();
    ctx.ast.folds.truncate(0);
    Ok(())
}

/// jq reports the number of newline-terminated lines already read, including
/// the rest of the current line. Advance only for documents reaching the
/// evaluator. Reuse the newline for adjacent documents on one long line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadLines {
    pub through: u64,
    pub total: u64,
}

pub(crate) fn document_line(lines: &mut ReadLines, data: &[u8], pos: u64) -> u64 {
    if pos > lines.through {
        lines.total += count_nl_fast(&data[lines.through as usize..pos as usize]);
        let end = rt::bytes::find_byte(data, pos, data.len() as u64, b'\n');
        lines.through = end;
        if end < data.len() as u64 {
            lines.total += 1;
            lines.through += 1;
        }
    }
    lines.total
}

/// Splits the buffered input chunk into documents via `std.json.Framer` (with single-pass
/// zero-DOM fast paths when idle) and clears `c.buf` so streaming stays O(1) memory.
pub(crate) fn pump(c: &mut Cursor, eof: bool, ctx: &mut Ctx) -> Result<(), Fault> {
    let data = &c.buf[..];
    let spec_at: u64 = rt::bytes::find_byte2(data, 0, data.len() as u64, b'\\', 127);
    let bad_escape: bool =
        spec_at < data.len() as u64 && bad_pair(&data[spec_at as usize..data.len()]).is_some();
    let chunk_has_del: bool = bad_escape
        || (spec_at < data.len() as u64
            && (data[spec_at as usize] == 127
                || rt::bytes::find_byte(data, spec_at + 1, data.len() as u64, 127)
                    < data.len() as u64));
    let from: u64 = c.skip;
    let mut pos: u64 = from;
    let mut lines = ReadLines {
        through: from,
        total: c.line - 1,
    };
    let mut pos_at: u64 = from;
    let mut pos_line: u64 = c.line;
    let mut pos_col: u64 = c.col;
    c.skip = 0;
    loop {
        let was_idle = !c.fallback.active && c.framer.is_idle();
        let at_doc_start: bool = pos == from;
        if was_idle {
            let at: u64 = skip_json_space(data, pos);
            pos = at;
            if at >= data.len() as u64 {
                break;
            }
            // When a complete root array matches a zero-DOM `ArrayFastPlan` (such as
            // `map(select(...))` or `[.[] | {...}]`), try it before entering row-by-row
            // streaming; on fallback it leaves `ctx.out` untouched and falls through cleanly.
            if eof
                && at_doc_start
                && !chunk_has_del
                && !ctx.slurp
                && matches!(c.rows, ArrayPhase::Outside)
                && matches!(
                    ctx.direct,
                    DirectPlan::Array(_)
                        | DirectPlan::Document(_)
                        | DirectPlan::ByKey { .. }
                        | DirectPlan::EditPath(_)
                )
                && data[at as usize] == b'['
            {
                if let Some(end) = direct_at(ctx, data, at, Boundary::Document)? {
                    ctx.last_failed = false;
                    pos = end;
                    continue;
                }
            }
            // A root array is a stream of the same rows as -s. Keep its separator
            // state here and let the shared framer validate each complete element.
            if !ctx.slurp && !matches!(ctx.slurp_plan, SlurpPlan::Hold) {
                if matches!(c.rows, ArrayPhase::Outside) {
                    if data[at as usize] == b'[' && ctx.depth_cap > 1 {
                        c.rows = ArrayPhase::First;
                        c.framer = document_framer(ctx.depth_cap - 1);
                        pos += 1;
                        continue;
                    }
                } else {
                    if (data[at as usize] == b']' && matches!(c.rows, ArrayPhase::Next))
                        || (data[at as usize] == b',' && !matches!(c.rows, ArrayPhase::Separator))
                    {
                        let (ln, col) =
                            advance_pos(&data[pos_at as usize..at as usize], pos_line, pos_col);
                        let what: &str = if data[at as usize] == b']' {
                            "Expected another array element"
                        } else {
                            "Expected value before ','"
                        };
                        return Err(parse_fault(&rt::text(&[
                            &what,
                            &" at line ",
                            &ln,
                            &", column ",
                            &col,
                        ])));
                    }
                    if data[at as usize] == b']' {
                        pos += 1;
                        c.rows = ArrayPhase::Outside;
                        c.framer = document_framer(ctx.depth_cap);
                        ctx.ast.site.line = document_line(&mut lines, data, pos);
                        finish_rows(ctx)?;
                        continue;
                    }
                    if matches!(c.rows, ArrayPhase::Separator) {
                        if data[at as usize] != b',' {
                            // Give the malformed suffix to the ordinary token
                            // reader, carrying only the fact that a value was
                            // already seen. A split token can span more chunks.
                            let (ln, col) =
                                advance_pos(&data[pos_at as usize..at as usize], pos_line, pos_col);
                            let mut reader = json_reader(JsonMode::Values, false, ctx.depth_cap);
                            reader.line = ln;
                            reader.col = col - 1;
                            reader_open(&mut reader, true)?;
                            reader.pending = Some(Value::Null);
                            c.fallback.reader = reader;
                            c.fallback.active = true;
                            continue;
                        }
                        c.rows = ArrayPhase::Next;
                        pos += 1;
                        continue;
                    }
                    c.rows = if data[at as usize] == b'{'
                        || data[at as usize] == b'['
                        || data[at as usize] == b'"'
                    {
                        ArrayPhase::Nested
                    } else {
                        ArrayPhase::Scalar
                    };
                }
            }
            if !bad_escape
                && !chunk_has_del
                && matches!(ctx.slurp_err, None)
                && matches!(ctx.slurp_plan, SlurpPlan::Count { validate: None, .. })
                && ctx.depth_cap >= 256
            {
                if !matches!(c.rows, ArrayPhase::Outside) {
                    let mut cur: u64 = at;
                    let mut added: u64 = 0;
                    let mut saw_sep: bool = false;
                    loop {
                        let ch: u8 = data[cur as usize];
                        let mut dummy: bool = true;
                        let Some(end) = (if ch == b'"' || ch == b'{' || ch == b'[' {
                            skip_val_iter(data, cur, 1)
                        } else {
                            skip_scalar_fast(data, cur, CleanTrack::Ignore, false, &mut dummy)
                        }) else {
                            break;
                        };
                        added += 1;
                        let p1: u64 = skip_ws_fast(data, end);
                        if p1 >= data.len() as u64 || data[p1 as usize] != b',' {
                            cur = p1;
                            saw_sep = true;
                            break;
                        }
                        cur = skip_ws_fast(data, p1 + 1);
                        if cur >= data.len() as u64
                            || data[cur as usize] == b']'
                            || data[cur as usize] == b','
                        {
                            break;
                        }
                    }
                    if added > 0 {
                        ctx.slurp_count += added;
                        c.rows = if saw_sep {
                            ArrayPhase::Separator
                        } else {
                            ArrayPhase::Next
                        };
                        ctx.last_failed = false;
                        pos = cur;
                        continue;
                    }
                } else if ctx.slurp
                    && (data[at as usize] == b'{'
                        || data[at as usize] == b'['
                        || data[at as usize] == b'"')
                {
                    let mut cur: u64 = at;
                    let mut added: u64 = 0;
                    loop {
                        let ch: u8 = data[cur as usize];
                        let mut st: WalkState = WalkState {
                            present: 0,
                            plain: 0,
                            clean: true,
                            dup_ok: true,
                        };
                        let r: Option<u64> = if ch == b'{' {
                            skip_object_val(data, cur, 0, CleanTrack::Ignore, &mut st, &mut ctx.dup)
                        } else {
                            skip_val_iter(data, cur, 0)
                        };
                        let Some(end) = r else {
                            break;
                        };
                        added += 1;
                        cur = skip_ws_fast(data, end);
                        if cur >= data.len() as u64
                            || (data[cur as usize] != b'{'
                                && data[cur as usize] != b'['
                                && data[cur as usize] != b'"')
                        {
                            break;
                        }
                    }
                    if added > 0 {
                        ctx.slurp_count += added;
                        ctx.last_failed = false;
                        pos = cur;
                        continue;
                    }
                }
            }
            let jumped: Option<u64> = if bad_escape
                || (data[at as usize] != b'['
                    && data[at as usize] != b'{'
                    && data[at as usize] != b'"')
            {
                None
            } else if ctx.slurp || !matches!(c.rows, ArrayPhase::Outside) {
                slurp_map_at(ctx, data, at)
            } else if chunk_has_del {
                None
            } else {
                let boundary: Boundary =
                    if eof && at_doc_start && matches!(ctx.direct, DirectPlan::Array(_)) {
                        Boundary::Document
                    } else {
                        Boundary::Chunk
                    };
                let direct_res: Option<u64> = direct_at(ctx, data, at, boundary)?;
                if matches!(direct_res, None)
                    && eof
                    && at_doc_start
                    && from == 0
                    && let DirectPlan::Identity(obj_only) = ctx.direct
                    && !ctx.fmt.compact
                    && !ctx.fmt.sorted
                    && (!obj_only || data[at as usize] == b'{')
                {
                    if fast_identity_pretty_doc(ctx, data)? {
                        Some(data.len() as u64)
                    } else {
                        None
                    }
                } else {
                    direct_res
                }
            };
            // A fast-path hit is a document that succeeded (even with no output), so it clears
            // the failure the document before it may have recorded: the last document decides.
            if let Some(end) = jumped {
                if !matches!(c.rows, ArrayPhase::Outside) {
                    c.rows = ArrayPhase::Separator;
                }
                ctx.last_failed = false;
                pos = end;
                continue;
            }
        } else if pos >= data.len() as u64 && !eof {
            break;
        }
        // The top-level framer requires whitespace after a scalar. Inside
        // an array the comma or close ends it, including across a chunk split.
        let boundary = if matches!(c.rows, ArrayPhase::Scalar) {
            let end = rt::bytes::find_byte2(data, pos, data.len() as u64, b',', b']');
            if pos < end {
                rt::bytes::find_byte2(data, pos + 1, end, b':', b'}')
            } else {
                end
            }
        } else {
            data.len() as u64
        };
        let tail = &data[pos as usize..boundary as usize];
        // The framer's stream offset is the absolute position of `tail`'s first byte, so an
        // error's offset minus this is its index in `tail` — even when a fast path skipped
        // bytes or `pump` skipped whitespace before feeding it.
        let fed_before: u64 = c.framer.stream_offset();
        let cap = if matches!(c.rows, ArrayPhase::Outside) {
            ctx.depth_cap
        } else {
            ctx.depth_cap - 1
        };
        let outcome = {
            let row_end = boundary < data.len() as u64;
            read_frame(
                &mut c.framer,
                &mut c.fallback,
                tail,
                eof,
                row_end,
                &data[pos_at as usize..pos as usize],
                pos_line,
                pos_col,
                cap,
            )
        }?;
        match outcome {
            ReadFrame::Relaxed(consumed) => {
                if was_idle {
                    pos_line = c.fallback.line;
                    pos_col = c.fallback.col;
                    pos_at = pos;
                }
                let value = c
                    .fallback
                    .reader
                    .ready
                    .pop()
                    .expect("pop of an empty buffer");
                pos += consumed;
                if ctx.slurp || !matches!(c.rows, ArrayPhase::Outside) {
                    if !matches!(c.rows, ArrayPhase::Outside) {
                        c.rows = ArrayPhase::Separator;
                    }
                    slurp_feed(ctx, value);
                } else {
                    ctx.ast.site.line = document_line(&mut lines, data, pos);
                    deliver(ctx, value)?;
                }
            }
            ReadFrame::Value { span, consumed } => {
                let doc = c.framer.value(tail, span);
                let start = pos;
                pos = pos + consumed;
                if (bad_escape || matches!(span, ValueSpan::Buffered(_))) && bad_pair(doc).is_some()
                {
                    let (ln, col) = if was_idle {
                        advance_pos(&data[pos_at as usize..start as usize], pos_line, pos_col)
                    } else {
                        (c.fallback.line, c.fallback.col)
                    };
                    let mut r = json_reader(JsonMode::Values, false, cap);
                    r.line = ln;
                    r.col = col - 1;
                    let mut at = 0u64;
                    let _ = read_json(&mut r, doc, &mut at, true)?;
                    return Err(syntax(&r, PAIR_ERROR));
                }
                if ctx.slurp || !matches!(c.rows, ArrayPhase::Outside) {
                    if !matches!(c.rows, ArrayPhase::Outside) {
                        c.rows = ArrayPhase::Separator;
                    }
                    if !matches!(ctx.slurp_err, None) {
                        continue;
                    }
                    match ctx.slurp_plan {
                        SlurpPlan::Count { validate: None, .. } => {
                            ctx.slurp_count += 1;
                            continue;
                        }
                        SlurpPlan::Last(..) => {
                            ctx.last_doc.clear();
                            truncate_vec_values_iter(&mut ctx.held, 0);
                            rt::push_bytes(&mut ctx.last_doc, doc);
                            ctx.slurp_count = ctx.slurp_count + 1;
                            continue;
                        }
                        SlurpPlan::Nth { index, .. } => {
                            if ctx.slurp_count != index {
                                ctx.slurp_count = ctx.slurp_count + 1;
                                continue;
                            }
                        }
                        _ => {}
                    }
                }
                if !matches!(c.rows, ArrayPhase::Outside) {
                    let (value, shallow) = if bad_escape || matches!(span, ValueSpan::Buffered(_)) {
                        (decode_document(doc, ctx.depth_cap - 1)?, false)
                    } else {
                        decode_document_strict(doc, ctx.depth_cap - 1)?
                    };
                    slurp_feed_checked(ctx, value, shallow);
                    continue;
                }
                let try_fast: bool = match span {
                    ValueSpan::Chunk { .. } => {
                        // Array projections and pretty identity need a complete span.
                        let framed = matches!(ctx.direct, DirectPlan::Array(_))
                            || (matches!(ctx.direct, DirectPlan::Identity(_)) && !ctx.fmt.compact);
                        !chunk_has_del && (!was_idle || framed)
                    }
                    ValueSpan::Buffered(..) => true,
                };
                // jq reports a runtime error per input document and keeps going; the last
                // document's outcome then decides the exit code. Parse and I/O faults still
                // end the run.
                let prior = output_status(ctx);
                match 'try_14: {
                    match document(ctx, doc, try_fast) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    ctx.last_failed = false;
                    Ok(())
                } {
                    Ok(()) => {}
                    Err(Fault {
                        kind: FaultKind::Runtime,
                        msg,
                        path,
                    }) => {
                        ctx.ast.site.line = document_line(&mut lines, data, pos);
                        report_runtime(
                            ctx,
                            &Fault {
                                kind: FaultKind::Runtime,
                                msg,
                                path,
                            },
                            prior,
                        )?;
                    }
                    Err(other) => return Err(other),
                };
            }
            ReadFrame::NeedMore => {
                if was_idle {
                    pos_at = pos;
                    pos_line = c.fallback.line;
                    pos_col = c.fallback.col;
                }
                break;
            }
            ReadFrame::Eof => break,
            ReadFrame::TooLarge(at) => {
                return Err(parse_fault(&parse_at(
                    "invalid JSON",
                    data,
                    pos_at,
                    pos,
                    fed_before,
                    pos_line,
                    pos_col,
                    at,
                )));
            }
        }
    }
    if eof
        && !ctx.slurp
        && matches!(c.rows, ArrayPhase::Outside)
        && c.framer.is_idle()
        && !c.fallback.active
    {
        c.buf.clear();
        return Ok(());
    }
    // Every byte of the chunk is either framed or carried into the next chunk, so the position
    // the next chunk starts at is this chunk's end.
    let (line, col) = advance_pos(&data[pos_at as usize..data.len()], pos_line, pos_col);
    if eof && !matches!(c.rows, ArrayPhase::Outside) {
        return Err(parse_fault(&rt::text(&[
            &"Unfinished JSON term at EOF at line ",
            &line,
            &", column ",
            &(col - 1),
        ])));
    }
    if ctx.slurp {
        ctx.ast.site.line = line - 1;
    }
    c.line = line;
    c.col = col;
    c.buf.clear();
    Ok(())
}

/// jq counts bytes, including the trailing byte of a multibyte character.
/// Count newlines in bulk; on a single-line array never walk back to its start.
pub(crate) fn advance_pos(data: &[u8], line: u64, column: u64) -> (u64, u64) {
    let lines = count_nl_fast(data);
    if lines == 0 {
        return (line, column + data.len() as u64);
    }
    let mut start = data.len() as u64;
    while start > 0 && data[(start - 1) as usize] != b'\n' {
        start -= 1;
    }
    (line + lines, 1 + data.len() as u64 - start)
}

/// `label at line L, column C`: the location jq names beside a parse error. `at` is the framer's
/// offset in the stream, `base` (`stream_offset` before the feed) where the fed chunk began in
/// it, and `pos`/`line`/`column` place `data[from..]` inside the input.
pub(crate) fn parse_at(
    label: &str,
    data: &[u8],
    from: u64,
    pos: u64,
    base: u64,
    line: u64,
    column: u64,
    at: u64,
) -> Str {
    let delta: u64 = if at > base { at - base } else { 0 };
    let stop: u64 = if pos + delta < data.len() as u64 {
        pos + delta
    } else {
        data.len() as u64
    };
    let (ln, col) = advance_pos(&data[from as usize..stop as usize], line, column);
    rt::text(&[&label, &" at line ", &ln, &", column ", &col])
}

pub(crate) fn close_opt_fd(fd: Option<Fd>) {
    match fd {
        Some(handle) => {
            let _ = rt::sys::fs::close(handle);
        }
        None => {}
    }
}

pub(crate) fn stat_opt_fd(fd: Option<Fd>) -> Option<Stat> {
    match fd {
        Some(handle) => rt::sys::fs::stat_fd(handle).ok(),
        None => None,
    }
}

pub(crate) fn read_stream_chunk(fd: Option<Fd>, buf: &mut Bytes) -> Result<u64, IoError> {
    match fd {
        None => rt::sys::stdio::read_in(buf),
        Some(handle) => rt::sys::fs::read_some(handle, buf),
    }
}

/// Shared JSON chunk loop for stdin (`fd = None`, `flush_short = true`) and open files.
/// When `whole` is true, accumulates up to `hint_cap` bytes before pumping so `direct_at` runs in
/// one pass, pumping any buffered prefix before propagating a read error.
pub(crate) fn read_json_loop(
    fd: Option<Fd>,
    flush_short: bool,
    whole: bool,
    hint_cap: u64,
    probe_len: u64,
    probe_cap: u64,
    c: &mut Cursor,
    ctx: &mut Ctx,
) -> Result<(), rt::OneOf2<Fault, IoError>> {
    let mut buffer_whole: bool = whole;
    let mut cap: u64 = hint_cap;
    let mut pending_probe: u64 = probe_len;
    let out_tty: bool = flush_short && !ctx.slurp && rt::sys::stdio::is_tty(1);
    loop {
        let read_res: Result<u64, IoError> = match 'try_17: {
            Ok(Ok(match read_stream_chunk(fd, &mut c.buf) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(err) => Err(err.clone()),
        };
        let got: u64 = match read_res {
            Ok(value) => value,
            Err(err) => {
                if buffer_whole && !c.buf.is_empty() && bom_gate(c, false).map_err(rt::OneOf2::A)? {
                    pump(c, false, ctx).map_err(rt::OneOf2::A)?;
                }
                return Err(rt::OneOf2::B(err));
            }
        };
        if got == 0 {
            break;
        }
        if buffer_whole {
            if (c.buf.len() as u64) <= cap {
                continue;
            }
            buffer_whole = false;
        }
        if !bom_gate(c, false).map_err(rt::OneOf2::A)? {
            continue;
        }
        if pending_probe > 0 {
            let v = &c.buf[..];
            let at: u64 = skip_json_space(v, c.skip);
            if at < v.len() as u64 {
                let want_len: u64 = pending_probe;
                pending_probe = 0;
                if (v[at as usize] == b'{' || v[at as usize] == b'[')
                    && matches!(skip_val_iter(v, at, 0), None)
                {
                    let need: u64 = want_len + rt::sys::READ_SPARE;
                    if need > c.buf.capacity() as u64 {
                        {
                            let spare__ = need - c.buf.len() as u64;
                            bytes_reserve(&mut c.buf, spare__)
                        };
                    }
                    buffer_whole = true;
                    cap = probe_cap;
                    continue;
                }
            }
        }
        pump(c, false, ctx).map_err(rt::OneOf2::A)?;
        if flush_short && !ctx.slurp && (got < IN_CHUNK || out_tty) {
            flush(ctx).map_err(rt::OneOf2::A)?;
        }
    }
    if bom_gate(c, true).map_err(rt::OneOf2::A)? {
        pump(c, true, ctx).map_err(rt::OneOf2::A)?;
    };
    Ok(())
}

/// Reads standard input to its end, one chunk at a time.
pub(crate) fn read_stdin(c: &mut Cursor, ctx: &mut Ctx) -> Result<(), Fault> {
    let none: Option<Fd> = None;
    let _none_guard = Scoped::new(none, close_opt_fd);
    match read_json_loop(none, true, false, 0, 0, 0, c, ctx) {
        Ok(()) => {}
        Err(rt::OneOf2::B(IoError { kind, .. })) => return Err(io("<stdin>", &kind.message())),
        Err(e) => {
            return Err(match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(_) => unreachable!(),
            });
        }
    };
    Ok(())
}

/// Reads one file (or FIFO/pipe) to its end, one chunk at a time; the descriptor closes on
/// every path via `defer`.
pub(crate) const READ_WHOLE_HINT_MAX: u64 = 16_777_216;

pub(crate) const ADAPTIVE_WHOLE_MAX: u64 = 134_217_728;

pub(crate) fn read_file(path: &OsPath, c: &mut Cursor, ctx: &mut Ctx) -> Result<(), Fault> {
    read_file_with_caps(path, c, ctx, READ_WHOLE_HINT_MAX, ADAPTIVE_WHOLE_MAX)
}

/// Reads one file to EOF. For eligible direct plans on regular files with `stat_fd` size
/// `<= hint_cap`, allocates exact hinted capacity plus EOF headroom and buffers until EOF
/// (or `c.buf.len() > hint_cap` if the file grows) so `direct_at` runs in one pass without
/// `std.json.Framer` copying. Any valid buffered prefix is pumped before propagating a read error.
/// When `adaptive_cap > hint_cap`, eligible files up to `adaptive_cap` probe chunk one first.
pub(crate) fn read_file_with_caps(
    path: &OsPath,
    c: &mut Cursor,
    ctx: &mut Ctx,
    hint_cap: u64,
    adaptive_cap: u64,
) -> Result<(), Fault> {
    match 'try_18: {
        let opt_fd: Option<Fd> = Some(match rt::sys::fs::open_os(path, OpenHow::Read) {
            Ok(v) => v,
            Err(e) => break 'try_18 Err(rt::OneOf2::B(e)),
        });
        let _opt_fd_guard = Scoped::new(opt_fd, close_opt_fd);
        let mut buffer_whole: bool = false;
        let mut probe_len: u64 = 0;
        if !ctx.unbuffered && c.buf.is_empty() && !matches!(ctx.direct, DirectPlan::General) {
            let st_opt: Option<Stat> = stat_opt_fd(opt_fd);
            if let Some(st) = st_opt
                && matches!(st.kind, FileKind::File)
                && st.len > 0
            {
                if hint_cap > 0 && st.len <= hint_cap {
                    // Include READ_SPARE headroom so the confirming EOF read_some does not reallocate.
                    let need: u64 = st.len + rt::sys::READ_SPARE;
                    if need > c.buf.capacity() as u64 {
                        c.buf = Bytes::with_capacity(need as usize);
                    }
                    buffer_whole = true;
                } else if adaptive_cap > hint_cap
                    && st.len <= adaptive_cap
                    && matches!(
                        ctx.direct,
                        DirectPlan::Identity(_)
                            | DirectPlan::Array(_)
                            | DirectPlan::Document(_)
                            | DirectPlan::EditPath(_)
                    )
                    && matches!(
                        ctx.slurp_plan,
                        SlurpPlan::Hold | SlurpPlan::MapInto { .. } | SlurpPlan::MapCount { .. }
                    )
                {
                    // Single large document probe: after the first chunk, only buffer whole if doc 0 exceeds the chunk.
                    probe_len = st.len;
                }
            }
        }
        match read_json_loop(
            opt_fd,
            false,
            buffer_whole,
            hint_cap,
            probe_len,
            adaptive_cap,
            c,
            ctx,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_18 Err(e),
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(rt::OneOf2::B(IoError { kind, .. })) => {
            return Err(io(&path.display_safe(), &kind.message()));
        }
        Err(e) => {
            return Err(match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(_) => unreachable!(),
            });
        }
    };
    Ok(())
}

/// `-R`: each line of input is a string. A trailing newline does not make a final empty line,
/// a line split across chunks is joined before it is emitted, and invalid UTF-8 becomes U+FFFD.
pub(crate) fn take_line(rest: &mut Bytes, tail: &[u8]) -> Value {
    if rest.is_empty() {
        return Value::Str(jq_text(tail));
    }
    rt::push_bytes(rest, tail);
    let view = &*rest;
    let line: Str = jq_text(view);
    rest.clear();
    Value::Str(line)
}

/// Runs the query once on one raw line and writes every value it makes. A runtime error is
/// reported per line and the next line still runs, the same recovery JSON documents get.
pub(crate) fn deliver(ctx: &mut Ctx, v: Value) -> Result<(), Fault> {
    deliver_checked(ctx, v, false)
}

/// Committed `-e` exit-status state after the last input that finished without failing.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OutputStatus {
    Empty,
    Falsy,
    Truthy,
}

pub(crate) fn output_status(ctx: &Ctx) -> OutputStatus {
    if !ctx.produced {
        OutputStatus::Empty
    } else if ctx.last_truthy {
        OutputStatus::Truthy
    } else {
        OutputStatus::Falsy
    }
}

pub(crate) fn deliver_checked(ctx: &mut Ctx, v: Value, shallow: bool) -> Result<(), Fault> {
    let prior = output_status(ctx);
    if let Err(err) = 'try_19: {
        match run_value_checked(ctx, v, shallow) {
            Ok(v) => v,
            Err(e) => break 'try_19 Err(e),
        };
        ctx.last_failed = false;
        Ok(())
    } {
        if !matches!(err.kind, FaultKind::Runtime) {
            return Err(err.clone());
        }
        report_runtime(ctx, &err, prior)?;
    };
    Ok(())
}

pub(crate) fn report_runtime(ctx: &mut Ctx, err: &Fault, prior: OutputStatus) -> Result<(), Fault> {
    flush(ctx)?;
    let site = &ctx.ast.site;
    let at_own__;
    let at: &str = if site.name.is_empty() {
        "<unknown>"
    } else {
        at_own__ = rt::text(&[&site.name, &":", &site.line]);
        &*at_own__
    };
    let n = ctx.ast.error_values.len() as u64;
    let note: &str = if n == 0 || matches!(ctx.ast.error_values[(n - 1) as usize], Value::Str(_)) {
        ""
    } else {
        " (not a string)"
    };
    let end = rt::bytes::find_byte(err.msg.as_bytes(), 0, err.msg.len() as u64, 0);
    let text = &err.msg[..end as usize];
    rt::sys::stdio::eprintln(&rt::text(&[
        &"jq: error (at ",
        &at,
        &")",
        &note,
        &": ",
        &text,
    ]));
    clear_error_values(&mut ctx.ast);
    // Preserve `-e` status from the last completed input; partial output from this failing input
    // does not count, matching jq.
    ctx.produced = !matches!(prior, OutputStatus::Empty);
    ctx.last_truthy = matches!(prior, OutputStatus::Truthy);
    ctx.last_failed = true;
    Ok(())
}

/// Feeds one chunk of raw input: complete lines run now, and the unfinished tail waits in `rest`.
/// With `-s` the bytes collect in `whole` instead, the whole input becoming one string.
pub(crate) fn raw_chunk(
    ctx: &mut Ctx,
    data: &[u8],
    rest: &mut Bytes,
    whole: &mut Bytes,
) -> Result<(), Fault> {
    if ctx.slurp {
        ctx.ast.site.line += count_nl_fast(data);
        rt::push_bytes(whole, data);
        return Ok(());
    }
    let mut start: u64 = 0;
    let mut i: u64 = 0;
    while i < data.len() as u64 {
        if data[i as usize] == 10 {
            ctx.ast.site.line += 1;
            let line: Value = take_line(rest, &data[start as usize..i as usize]);
            deliver(ctx, line)?;
            start = i + 1;
        }
        i = i + 1;
    }
    if start < data.len() as u64 {
        rt::push_bytes(rest, &data[start as usize..data.len()]);
    };
    Ok(())
}

/// Ends raw input: the last unterminated line, or the whole text under `-s`.
pub(crate) fn raw_end(ctx: &mut Ctx, rest: &mut Bytes, whole: &Bytes) -> Result<(), Fault> {
    if ctx.slurp {
        let view = whole;
        deliver(ctx, Value::Str(jq_text(view)))?;
        return Ok(());
    }
    if !rest.is_empty() {
        let view = &*rest;
        deliver(ctx, Value::Str(jq_text(view)))?;
    };
    Ok(())
}

/// Shared raw-text (`-R`) chunk loop for stdin (`fd = None`) and open files.
pub(crate) fn raw_stream_loop(
    fd: Option<Fd>,
    ctx: &mut Ctx,
    rest: &mut Bytes,
    whole: &mut Bytes,
) -> Result<(), rt::OneOf2<Fault, IoError>> {
    // Raw text is never framed, so its buffer carries no depth bound.
    let mut c: Cursor = Cursor::new();
    loop {
        let got: u64 = read_stream_chunk(fd, &mut c.buf).map_err(rt::OneOf2::B)?;
        if got == 0 {
            break;
        }
        raw_chunk(ctx, &c.buf, rest, whole).map_err(rt::OneOf2::A)?;
        c.buf.clear();
    }
    Ok(())
}

/// Reads standard input as raw text (`-R`) into the run's line buffer `rest` and whole-text
/// buffer `whole`, one chunk at a time.
pub(crate) fn raw_stream_stdin(
    ctx: &mut Ctx,
    rest: &mut Bytes,
    whole: &mut Bytes,
) -> Result<(), Fault> {
    let none: Option<Fd> = None;
    let _none_guard = Scoped::new(none, close_opt_fd);
    match raw_stream_loop(none, ctx, rest, whole) {
        Ok(()) => {}
        Err(rt::OneOf2::B(IoError { kind, .. })) => return Err(io("<stdin>", &kind.message())),
        Err(e) => {
            return Err(match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(_) => unreachable!(),
            });
        }
    };
    Ok(())
}

/// Reads one file as raw text (`-R`) into `rest`/`whole`; the descriptor closes on every path.
pub(crate) fn raw_stream_file(
    path: &OsPath,
    ctx: &mut Ctx,
    rest: &mut Bytes,
    whole: &mut Bytes,
) -> Result<(), Fault> {
    match 'try_22: {
        let opt_fd: Option<Fd> = Some(match rt::sys::fs::open_os(path, OpenHow::Read) {
            Ok(v) => v,
            Err(e) => break 'try_22 Err(rt::OneOf2::B(e)),
        });
        let _opt_fd_guard = Scoped::new(opt_fd, close_opt_fd);
        match raw_stream_loop(opt_fd, ctx, rest, whole) {
            Ok(v) => v,
            Err(e) => break 'try_22 Err(e),
        }
        Ok(())
    } {
        Ok(()) => {}
        Err(rt::OneOf2::B(IoError { kind, .. })) => {
            return Err(io(&path.display_safe(), &kind.message()));
        }
        Err(e) => {
            return Err(match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(_) => unreachable!(),
            });
        }
    };
    Ok(())
}
