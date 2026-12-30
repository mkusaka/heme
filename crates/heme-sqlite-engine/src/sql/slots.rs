use crate::*;

/// Source coordinates live in the *original* SQL. Two identical subqueries
/// can have different anonymous slots; their SQL bytes are not their identity.
#[derive(Clone, Copy, Debug)]
pub struct SlotUse {
    pub at: u64,
    pub end: u64,
    pub slot: ParamId,
}

#[derive(Debug)]
pub struct SlotPlan {
    pub count: u32,
    pub uses: Vec<SlotUse>,
}

/// Whether `t` is a single-byte parameter prefix (`?`, `:`, `@`, `$`).
#[inline]
pub fn is_param_sigil(b: &[u8], t: Token) -> bool {
    if t.kind != TK_PUNCT || t.len != 1 {
        return false;
    }
    let c = b[t.off as usize];
    c == b'?' || c == b':' || c == b'@' || c == b'$'
}

/// Parse the `?` or `?NNN` slot at `t`; returns `(1-based slot, offset after digits)`.
#[inline]
pub fn try_slot_number(b: &[u8], t: Token, count: u32) -> Option<(u32, u64)> {
    let mut at = tok_after(t);
    let mut n = count + 1;
    if at < b.len() as u64 && is_digit(b[at as usize]) {
        n = 0;
        while at < b.len() as u64 && is_digit(b[at as usize]) {
            n = n * 10 + b[at as usize] as u32 - 48;
            if n > 32_766 {
                return None;
            }
            at += 1;
        }
    }
    if n == 0
        || n > 32_766
        || (at < b.len() as u64 && (is_ident(b[at as usize]) || b[at as usize] == b'.'))
    {
        return None;
    }
    Some((n, at))
}

/// Parse `:AAA`, `@AAA`, or `$AAA` (with optional leading/repeated `::`
/// namespace separators and, for `$`, a Tcl-style `(...)` suffix without
/// whitespace/quotes; requires at least one identifier or digit segment).
/// Returns the byte offset immediately after the parameter token, or `.None`.
pub fn try_named_end(b: &[u8], t: Token) -> Option<u64> {
    let sigil = b[t.off as usize];
    let mut at = tok_after(t);
    let mut has_name = false;
    while at < b.len() as u64 {
        if b[at as usize] == b':' && at + 1 < b.len() as u64 && b[(at + 1) as usize] == b':' {
            at += 2;
            continue;
        }
        if is_ident_start(b[at as usize]) {
            at += 1;
            while at < b.len() as u64 && is_ident(b[at as usize]) {
                at += 1;
            }
            has_name = true;
        } else if is_digit(b[at as usize]) {
            at += 1;
            while at < b.len() as u64 && is_digit(b[at as usize]) {
                at += 1;
            }
            if at < b.len() as u64 && (is_ident(b[at as usize]) || b[at as usize] == b'.') {
                return None;
            }
            has_name = true;
        } else {
            break;
        }
    }
    if !has_name {
        return None;
    }
    if sigil == b'$' && at < b.len() as u64 && b[at as usize] == b'(' {
        let mut j = at + 1;
        let mut depth = 1u32;
        while j < b.len() as u64 && depth > 0 {
            let ch = b[j as usize];
            if is_space(ch) || ch == 0 || ch == b'\'' || ch == b'"' || ch == b';' {
                return None;
            }
            if ch == b'(' {
                depth += 1;
            } else if ch == b')' {
                depth -= 1;
            }
            j += 1;
        }
        if depth != 0 {
            return None;
        }
        at = j;
    }
    Some(at)
}

/// Stack-backed index for up to 16 distinct named parameters; promotes lazily
/// to an open-addressed hash table beyond 16. Only named-parameter `use`
/// indices are stored, so anonymous `?` and `?NNN` uses are never scanned.
#[derive(Debug)]
pub struct NamedIndex {
    pub small: [u32; 16],
    pub buckets: Vec<u32>,
    pub distinct: u32,
    pub hash_key: SipKey,
}

pub fn named_index_with_key(hash_key: SipKey) -> NamedIndex {
    NamedIndex {
        small: [0; 16],
        buckets: Vec::new(),
        distinct: 0,
        hash_key,
    }
}

pub fn find_named_small(b: &[u8], uses: &[SlotUse], small: &[u32], name: &[u8]) -> Option<u32> {
    for &pos in small.iter() {
        let u = uses[pos as u64 as usize];
        if u.end - u.at == name.len() as u64 && &b[u.at as usize..u.end as usize] == name {
            return Some(u.slot.raw + 1);
        }
    }
    None
}

pub fn find_named_indexed(
    b: &[u8],
    uses: &[SlotUse],
    buckets: &[u32],
    name: &[u8],
    hash_key: SipKey,
) -> Option<u32> {
    let mask = buckets.len() as u64 - 1;
    let mut pos = hash_key.hash13(name) & mask;
    loop {
        let entry = buckets[pos as usize];
        if entry == 0 {
            return None;
        }
        let u = uses[(entry - 1) as u64 as usize];
        if u.end - u.at == name.len() as u64 && &b[u.at as usize..u.end as usize] == name {
            return Some(u.slot.raw + 1);
        }
        pos = (pos + 1) & mask;
    }
}

pub fn named_bucket_insert(
    b: &[u8],
    uses: &[SlotUse],
    table: &mut Vec<u32>,
    use_idx: u32,
    hash_key: SipKey,
) {
    let u = uses[use_idx as u64 as usize];
    let mask = table.len() as u64 - 1;
    let mut pos = hash_key.hash13(&b[u.at as usize..u.end as usize]) & mask;
    while table[pos as usize] != 0 {
        pos = (pos + 1) & mask;
    }
    table[pos as usize] = use_idx + 1;
}

pub fn named_index_grow(b: &[u8], uses: &[SlotUse], idx: &mut NamedIndex, new_use: u32) {
    let old_len = idx.buckets.len() as u64;
    let new_cap = if old_len == 0 { 64u64 } else { old_len * 2 };
    let mut table = vec![0; new_cap as usize];
    if old_len == 0 {
        for i in 0..16u64 {
            named_bucket_insert(b, uses, &mut table, idx.small[i as usize], idx.hash_key);
        }
    } else {
        for i in 0..old_len {
            let entry = idx.buckets[i as usize];
            if entry != 0 {
                named_bucket_insert(b, uses, &mut table, entry - 1, idx.hash_key);
            }
        }
    }
    named_bucket_insert(b, uses, &mut table, new_use, idx.hash_key);
    idx.buckets = table;
}

pub fn named_index_record(b: &[u8], uses: &[SlotUse], use_pos: u64, idx: &mut NamedIndex) {
    let uid = use_pos as u32;
    if idx.buckets.is_empty() {
        if idx.distinct < 16 {
            idx.small[idx.distinct as u64 as usize] = uid;
            idx.distinct += 1;
            return;
        }
        idx.distinct += 1;
        named_index_grow(b, uses, idx, uid);
        return;
    }
    idx.distinct += 1;
    if idx.distinct as u64 * 2 >= idx.buckets.len() as u64 {
        named_index_grow(b, uses, idx, uid);
        return;
    }
    {
        let hash_key = idx.hash_key;
        named_bucket_insert(b, uses, &mut idx.buckets, uid, hash_key)
    }
}

/// Resolve a parameter token at `t` to `(1-based slot, end offset, is_new_named)`.
pub fn resolve_param_token(
    b: &[u8],
    t: Token,
    uses: &[SlotUse],
    count: u32,
    idx: &NamedIndex,
) -> Result<(u32, u64, bool), Error> {
    if b[t.off as usize] == b'?' {
        let Some((n, at)) = try_slot_number(b, t, count) else {
            return Err(Error::Usage);
        };
        return Ok((n, at, false));
    }
    let Some(at) = try_named_end(b, t) else {
        return Err(Error::Usage);
    };
    let name = &b[t.off as usize..at as usize];
    let existing = if !idx.buckets.is_empty() {
        find_named_indexed(b, uses, &idx.buckets, name, idx.hash_key)
    } else if idx.distinct > 0 {
        find_named_small(b, uses, &idx.small[..idx.distinct as u64 as usize], name)
    } else {
        None
    };
    if let Some(n) = existing {
        return Ok((n, at, false));
    }
    let n = count + 1;
    if n == 0 || n > 32_766 {
        return Err(Error::Usage);
    }
    Ok((n, at, true))
}

/// Number the parameter slot at `t`; returns the offset after it.
pub fn scan_slot_number(
    b: &[u8],
    t: Token,
    plan: &mut SlotPlan,
    idx: &mut NamedIndex,
) -> Result<u64, Error> {
    let (n, at, is_new_named) = resolve_param_token(b, t, &plan.uses, plan.count, idx)?;
    if n > plan.count {
        plan.count = n;
    }
    let use_pos = plan.uses.len() as u64;
    if use_pos >= MAX_RETAINED / 32 {
        return Err(Error::ResourceLimit);
    }
    plan.uses.push(SlotUse {
        at: t.off,
        end: at,
        slot: ParamId { raw: n - 1 },
    });
    if is_new_named {
        named_index_record(b, &plan.uses, use_pos, idx);
    }
    Ok(at)
}

pub const INLINE_SLOTS: u64 = 4;

pub const EMPTY_SLOT_USE: SlotUse = SlotUse {
    at: 0,
    end: 0,
    slot: ParamId { raw: 0 },
};

/// Stack-backed slot table for up to 4 parameter sites; spills to a Vec beyond that.
#[derive(Debug)]
pub struct InlineSlots {
    pub count: u32,
    pub len: u64,
    pub head: [SlotUse; 4],
    pub spill: Vec<SlotUse>,
}

impl InlineSlots {
    #[inline]
    pub fn empty() -> InlineSlots {
        InlineSlots {
            count: 0,
            len: 0,
            head: [EMPTY_SLOT_USE; 4],
            spill: Vec::new(),
        }
    }
}

impl InlineSlots {
    #[inline]
    pub fn view(&self) -> &[SlotUse] {
        if self.len > INLINE_SLOTS {
            &self.spill
        } else {
            &self.head[..self.len as usize]
        }
    }
}

pub fn scan_inline_slot(
    b: &[u8],
    t: Token,
    plan: &mut InlineSlots,
    idx: &mut NamedIndex,
) -> Result<u64, Error> {
    let (n, at, is_new_named) = resolve_param_token(b, t, plan.view(), plan.count, idx)?;
    if n > plan.count {
        plan.count = n;
    }
    let use_pos = plan.len;
    if use_pos >= MAX_RETAINED / 32 {
        return Err(Error::ResourceLimit);
    }
    let site = SlotUse {
        at: t.off,
        end: at,
        slot: ParamId { raw: n - 1 },
    };
    if use_pos < INLINE_SLOTS {
        plan.head[use_pos as usize] = site;
    } else {
        if use_pos == INLINE_SLOTS {
            plan.spill.reserve((INLINE_SLOTS * 2) as usize);
            for i in 0..INLINE_SLOTS {
                plan.spill.push(plan.head[i as usize]);
            }
        }
        plan.spill.push(site);
    }
    plan.len += 1;
    if is_new_named {
        named_index_record(b, plan.view(), use_pos, idx);
    }
    Ok(at)
}

pub fn inline_number_slots_with_key(text: &[u8], hash_key: SipKey) -> Result<InlineSlots, Error> {
    let mut plan = InlineSlots::empty();
    let mut idx = named_index_with_key(hash_key);
    let mut at = 0u64;
    while at < text.len() as u64 {
        let t = lex_at(text, at);
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        at = tok_after(t);
        if is_param_sigil(text, t) {
            at = scan_inline_slot(text, t, &mut plan, &mut idx)?;
        }
    }
    Ok(plan)
}

/// Delegates with the all-zero `default_hash_key()` for test callers; production callers use `inline_number_slots_with_key`.
pub fn inline_number_slots(text: &[u8]) -> Result<InlineSlots, Error> {
    inline_number_slots_with_key(text, default_hash_key())
}

pub fn inline_slots_from_tokens_with_key(
    b: &[u8],
    toks: &[Token],
    hash_key: SipKey,
) -> Result<InlineSlots, Error> {
    let mut plan = InlineSlots::empty();
    let mut idx = named_index_with_key(hash_key);
    let mut skip_until = 0u64;
    for &t in toks.iter() {
        if t.off < skip_until {
            continue;
        }
        if is_param_sigil(b, t) {
            skip_until = scan_inline_slot(b, t, &mut plan, &mut idx)?;
        }
    }
    Ok(plan)
}

pub fn number_slots_with_key(text: &[u8], hash_key: SipKey) -> Result<SlotPlan, Error> {
    let mut plan = SlotPlan {
        count: 0,
        uses: Vec::new(),
    };
    let mut idx = named_index_with_key(hash_key);
    let mut at = 0u64;
    while at < text.len() as u64 {
        let t = lex_at(text, at);
        if t.kind == TK_BAD {
            return Err(Error::Sql(t.off));
        }
        at = tok_after(t);
        if is_param_sigil(text, t) {
            at = scan_slot_number(text, t, &mut plan, &mut idx)?;
        }
    }
    Ok(plan)
}

/// Delegates with the all-zero `default_hash_key()` for test callers; production callers use `number_slots_with_key`.
pub fn number_slots(text: &[u8]) -> Result<SlotPlan, Error> {
    number_slots_with_key(text, default_hash_key())
}

/// [[number_slots]] over tokens a statement scan already lexed.
pub fn slots_from_tokens_with_key(
    b: &[u8],
    toks: &[Token],
    hash_key: SipKey,
) -> Result<SlotPlan, Error> {
    let mut plan = SlotPlan {
        count: 0,
        uses: Vec::new(),
    };
    let mut idx = named_index_with_key(hash_key);
    let mut skip_until = 0u64;
    for &t in toks.iter() {
        if t.off < skip_until {
            continue;
        }
        if is_param_sigil(b, t) {
            skip_until = scan_slot_number(b, t, &mut plan, &mut idx)?;
        }
    }
    Ok(plan)
}

/// Delegates with the all-zero `default_hash_key()` for test callers; production callers use `slots_from_tokens_with_key`.
pub fn slots_from_tokens(b: &[u8], toks: &[Token]) -> Result<SlotPlan, Error> {
    slots_from_tokens_with_key(b, toks, default_hash_key())
}

/// A parser either reads legacy numbered arguments or emits typed operands
/// into an immutable plan. An absent base is persisted SQL (no bind slots).
#[derive(Clone, Copy, Debug)]
pub struct SlotSource<'a> {
    pub uses: &'a [SlotUse],
    pub base: Option<u64>,
}

pub fn fragment_base(p: &Parser<'_>, off: u64) -> Option<u64> {
    if let Some(src) = p.slots
        && let Some(base) = src.base
    {
        return Some(base + off);
    }
    None
}

pub fn slot_at(uses: &[SlotUse], at: u64) -> Result<SlotUse, Error> {
    let mut lo = 0u64;
    let mut hi = uses.len() as u64;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if uses[mid as usize].at < at {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == uses.len() as u64 || uses[lo as usize].at != at {
        return Err(Error::Usage);
    }
    Ok(uses[lo as usize])
}

#[derive(Clone, Copy, Debug)]
pub struct Operand {
    pub node: ExprId,
    pub slot: ParamId,
}

pub fn parse_operand(p: &mut Parser<'_>, q: &mut Query, t: Token) -> Result<ExprId, Error> {
    if let Some(src) = p.slots {
        let Some(base) = src.base else {
            return Err(Error::Usage);
        };
        let site = slot_at(src.uses, base + t.off)?;
        if site.end != base + tok_after(t) {
            if tok_punct(p.b, t, b'?') {
                let n = p.take();
                if n.kind != TK_NUM || n.off != tok_after(t) || base + tok_after(n) != site.end {
                    return Err(Error::Usage);
                }
            } else {
                let mut cur_end = base + tok_after(t);
                while cur_end < site.end {
                    let n = p.take();
                    if n.kind == TK_END || base + n.off != cur_end {
                        return Err(Error::Usage);
                    }
                    cur_end = base + tok_after(n);
                }
                if cur_end != site.end {
                    return Err(Error::Usage);
                }
            }
        }
        let node = {
            let kind = ExprKind::Extension(q.operands.len() as u64 as u32);
            push_node(q, kind)
        };
        q.operands.push(Operand {
            node,
            slot: site.slot,
        });
        return Ok(node);
    }
    let index = p.parameter(t)?;
    let value = subquery_value(&p.params[index as usize], &mut q.lits)?;
    Ok(push_node(q, ExprKind::Lit(value)))
}

/// The arena belongs to this execution. Never cache one of these values,
/// nor reuse a CmpCol containing a previous operand on the next reset.
pub fn resolve_operands(q: &mut Query, values: &[OwnedVal]) -> Result<(), Error> {
    resolve_operands_unfolded(q, values)?;
    if q.operands.is_empty() {
        return Ok(());
    }
    let mut op_of = Vec::new();
    for i in 0..q.exprs.len() {
        let ExprKind::Neg(inner) = q.exprs[i].kind else {
            continue;
        };
        let j = inner.raw as usize;
        let Some(node) = q.exprs.get(j) else { continue };
        let Some(neg) = fold_neg_int(node) else {
            continue;
        };
        if op_of.is_empty() {
            op_of.resize(q.exprs.len(), usize::MAX);
            for (k, op) in q.operands.iter().enumerate() {
                op_of[op.node.raw as usize] = k;
            }
        }
        let k = op_of[j];
        if k != usize::MAX {
            q.exprs[i].kind = ExprKind::Lit(Val::Int(neg));
            q.operands[k].node = ExprId { raw: i as u32 };
            op_of[i] = k;
        }
    }
    Ok(())
}

pub fn fold_neg_int(node: &ExprNode) -> Option<i64> {
    if node.collate.is_none()
        && !node.from_outer
        && node.register_coll.is_none()
        && node.affinity == Affinity::None
        && let ExprKind::Lit(Val::Int(n)) = node.kind
    {
        return n.checked_neg();
    }
    None
}

pub fn resolve_operands_unfolded(q: &mut Query, values: &[OwnedVal]) -> Result<(), Error> {
    // The same large value can occur many times in a predicate. Keep
    // only one literal per slot, without a table for the common lone site.
    let mut offsets: Vec<u64> = Vec::new();
    for i in 0..q.operands.len() as u64 {
        let site = q.operands[i as usize];
        let n = site.slot.raw as u64;
        if n >= values.len() as u64 || site.node.raw as u64 >= q.exprs.len() as u64 {
            return Err(Error::Corrupt);
        }
        if !matches!(q.exprs[site.node.raw as usize].kind, ExprKind::Extension(id) if id as u64 == i)
        {
            return Err(Error::Corrupt);
        }
        let v = if q.operands.len() > 1 && binding_bytes(&values[n as usize]) > 0 {
            if offsets.is_empty() {
                offsets = vec![u64::MAX; values.len()];
            }
            if offsets[n as usize] == u64::MAX {
                offsets[n as usize] = q.lits.len() as u64;
                subquery_value(&values[n as usize], &mut q.lits)?
            } else {
                owned_ref(&values[n as usize], offsets[n as usize], BytesIn::Literals)
            }
        } else {
            subquery_value(&values[n as usize], &mut q.lits)?
        };
        q.exprs[site.node.raw as usize].kind = ExprKind::Lit(v);
    }
    if !q.bounds.is_empty() && !limit_plan_has_random(&q.bounds[0]) {
        let bound = q.bounds[0].clone();
        apply_limit_plan(q, &bound, values)?;
    };
    Ok(())
}

/// LIMIT has a constant-expression scope of its own. Retain just the
/// expression arena, not a recursive tree of Query values.
#[derive(Clone, Debug)]
pub struct LimitTerm {
    pub exprs: Vec<ExprNode>,
    pub args: Vec<ExprId>,
    pub literals: Vec<u8>,
    pub facts: Vec<ExprFacts>,
    pub sites: Vec<Operand>,
    pub root: ExprId,
    pub at: u64,
}

#[derive(Clone, Debug)]
pub struct LimitPlan {
    pub first: LimitTerm,
    pub second: Option<LimitTerm>,
    pub swap: bool,
}

pub fn limit_eval_val(
    term: &LimitTerm,
    values: &[OwnedVal],
    sql: SqlState,
) -> Result<LimitVal, Error> {
    let mut lq = empty_query();
    lq.sql = sql;
    lq.exprs = term.exprs.clone();
    lq.args = term.args.clone();
    lq.lits = term.literals.clone();
    lq.facts = term.facts.clone();
    lq.operands = term.sites.clone();
    resolve_operands(&mut lq, values)?;
    let mut tmp = Bytes::new();
    eval_limit_val(
        &lq,
        TableRef {
            cols: &[],
            root: 0,
            rowid_alias: None,
            without_rowid: false,
            generated: None,
        },
        term.root,
        term.at,
        &mut tmp,
    )
}

pub fn limit_value(term: &LimitTerm, values: &[OwnedVal], sql: SqlState) -> Result<i64, Error> {
    match limit_eval_val(term, values, sql)? {
        LimitVal::Int(i) => Ok(i),
        LimitVal::NonInt(at) | LimitVal::NegZero(at) => Err(Error::Sql(at)),
    }
}

pub fn set_limit(q: &mut Query, first: i64, second: i64, swap: bool) {
    let count = if swap { second } else { first };
    let offset = if swap { first } else { second };
    q.limit = if count < 0 { None } else { Some(count as u64) };
    q.offset = if offset > 0 { offset as u64 } else { 0 };
}

/// During prepare the normal source binder describes each nested relation
/// without reading rows. The resulting flat program is borrowed on step.
#[derive(Debug)]
pub struct ReadFragment {
    pub base: Option<u64>,
    pub sql: Str,
    pub query: Query,
}

#[derive(Clone, Copy, Debug)]
pub enum ReadPass<'a> {
    Direct,
    Describe(&'a [SlotUse]),
    Execute(&'a [ReadFragment]),
}

pub fn child_query(env: &mut Scope<'_>, sql: &str, base: Option<u64>) -> Result<Query, Error> {
    let defer_untrusted = matches!(env.schema_trust, SchemaTrust::Untrusted)
        && view_trust_gated(env.trust_check, env.view_stack.len() as u64);
    match env.pass {
        ReadPass::Direct => {
            if !env.view_stack.is_empty() {
                if defer_untrusted {
                    // Defer untrusted LIMIT/OFFSET evaluation until run_query checks
                    // q.has_untrusted and sets env.trust_rejected.
                    let mut q = parse_read(
                        sql.as_bytes(),
                        &[],
                        Some(SlotSource {
                            uses: &[],
                            base: None,
                        }),
                    )?;
                    if !q.bounds.is_empty()
                        && !q.has_untrusted
                        && !limit_plan_has_random(&q.bounds[0])
                    {
                        let bounds = std::mem::take(&mut q.bounds);
                        apply_limit_plan(&mut q, &bounds[0], &[])?;
                    }
                    Ok(q)
                } else {
                    parse_bound(sql, &[])
                }
            } else {
                parse_bound(sql, env.params)
            }
        }
        ReadPass::Describe(uses) => {
            // A referenced view is a different definition (base=None).
            // Bind it normally but do not attribute its tokens to this view.
            if env.tracking {
                let mode = if base.is_some() {
                    SyntaxUse::Track
                } else {
                    SyntaxUse::Direct
                };
                return read_syntax(sql.as_bytes(), &[], Some(SlotSource { uses, base }), mode);
            }
            if env.fragments.len() >= 128 {
                return Err(Error::ResourceLimit);
            }
            let q = parse_read(sql.as_bytes(), &[], Some(SlotSource { uses, base }))?;
            // hand: the name binder consumes its private copy while the
            // caller-owned plan retains the unbound expression arena.
            env.fragments.push(ReadFragment {
                base,
                sql: sql.to_text(),
                query: q.clone(),
            });
            Ok(q)
        }
        ReadPass::Execute(fragments) => {
            for fragment in fragments.iter() {
                if fragment.base == base && fragment.sql == *sql {
                    let mut q = fragment.query.clone();
                    if !(defer_untrusted && q.has_untrusted) {
                        resolve_operands(&mut q, env.params)?;
                    }
                    return Ok(q);
                }
            }
            Err(Error::Corrupt)
        }
    }
}

pub fn describe_bound_read(
    p: &mut Pager,
    schema: &Schema,
    q: &mut Query,
    slots: &[SlotUse],
    pull: bool,
    fragments: &mut Vec<ReadFragment>,
) -> Result<Vec<ColSpec>, Error> {
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(slots),
        hash_key: schema.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        push_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        trust_check: TrustCheck::Enforce,
        saw_untrusted: false,
        trust_rejected: false,
    };
    let mut rel = relation();
    let mut sink = Output::memory();
    let _ = run_query(
        p,
        q,
        schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            pull,
            header: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    )?;
    *fragments = take_fragments(&mut env);
    Ok(rel.cols)
}

pub fn describe_read_with(
    p: &mut Pager,
    schema: &Schema,
    src: &Query,
    slots: &[SlotUse],
    pull: bool,
    fragments: &mut Vec<ReadFragment>,
) -> Result<Vec<ColSpec>, Error> {
    let mut q = src.clone();
    describe_bound_read(p, schema, &mut q, slots, pull, fragments)
}

pub fn describe_read(
    p: &mut Pager,
    schema: &Schema,
    src: &Query,
    slots: &[SlotUse],
    fragments: &mut Vec<ReadFragment>,
) -> Result<Vec<ColSpec>, Error> {
    describe_read_with(p, schema, src, slots, false, fragments)
}

/// Whether a freshly parsed query may be served by a [[SelectPlan]].
/// Non-pullable shapes keep their unbound tree via [[describe_read_with]].
pub fn may_pull_plan(q: &Query) -> bool {
    if !q.subqueries.is_empty() || !q.ctes.is_empty() || !q.arms.is_empty() || !q.bounds.is_empty()
    {
        return false;
    }
    if !q.agg_args.is_empty()
        || has_win_syntax(q)
        || !q.group_by.is_empty()
        || q.distinct
        || q.having.is_some()
    {
        return false;
    }
    if q.sources.len() > 1 || q.order.len() > 1 || q.limit == Some(0) {
        return false;
    }
    if q.sources.len() == 1 && !q.sources[0].sql.is_empty() {
        return false;
    }
    !(!q.operands.is_empty() && !q.value_rows.is_empty())
}

/// A prepared read is described once in place, returning only the small
/// plan header so callers move or box the `Query` at most once.
#[derive(Debug)]
pub struct BoundPlan {
    pub head: PlanHead,
    pub storage: Vec<ColSpec>,
}

#[derive(Debug)]
pub struct CompiledRead {
    pub columns: Vec<ColSpec>,
    pub plan: Option<BoundPlan>,
}

pub fn compile_read(
    p: &mut Pager,
    schema: &Schema,
    q: &mut Query,
    slots: &[SlotUse],
    fragments: &mut Vec<ReadFragment>,
) -> Result<CompiledRead, Error> {
    let mut env = Scope {
        tables: Vec::new(),
        retained: 0,
        statements: 0,
        params: &[],
        pass: ReadPass::Describe(slots),
        hash_key: schema.hash_key,
        bindings: Vec::new(),
        visible: None,
        view_stack: Vec::new(),
        describe_only: false,
        no_values_merge: false,
        no_cte_cache: false,
        cte_cache_floor: 0,
        temp_desc: Vec::new(),
        outer: None,
        outer_extra: Vec::new(),
        used_outer: false,
        used_nondet: false,
        spec_work: 0,
        total_spec_work: 0,
        push_work: 0,
        correlated_execs: 0,
        min_non_trig_depth: u32::MAX,
        min_outer_depth: u32::MAX,
        outer_refs: Vec::new(),
        fragments: Vec::new(),
        tracking: false,
        resolved: Vec::new(),
        fts_plans: Vec::new(),
        schema_trust: SchemaTrust::Trusted,
        trust_check: TrustCheck::Enforce,
        saw_untrusted: false,
        trust_rejected: false,
    };
    let mut rel = relation();
    let mut sink = Output::memory();
    let _ = run_query(
        p,
        q,
        schema,
        &mut env,
        Run {
            destination: Destination::Typed,
            pull: true,
            header: false,
            exists_only: false,
            trusted_indexes: false,
            depth: 0,
            key_proj: KeyProj::None,
            pushed: PushedRef::Absent,
        },
        &mut rel,
        &mut sink,
    )?;
    *fragments = take_fragments(&mut env);
    let pull = rel.pull;
    let cols = std::mem::take(&mut rel.cols);
    let plan = if fragments.is_empty() {
        let storage = std::mem::take(&mut rel.storage);
        match select_plan(q, pull, &storage, schema)? {
            Some(head) => Some(BoundPlan { head, storage }),
            None => None,
        }
    } else {
        None
    };
    Ok(CompiledRead {
        columns: cols,
        plan,
    })
}

pub fn take_fragments(env: &mut Scope<'_>) -> Vec<ReadFragment> {
    std::mem::take(&mut env.fragments)
}
