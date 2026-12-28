//! `apps/bjq/fast/match.blood`.
use crate::*;

/// Whether an escaped object key decodes to any edge referenced by trie node.
pub(crate) fn escaped_key_matches_node(
    data: &[u8],
    ks: u64,
    ke: u64,
    plan: &FastPlan,
    node: TrieNode,
) -> bool {
    let mut ei: u64 = node.lo;
    while ei < node.hi {
        if escaped_body_eq_str(data, ks, ke, &plan.edge_keys[ei as usize]) {
            return true;
        }
        ei += 1;
    }
    false
}

/// Walks the JSON object opening at `at` against trie node `node_idx`, validating every byte via
/// `std.json` while capturing the last raw span for every referenced slot.
pub(crate) fn walk_trie(
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    node_idx: TrieId,
    depth: u64,
    track: CleanTrack,
    slots: &mut Vec<Span>,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> Option<u64> {
    if depth >= MAX_FAST_DEPTH || at >= data.len() as u64 || data[at as usize] != 123 {
        return None;
    }
    let node: TrieNode = plan.nodes[node_idx.raw as u64 as usize];
    let mut clean: bool = st.clean;
    let mut i: u64 = skip_ws_track(data, at.wrapping_add(1), &mut clean);
    if i >= data.len() as u64 {
        return None;
    }
    if data[i as usize] == 125 {
        st.clean = clean;
        return Some(i.wrapping_add(1));
    }
    let check_dup: bool = !matches!(track, CleanTrack::Ignore) && st.dup_ok;
    if check_dup {
        dup_push_obj(dup, depth);
    }
    let has_edges: bool = node.lo < node.hi;
    let len_mask: u64 = node.len_mask;
    let first_mask: u64 = node.first_mask;
    let has_long: bool = node.has_long;
    loop {
        if data[i as usize] != 34 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        let key_start: u64 = i.wrapping_add(1);
        let mut key_esc: bool = false;
        let kstop: u64 = stop_at_32(data, key_start);
        let key_end: u64 = if kstop < data.len() as u64 && data[kstop as usize] == 34 {
            kstop.wrapping_add(1)
        } else {
            match skip_str_info(data, i, &mut key_esc) {
                Some(value) => value,
                None => {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
            }
        };
        let edge: Option<EdgeMeta> = if has_edges {
            if key_esc {
                if escaped_key_matches_node(data, key_start, key_end.wrapping_sub(1), plan, node) {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
                None
            } else {
                let kend: u64 = key_end.wrapping_sub(1);
                let klen: u64 = kend.wrapping_sub(key_start);
                let len_ok: bool = if klen < 64 {
                    (len_mask & 1u64.wrapping_shl(klen as u32)) != 0
                } else {
                    has_long
                };
                if len_ok {
                    let b0: u8 = if klen > 0 {
                        data[key_start as usize]
                    } else {
                        0
                    };
                    if (first_mask & 1u64.wrapping_shl((b0 & 63) as u64 as u32)) != 0 {
                        find_trie_edge(data, key_start, kend, plan, node)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        } else {
            None
        };
        if key_esc {
            clean = false;
        }
        if check_dup && st.dup_ok {
            if key_esc || !dup_add(dup, depth, data, key_start, key_end.wrapping_sub(1)) {
                st.dup_ok = false;
                clean = false;
            }
        }
        i = skip_ws_track(data, key_end, &mut clean);
        if i >= data.len() as u64 || data[i as usize] != 58 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        let value_at: u64 = skip_ws_track(data, i.wrapping_add(1), &mut clean);
        if let Some(em) = edge {
            if let Some(child) = em.child {
                st.present = st.present & !em.sub_mask;
                if value_at >= data.len() as u64 {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
                let vc: u8 = data[value_at as usize];
                if vc == 123 {
                    st.clean = clean;
                    let end: u64 = match walk_trie(
                        data,
                        value_at,
                        plan,
                        child,
                        depth.wrapping_add(1),
                        track,
                        slots,
                        st,
                        dup,
                    ) {
                        Some(value) => value,
                        None => {
                            if check_dup {
                                dup_pop_obj(dup, depth);
                            }
                            return None;
                        }
                    };
                    clean = st.clean;
                    if let Some(slot) = em.slot {
                        record_slot(slots, st, slot, value_at, end, false);
                    }
                    i = skip_ws_track(data, end, &mut clean);
                } else if vc == 110 {
                    let mut cur: u64 = value_at;
                    match rt::json::lex(data, &mut cur) {
                        rt::json::Token::Null => {}
                        _ => {
                            if check_dup {
                                dup_pop_obj(dup, depth);
                            }
                            return None;
                        }
                    }
                    if let Some(slot) = em.slot {
                        record_slot(slots, st, slot, value_at, cur, true);
                    }
                    i = skip_ws_track(data, cur, &mut clean);
                } else {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
            } else {
                if value_at >= data.len() as u64 {
                    if check_dup {
                        dup_pop_obj(dup, depth);
                    }
                    return None;
                }
                let vc: u8 = data[value_at as usize];
                let mut is_plain: bool = true;
                let end: u64 = if vc == 34 {
                    let vstop: u64 = stop_at_32(data, value_at.wrapping_add(1));
                    if vstop < data.len() as u64 && data[vstop as usize] == 34 {
                        vstop.wrapping_add(1)
                    } else {
                        let mut esc: bool = false;
                        let se: u64 = match skip_str_info(data, value_at, &mut esc) {
                            Some(value) => value,
                            None => {
                                if check_dup {
                                    dup_pop_obj(dup, depth);
                                }
                                return None;
                            }
                        };
                        if esc {
                            is_plain = false;
                            clean = false;
                        }
                        se
                    }
                } else {
                    if vc == 123 || vc == 91 {
                        is_plain = false;
                    }
                    st.clean = clean;
                    let se: u64 =
                        match skip_val(data, value_at, depth.wrapping_add(1), track, st, dup) {
                            Some(value) => value,
                            None => {
                                if check_dup {
                                    dup_pop_obj(dup, depth);
                                }
                                return None;
                            }
                        };
                    clean = st.clean;
                    se
                };
                if let Some(slot) = em.slot {
                    record_slot(slots, st, slot, value_at, end, is_plain);
                }
                i = skip_ws_track(data, end, &mut clean);
            }
        } else {
            if value_at >= data.len() as u64 {
                if check_dup {
                    dup_pop_obj(dup, depth);
                }
                return None;
            }
            let vc: u8 = data[value_at as usize];
            let end: u64 = if vc == 34 {
                let vstop: u64 = stop_at_32(data, value_at.wrapping_add(1));
                if vstop < data.len() as u64 && data[vstop as usize] == 34 {
                    vstop.wrapping_add(1)
                } else {
                    let mut esc: bool = false;
                    let se: u64 = match skip_str_info(data, value_at, &mut esc) {
                        Some(value) => value,
                        None => {
                            if check_dup {
                                dup_pop_obj(dup, depth);
                            }
                            return None;
                        }
                    };
                    if esc {
                        clean = false;
                    }
                    se
                }
            } else if vc != 123 && vc != 91 {
                match skip_scalar_fast(data, value_at, track, false, &mut clean) {
                    Some(value) => value,
                    None => {
                        if check_dup {
                            dup_pop_obj(dup, depth);
                        }
                        return None;
                    }
                }
            } else {
                st.clean = clean;
                let sub: Option<u64> = if vc == 123 {
                    skip_object_val(data, value_at, depth.wrapping_add(1), track, st, dup)
                } else {
                    skip_array_val(data, value_at, depth.wrapping_add(1), track, st, dup)
                };
                let se: u64 = match sub {
                    Some(value) => value,
                    None => {
                        if check_dup {
                            dup_pop_obj(dup, depth);
                        }
                        return None;
                    }
                };
                clean = st.clean;
                se
            };
            i = skip_ws_track(data, end, &mut clean);
        }
        if i >= data.len() as u64 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        if data[i as usize] == 125 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            st.clean = clean;
            return Some(i.wrapping_add(1));
        }
        if data[i as usize] != 44 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
        i = skip_ws_track(data, i.wrapping_add(1), &mut clean);
        if i >= data.len() as u64 {
            if check_dup {
                dup_pop_obj(dup, depth);
            }
            return None;
        }
    }
}

// ------------------------------------------------------------------ predicate evaluation
#[inline]
pub(crate) fn apply_cmp_ord(op: CmpOp, ord: Ordering) -> bool {
    match op {
        CmpOp::Eq => matches!(ord, Ordering::Equal),
        CmpOp::Ne => !matches!(ord, Ordering::Equal),
        CmpOp::Lt => matches!(ord, Ordering::Less),
        CmpOp::Le => !matches!(ord, Ordering::Greater),
        CmpOp::Gt => matches!(ord, Ordering::Greater),
        CmpOp::Ge => !matches!(ord, Ordering::Less),
    }
}

pub(crate) const POW10: [f64; 16] = [
    1.0,
    10.0,
    100.0,
    1000.0,
    10000.0,
    100000.0,
    1000000.0,
    10000000.0,
    100000000.0,
    1000000000.0,
    10000000000.0,
    100000000000.0,
    1000000000000.0,
    10000000000000.0,
    100000000000000.0,
    1000000000000000.0,
];

pub(crate) fn cmp_int_slice_str(data: &[u8], start: u64, end: u64, rhs_canon: &str) -> Ordering {
    let mut neg_a: bool = data[start as usize] == 45;
    let mut a_from: u64 = if neg_a { start + 1 } else { start };
    while a_from + 1 < end && data[a_from as usize] == 48 {
        a_from = a_from + 1;
    }
    let a_len: u64 = end - a_from;
    if neg_a && a_len == 1 && data[a_from as usize] == 48 {
        neg_a = false;
    }
    let neg_b: bool = !rhs_canon.is_empty() && rhs_canon.as_bytes()[0] == b'-';
    let b_from: u64 = if neg_b { 1 } else { 0 };
    let b_len: u64 = rhs_canon.len() as u64 - b_from;
    if neg_a && !neg_b {
        return Ordering::Less;
    }
    if !neg_a && neg_b {
        return Ordering::Greater;
    }
    let mut mag: Ordering = a_len.cmp(&b_len);
    if matches!(mag, Ordering::Equal) {
        for i in 0..a_len {
            let ca: u8 = data[(a_from + i) as usize];
            let cb: u8 = rhs_canon.as_bytes()[(b_from + i) as usize];
            if ca != cb {
                mag = if ca < cb {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
                break;
            }
        }
    }
    if neg_a {
        match mag {
            Ordering::Less => Ordering::Greater,
            Ordering::Greater => Ordering::Less,
            Ordering::Equal => Ordering::Equal,
        }
    } else {
        mag
    }
}

#[inline]
pub(crate) fn cmp_num_slice(data: &[u8], start: u64, end: u64, rhs: &NumLit) -> Option<Ordering> {
    let neg: bool = data[start as usize] == 45;
    let mut p: u64 = if neg { start.wrapping_add(1) } else { start };
    let mut acc: u64 = 0;
    let mut count: u64 = 0;
    while p < end {
        let c: u8 = data[p as usize];
        if !is_digit(c) {
            break;
        }
        if count < 18 {
            acc = acc.wrapping_mul(10).wrapping_add(c.wrapping_sub(48) as u64);
        }
        count = count.wrapping_add(1);
        p = p.wrapping_add(1);
    }
    if p == end {
        if count <= 18 {
            let lv: i64 = if neg {
                0i64.wrapping_sub(acc as i64)
            } else {
                acc as i64
            };
            if rhs.has_i64 {
                return Some(lv.cmp(&rhs.ival));
            }
            if rhs.is_int {
                return Some(cmp_int_slice_str(data, start, end, &rhs.text));
            }
            if count <= 15 && rhs.exact_f64 {
                return Some(cmp_f64(lv as f64, rhs.fval));
            }
            return None;
        }
        if rhs.is_int {
            return Some(cmp_int_slice_str(data, start, end, &rhs.text));
        }
        return None;
    }
    if data[p as usize] == 46 && rhs.exact_f64 {
        if let Some(fv) = parse_f64_slice(data, start, end) {
            return Some(cmp_f64(fv, rhs.fval));
        }
    }
    None
}

#[inline]
pub(crate) fn cmp_str_bytes(data: &[u8], from: u64, to: u64, rhs: &str) -> Ordering {
    let alen: u64 = to - from;
    let n: u64 = if alen < rhs.len() as u64 {
        alen
    } else {
        rhs.len() as u64
    };
    let mut i: u64 = 0;
    while i < n {
        let ca: u8 = data[(from + i) as usize];
        let cb: u8 = rhs.as_bytes()[i as usize];
        if ca != cb {
            return if ca < cb {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        i = i + 1;
    }
    alen.cmp(&(rhs.len() as u64))
}

#[inline]
pub(crate) fn raw_kind_rank(c: u8) -> u8 {
    if c == 110 {
        0
    } else if c == b'f' || c == 116 {
        1
    } else if c == b'-' || is_digit(c) {
        2
    } else if c == b'"' {
        3
    } else if c == b'[' {
        4
    } else {
        5
    }
}

#[inline]
pub(crate) fn lit_rank(rhs: &Lit) -> u8 {
    match rhs {
        Lit::Null => 0,
        Lit::Bool(..) => 1,
        Lit::Num(..) => 2,
        Lit::Str(..) => 3,
    }
}

pub(crate) fn eval_cmp(
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    slot: SlotId,
    op: CmpOp,
    rhs: &Lit,
) -> Option<bool> {
    let bit: u64 = slot.bit();
    let rb: u8 = lit_rank(rhs);
    if (st.present & bit) == 0 {
        let ord: Ordering = if rb == 0 {
            Ordering::Equal
        } else {
            Ordering::Less
        };
        return Some(apply_cmp_ord(op, ord));
    }
    let sp: Span = slots[slot.index() as usize];
    let c: u8 = data[sp.start as usize];
    let ra: u8 = raw_kind_rank(c);
    if ra != rb {
        let ord: Ordering = if ra < rb {
            Ordering::Less
        } else {
            Ordering::Greater
        };
        return Some(apply_cmp_ord(op, ord));
    }
    match rhs {
        Lit::Null => Some(apply_cmp_ord(op, Ordering::Equal)),
        Lit::Bool(bv) => Some(apply_cmp_ord(op, (c == 116).cmp(bv))),
        Lit::Num(nl) => match cmp_num_slice(data, sp.start, sp.end, nl) {
            Some(ord) => Some(apply_cmp_ord(op, ord)),
            None => None,
        },
        Lit::Str(rs) => {
            if (st.plain & bit) != 0 {
                if matches!(op, CmpOp::Eq) {
                    Some(key_matches(data, sp.start + 1, sp.end - 1, rs))
                } else if matches!(op, CmpOp::Ne) {
                    Some(!key_matches(data, sp.start + 1, sp.end - 1, rs))
                } else {
                    Some(apply_cmp_ord(
                        op,
                        cmp_str_bytes(data, sp.start + 1, sp.end - 1, rs),
                    ))
                }
            } else {
                Some(apply_cmp_ord(
                    op,
                    cmp_escaped_body_str(data, sp.start + 1, sp.end - 1, rs),
                ))
            }
        }
    }
}

pub(crate) fn eval_pred(
    data: &[u8],
    plan: &FastPlan,
    slots: &Vec<Span>,
    st: WalkState,
    idx: PredId,
) -> Option<bool> {
    match &plan.preds[idx.raw as usize] {
        PredNode::Cmp { slot, op, rhs } => eval_cmp(data, slots, st, *slot, *op, rhs),
        PredNode::Truthy(slot) => {
            let bit: u64 = slot.bit();
            if (st.present & bit) == 0 {
                return Some(false);
            }
            let c: u8 = data[slots[slot.index() as usize].start as usize];
            Some(c != 110 && c != b'f')
        }
        PredNode::Not(inner) => match eval_pred(data, plan, slots, st, *inner) {
            Some(value) => Some(!value),
            None => None,
        },
        PredNode::And { left, right } => match eval_pred(data, plan, slots, st, *left) {
            Some(lv) => {
                if !lv {
                    Some(false)
                } else {
                    eval_pred(data, plan, slots, st, *right)
                }
            }
            None => None,
        },
        PredNode::Or { left, right } => match eval_pred(data, plan, slots, st, *left) {
            Some(lv) => {
                if lv {
                    Some(true)
                } else {
                    eval_pred(data, plan, slots, st, *right)
                }
            }
            None => None,
        },
    }
}

// ------------------------------------------------------------------ emitting
pub(crate) fn emit_single_slot(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    slot: SlotId,
    style: EmitStyle,
    end: u64,
) -> StepOutcome {
    let raw: bool = !matches!(style, EmitStyle::Json);
    let join: bool = matches!(style, EmitStyle::Join);
    let bit: u64 = slot.bit();
    if (st.present & bit) == 0 {
        rt::push_bytes(out, "null".as_bytes());
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: false };
    }
    let sp: Span = slots[slot.index() as usize];
    let is_plain: bool = (st.plain & bit) != 0;
    let c: u8 = data[sp.start as usize];
    if c == b'"' {
        push_str_span(out, data, sp.start, sp.end, !is_plain, raw);
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    if !is_plain {
        return StepOutcome::Fallback;
    }
    if (c == b'-' || is_digit(c)) && needs_dec_reformat(data, sp.start, sp.end) {
        return StepOutcome::Fallback;
    }
    rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
    if !join {
        rt::push_byte(out, 10);
    }
    StepOutcome::Emitted {
        end,
        truthy: c != 110 && c != b'f',
    }
}

#[inline]
pub(crate) fn push_slot_json(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    slot: SlotId,
) -> bool {
    let bit = slot.bit();
    if (st.present & bit) == 0 {
        rt::push_bytes(out, "null".as_bytes());
        return true;
    }
    let sp: Span = slots[slot.index() as usize];
    let c: u8 = data[sp.start as usize];
    if (st.plain & bit) != 0 {
        if (c == b'-' || is_digit(c)) && needs_dec_reformat(data, sp.start, sp.end) {
            return false;
        }
        rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
        return true;
    }
    if c != b'"' {
        return false;
    }
    if json_str_span_canonical(data, sp.start, sp.end) {
        rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
    } else {
        push_canonical_json_str_span(out, data, sp.start, sp.end);
    }
    true
}

#[inline]
pub(crate) fn push_slot_type_json(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    slot: SlotId,
) {
    let c: u8 = if (st.present & slot.bit()) == 0 {
        b'n'
    } else {
        data[slots[slot.index() as usize].start as usize]
    };
    rt::push_byte(out, b'"');
    rt::push_bytes(out, raw_type_tag(c).as_bytes());
    rt::push_byte(out, b'"');
}

#[inline]
pub(crate) fn push_alt_field(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    alts: &Vec<SlotId>,
    tail: &AltTail,
    mode: AltMode,
) -> bool {
    for &s in alts.iter() {
        if (st.present & s.bit()) != 0 {
            let c: u8 = data[slots[s.index() as usize].start as usize];
            if c != b'n' && c != b'f' {
                return match mode {
                    AltMode::TypeName => {
                        push_slot_type_json(out, data, slots, st, s);
                        true
                    }
                    AltMode::Value => push_slot_json(out, data, slots, st, s),
                };
            }
        }
    }
    match tail {
        AltTail::Slot(s) => match mode {
            AltMode::TypeName => {
                push_slot_type_json(out, data, slots, st, *s);
                true
            }
            AltMode::Value => push_slot_json(out, data, slots, st, *s),
        },
        AltTail::Const(raw) => {
            rt::push_bytes(out, raw.as_bytes());
            true
        }
    }
}

pub(crate) fn emit_construct(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    fields: &Vec<ProjField>,
    suffix: &str,
    proj_mask: u64,
    end: u64,
    root_len: u64,
) -> StepOutcome {
    let mut rem: u64 = st.present & proj_mask & !st.plain;
    while rem != 0 {
        let s: u64 = rem.trailing_zeros() as u64;
        if data[slots[s as usize].start as usize] != 34 {
            return StepOutcome::Fallback;
        }
        rem = rem & (rem - 1);
    }
    let saved: u64 = out.len() as u64;
    for i in 0..fields.len() as u64 {
        rt::push_bytes(out, fields[i as usize].prefix.as_bytes());
        let ok: bool = match &fields[i as usize].src {
            FieldSrc::Slot(slot) => push_slot_json(out, data, slots, st, *slot),
            FieldSrc::Const(raw) => {
                rt::push_bytes(out, raw.as_bytes());
                true
            }
            FieldSrc::RootLen => {
                rt::bytes::bytes_::push_u64(out, root_len);
                true
            }
            FieldSrc::Arith(spec) => push_field_arith(out, data, slots, st, spec),
            FieldSrc::Cmp { slot, op, rhs } => match eval_cmp(data, slots, st, *slot, *op, rhs) {
                Some(hit) => {
                    rt::push_bytes(out, (if hit { "true" } else { "false" }).as_bytes());
                    true
                }
                None => false,
            },
            FieldSrc::Alt {
                slots: alts,
                tail,
                mode,
            } => push_alt_field(out, data, slots, st, alts, tail, *mode),
        };
        if !ok {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
    }
    rt::push_bytes(out, suffix.as_bytes());
    StepOutcome::Emitted { end, truthy: true }
}

pub(crate) fn emit_template(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    mode: TemplateMode,
    fields: &Vec<ProjField>,
    suffix: &str,
    proj_mask: u64,
    end: u64,
) -> StepOutcome {
    let is_interp: bool = matches!(mode, TemplateMode::Interp);
    let is_csv: bool = matches!(mode, TemplateMode::Csv);
    let mut rem: u64 = st.present & proj_mask & !st.plain;
    while rem != 0 {
        if !is_interp || data[slots[rem.trailing_zeros() as u64 as usize].start as usize] != 34 {
            return StepOutcome::Fallback;
        }
        rem = rem & (rem - 1);
    }
    let saved: u64 = out.len() as u64;
    for i in 0..fields.len() as u64 {
        if !is_interp {
            if i > 0 {
                rt::push_byte(out, if is_csv { b',' } else { b'\t' });
            }
        } else {
            let pfx = &fields[i as usize].prefix;
            if !pfx.is_empty() {
                rt::push_bytes(out, pfx.as_bytes());
            }
        }
        let FieldSrc::Slot(slot) = &fields[i as usize].src else {
            continue;
        };
        let bit: u64 = slot.bit();
        if (st.present & bit) == 0 {
            if is_interp {
                rt::push_bytes(out, "null".as_bytes());
            }
            continue;
        }
        let sp: Span = slots[slot.index() as usize];
        let c: u8 = data[sp.start as usize];
        if c == b'"' {
            if (st.plain & bit) != 0 {
                rt::push_bytes(
                    out,
                    if is_csv {
                        &data[sp.start as usize..sp.end as usize]
                    } else {
                        &data[(sp.start + 1) as usize..(sp.end - 1) as usize]
                    },
                );
            } else {
                push_unescaped_json_str_span(out, data, sp.start, sp.end);
            }
        } else if c == b'n' {
            if is_interp {
                rt::push_bytes(out, "null".as_bytes());
            }
        } else if c == b't' || c == b'f' {
            rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
        } else if (c == b'-' || is_digit(c)) && !needs_dec_reformat(data, sp.start, sp.end) {
            rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
        } else {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
    }
    if suffix.len() == 1 {
        rt::push_byte(out, suffix.as_bytes()[0]);
    } else if !suffix.is_empty() {
        rt::push_bytes(out, suffix.as_bytes());
    }
    StepOutcome::Emitted { end, truthy: true }
}
