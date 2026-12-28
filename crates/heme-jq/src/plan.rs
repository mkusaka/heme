//! `apps/bjq/plan.blood`.
use crate::*;

/// A query that is nothing but field steps, `.a.b.c`: the shape a raw byte scanner can answer
/// without building a value tree.
#[derive(Debug)]
pub(crate) struct FastPath {
    pub keys: Vec<Str>,
}

/// The field chain `root` names, or `None` when the query does anything else. An optional step
/// is left to the general evaluator, which knows exactly which errors `?` swallows.
pub(crate) fn fast_path_of(ast: &Ast, root: NodeId) -> Option<FastPath> {
    let mut chain: Vec<NodeId> = Vec::new();
    let mut cur: NodeId = root;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Pipe { left, right } => {
                chain.push_grown(*right);
                cur = *left;
            }
            Node::Field { .. } => {
                chain.push_grown(cur);
                break;
            }
            Node::Identity => break,
            _ => return None,
        }
    }
    if chain.is_empty() {
        return None;
    }
    let mut keys: Vec<Str> = Vec::new();
    let mut i: u64 = chain.len() as u64;
    while i > 0 {
        i = i - 1;
        match &ast.nodes[chain[i as usize].raw as usize] {
            Node::Field { name, optional } => {
                if *optional {
                    return None;
                }
                keys.push_grown(rt::owned(&name));
            }
            _ => return None,
        }
    }
    Some(FastPath { keys })
}

/// How emitted values are formatted: JSON quotes with newline, raw strings with newline (`-r`),
/// or raw strings without a trailing newline (`-j`). Prevents the invalid join-without-raw pair.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EmitStyle {
    Json,
    Raw,
    Join,
}

/// Captured raw byte span inside the current input buffer for one referenced path slot.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub start: u64,
    pub end: u64,
}

pub(crate) const MAX_FAST_SLOTS: u64 = 64;

/// Only intern_path allocates slots. Each one has a bit in the walk's presence and plain masks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotId {
    pub(crate) raw: u8,
}

impl SlotId {
    #[inline]
    pub fn index(self) -> u64 {
        self.raw as u64
    }
}

impl SlotId {
    #[inline]
    pub fn bit(self) -> u64 {
        1u64 << self.index()
    }
}

/// At most MAX_FAST_SLOTS paths of MAX_FAST_DEPTH steps share the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrieId {
    pub(crate) raw: u16,
}

pub const TRIE_ROOT: TrieId = TrieId { raw: 0 };

#[derive(Clone, Copy, Debug)]
pub struct PredId {
    pub(crate) raw: u64,
}

/// Pure-scalar metadata for one key edge (no `str` inside, so hot trie lookup never copies a
/// string header). Keys of length 1..=8 pack little-endian into `key_u64` for a 1-instruction eq.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EdgeMeta {
    pub key_len: u64,
    pub key_u64: u64,
    pub slot: Option<SlotId>,
    pub child: Option<TrieId>,
    /// Bitmask of all descendant slots under `child`, cleared in one instruction on duplicate keys
    /// or `null` intermediates so last-key-wins stays exact for nested paths.
    pub sub_mask: u64,
}

/// One object level in the compiled path trie: edges `lo..hi` plus length and first-byte bitmasks
/// for two-instruction rejection of unreferenced keys.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrieNode {
    pub lo: u64,
    pub hi: u64,
    pub len_mask: u64,
    pub first_mask: u64,
    pub has_long: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug)]
pub(crate) struct NumLit {
    pub text: Str,
    pub fval: f64,
    pub is_int: bool,
    pub has_i64: bool,
    pub exact_f64: bool,
    pub ival: i64,
    pub digit_count: u64,
}

#[derive(Clone, Debug)]
pub(crate) enum Lit {
    Null,
    Bool(bool),
    Num(NumLit),
    Str(Str),
}

#[derive(Clone, Debug)]
pub(crate) enum PredNode {
    Cmp { slot: SlotId, op: CmpOp, rhs: Lit },
    Truthy(SlotId),
    Not(PredId),
    And { left: PredId, right: PredId },
    Or { left: PredId, right: PredId },
}

#[derive(Clone, Debug)]
pub(crate) enum AltTail {
    Slot(SlotId),
    Const(Str),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AltMode {
    Value,
    TypeName,
}

#[derive(Clone, Debug)]
pub(crate) enum FieldSrc {
    Slot(SlotId),
    Const(Str),
    RootLen,
    Arith(ArithSpec),
    Cmp {
        slot: SlotId,
        op: CmpOp,
        rhs: Lit,
    },
    Alt {
        slots: Vec<SlotId>,
        tail: AltTail,
        mode: AltMode,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ProjField {
    pub prefix: Str,
    pub src: FieldSrc,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TemplateMode {
    Interp,
    Csv,
    Tsv,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FieldOp {
    TypeOf,
    AsciiDown,
    AsciiUp,
    ToJson,
    Length,
}

#[derive(Clone, Debug)]
pub(crate) struct ArithSpec {
    pub slot: SlotId,
    pub op: BinOp,
    pub rhs: f64,
    pub rint: i64,
    pub is_int: bool,
    pub flipped: bool,
    pub null_rhs: Str,
}

#[derive(Clone, Debug)]
pub(crate) enum EmitKind {
    SingleField(SlotId),
    WholeObject,
    Construct {
        fields: Vec<ProjField>,
        suffix: Str,
        proj_mask: u64,
    },
    Template {
        mode: TemplateMode,
        fields: Vec<ProjField>,
        suffix: Str,
        proj_mask: u64,
    },
    Pair {
        op: BinOp,
        left: SlotId,
        right: SlotId,
    },
    FieldOp {
        slot: SlotId,
        op: FieldOp,
    },
    FieldArith(ArithSpec),
}

/// Whether `skip_val` tracks compact raw cleanliness (for `select(pred)` raw memcpy in `-c`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum CleanTrack {
    Ignore,
    DupOnly,
    Track,
}

/// Compiled zero-DOM streaming plan covering `.a.b`, `select(pred)`, `{k1, k2: .a.b}`,
/// `select(pred) | {k1, k2: .a.b}`, and `select(pred) | .a.b`.
#[derive(Clone, Debug)]
pub(crate) struct FastPlan {
    pub nodes: Vec<TrieNode>,
    pub edge_meta: Vec<EdgeMeta>,
    pub edge_keys: Vec<Str>,
    pub slot_count: u64,
    pub preds: Vec<PredNode>,
    pub pred_root: Option<PredId>,
    pub emit: EmitKind,
    pub clean_track: CleanTrack,
}

/// Outcome of trying `FastPlan` on one JSON object opening at `at` inside `data`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum StepOutcome {
    Emitted { end: u64, truthy: bool },
    Skipped(u64),
    Fallback,
}

/// The builder keeps each edge together until the final pass groups edges by parent
/// and splits the cold key strings from the hot metadata.
#[derive(Debug)]
pub(crate) struct BuildEdge {
    pub(crate) parent: TrieId,
    pub(crate) key: Str,
    pub(crate) meta: EdgeMeta,
}

#[derive(Debug)]
pub(crate) struct PlanBuilder {
    pub(crate) edges: Vec<BuildEdge>,
    pub(crate) node_count: u64,
    pub(crate) slot_count: u64,
}

pub(crate) fn new_builder() -> PlanBuilder {
    PlanBuilder {
        edges: Vec::new(),
        node_count: 1,
        slot_count: 0,
    }
}

pub(crate) fn intern_edge(b: &mut PlanBuilder, parent: TrieId, key: &str) -> u64 {
    for i in 0..b.edges.len() as u64 {
        if b.edges[i as usize].parent == parent && b.edges[i as usize].key == *key {
            return i;
        }
    }
    let idx = b.edges.len() as u64;
    let meta = EdgeMeta {
        key_len: key.len() as u64,
        key_u64: pack_str_u64(key),
        slot: None,
        child: None,
        sub_mask: 0,
    };
    b.edges.push_grown(BuildEdge {
        parent,
        key: rt::owned(&key),
        meta,
    });
    idx
}

pub(crate) fn intern_path(b: &mut PlanBuilder, keys: &Vec<Str>) -> Option<SlotId> {
    if keys.is_empty() || keys.len() as u64 > MAX_FAST_DEPTH {
        return None;
    }
    let mut trail: Vec<u64> = Vec::new();
    let mut cur = TRIE_ROOT;
    for k in 0..keys.len() as u64 - 1 {
        let ei = intern_edge(b, cur, &keys[k as usize]);
        trail.push_grown(ei);
        if let Some(child) = b.edges[ei as usize].meta.child {
            cur = child;
        } else {
            cur = TrieId {
                raw: b.node_count as u16,
            };
            b.node_count += 1;
            b.edges[ei as usize].meta.child = Some(cur);
        }
    }
    let last = intern_edge(b, cur, &keys[keys.len() - 1]);
    if let Some(existing) = b.edges[last as usize].meta.slot {
        return Some(existing);
    }
    if b.slot_count >= MAX_FAST_SLOTS {
        return None;
    }
    let slot = SlotId {
        raw: b.slot_count as u8,
    };
    b.slot_count += 1;
    b.edges[last as usize].meta.slot = Some(slot);
    let bit = slot.bit();
    for &ei in trail.iter() {
        b.edges[ei as usize].meta.sub_mask |= bit;
    }
    Some(slot)
}

pub(crate) fn pack_str_u64(s: &str) -> u64 {
    if s.is_empty() || s.len() > 8 {
        return 0;
    }
    let mut w: u64 = 0;
    for i in 0..s.len() as u64 {
        w = w | ((s.as_bytes()[i as usize] as u64) << (i << 3u64));
    }
    w
}

pub(crate) fn is_exact_clinger_dec(text: &str) -> bool {
    let mut p: u64 = if !text.is_empty() && text.as_bytes()[0] == b'-' {
        1
    } else {
        0
    };
    if p >= text.len() as u64 {
        return false;
    }
    let mut sig: u64 = 0;
    let mut frac: u64 = 0;
    let mut seen_dot: bool = false;
    while p < text.len() as u64 {
        let c: u8 = text.as_bytes()[p as usize];
        if c == b'.' {
            if seen_dot {
                return false;
            }
            seen_dot = true;
        } else if is_digit(c) {
            if sig > 0 || c != b'0' {
                sig += 1;
                if sig > 15 {
                    return false;
                }
            }
            if seen_dot {
                frac += 1;
                if frac > 15 {
                    return false;
                }
            }
        } else {
            return false;
        }
        p += 1;
    }
    true
}

pub(crate) fn build_num_lit(raw_text: &str) -> Option<NumLit> {
    if !raw_text.is_empty() && raw_text.as_bytes()[0] == b'+' {
        return None;
    }
    let text = raw_text;
    let fval: f64 = match rt::num::parse_f64(text) {
        Ok(v) => v,
        Err(Malformed { .. }) => return None,
    };
    let inf: f64 = 1.0 / 0.0;
    if fval.is_nan() || fval == inf || fval == -inf {
        return None;
    }
    if is_plain_int(text) {
        let canon: Str = canonical_int(text).clone();
        let neg: bool = !canon.is_empty() && canon.as_bytes()[0] == b'-';
        let dstart: u64 = if neg { 1 } else { 0 };
        let dcount: u64 = canon.len() as u64 - dstart;
        let exact_f64: bool = dcount <= 15;
        if dcount <= 18 {
            let mut acc: u64 = 0;
            for i in dstart..canon.len() as u64 {
                acc = acc * 10 + (canon.as_bytes()[i as usize] - 48) as u64;
            }
            let ival: i64 = if neg { 0 - acc as i64 } else { acc as i64 };
            return Some(NumLit {
                text: canon,
                fval,
                is_int: true,
                has_i64: true,
                exact_f64,
                ival,
                digit_count: dcount,
            });
        }
        return Some(NumLit {
            text: canon,
            fval,
            is_int: true,
            has_i64: false,
            exact_f64: false,
            ival: 0,
            digit_count: dcount,
        });
    }
    let exact_f64: bool = is_exact_clinger_dec(text);
    Some(NumLit {
        text: rt::owned(&text),
        fval,
        is_int: false,
        has_i64: false,
        exact_f64,
        ival: 0,
        digit_count: text.len() as u64,
    })
}

pub(crate) fn value_to_lit(v: &Value) -> Option<Lit> {
    match v {
        Value::Null => Some(Lit::Null),
        Value::Bool(value) => Some(Lit::Bool(*value)),
        Value::Number(value) => match build_num_lit(&value.text) {
            Some(nl) => Some(Lit::Num(nl)),
            None => None,
        },
        Value::Str(value) => Some(Lit::Str(rt::owned(&value))),
        _ => None,
    }
}

pub(crate) fn is_unsigned_short_num(text: &str) -> bool {
    if text.is_empty() || text.len() > 15 || !is_digit(text.as_bytes()[0]) {
        return false;
    }
    for i in 0..text.len() as u64 {
        let c: u8 = text.as_bytes()[i as usize];
        if c == 101 || c == 69 {
            return false;
        }
    }
    true
}

pub(crate) fn lit_of_node(ast: &Ast, id: NodeId) -> Option<Lit> {
    match &ast.nodes[id.raw as usize] {
        Node::Literal(value) => value_to_lit(value),
        Node::Var(index) => value_to_lit(&ast.vars[*index as usize].value),
        Node::Negate(operand) => match &ast.nodes[operand.raw as usize] {
            Node::Literal(value) => match value {
                Value::Number(n) => {
                    if !is_unsigned_short_num(&n.text) {
                        return None;
                    }
                    let text = if number_text_is_zero(&n.text) {
                        n.text.clone()
                    } else {
                        rt::str_concat("-", &n.text)
                    };
                    match build_num_lit(&text) {
                        Some(nl) => Some(Lit::Num(nl)),
                        None => None,
                    }
                }
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn cmp_op_of(op: BinOp) -> Option<CmpOp> {
    match op {
        BinOp::Eq => Some(CmpOp::Eq),
        BinOp::Ne => Some(CmpOp::Ne),
        BinOp::Lt => Some(CmpOp::Lt),
        BinOp::Le => Some(CmpOp::Le),
        BinOp::Gt => Some(CmpOp::Gt),
        BinOp::Ge => Some(CmpOp::Ge),
        _ => None,
    }
}

pub(crate) fn flip_cmp(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Eq => CmpOp::Eq,
        CmpOp::Ne => CmpOp::Ne,
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
    }
}

pub(crate) fn push_pred(preds: &mut Vec<PredNode>, node: PredNode) -> PredId {
    let id = PredId {
        raw: preds.len() as u64,
    };
    preds.push_grown(node);
    id
}

pub(crate) fn compile_cmp_parts(
    ast: &Ast,
    path_node: NodeId,
    lit_node: NodeId,
    op: CmpOp,
    b: &mut PlanBuilder,
) -> Option<(SlotId, CmpOp, Lit)> {
    let fp = fast_path_of(ast, path_node)?;
    let rhs = lit_of_node(ast, lit_node)?;
    let slot = intern_path(b, &fp.keys)?;
    Some((slot, op, rhs))
}

pub(crate) fn compile_cmp_pair(
    ast: &Ast,
    path_node: NodeId,
    lit_node: NodeId,
    op: CmpOp,
    b: &mut PlanBuilder,
    preds: &mut Vec<PredNode>,
) -> Option<PredId> {
    let (slot, cop, rhs) = compile_cmp_parts(ast, path_node, lit_node, op, b)?;
    Some(push_pred(preds, PredNode::Cmp { slot, op: cop, rhs }))
}

pub(crate) const MAX_PRED_DEPTH: u64 = 128;

pub(crate) fn compile_pred(
    ast: &Ast,
    id: NodeId,
    depth: u64,
    b: &mut PlanBuilder,
    preds: &mut Vec<PredNode>,
) -> Option<PredId> {
    if depth >= MAX_PRED_DEPTH {
        return None;
    }
    match &ast.nodes[id.raw as usize] {
        Node::Binary { op, left, right } => {
            if matches!(*op, BinOp::And | BinOp::Or) {
                let l = compile_pred(ast, *left, depth + 1, b, preds)?;
                let r = compile_pred(ast, *right, depth + 1, b, preds)?;
                let node: PredNode = if matches!(*op, BinOp::And) {
                    PredNode::And { left: l, right: r }
                } else {
                    PredNode::Or { left: l, right: r }
                };
                return Some(push_pred(preds, node));
            }
            let cop = cmp_op_of(*op)?;
            match compile_cmp_pair(ast, *left, *right, cop, b, preds) {
                Some(pred) => Some(pred),
                None => compile_cmp_pair(ast, *right, *left, flip_cmp(cop), b, preds),
            }
        }
        Node::Pipe { .. } | Node::Field { .. } => {
            if let Node::Pipe { left, right } = &ast.nodes[id.raw as usize]
                && matches!(
                    ast.nodes[right.raw as usize],
                    Node::Call {
                        op: Builtin::Not,
                        arg: None
                    }
                )
            {
                let inner = compile_pred(ast, *left, depth + 1, b, preds)?;
                return Some(push_pred(preds, PredNode::Not(inner)));
            }
            let fp = fast_path_of(ast, id)?;
            let slot = intern_path(b, &fp.keys)?;
            Some(push_pred(preds, PredNode::Truthy(slot)))
        }
        _ => None,
    }
}

pub(crate) fn scalar_const_json(ast: &Ast, id: NodeId, fmt: Format) -> Option<Str> {
    let v: Value = match &ast.nodes[id.raw as usize] {
        Node::Literal(value) => value.clone(),
        Node::Var(index) => ast.vars[*index as usize].value.clone(),
        _ => return None,
    };
    if matches!(v, Value::List(_)) || matches!(v, Value::Object(_)) {
        return None;
    }
    let mut tmp: Bytes = Bytes::with_capacity(32);
    render(&v, fmt, 1, &mut tmp);
    match 'try_10: {
        Ok(Some(match bytes_to_str(&tmp) {
            Ok(v) => v,
            Err(e) => break 'try_10 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    }
}

pub(crate) fn const_type_json(ast: &Ast, id: NodeId) -> Option<(bool, Str)> {
    match &ast.nodes[id.raw as usize] {
        Node::Literal(value) => Some((truthy(value), rt::text(&[&"\"", &type_name(value), &"\""]))),
        Node::Var(index) => {
            let v = &ast.vars[*index as usize].value;
            Some((truthy(v), rt::text(&[&"\"", &type_name(v), &"\""])))
        }
        _ => None,
    }
}

pub(crate) fn compile_alt_src(
    ast: &Ast,
    root: NodeId,
    mode: AltMode,
    fmt: Format,
    b: &mut PlanBuilder,
) -> Option<FieldSrc> {
    let mut stack: Vec<NodeId> = vec![root];
    let mut arms: Vec<NodeId> = Vec::new();
    while !stack.is_empty() {
        if arms.len() as u64 + stack.len() as u64 > MAX_PRED_DEPTH {
            return None;
        }
        let cur = stack.pop().expect("pop of an empty buffer");
        if let Node::Binary {
            op: BinOp::Alt,
            left,
            right,
        } = &ast.nodes[cur.raw as usize]
        {
            stack.push_grown(*right);
            stack.push_grown(*left);
        } else {
            arms.push_grown(cur);
        }
    }
    if arms.is_empty() {
        return None;
    }
    let mut slots: Vec<SlotId> = Vec::new();
    let last = arms.len() as u64 - 1;
    for i in 0..arms.len() as u64 {
        let arm = arms[i as usize];
        if let Some(fp) = fast_path_of(ast, arm) {
            let slot = intern_path(b, &fp.keys)?;
            if i == last {
                return Some(FieldSrc::Alt {
                    slots,
                    tail: AltTail::Slot(slot),
                    mode,
                });
            }
            slots.push_grown(slot);
            continue;
        }
        let (is_true, tjson) = const_type_json(ast, arm)?;
        if i == last || is_true {
            let raw = match mode {
                AltMode::TypeName => tjson,
                AltMode::Value => scalar_const_json(ast, arm, fmt)?,
            };
            if slots.is_empty() {
                return Some(FieldSrc::Const(raw));
            }
            return Some(FieldSrc::Alt {
                slots,
                tail: AltTail::Const(raw),
                mode,
            });
        }
    }
    None
}

pub(crate) fn compile_field_cmp(
    ast: &Ast,
    path_node: NodeId,
    lit_node: NodeId,
    op: CmpOp,
    b: &mut PlanBuilder,
) -> Option<FieldSrc> {
    let (slot, cop, rhs) = compile_cmp_parts(ast, path_node, lit_node, op, b)?;
    Some(FieldSrc::Cmp { slot, op: cop, rhs })
}

pub(crate) fn compile_field_src(
    ast: &Ast,
    vnode: NodeId,
    fmt: Format,
    root_len_slot: Option<u64>,
    proj_mask: &mut u64,
    b: &mut PlanBuilder,
) -> Option<FieldSrc> {
    if let Some(fp) = fast_path_of(ast, vnode) {
        let slot = intern_path(b, &fp.keys)?;
        *proj_mask |= slot.bit();
        return Some(FieldSrc::Slot(slot));
    }
    if let Some(rslot) = root_len_slot
        && let Node::Pipe { left, right } = &ast.nodes[vnode.raw as usize]
        && is_env_var_at(ast, *left, 0, rslot)
        && is_length_call(ast, *right)
    {
        return Some(FieldSrc::RootLen);
    }
    match &ast.nodes[vnode.raw as usize] {
        Node::Binary { op, left, right } => {
            if matches!(*op, BinOp::Alt) {
                return compile_alt_src(ast, vnode, AltMode::Value, fmt, b);
            }
            if matches!(*op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Mod) {
                let spec = match compile_arith_spec(ast, *left, *right, *op, false, b) {
                    Some(s) => s,
                    None => compile_arith_spec(ast, *right, *left, *op, true, b)?,
                };
                return Some(FieldSrc::Arith(spec));
            }
            let cop = cmp_op_of(*op)?;
            match compile_field_cmp(ast, *left, *right, cop, b) {
                Some(src) => Some(src),
                None => compile_field_cmp(ast, *right, *left, flip_cmp(cop), b),
            }
        }
        Node::Pipe { left, right }
            if matches!(
                ast.nodes[right.raw as usize],
                Node::Call {
                    op: Builtin::Type,
                    arg: None
                }
            ) =>
        {
            compile_alt_src(ast, *left, AltMode::TypeName, fmt, b)
        }
        _ => Some(FieldSrc::Const(scalar_const_json(ast, vnode, fmt)?)),
    }
}

/// Whether emitting a matched `FastPlan` row can raise a runtime fault even after `walk_trie`
/// validated every referenced object path. Count-only paths must skip such plans.
pub(crate) fn emit_may_fault(emit: &EmitKind) -> bool {
    match emit {
        EmitKind::Pair { .. } | EmitKind::Template { .. } | EmitKind::FieldArith(_) => true,
        EmitKind::FieldOp {
            op: FieldOp::AsciiDown | FieldOp::AsciiUp | FieldOp::Length,
            ..
        } => true,
        EmitKind::Construct { fields, .. } => {
            for f in fields.iter() {
                if matches!(f.src, FieldSrc::Arith(_)) {
                    return true;
                }
            }
            false
        }
        EmitKind::SingleField(_) | EmitKind::WholeObject | EmitKind::FieldOp { .. } => false,
    }
}

#[derive(Debug)]
pub(crate) struct RawProj {
    pub name: Str,
    pub src: FieldSrc,
}

pub(crate) fn is_env_var_at(ast: &Ast, id: NodeId, levels: u64, slot: u64) -> bool {
    matches!(&ast.nodes[id.raw as usize], Node::EnvVar { levels: l, slot: s } if *l == levels && *s == slot)
}

pub(crate) fn compile_object_emit(
    ast: &Ast,
    entries: &Vec<Entry>,
    fmt: Format,
    style: EmitStyle,
    root_len_slot: Option<u64>,
    b: &mut PlanBuilder,
) -> Option<EmitKind> {
    let join: bool = matches!(style, EmitStyle::Join);
    if entries.is_empty() {
        let suffix: &str = if join { "{}" } else { "{}\n" };
        return Some(EmitKind::Construct {
            fields: Vec::new(),
            suffix: rt::owned(&suffix),
            proj_mask: 0,
        });
    }
    let mut raw: Vec<RawProj> = Vec::with_capacity(entries.len());
    let mut proj_mask: u64 = 0;
    for i in 0..entries.len() as u64 {
        let e = &entries[i as usize];
        let name: Str = match &e.key {
            Key::Name(text) => rt::owned(&text),
            Key::Expr(..) => return None,
        };
        for prev in 0..raw.len() as u64 {
            if raw[prev as usize].name == name {
                return None;
            }
        }
        let src = compile_field_src(ast, e.value, fmt, root_len_slot, &mut proj_mask, b)?;
        raw.push_grown(RawProj { name, src });
    }
    let mut order: Vec<u64> = natural_order(raw.len() as u64);
    if fmt.sorted {
        rt::sure(rt::vec_::sort_by(
            &mut order,
            |&x, &y| -> Result<_, std::convert::Infallible> {
                Ok(rt::text::cmp(&raw[x as usize].name, &raw[y as usize].name))
            },
        ));
    }
    let mut fields: Vec<ProjField> = Vec::with_capacity(raw.len());
    for i in 0..order.len() as u64 {
        let rp = &raw[order[i as usize] as usize];
        let mut pbuf: Bytes = Bytes::with_capacity(rp.name.len() + 10);
        rt::push_byte(&mut pbuf, if i == 0 { 123 } else { 44 });
        if !fmt.compact {
            rt::push_byte(&mut pbuf, 10);
            push_indent(&mut pbuf, 1, fmt);
        }
        push_json_str(&mut pbuf, &rp.name);
        rt::push_byte(&mut pbuf, 58);
        if !fmt.compact {
            rt::push_byte(&mut pbuf, 32);
        }
        let prefix: Str = match bytes_to_str(&pbuf) {
            Ok(v) => v,
            Err(Malformed { .. }) => return None,
        };
        fields.push_grown(ProjField {
            prefix,
            src: rp.src.clone(),
        });
    }
    let suffix: &str = if fmt.compact {
        &(if join { "}" } else { "}\n" })
    } else {
        &(if join { "\n}" } else { "\n}\n" })
    };
    Some(EmitKind::Construct {
        fields,
        suffix: rt::owned(&suffix),
        proj_mask,
    })
}

pub(crate) fn compile_array_emit(
    ast: &Ast,
    root_opt: Option<NodeId>,
    fmt: Format,
    style: EmitStyle,
    b: &mut PlanBuilder,
) -> Option<EmitKind> {
    if !fmt.compact {
        return None;
    }
    let nl: &str = if matches!(style, EmitStyle::Join) {
        ""
    } else {
        "\n"
    };
    let Some(root) = root_opt else {
        return Some(EmitKind::Construct {
            fields: Vec::new(),
            suffix: rt::str_concat("[]", nl),
            proj_mask: 0,
        });
    };
    let mut stack: Vec<NodeId> = vec![root];
    let mut fields: Vec<ProjField> = Vec::new();
    let mut proj_mask: u64 = 0;
    while !stack.is_empty() {
        let cur: NodeId = stack.pop().expect("pop of an empty buffer");
        if let Node::Comma { left, right } = &ast.nodes[cur.raw as usize] {
            stack.push_grown(*right);
            stack.push_grown(*left);
            continue;
        }
        let src = compile_field_src(ast, cur, fmt, None, &mut proj_mask, b)?;
        fields.push_grown(ProjField {
            prefix: if fields.is_empty() {
                Str::lit("[")
            } else {
                Str::lit(",")
            },
            src,
        });
    }
    Some(EmitKind::Construct {
        fields,
        suffix: rt::str_concat("]", nl),
        proj_mask,
    })
}

pub(crate) fn compile_template_emit(
    ast: &Ast,
    root_opt: Option<NodeId>,
    mode: TemplateMode,
    style: EmitStyle,
    b: &mut PlanBuilder,
) -> Option<EmitKind> {
    let is_interp: bool = matches!(mode, TemplateMode::Interp);
    let nl: &str = if matches!(style, EmitStyle::Join) {
        ""
    } else {
        "\n"
    };
    let Some(root) = root_opt else {
        return Some(EmitKind::Template {
            mode,
            fields: Vec::new(),
            suffix: rt::owned(&nl),
            proj_mask: 0,
        });
    };
    let mut stack: Vec<NodeId> = vec![root];
    let mut fields: Vec<ProjField> = Vec::new();
    let mut pending: Str = Str::new();
    let mut proj_mask: u64 = 0;
    while !stack.is_empty() {
        let cur: NodeId = stack.pop().expect("pop of an empty buffer");
        if !is_interp {
            if let Node::Comma { left, right } = &ast.nodes[cur.raw as usize] {
                stack.push_grown(*right);
                stack.push_grown(*left);
                continue;
            }
            let slot = intern_path(b, &fast_path_of(ast, cur)?.keys)?;
            proj_mask |= slot.bit();
            fields.push_grown(ProjField {
                prefix: Str::new(),
                src: FieldSrc::Slot(slot),
            });
        } else {
            match &ast.nodes[cur.raw as usize] {
                Node::Binary {
                    op: BinOp::Add,
                    left,
                    right,
                } => {
                    stack.push_grown(*right);
                    stack.push_grown(*left);
                }
                Node::Literal(Value::Str(value)) => {
                    pending = rt::str_concat(&pending, value);
                }
                Node::Pipe { left, right }
                    if matches!(
                        ast.nodes[right.raw as usize],
                        Node::Call {
                            op: Builtin::Tostring,
                            arg: None
                        }
                    ) =>
                {
                    let slot = intern_path(b, &fast_path_of(ast, *left)?.keys)?;
                    proj_mask |= slot.bit();
                    fields.push_grown(ProjField {
                        prefix: pending,
                        src: FieldSrc::Slot(slot),
                    });
                    pending = Str::new();
                }
                _ => return None,
            }
        }
    }
    if is_interp && fields.is_empty() {
        return None;
    }
    Some(EmitKind::Template {
        mode,
        fields,
        suffix: rt::str_concat(&pending, nl),
        proj_mask,
    })
}

pub(crate) fn format_row_mode(ast: &Ast, id: NodeId) -> Option<TemplateMode> {
    let Node::Call {
        op: Builtin::Format,
        arg: Some(a),
    } = &ast.nodes[id.raw as usize]
    else {
        return None;
    };
    let Node::Literal(Value::Str(value)) = &ast.nodes[a.raw as usize] else {
        return None;
    };
    if value == "csv" {
        Some(TemplateMode::Csv)
    } else if value == "tsv" {
        Some(TemplateMode::Tsv)
    } else {
        None
    }
}

/// Compiles `root` into a single-pass `FastPlan`, or `None` when the general evaluator is needed.
pub(crate) fn fast_plan_of(
    ast: &Ast,
    root: NodeId,
    fmt: Format,
    style: EmitStyle,
) -> Option<FastPlan> {
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    fast_plan_of_rev_mode(ast, &rev, fmt, style, None, true)
}

pub(crate) fn fast_plan_of_rev(
    ast: &Ast,
    rev: &[NodeId],
    fmt: Format,
    style: EmitStyle,
    root_len_slot: Option<u64>,
) -> Option<FastPlan> {
    fast_plan_of_rev_mode(ast, rev, fmt, style, root_len_slot, false)
}

pub(crate) fn fast_plan_of_rev_mode(
    ast: &Ast,
    rev: &[NodeId],
    fmt: Format,
    style: EmitStyle,
    root_len_slot: Option<u64>,
    allow_pair: bool,
) -> Option<FastPlan> {
    if rev.is_empty() {
        return None;
    }
    let mut steps: Vec<NodeId> = Vec::with_capacity(rev.len());
    for k in 0..rev.len() as u64 {
        steps.push_grown(rev[(rev.len() as u64 - 1 - k) as usize]);
    }
    let mut b: PlanBuilder = new_builder();
    let mut preds: Vec<PredNode> = Vec::new();
    let mut pred_root: Option<PredId> = None;
    let mut i: u64 = 0;
    while i < steps.len() as u64 {
        let is_select: bool = match &ast.nodes[steps[i as usize].raw as usize] {
            Node::Call {
                op: Builtin::Select,
                arg,
            } => {
                let Some(arg_id) = *arg else {
                    return None;
                };
                let p = compile_pred(ast, arg_id, 0, &mut b, &mut preds)?;
                pred_root = match pred_root {
                    None => Some(p),
                    Some(prev) => Some(push_pred(
                        &mut preds,
                        PredNode::And {
                            left: prev,
                            right: p,
                        },
                    )),
                };
                true
            }
            _ => false,
        };
        if !is_select {
            break;
        }
        i = i + 1;
    }
    let mut clean_track: CleanTrack = CleanTrack::Ignore;
    let emit: EmitKind = if i == steps.len() as u64 {
        if fmt.compact && !fmt.sorted {
            clean_track = CleanTrack::Track;
        }
        EmitKind::WholeObject
    } else if i + 1 == steps.len() as u64
        && matches!(ast.nodes[steps[i as usize].raw as usize], Node::Object(_))
    {
        match &ast.nodes[steps[i as usize].raw as usize] {
            Node::Object(entries) => {
                match compile_object_emit(ast, entries, fmt, style, root_len_slot, &mut b) {
                    Some(value) => value,
                    None => return None,
                }
            }
            _ => return None,
        }
    } else if !matches!(style, EmitStyle::Json)
        && i + 2 == steps.len() as u64
        && let Node::Array(body) = &ast.nodes[steps[i as usize].raw as usize]
        && let Some(mode) = format_row_mode(ast, steps[(i + 1) as usize])
    {
        compile_template_emit(ast, *body, mode, style, &mut b)?
    } else if i + 1 == steps.len() as u64
        && let Node::Array(body) = &ast.nodes[steps[i as usize].raw as usize]
    {
        compile_array_emit(ast, *body, fmt, style, &mut b)?
    } else if !matches!(style, EmitStyle::Json)
        && i + 1 == steps.len() as u64
        && matches!(
            ast.nodes[steps[i as usize].raw as usize],
            Node::Binary { op: BinOp::Add, .. }
        )
        && let Some(tmpl) = compile_template_emit(
            ast,
            Some(steps[i as usize]),
            TemplateMode::Interp,
            style,
            &mut b,
        )
    {
        tmpl
    } else if allow_pair
        && i + 1 == steps.len() as u64
        && let Node::Binary {
            op: BinOp::Mul | BinOp::Add | BinOp::Sub,
            left,
            right,
        } = &ast.nodes[steps[i as usize].raw as usize]
    {
        let op = match &ast.nodes[steps[i as usize].raw as usize] {
            Node::Binary { op, .. } => *op,
            _ => return None,
        };
        match (fast_path_of(ast, *left), fast_path_of(ast, *right)) {
            (Some(lf), Some(rf)) => EmitKind::Pair {
                op,
                left: intern_path(&mut b, &lf.keys)?,
                right: intern_path(&mut b, &rf.keys)?,
            },
            _ => match compile_field_arith(ast, *left, *right, op, false, &mut b) {
                Some(e) => e,
                None => compile_field_arith(ast, *right, *left, op, true, &mut b)?,
            },
        }
    } else {
        let fop: Option<FieldOp> = if i + 1 < steps.len() as u64 {
            match ast.nodes[steps[steps.len() - 1].raw as usize] {
                Node::Call {
                    op: Builtin::Type,
                    arg: None,
                } => Some(FieldOp::TypeOf),
                Node::Call {
                    op: Builtin::AsciiDowncase,
                    arg: None,
                } => Some(FieldOp::AsciiDown),
                Node::Call {
                    op: Builtin::AsciiUpcase,
                    arg: None,
                } => Some(FieldOp::AsciiUp),
                Node::Call {
                    op: Builtin::Tojson,
                    arg: None,
                } => Some(FieldOp::ToJson),
                Node::Call {
                    op: Builtin::Length,
                    arg: None,
                } => Some(FieldOp::Length),
                _ => None,
            }
        } else {
            None
        };
        let end_i: u64 = if matches!(fop, Some(_)) {
            steps.len() as u64 - 1
        } else {
            steps.len() as u64
        };
        let mut keys: Vec<Str> = Vec::new();
        while i < end_i {
            match &ast.nodes[steps[i as usize].raw as usize] {
                Node::Field { name, optional } => {
                    if *optional {
                        return None;
                    }
                    keys.push_grown(rt::owned(&name));
                }
                _ => return None,
            }
            i = i + 1;
        }
        let slot = intern_path(&mut b, &keys)?;
        match fop {
            Some(op) => EmitKind::FieldOp { slot, op },
            None => EmitKind::SingleField(slot),
        }
    };
    let mut nodes: Vec<TrieNode> = Vec::with_capacity(b.node_count as usize);
    let mut edge_meta: Vec<EdgeMeta> = Vec::with_capacity(b.edges.len());
    let mut edge_keys: Vec<Str> = Vec::with_capacity(b.edges.len());
    for ni in 0..b.node_count {
        let lo: u64 = edge_meta.len() as u64;
        let mut len_mask: u64 = 0;
        let mut first_mask: u64 = 0;
        let mut has_long: bool = false;
        for edge in b.edges.iter() {
            if edge.parent.raw as u64 != ni {
                continue;
            }
            let klen = edge.meta.key_len;
            let b0: u8 = if klen > 0 { edge.key.as_bytes()[0] } else { 0 };
            if klen < 64 {
                len_mask |= 1u64 << klen;
            } else {
                has_long = true;
            }
            first_mask |= 1u64 << (b0 & 63) as u64;
            edge_meta.push_grown(edge.meta);
            edge_keys.push_grown(edge.key.clone());
        }
        nodes.push_grown(TrieNode {
            lo,
            hi: edge_meta.len() as u64,
            len_mask,
            first_mask,
            has_long,
        });
    }
    Some(FastPlan {
        nodes,
        edge_meta,
        edge_keys,
        slot_count: b.slot_count,
        preds,
        pred_root,
        emit,
        clean_track,
    })
}

/// Whole-document zero-DOM plans for `length`, `keys`, `keys_unsorted`, `sort`, and `unique`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DocFast {
    Length,
    KeysLen,
    Keys(bool),
    SortNums(bool),
    RecurseKind(u8),
    MapNum {
        op: BinOp,
        rhs: f64,
        rint: i64,
        is_int: bool,
        wrap: bool,
    },
}

pub(crate) fn compile_arith_spec(
    ast: &Ast,
    path_node: NodeId,
    lit_node: NodeId,
    op: BinOp,
    flipped: bool,
    b: &mut PlanBuilder,
) -> Option<ArithSpec> {
    let fp = fast_path_of(ast, path_node)?;
    let (rhs, rint, is_int, null_rhs) = num_rhs_of(ast, lit_node, op)?;
    if matches!(op, BinOp::Mod) && (!is_int || (!flipped && rint == 0)) {
        return None;
    }
    if rhs.to_bits() == 0x8000_0000_0000_0000
        || (matches!(ast.nodes[lit_node.raw as usize], Node::Negate(_)) && rhs == 0.0)
    {
        return None;
    }
    let slot = intern_path(b, &fp.keys)?;
    Some(ArithSpec {
        slot,
        op,
        rhs,
        rint,
        is_int,
        flipped,
        null_rhs,
    })
}

pub(crate) fn compile_field_arith(
    ast: &Ast,
    path_node: NodeId,
    lit_node: NodeId,
    op: BinOp,
    flipped: bool,
    b: &mut PlanBuilder,
) -> Option<EmitKind> {
    Some(EmitKind::FieldArith(compile_arith_spec(
        ast, path_node, lit_node, op, flipped, b,
    )?))
}

pub(crate) fn num_rhs_of(ast: &Ast, id: NodeId, op: BinOp) -> Option<(f64, i64, bool, Str)> {
    let Some(Lit::Num(nl)) = lit_of_node(ast, id) else {
        return None;
    };
    if !nl.exact_f64 {
        return None;
    }
    let raw: Str = if matches!(op, BinOp::Add) {
        match scalar_const_json(
            ast,
            id,
            Format {
                compact: true,
                sorted: false,
                zero: false,
                indent: 2,
                tab: false,
                ascii: false,
                color: false,
                seq: false,
            },
        ) {
            Some(v) => v,
            None => {
                (if nl.is_int {
                    nl.text.clone()
                } else {
                    return None;
                })
            }
        }
    } else {
        Str::new()
    };
    Some((
        nl.fval,
        nl.ival,
        nl.is_int
            && nl.has_i64
            && nl.fval.to_bits() != 0x8000_0000_0000_0000
            && nl.ival >= -999_999_999_999_999
            && nl.ival <= 999_999_999_999_999,
        raw,
    ))
}

pub(crate) fn dot_arith_of(ast: &Ast, id: NodeId) -> Option<(BinOp, f64, i64, bool, Str)> {
    let Node::Binary { op, left, right } = &ast.nodes[id.raw as usize] else {
        return None;
    };
    if !matches!(*op, BinOp::Add | BinOp::Sub | BinOp::Mul)
        || !matches!(ast.nodes[left.raw as usize], Node::Identity)
    {
        return None;
    }
    let (fv, iv, ok, raw) = num_rhs_of(ast, *right, *op)?;
    Some((*op, fv, iv, ok, raw))
}

pub(crate) fn is_strict_iter(ast: &Ast, id: NodeId) -> bool {
    let pr: Vec<NodeId> = flatten_pipe(ast, id);
    pr.len() == 1 && matches!(ast.nodes[pr[0].raw as usize], Node::Iterate(false))
}

pub(crate) fn doc_fast_of(ast: &Ast, root: NodeId, fmt: Format) -> Option<DocFast> {
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    if rev.len() == 2 && is_length_call(ast, rev[0]) {
        if matches!(
            ast.nodes[rev[1].raw as usize],
            Node::Call {
                op: Builtin::Keys | Builtin::KeysUnsorted,
                arg: None
            }
        ) {
            return Some(DocFast::KeysLen);
        }
        return None;
    }
    if rev.len() == 2 && matches!(ast.nodes[rev[1].raw as usize], Node::Recurse) {
        if let Node::Call { op, arg: None } = &ast.nodes[rev[0].raw as usize] {
            let mask: u8 = match *op {
                Builtin::Nulls => 1,
                Builtin::Booleans => 2,
                Builtin::Numbers => 4,
                Builtin::Strings => 8,
                Builtin::Scalars => 15,
                _ => 0,
            };
            if mask != 0 {
                return Some(DocFast::RecurseKind(mask));
            }
        }
    }
    if rev.len() == 2 && matches!(ast.nodes[rev[1].raw as usize], Node::Iterate(false)) {
        if let Some((op, rhs, rint, is_int, _)) = dot_arith_of(ast, rev[0]) {
            return Some(DocFast::MapNum {
                op,
                rhs,
                rint,
                is_int,
                wrap: false,
            });
        }
    }
    if rev.len() != 1 {
        return None;
    }
    if fmt.compact {
        let mn: Option<(BinOp, f64, i64, bool, Str)> = match &ast.nodes[rev[0].raw as usize] {
            Node::Call {
                op: Builtin::Map,
                arg: Some(f),
            } => dot_arith_of(ast, *f),
            Node::Array(Some(b)) => {
                let ir = flatten_pipe(ast, *b);
                if ir.len() == 2 && matches!(ast.nodes[ir[1].raw as usize], Node::Iterate(false)) {
                    dot_arith_of(ast, ir[0])
                } else {
                    None
                }
            }
            Node::Assign {
                path,
                op: AssignOp::Update,
                rhs: rn,
            } => {
                if is_strict_iter(ast, *path) {
                    dot_arith_of(ast, *rn)
                } else {
                    None
                }
            }
            Node::Assign {
                path,
                op: aop,
                rhs: rn,
            } if is_strict_iter(ast, *path)
                && matches!(*aop, AssignOp::Add | AssignOp::Sub | AssignOp::Mul) =>
            {
                let bop: BinOp = match *aop {
                    AssignOp::Add => BinOp::Add,
                    AssignOp::Sub => BinOp::Sub,
                    _ => BinOp::Mul,
                };
                match num_rhs_of(ast, *rn, bop) {
                    Some((f, iv, ok, r)) => Some((bop, f, iv, ok, r)),
                    None => None,
                }
            }
            _ => None,
        };
        if let Some((op, rhs, rint, is_int, _)) = &mn {
            return Some(DocFast::MapNum {
                op: *op,
                rhs: *rhs,
                rint: *rint,
                is_int: *is_int,
                wrap: true,
            });
        }
    }
    match ast.nodes[rev[0].raw as usize] {
        Node::Call {
            op: Builtin::Length,
            arg: None,
        } => Some(DocFast::Length),
        Node::Call {
            op: Builtin::Keys,
            arg: None,
        } => Some(DocFast::Keys(true)),
        Node::Call {
            op: Builtin::KeysUnsorted,
            arg: None,
        } => Some(DocFast::Keys(false)),
        Node::Call {
            op: Builtin::Sort,
            arg: None,
        } => Some(DocFast::SortNums(false)),
        Node::Call {
            op: Builtin::Unique,
            arg: None,
        } => Some(DocFast::SortNums(true)),
        _ => None,
    }
}

pub(crate) fn by_key_plan_of(ast: &Ast, root: NodeId, fmt: Format) -> Option<(FastPlan, ByMode)> {
    if !fmt.compact || fmt.sorted {
        return None;
    }
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    if rev.len() != 1 {
        return None;
    }
    let Node::Call { op, arg: Some(arg) } = &ast.nodes[rev[0].raw as usize] else {
        return None;
    };
    let mode: ByMode = match *op {
        Builtin::SortBy => ByMode::Sort,
        Builtin::GroupBy => ByMode::Group,
        _ => return None,
    };
    let fp: FastPlan = fast_plan_of(
        ast,
        *arg,
        Format {
            compact: true,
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
        Some((fp, mode))
    } else {
        None
    }
}

#[derive(Debug)]
pub(crate) enum EditOp {
    Set(Str),
    Del,
    Arith { op: BinOp, rhs: f64, null_rhs: Str },
}

#[derive(Debug)]
pub(crate) struct EditPathPlan {
    pub keys: Vec<Str>,
    pub op: EditOp,
    pub per_elem: bool,
}

pub(crate) fn split_iter_path(ast: &Ast, path: NodeId) -> Option<(Vec<Str>, bool)> {
    if let Some(fp) = fast_path_of(ast, path) {
        return Some((fp.keys, false));
    }
    let rev: Vec<NodeId> = flatten_pipe(ast, path);
    if rev.len() < 2
        || !matches!(
            ast.nodes[rev[rev.len() - 1].raw as usize],
            Node::Iterate(false)
        )
    {
        return None;
    }
    let mut keys: Vec<Str> = Vec::with_capacity(rev.len() - 1);
    let mut k: u64 = rev.len() as u64 - 1;
    while k > 0 {
        k -= 1;
        let Node::Field {
            name,
            optional: false,
        } = &ast.nodes[rev[k as usize].raw as usize]
        else {
            return None;
        };
        keys.push_grown(rt::owned(&name));
    }
    Some((keys, true))
}

pub(crate) fn edit_path_node_of(ast: &Ast, id: NodeId, allow_iter: bool) -> Option<EditPathPlan> {
    let cfmt = Format {
        compact: true,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    let (keys, per_elem, op) = match &ast.nodes[id.raw as usize] {
        Node::Del(path) => {
            let (ks, pe) = split_iter_path(ast, *path)?;
            (ks, pe, EditOp::Del)
        }
        Node::Assign { path, op: aop, rhs } => {
            let (ks, pe) = split_iter_path(ast, *path)?;
            let eop: EditOp = match *aop {
                AssignOp::Set => EditOp::Set(scalar_const_json(ast, *rhs, cfmt)?),
                AssignOp::Update => {
                    let (bop, fv, _, _, raw) = dot_arith_of(ast, *rhs)?;
                    EditOp::Arith {
                        op: bop,
                        rhs: fv,
                        null_rhs: raw,
                    }
                }
                AssignOp::Add | AssignOp::Sub | AssignOp::Mul => {
                    let bop: BinOp = match *aop {
                        AssignOp::Add => BinOp::Add,
                        AssignOp::Sub => BinOp::Sub,
                        _ => BinOp::Mul,
                    };
                    let (fv, _, _, raw) = num_rhs_of(ast, *rhs, bop)?;
                    EditOp::Arith {
                        op: bop,
                        rhs: fv,
                        null_rhs: raw,
                    }
                }
                _ => return None,
            };
            (ks, pe, eop)
        }
        Node::Call2 {
            op: Builtin::Setpath,
            a,
            b,
        } => {
            let Node::Array(Some(body)) = &ast.nodes[a.raw as usize] else {
                return None;
            };
            let mut st: Vec<NodeId> = vec![*body];
            let mut ks: Vec<Str> = Vec::new();
            while !st.is_empty() {
                let cur: NodeId = st.pop().expect("pop of an empty buffer");
                if let Node::Comma { left, right } = &ast.nodes[cur.raw as usize] {
                    st.push_grown(*right);
                    st.push_grown(*left);
                    continue;
                }
                let Node::Literal(Value::Str(value)) = &ast.nodes[cur.raw as usize] else {
                    return None;
                };
                ks.push_grown(rt::owned(&value));
            }
            if ks.is_empty() {
                return None;
            }
            (ks, false, EditOp::Set(scalar_const_json(ast, *b, cfmt)?))
        }
        _ => return None,
    };
    if (per_elem && !allow_iter) || keys.len() as u64 + 1 >= MAX_FAST_DEPTH {
        return None;
    }
    Some(EditPathPlan { keys, op, per_elem })
}

pub(crate) fn edit_path_plan_of(ast: &Ast, root: NodeId, fmt: Format) -> Option<EditPathPlan> {
    if !fmt.compact || fmt.sorted {
        return None;
    }
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    if rev.len() != 1 {
        return None;
    }
    if let Some(p) = edit_path_node_of(ast, rev[0], true) {
        return Some(p);
    }
    let inner: NodeId = match &ast.nodes[rev[0].raw as usize] {
        Node::Call {
            op: Builtin::Map,
            arg: Some(f),
        } => *f,
        Node::Array(Some(b)) => {
            let ir = flatten_pipe(ast, *b);
            if ir.len() == 2 && matches!(ast.nodes[ir[1].raw as usize], Node::Iterate(false)) {
                ir[0]
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let p = edit_path_node_of(ast, inner, false)?;
    Some(EditPathPlan {
        keys: p.keys,
        op: p.op,
        per_elem: true,
    })
}

/// Aggregation mode for a zero-DOM array-element fast plan (`.items[] | ...`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArrayAgg {
    Stream,
    Count,
    AddNum,
    AddSelf,
    Map,
}

/// Compiled zero-DOM plan walking `prefix` field steps to a JSON array and running `elem` over
/// each element in a single validating byte pass without building a `Value` tree.
#[derive(Clone, Debug)]
pub(crate) struct ArrayFastPlan {
    pub prefix: Vec<Str>,
    pub elem: Option<FastPlan>,
    pub count_any_obj: bool,
    pub agg: ArrayAgg,
    pub init_zero: bool,
}

pub(crate) fn is_add_call(ast: &Ast, id: NodeId) -> bool {
    matches!(
        ast.nodes[id.raw as usize],
        Node::Call {
            op: Builtin::Add,
            arg: None
        }
    )
}

/// Whether `root` reduces to the bare identity filter `.` (including `. | .`).
pub(crate) fn is_identity_plan(ast: &Ast, root: NodeId) -> bool {
    flatten_pipe(ast, root).is_empty()
}

pub(crate) fn is_entries_roundtrip(ast: &Ast, root: NodeId) -> bool {
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    rev.len() == 2
        && matches!(
            ast.nodes[rev[1].raw as usize],
            Node::Call {
                op: Builtin::ToEntries,
                arg: None
            }
        )
        && matches!(
            ast.nodes[rev[0].raw as usize],
            Node::Call {
                op: Builtin::FromEntries,
                arg: None
            }
        )
}

pub(crate) fn needs_root_len(aplan: &ArrayFastPlan) -> bool {
    if let Some(fp) = &aplan.elem
        && let EmitKind::Construct { fields, .. } = &fp.emit
    {
        for f in fields.iter() {
            if matches!(f.src, FieldSrc::RootLen) {
                return true;
            }
        }
    }
    false
}

pub(crate) fn build_array_plan(
    ast: &Ast,
    prefix: Vec<Str>,
    tail_rev: &[NodeId],
    agg: ArrayAgg,
    fmt: Format,
    style: EmitStyle,
) -> Option<ArrayFastPlan> {
    build_array_plan_root(ast, prefix, tail_rev, agg, fmt, style, None)
}

pub(crate) fn build_array_plan_root(
    ast: &Ast,
    prefix: Vec<Str>,
    tail_rev: &[NodeId],
    agg: ArrayAgg,
    fmt: Format,
    style: EmitStyle,
    root_len_slot: Option<u64>,
) -> Option<ArrayFastPlan> {
    if tail_rev.is_empty() {
        if matches!(agg, ArrayAgg::Count) || (matches!(agg, ArrayAgg::Stream) && !fmt.sorted) {
            return Some(ArrayFastPlan {
                prefix,
                elem: None,
                count_any_obj: false,
                agg,
                init_zero: false,
            });
        }
        return None;
    }
    let elem_fmt: Format = if matches!(agg, ArrayAgg::Map) {
        Format {
            compact: true,
            sorted: fmt.sorted,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        }
    } else {
        fmt
    };
    let elem_style: EmitStyle = if matches!(agg, ArrayAgg::Map) {
        EmitStyle::Json
    } else {
        style
    };
    let fp = fast_plan_of_rev_mode(
        ast,
        tail_rev,
        elem_fmt,
        elem_style,
        root_len_slot,
        matches!(agg, ArrayAgg::AddNum | ArrayAgg::Map | ArrayAgg::Stream),
    )?;
    if matches!(agg, ArrayAgg::AddSelf) {
        return None;
    }
    if matches!(agg, ArrayAgg::AddNum)
        && !matches!(fp.emit, EmitKind::SingleField(_) | EmitKind::Pair { .. })
    {
        return None;
    }
    if matches!(agg, ArrayAgg::Count) && emit_may_fault(&fp.emit) {
        return None;
    }
    let count_any_obj =
        matches!(agg, ArrayAgg::Count) && matches!(fp.pred_root, None) && fp.nodes.len() == 1;
    Some(ArrayFastPlan {
        prefix,
        elem: Some(fp),
        count_any_obj,
        agg,
        init_zero: false,
    })
}

pub(crate) fn split_prefix_iterate(
    ast: &Ast,
    rev: &[NodeId],
    prefix: &mut Vec<Str>,
) -> Option<u64> {
    let mut k: u64 = rev.len() as u64;
    while k > 0 {
        k = k - 1;
        match &ast.nodes[rev[k as usize].raw as usize] {
            Node::Field { name, optional } => {
                if *optional {
                    return None;
                }
                prefix.push_grown(rt::owned(&name));
            }
            Node::Iterate(optional) => {
                if *optional {
                    return None;
                }
                return Some(k);
            }
            _ => return None,
        }
    }
    None
}

/// Compiles `.items[] | <fast>`, `[.items[] | <fast>] | length|add`, and
/// `.items | map(<fast>) | length|add` (including top-level `.[]`) into an `ArrayFastPlan`.
pub(crate) fn array_fast_plan_of(
    ast: &Ast,
    root: NodeId,
    fmt: Format,
    style: EmitStyle,
) -> Option<ArrayFastPlan> {
    let rev: Vec<NodeId> = flatten_pipe(ast, root);
    if rev.is_empty() {
        return None;
    }
    if is_add_call(ast, rev[0]) {
        let mut prefix: Vec<Str> = Vec::new();
        let mut all_fields: bool = true;
        let mut k: u64 = rev.len() as u64;
        while k > 1 {
            k -= 1;
            match &ast.nodes[rev[k as usize].raw as usize] {
                Node::Field {
                    name: fname,
                    optional,
                } => {
                    if *optional {
                        all_fields = false;
                        break;
                    }
                    prefix.push_grown(rt::owned(&fname));
                }
                _ => {
                    all_fields = false;
                    break;
                }
            }
        }
        if all_fields && (prefix.len() as u64) <= MAX_FAST_DEPTH {
            return Some(ArrayFastPlan {
                prefix,
                elem: None,
                count_any_obj: false,
                agg: ArrayAgg::AddSelf,
                init_zero: false,
            });
        }
    }
    if fmt.compact {
        if rev.len() == 1 {
            if let Node::Array(Some(b)) = &ast.nodes[rev[0].raw as usize] {
                let inner: Vec<NodeId> = flatten_pipe(ast, *b);
                let mut prefix: Vec<Str> = Vec::new();
                if let Some(tail_len) = split_prefix_iterate(ast, &inner, &mut prefix) {
                    if (prefix.len() as u64) <= MAX_FAST_DEPTH {
                        return build_array_plan(
                            ast,
                            prefix,
                            &(&inner)[..tail_len as usize],
                            ArrayAgg::Map,
                            fmt,
                            style,
                        );
                    }
                }
            }
        }
        if let Node::Call {
            op: Builtin::Map,
            arg: Some(f),
        } = &ast.nodes[rev[0].raw as usize]
        {
            let mut prefix: Vec<Str> = Vec::new();
            let mut ok: bool = true;
            let mut k: u64 = rev.len() as u64;
            while k > 1 {
                k -= 1;
                match &ast.nodes[rev[k as usize].raw as usize] {
                    Node::Field {
                        name: fname,
                        optional,
                    } => {
                        if *optional {
                            ok = false;
                            break;
                        }
                        prefix.push_grown(rt::owned(&fname));
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && (prefix.len() as u64) <= MAX_FAST_DEPTH {
                let tail: Vec<NodeId> = flatten_pipe(ast, *f);
                return build_array_plan(ast, prefix, &tail, ArrayAgg::Map, fmt, style);
            }
        }
    }
    if rev.len() >= 2 && (is_length_call(ast, rev[0]) || is_add_call(ast, rev[0])) {
        let agg: ArrayAgg = if is_length_call(ast, rev[0]) {
            ArrayAgg::Count
        } else {
            ArrayAgg::AddNum
        };
        if rev.len() == 2 {
            if let Node::Array(Some(b)) = &ast.nodes[rev[1].raw as usize] {
                let inner: Vec<NodeId> = flatten_pipe(ast, *b);
                let mut prefix: Vec<Str> = Vec::new();
                if let Some(tail_len) = split_prefix_iterate(ast, &inner, &mut prefix) {
                    return build_array_plan(
                        ast,
                        prefix,
                        &(&inner)[..tail_len as usize],
                        agg,
                        fmt,
                        style,
                    );
                }
            }
        }
        if let Node::Call {
            op: Builtin::Map,
            arg: Some(f),
        } = &ast.nodes[rev[1].raw as usize]
        {
            {
                let mut prefix: Vec<Str> = Vec::new();
                let mut ok: bool = true;
                let mut k: u64 = rev.len() as u64;
                while k > 2 {
                    k = k - 1;
                    match &ast.nodes[rev[k as usize].raw as usize] {
                        Node::Field {
                            name: fname,
                            optional,
                        } => {
                            if *optional {
                                ok = false;
                                break;
                            }
                            prefix.push_grown(rt::owned(&fname));
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    let tail: Vec<NodeId> = flatten_pipe(ast, *f);
                    return build_array_plan(ast, prefix, &tail, agg, fmt, style);
                }
            }
        }
        return None;
    }
    if rev.len() == 1 {
        if let Node::Reduce {
            expr,
            pattern: Pattern::Var(slot),
            init,
            update,
        } = &ast.nodes[rev[0].raw as usize]
        {
            if let Node::Literal(Value::Number(nv)) = &ast.nodes[init.raw as usize]
                && nv.text == "0"
            {
                let er = flatten_pipe(ast, *expr);
                let mut prefix: Vec<Str> = Vec::new();
                if matches!(split_prefix_iterate(ast, &er, &mut prefix), Some(0))
                    && (prefix.len() as u64) <= MAX_FAST_DEPTH
                {
                    if let Node::Binary {
                        op: BinOp::Add,
                        left,
                        right,
                    } = &ast.nodes[update.raw as usize]
                        && matches!(ast.nodes[left.raw as usize], Node::Identity)
                    {
                        let rr = flatten_pipe(ast, *right);
                        if rr.len() == 1 && is_env_var_at(ast, rr[0], 0, *slot) {
                            return Some(ArrayFastPlan {
                                prefix,
                                elem: None,
                                count_any_obj: false,
                                agg: ArrayAgg::AddSelf,
                                init_zero: true,
                            });
                        }
                        if rr.len() >= 2 && is_env_var_at(ast, rr[rr.len() - 1], 0, *slot) {
                            if let Some(ap) = build_array_plan(
                                ast,
                                prefix,
                                &(&rr)[..rr.len() - 1],
                                ArrayAgg::AddNum,
                                fmt,
                                style,
                            ) {
                                if match &ap.elem {
                                    Some(fp) => matches!(fp.pred_root, None),
                                    None => false,
                                } {
                                    return Some(ArrayFastPlan {
                                        prefix: ap.prefix,
                                        elem: ap.elem,
                                        count_any_obj: false,
                                        agg: ArrayAgg::AddNum,
                                        init_zero: true,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Node::Bind {
            expr,
            pattern: Pattern::Var(slot),
            body,
        } = &ast.nodes[rev[0].raw as usize]
        {
            let expr_rev: Vec<NodeId> = flatten_pipe(ast, *expr);
            let mut bind_prefix: Vec<Str> = Vec::new();
            let tail: Vec<NodeId> = flatten_pipe(ast, *body);
            if expr_rev.is_empty() {
                if let Some(tail_len) = split_prefix_iterate(ast, &tail, &mut bind_prefix)
                    && (bind_prefix.len() as u64) <= MAX_FAST_DEPTH
                {
                    return build_array_plan_root(
                        ast,
                        bind_prefix,
                        &(&tail)[..tail_len as usize],
                        ArrayAgg::Stream,
                        fmt,
                        style,
                        Some(*slot),
                    );
                }
            } else if matches!(
                split_prefix_iterate(ast, &expr_rev, &mut bind_prefix),
                Some(0)
            ) && (bind_prefix.len() as u64) <= MAX_FAST_DEPTH
            {
                if tail.len() >= 2 && is_env_var_at(ast, tail[tail.len() - 1], 0, *slot) {
                    // `fast_plan_of_rev` rejects every `Node.EnvVar`, so the remaining tail cannot reference the bound variable.
                    return build_array_plan(
                        ast,
                        bind_prefix,
                        &(&tail)[..tail.len() - 1],
                        ArrayAgg::Stream,
                        fmt,
                        style,
                    );
                }
            }
        }
    }
    let mut prefix: Vec<Str> = Vec::new();
    match split_prefix_iterate(ast, &rev, &mut prefix) {
        Some(tail_len) => build_array_plan(
            ast,
            prefix,
            &(&rev)[..tail_len as usize],
            ArrayAgg::Stream,
            fmt,
            style,
        ),
        None => None,
    }
}
