//! `apps/bjq/fast/doc.blood`.
use crate::*;

pub(crate) fn skip_count_array(data: &[u8], at: u64) -> Option<(u64, u64)> {
    let n: u64 = data.len() as u64;
    let mut i: u64 = skip_ws_fast(data, at + 1);
    if i >= n {
        return None;
    }
    let mut count: u64 = 0;
    if data[i as usize] != b']' {
        loop {
            if data[i as usize] == b'"' {
                let stop: u64 = stop_at_32(data, i + 1);
                i = if stop < n && data[stop as usize] == b'"' {
                    stop + 1
                } else {
                    skip_val_iter(data, i, 1)?
                };
            } else {
                i = skip_val_iter(data, i, 1)?;
            }
            count += 1;
            i = skip_ws_fast(data, i);
            if i >= n {
                return None;
            }
            if data[i as usize] == b']' {
                break;
            }
            if data[i as usize] != b',' {
                return None;
            }
            i = skip_ws_fast(data, i + 1);
            if i >= n {
                return None;
            }
        }
    }
    Some((count, i + 1))
}

// ------------------------------------------------------------------ zero-DOM array plans
#[derive(Clone, Copy, Debug)]
pub(crate) struct ArrRunState {
    pub(crate) found: bool,
    pub(crate) emitted_any: bool,
    pub(crate) last_truthy: bool,
    pub(crate) add_raw: bool,
    pub(crate) count: u64,
    pub(crate) add_seen: u64,
    pub(crate) add_first: Span,
    pub(crate) add_sum: f64,
    pub(crate) root_len: u64,
}

#[inline]
pub(crate) fn match_elem_at(
    data: &[u8],
    at: u64,
    elem_depth: u64,
    fp: &FastPlan,
    slots: &mut Vec<Span>,
    st: &mut WalkState,
    dup: &mut DupScratch,
    keep: &mut bool,
) -> Option<u64> {
    if !matches!(fp.clean_track, CleanTrack::Ignore) {
        dup_reset(dup);
    }
    let end: u64 = match walk_trie(
        data,
        at,
        fp,
        TRIE_ROOT,
        elem_depth,
        fp.clean_track,
        slots,
        st,
        dup,
    ) {
        Some(value) => value,
        None => return None,
    };
    *keep = match fp.pred_root {
        Some(pr) => match eval_pred(data, fp, slots, *st, pr) {
            Some(value) => value,
            None => return None,
        },
        None => true,
    };
    Some(end)
}

#[inline]
pub(crate) fn add_f64_val(
    fv: f64,
    sp: Span,
    is_raw: bool,
    inf: f64,
    ars: &mut ArrRunState,
) -> bool {
    if fv.is_nan() || fv == inf || fv == -inf {
        return false;
    }
    if ars.add_seen == 0 {
        ars.add_first = sp;
        ars.add_raw = is_raw;
        ars.add_sum = fv;
        ars.add_seen = 1;
    } else {
        let next_sum: f64 = ars.add_sum + fv;
        if next_sum.is_nan() || next_sum == inf || next_sum == -inf {
            return false;
        }
        ars.add_sum = next_sum;
        ars.add_seen = ars.add_seen + 1;
    }
    true
}

#[inline]
pub(crate) fn add_num_span(data: &[u8], sp: Span, inf: f64, ars: &mut ArrRunState) -> bool {
    let vc: u8 = data[sp.start as usize];
    if vc == 110 {
        return true;
    }
    if vc != 45 && !is_digit(vc) {
        return false;
    }
    let fv: f64 = match parse_f64_slice(data, sp.start, sp.end) {
        Some(value) => value,
        // The scanner already validated the token. Match text_f64 for longer decimals and exponents.
        None => match rt::num::parse_f64_bytes(&data[sp.start as usize..sp.end as usize]) {
            Ok(v) => v,
            Err(_) => return false,
        },
    };
    add_f64_val(fv, sp, true, inf, ars)
}

#[inline]
pub(crate) fn eval_pair_f64(
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    op: BinOp,
    ls: SlotId,
    rs: SlotId,
) -> Option<f64> {
    if (st.present & (ls.bit() | rs.bit())) != (ls.bit() | rs.bit()) {
        return None;
    }
    let la: Span = slots[ls.index() as usize];
    let rb: Span = slots[rs.index() as usize];
    let ca: u8 = data[la.start as usize];
    let cb: u8 = data[rb.start as usize];
    if (ca != b'-' && !is_digit(ca)) || (cb != b'-' && !is_digit(cb)) {
        return None;
    }
    let fa: f64 = parse_f64_slice(data, la.start, la.end)?;
    let fb: f64 = parse_f64_slice(data, rb.start, rb.end)?;
    let fv: f64 = match op {
        BinOp::Mul => fa * fb,
        BinOp::Add => fa + fb,
        BinOp::Sub => fa - fb,
        _ => return None,
    };
    let inf: f64 = 1.0 / 0.0;
    if fv.is_nan() || fv == inf || fv == -inf {
        None
    } else {
        Some(fv)
    }
}

#[inline]
pub(crate) fn add_pair_slots(
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    op: BinOp,
    ls: SlotId,
    rs: SlotId,
    inf: f64,
    ars: &mut ArrRunState,
) -> bool {
    let Some(fv) = eval_pair_f64(data, slots, st, op, ls, rs) else {
        return false;
    };
    add_f64_val(fv, slots[ls.index() as usize], false, inf, ars)
}

pub(crate) fn run_array_elems(
    out: &mut Bytes,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    depth: u64,
    aplan: &ArrayFastPlan,
    fmt: Format,
    style: EmitStyle,
    ars: &mut ArrRunState,
) -> Option<u64> {
    if depth >= MAX_FAST_DEPTH || at >= data.len() as u64 || data[at as usize] != 91 {
        return None;
    }
    let mut i: u64 = skip_json_space(data, at.wrapping_add(1));
    if i >= data.len() as u64 {
        return None;
    }
    ars.found = true;
    ars.emitted_any = false;
    ars.last_truthy = false;
    ars.count = 0;
    ars.add_seen = 0;
    ars.add_sum = 0.0;
    let is_map: bool = matches!(aplan.agg, ArrayAgg::Map);
    if is_map {
        let rem: u64 = (data.len() as u64).wrapping_sub(at);
        let is_whole: bool =
            matches!(&aplan.elem, Some(fp) if matches!(fp.emit, EmitKind::WholeObject));
        let hint: u64 = if is_whole { rem } else { rem >> 2u64 };
        bytes_reserve(out, if hint > 4_194_304 { 4_194_304 } else { hint });
        rt::push_byte(out, b'[');
    }
    if data[i as usize] == 93 {
        if is_map {
            rt::push_byte(out, b']');
        }
        return Some(i.wrapping_add(1));
    }
    let elem_depth: u64 = depth.wrapping_add(1);
    // Hoist the `FastPlan` match out of the loop to avoid copying/binding it per element; reuses
    // `walk_trie` and `emit_single_slot` directly (no duplicate JSON parser).
    let inf: f64 = 1.0 / 0.0;
    if matches!(aplan.agg, ArrayAgg::AddSelf)
        || (matches!(aplan.agg, ArrayAgg::Count)
            && (aplan.count_any_obj || matches!(aplan.elem, None)))
    {
        loop {
            if matches!(aplan.agg, ArrayAgg::AddSelf) {
                let mut dummy: bool = true;
                let end: u64 = skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut dummy)?;
                if !add_num_span(data, Span { start: i, end }, inf, ars) {
                    return None;
                }
                i = end;
            } else {
                let mut st: WalkState = WalkState {
                    present: 0,
                    plain: 0,
                    clean: true,
                    dup_ok: true,
                };
                i = if aplan.count_any_obj {
                    if data[i as usize] != 123 {
                        return None;
                    }
                    skip_object_val(data, i, elem_depth, CleanTrack::Ignore, &mut st, dup)?
                } else {
                    skip_val(data, i, elem_depth, CleanTrack::Ignore, &mut st, dup)?
                };
                ars.count = ars.count.wrapping_add(1);
            }
            i = skip_ws_fast(data, i);
            if i >= data.len() as u64 {
                return None;
            }
            if data[i as usize] == 93 {
                return Some(i.wrapping_add(1));
            }
            if data[i as usize] != 44 {
                return None;
            }
            i = skip_ws_fast(data, i.wrapping_add(1));
            if i >= data.len() as u64 {
                return None;
            }
        }
    }
    if matches!(aplan.elem, None) && matches!(aplan.agg, ArrayAgg::Stream) {
        let rem: u64 = (data.len() as u64).wrapping_sub(at);
        bytes_reserve(out, if rem > 4_194_304 { 4_194_304 } else { rem });
        loop {
            let mut span_end: u64 = 0;
            let res: StepOutcome = if fmt.compact {
                fast_identity_compact_at(out, dup, data, i, false, style, &mut span_end)
            } else {
                fast_identity_pretty_at(out, dup, data, i, false, style)
            };
            let StepOutcome::Emitted { end, truthy } = res else {
                return None;
            };
            if span_end != 0 {
                rt::push_bytes(out, &data[i as usize..span_end as usize]);
                if !matches!(style, EmitStyle::Join) {
                    rt::push_byte(out, b'\n');
                }
            }
            ars.emitted_any = true;
            ars.last_truthy = truthy;
            i = skip_ws_fast(data, end);
            if i >= data.len() as u64 {
                return None;
            }
            if data[i as usize] == 93 {
                return Some(i.wrapping_add(1));
            }
            if data[i as usize] != 44 {
                return None;
            }
            i = skip_ws_fast(data, i.wrapping_add(1));
            if i >= data.len() as u64 {
                return None;
            }
        }
    }
    let Some(fp) = &aplan.elem else {
        return None;
    };
    let map_fmt: Format = Format {
        compact: true,
        sorted: fmt.sorted,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    let no_pred: bool =
        matches!(fp.pred_root, None) && matches!(fp.clean_track, CleanTrack::Ignore);
    let is_raw: bool = matches!(style, EmitStyle::Raw);
    if no_pred
        && matches!(aplan.agg, ArrayAgg::Stream)
        && let EmitKind::SingleField(slot) = &fp.emit
    {
        let bit: u64 = slot.bit();
        let sidx: u64 = slot.index();
        loop {
            let mut st: WalkState = WalkState {
                present: 0,
                plain: 0,
                clean: true,
                dup_ok: true,
            };
            let end: u64 = walk_trie(
                data,
                i,
                fp,
                TRIE_ROOT,
                elem_depth,
                CleanTrack::Ignore,
                slots,
                &mut st,
                dup,
            )?;
            if is_raw
                && (st.present & bit) != 0
                && (st.plain & bit) != 0
                && data[slots[sidx as usize].start as usize] == 34
            {
                let sp: Span = slots[sidx as usize];
                rt::push_bytes(
                    out,
                    &data[sp.start.wrapping_add(1) as usize..sp.end.wrapping_sub(1) as usize],
                );
                rt::push_byte(out, 10);
                ars.emitted_any = true;
                ars.last_truthy = true;
            } else if let StepOutcome::Emitted { truthy, .. } =
                emit_single_slot(out, data, slots, st, *slot, style, end)
            {
                ars.emitted_any = true;
                ars.last_truthy = truthy;
            } else {
                return None;
            }
            i = skip_ws_fast(data, end);
            if i >= data.len() as u64 {
                return None;
            }
            if data[i as usize] == 93 {
                return Some(i.wrapping_add(1));
            }
            if data[i as usize] != 44 {
                return None;
            }
            i = skip_ws_fast(data, i.wrapping_add(1));
            if i >= data.len() as u64 {
                return None;
            }
        }
    }
    loop {
        let mut st: WalkState = WalkState {
            present: 0,
            plain: 0,
            clean: true,
            dup_ok: true,
        };
        let mut keep: bool = true;
        let end: u64 = if no_pred {
            walk_trie(
                data,
                i,
                fp,
                TRIE_ROOT,
                elem_depth,
                CleanTrack::Ignore,
                slots,
                &mut st,
                dup,
            )?
        } else {
            match_elem_at(data, i, elem_depth, fp, slots, &mut st, dup, &mut keep)?
        };
        if keep {
            match aplan.agg {
                ArrayAgg::Count => {
                    ars.count = ars.count.wrapping_add(1);
                }
                ArrayAgg::AddNum => match &fp.emit {
                    EmitKind::SingleField(slot) => {
                        if (st.present & slot.bit()) != 0
                            && !add_num_span(data, slots[slot.index() as usize], inf, ars)
                        {
                            return None;
                        }
                    }
                    EmitKind::Pair { op, left, right } => {
                        if !add_pair_slots(data, slots, st, *op, *left, *right, inf, ars) {
                            return None;
                        }
                    }
                    _ => return None,
                },
                ArrayAgg::Stream => {
                    let ok: bool = if is_raw
                        && let EmitKind::SingleField(slot) = &fp.emit
                        && (st.present & slot.bit()) != 0
                        && (st.plain & slot.bit()) != 0
                        && data[slots[slot.index() as usize].start as usize] == 34
                    {
                        let sp: Span = slots[slot.index() as usize];
                        rt::push_bytes(
                            out,
                            &data[sp.start.wrapping_add(1) as usize
                                ..sp.end.wrapping_sub(1) as usize],
                        );
                        rt::push_byte(out, 10);
                        ars.emitted_any = true;
                        ars.last_truthy = true;
                        true
                    } else if let StepOutcome::Emitted { truthy, .. } = emit_fast_hit(
                        out,
                        dup,
                        data,
                        i,
                        end,
                        slots,
                        st,
                        &fp.emit,
                        fmt,
                        style,
                        ars.root_len,
                    ) {
                        ars.emitted_any = true;
                        ars.last_truthy = truthy;
                        true
                    } else {
                        false
                    };
                    if !ok {
                        return None;
                    }
                }
                ArrayAgg::Map => {
                    if ars.emitted_any {
                        rt::push_byte(out, b',');
                    }
                    let StepOutcome::Emitted { .. } = emit_fast_hit(
                        out,
                        dup,
                        data,
                        i,
                        end,
                        slots,
                        st,
                        &fp.emit,
                        map_fmt,
                        EmitStyle::Json,
                        ars.root_len,
                    ) else {
                        return None;
                    };
                    if !out.is_empty() {
                        out.truncate((out.len() as u64).wrapping_sub(1) as usize);
                    }
                    ars.emitted_any = true;
                }
                ArrayAgg::AddSelf => {}
            }
        }
        i = skip_ws_fast(data, end);
        if i >= data.len() as u64 {
            return None;
        }
        if data[i as usize] == 93 {
            if is_map {
                rt::push_byte(out, b']');
            }
            return Some(i.wrapping_add(1));
        }
        if data[i as usize] != 44 {
            return None;
        }
        i = skip_ws_fast(data, i.wrapping_add(1));
        if i >= data.len() as u64 {
            return None;
        }
    }
}

pub(crate) fn walk_array_prefix(
    out: &mut Bytes,
    saved: u64,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    pidx: u64,
    aplan: &ArrayFastPlan,
    fmt: Format,
    style: EmitStyle,
    ars: &mut ArrRunState,
) -> Option<u64> {
    if pidx == aplan.prefix.len() as u64 {
        out.truncate(saved as usize);
        return run_array_elems(out, slots, dup, data, at, pidx, aplan, fmt, style, ars);
    }
    if pidx >= MAX_FAST_DEPTH || at >= data.len() as u64 || data[at as usize] != 123 {
        return None;
    }
    let want = &aplan.prefix[pidx as usize];
    let mut i: u64 = skip_json_space(data, at.wrapping_add(1));
    if i >= data.len() as u64 {
        return None;
    }
    if data[i as usize] == 125 {
        return Some(i.wrapping_add(1));
    }
    loop {
        if data[i as usize] != 34 {
            return None;
        }
        let ks: u64 = i.wrapping_add(1);
        let mut key_esc: bool = false;
        let ke: u64 = match skip_str_info(data, i, &mut key_esc) {
            Some(value) => value,
            None => return None,
        };
        let matched: bool = if !key_esc {
            key_matches(data, ks, ke.wrapping_sub(1), want)
        } else {
            if escaped_body_eq_str(data, ks, ke.wrapping_sub(1), want) {
                return None;
            }
            false
        };
        i = skip_json_space(data, ke);
        if i >= data.len() as u64 || data[i as usize] != 58 {
            return None;
        }
        let vat: u64 = skip_json_space(data, i.wrapping_add(1));
        if matched {
            ars.found = false;
            out.truncate(saved as usize);
            i = match walk_array_prefix(
                out,
                saved,
                slots,
                dup,
                data,
                vat,
                pidx.wrapping_add(1),
                aplan,
                fmt,
                style,
                ars,
            ) {
                Some(value) => value,
                None => return None,
            };
        } else {
            let mut st: WalkState = WalkState {
                present: 0,
                plain: 0,
                clean: true,
                dup_ok: true,
            };
            i = match skip_val(
                data,
                vat,
                pidx.wrapping_add(1),
                CleanTrack::Ignore,
                &mut st,
                dup,
            ) {
                Some(value) => value,
                None => return None,
            };
        }
        i = skip_json_space(data, i);
        if i >= data.len() as u64 {
            return None;
        }
        if data[i as usize] == 125 {
            return Some(i.wrapping_add(1));
        }
        if data[i as usize] != 44 {
            return None;
        }
        i = skip_json_space(data, i.wrapping_add(1));
        if i >= data.len() as u64 {
            return None;
        }
    }
}

/// Runs `aplan` over one JSON document opening at `at` in `data`, truncating `out` on fallback.
pub(crate) fn fast_array_at(
    out: &mut Bytes,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    aplan: &ArrayFastPlan,
    fmt: Format,
    style: EmitStyle,
) -> StepOutcome {
    let saved: u64 = out.len() as u64;
    let mut root_len: u64 = 0;
    if needs_root_len(aplan) {
        let mut lb: Bytes = Bytes::with_capacity(24);
        let StepOutcome::Emitted { .. } =
            fast_length_at(&mut lb, dup, data, at, true, EmitStyle::Join)
        else {
            return StepOutcome::Fallback;
        };
        let lv = &lb[..];
        for k in 0..lv.len() as u64 {
            root_len = root_len * 10 + (lv[k as usize] - 48) as u64;
        }
    }
    let mut ars: ArrRunState = ArrRunState {
        found: false,
        emitted_any: false,
        last_truthy: false,
        add_raw: true,
        count: 0,
        add_seen: 0,
        add_first: Span { start: 0, end: 0 },
        add_sum: 0.0,
        root_len,
    };
    let end: u64 = match walk_array_prefix(
        out, saved, slots, dup, data, at, 0, aplan, fmt, style, &mut ars,
    ) {
        Some(value) => value,
        None => {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
    };
    if !ars.found {
        out.truncate(saved as usize);
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    match aplan.agg {
        ArrayAgg::Stream => {
            if ars.emitted_any {
                StepOutcome::Emitted {
                    end,
                    truthy: ars.last_truthy,
                }
            } else {
                StepOutcome::Skipped(end)
            }
        }
        ArrayAgg::Map => {
            if !join {
                rt::push_byte(out, 10);
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        ArrayAgg::Count => {
            rt::bytes::bytes_::push_u64(out, ars.count);
            if !join {
                rt::push_byte(out, 10);
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        ArrayAgg::AddNum | ArrayAgg::AddSelf => {
            if ars.add_seen == 0 {
                if aplan.init_zero {
                    rt::push_byte(out, b'0');
                } else {
                    rt::push_bytes(out, "null".as_bytes());
                }
                if !join {
                    rt::push_byte(out, 10);
                }
                StepOutcome::Emitted {
                    end,
                    truthy: aplan.init_zero,
                }
            } else if ars.add_seen == 1 && ars.add_raw && !aplan.init_zero {
                if needs_dec_reformat(data, ars.add_first.start, ars.add_first.end) {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                rt::push_bytes(
                    out,
                    &data[ars.add_first.start as usize..ars.add_first.end as usize],
                );
                if !join {
                    rt::push_byte(out, 10);
                }
                StepOutcome::Emitted { end, truthy: true }
            } else {
                push_double(
                    out,
                    if aplan.init_zero {
                        0.0 + ars.add_sum
                    } else {
                        ars.add_sum
                    },
                );
                if !join {
                    rt::push_byte(out, 10);
                }
                StepOutcome::Emitted { end, truthy: true }
            }
        }
    }
}

// ------------------------------------------------------------------ zero-DOM whole-document plans
/// Iterative zero-DOM validator for nested values (`depth` 1..=128) avoiding recursion on deep
/// JSON trees so `deep.json | length` runs in O(1) extra memory without building a DOM.
pub(crate) fn skip_val_iter(data: &[u8], at: u64, init_depth: u64) -> Option<u64> {
    let n: u64 = data.len() as u64;
    if at >= n {
        return None;
    }
    let c0: u8 = data[at as usize];
    let mut esc: bool = false;
    if c0 == b'"' {
        return skip_str_fast(data, at, &mut esc);
    }
    if c0 != b'{' && c0 != b'[' {
        return skip_scalar_fast(data, at, CleanTrack::Ignore, false, &mut esc);
    }
    let mut lo: u64 = 0;
    let mut hi: u64 = 0;
    let mut depth: u64 = 0;
    let mut mode: IdMode = IdMode::Value;
    let mut i: u64 = at;
    loop {
        match mode {
            IdMode::Value => {
                i = skip_ws_fast(data, i);
                if i >= n {
                    return None;
                }
                let c: u8 = data[i as usize];
                if c == b'"' {
                    i = skip_str_fast(data, i, &mut esc)?;
                    mode = IdMode::After;
                } else if c == b'{' || c == b'[' {
                    if init_depth.wrapping_add(depth) >= MAX_FAST_DEPTH {
                        return None;
                    }
                    let is_obj: bool = c == b'{';
                    bstack_set(&mut lo, &mut hi, depth, is_obj);
                    depth = depth.wrapping_add(1);
                    i = skip_ws_fast(data, i.wrapping_add(1));
                    if i >= n {
                        return None;
                    }
                    if data[i as usize] == (if is_obj { b'}' } else { b']' }) {
                        i = i.wrapping_add(1);
                        depth = depth.wrapping_sub(1);
                        mode = IdMode::After;
                    } else {
                        mode = if is_obj { IdMode::Key } else { IdMode::Value };
                    }
                } else {
                    i = skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut esc)?;
                    mode = IdMode::After;
                }
            }
            IdMode::Key => {
                i = skip_ws_fast(data, i);
                if i >= n || data[i as usize] != b'"' {
                    return None;
                }
                i = skip_ws_fast(data, skip_str_fast(data, i, &mut esc)?);
                if i >= n || data[i as usize] != b':' {
                    return None;
                }
                i = i.wrapping_add(1);
                mode = IdMode::Value;
            }
            IdMode::After => {
                if depth == 0 {
                    return Some(i);
                }
                i = skip_ws_fast(data, i);
                if i >= n {
                    return None;
                }
                let is_obj: bool = bstack_is_obj(lo, hi, depth.wrapping_sub(1));
                let c: u8 = data[i as usize];
                if c == b',' {
                    i = i.wrapping_add(1);
                    mode = if is_obj { IdMode::Key } else { IdMode::Value };
                } else if (is_obj && c == b'}') || (!is_obj && c == b']') {
                    i = i.wrapping_add(1);
                    depth = depth.wrapping_sub(1);
                } else {
                    return None;
                }
            }
        }
    }
}

/// Zero-DOM `length` on arrays, objects (checking unique plain keys at level 0), plain ASCII
/// strings, and `null`. Child containers are validated iteratively without duplicate-key tracking.
pub(crate) fn fast_length_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n {
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    let c0: u8 = data[at as usize];
    if c0 == b'[' {
        let Some(pair) = skip_count_array(data, at) else {
            return StepOutcome::Fallback;
        };
        let (count, end) = pair;
        rt::bytes::bytes_::push_u64(out, count);
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    if c0 == b'{' {
        let mut i: u64 = skip_json_space(data, at.wrapping_add(1));
        if i >= n {
            return StepOutcome::Fallback;
        }
        let mut count: u64 = 0;
        if data[i as usize] != b'}' {
            dup_reset(dup);
            dup_push_obj(dup, 0);
            loop {
                if data[i as usize] != b'"' {
                    return StepOutcome::Fallback;
                }
                let ks: u64 = i.wrapping_add(1);
                let ke: u64 = match skip_plain_key(data, i) {
                    Some(e) => e,
                    None => return StepOutcome::Fallback,
                };
                if !dup_add(dup, 0, data, ks, ke.wrapping_sub(1)) {
                    return StepOutcome::Fallback;
                }
                i = skip_json_space(data, ke);
                if i >= n || data[i as usize] != b':' {
                    return StepOutcome::Fallback;
                }
                i = skip_json_space(data, i.wrapping_add(1));
                i = match skip_val_iter(data, i, 1) {
                    Some(e) => e,
                    None => return StepOutcome::Fallback,
                };
                count = count.wrapping_add(1);
                i = skip_json_space(data, i);
                if i >= n {
                    return StepOutcome::Fallback;
                }
                if data[i as usize] == b'}' {
                    break;
                }
                if data[i as usize] != b',' {
                    return StepOutcome::Fallback;
                }
                i = skip_json_space(data, i.wrapping_add(1));
                if i >= n {
                    return StepOutcome::Fallback;
                }
            }
        }
        rt::bytes::bytes_::push_u64(out, count);
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted {
            end: i.wrapping_add(1),
            truthy: true,
        };
    }
    if c0 == b'"' {
        let stop: u64 = rt::json::stop_at(data, at.wrapping_add(1));
        if stop < n && data[stop as usize] == b'"' {
            rt::bytes::bytes_::push_u64(out, stop.wrapping_sub(at.wrapping_add(1)));
            if !join {
                rt::push_byte(out, 10);
            }
            return StepOutcome::Emitted {
                end: stop.wrapping_add(1),
                truthy: true,
            };
        }
        return StepOutcome::Fallback;
    }
    if c0 == b'n' {
        let mut dummy: bool = true;
        if let Some(end) = skip_scalar_fast(data, at, CleanTrack::Ignore, eof, &mut dummy) {
            rt::push_byte(out, b'0');
            if !join {
                rt::push_byte(out, 10);
            }
            return StepOutcome::Emitted { end, truthy: true };
        }
    }
    StepOutcome::Fallback
}

/// Zero-DOM `keys` / `keys_unsorted` for objects (plain unique keys) and arrays.
pub(crate) fn fast_keys_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    sorted: bool,
    fmt: Format,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n {
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    let c0: u8 = data[at as usize];
    if c0 == b'{' {
        let mut i: u64 = skip_json_space(data, at.wrapping_add(1));
        if i >= n {
            return StepOutcome::Fallback;
        }
        if data[i as usize] == b'}' {
            rt::push_bytes(out, "[]".as_bytes());
            if !join {
                rt::push_byte(out, 10);
            }
            return StepOutcome::Emitted {
                end: i.wrapping_add(1),
                truthy: true,
            };
        }
        dup_reset(dup);
        dup_push_obj(dup, 0);
        loop {
            if data[i as usize] != b'"' {
                return StepOutcome::Fallback;
            }
            let ks: u64 = i.wrapping_add(1);
            let mut esc: bool = false;
            let Some(ke) = skip_str_fast(data, i, &mut esc) else {
                return StepOutcome::Fallback;
            };
            if esc || !dup_add(dup, 0, data, ks, ke.wrapping_sub(1)) {
                return StepOutcome::Fallback;
            }
            i = skip_ws_fast(data, ke);
            if i >= n || data[i as usize] != b':' {
                return StepOutcome::Fallback;
            }
            let Some(ve) = skip_val_iter(data, skip_ws_fast(data, i.wrapping_add(1)), 1) else {
                return StepOutcome::Fallback;
            };
            i = skip_ws_fast(data, ve);
            if i >= n {
                return StepOutcome::Fallback;
            }
            if data[i as usize] == b'}' {
                break;
            }
            if data[i as usize] != b',' {
                return StepOutcome::Fallback;
            }
            i = skip_ws_fast(data, i.wrapping_add(1));
            if i >= n {
                return StepOutcome::Fallback;
            }
        }
        let end: u64 = i.wrapping_add(1);
        let count: u64 = dup_depth0_count(dup);
        if fmt.compact {
            rt::push_byte(out, b'[');
        } else {
            push_open_arr_indent(out, 1, fmt);
        }
        let mut ord: [u64; 64] = [0u64; 64];
        let mut pfx: [u64; 64] = [0u64; 64];
        let mut big: Vec<u64> = Vec::new();
        let use_small: bool = sorted && count <= 64;
        if use_small {
            for k in 0u64..count {
                let s0: u64 = dup_depth0_start(dup, k);
                let e0: u64 = dup_depth0_end(dup, k);
                let pk: u64 = key_prefix_be(data, s0, e0);
                let mut j: u64 = k;
                while j > 0
                    && (pfx[j.wrapping_sub(1) as usize] > pk
                        || (pfx[j.wrapping_sub(1) as usize] == pk
                            && matches!(
                                cmp_raw_slices(
                                    data,
                                    dup_depth0_start(dup, ord[j.wrapping_sub(1) as usize]),
                                    dup_depth0_end(dup, ord[j.wrapping_sub(1) as usize]),
                                    s0,
                                    e0
                                ),
                                Ordering::Greater
                            )))
                {
                    ord[j as usize] = ord[j.wrapping_sub(1) as usize];
                    pfx[j as usize] = pfx[j.wrapping_sub(1) as usize];
                    j = j.wrapping_sub(1);
                }
                ord[j as usize] = k;
                pfx[j as usize] = pk;
            }
        } else if sorted {
            big = natural_order(count);
            rt::sure(rt::vec_::sort_by(
                &mut big,
                |&a, &b| -> Result<_, std::convert::Infallible> {
                    Ok(cmp_raw_slices(
                        data,
                        dup_depth0_start(dup, a),
                        dup_depth0_end(dup, a),
                        dup_depth0_start(dup, b),
                        dup_depth0_end(dup, b),
                    ))
                },
            ));
        }
        for k in 0u64..count {
            if k > 0 {
                if fmt.compact {
                    rt::push_byte(out, b',');
                } else {
                    push_comma_indent(out, 1, fmt);
                }
            }
            let idx: u64 = if use_small {
                ord[k as usize]
            } else if sorted {
                big[k as usize]
            } else {
                k
            };
            rt::push_bytes(
                out,
                &data[dup_depth0_start(dup, idx).wrapping_sub(1) as usize
                    ..dup_depth0_end(dup, idx).wrapping_add(1) as usize],
            );
        }
        if !fmt.compact {
            rt::push_byte(out, 10);
        }
        rt::push_byte(out, b']');
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    if c0 == b'[' {
        let Some(pair) = skip_count_array(data, at) else {
            return StepOutcome::Fallback;
        };
        let (count, end) = pair;
        if count == 0 {
            rt::push_bytes(out, "[]".as_bytes());
            if !join {
                rt::push_byte(out, 10);
            }
            return StepOutcome::Emitted { end, truthy: true };
        }
        if fmt.compact {
            rt::push_byte(out, b'[');
        } else {
            push_open_arr_indent(out, 1, fmt);
        }
        for k in 0..count {
            if k > 0 {
                if fmt.compact {
                    rt::push_byte(out, b',');
                } else {
                    push_comma_indent(out, 1, fmt);
                }
            }
            rt::bytes::bytes_::push_u64(out, k);
        }
        if !fmt.compact {
            rt::push_byte(out, 10);
        }
        rt::push_byte(out, b']');
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    StepOutcome::Fallback
}

pub(crate) fn fast_recurse_kind_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    style: EmitStyle,
    mask: u8,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n {
        return StepOutcome::Fallback;
    }
    let raw: bool = !matches!(style, EmitStyle::Json);
    let join: bool = matches!(style, EmitStyle::Join);
    let saved: u64 = out.len() as u64;
    let c0: u8 = data[at as usize];
    let strack: CleanTrack = if (mask & 4) != 0 {
        CleanTrack::Track
    } else {
        CleanTrack::Ignore
    };
    if c0 != b'{' && c0 != b'[' {
        let bit: u8 = if c0 == b'"' {
            8
        } else if c0 == b'n' {
            1
        } else if c0 == b't' || c0 == b'f' {
            2
        } else {
            4
        };
        if (mask & bit) != 0 {
            let mut d: u64 = 0;
            return fast_identity_compact_at(out, dup, data, at, eof, style, &mut d);
        }
        let mut esc: bool = false;
        let r = if c0 == b'"' {
            skip_str_fast(data, at, &mut esc)
        } else {
            skip_scalar_fast(data, at, CleanTrack::Ignore, eof, &mut esc)
        };
        return match r {
            Some(end) => StepOutcome::Skipped(end),
            None => StepOutcome::Fallback,
        };
    }
    dup_reset(dup);
    let mut lo: u64 = 0;
    let mut hi: u64 = 0;
    let mut depth: u64 = 0;
    let mut i: u64 = at;
    let mut visited: u64 = 0;
    let mut mode: IdMode = IdMode::Value;
    let mut emitted: bool = false;
    let mut last_truthy: bool = true;
    loop {
        match mode {
            IdMode::Value => {
                if visited >= MAX_LOOP_STEPS {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                visited = visited.wrapping_add(1);
                i = skip_ws_fast(data, i);
                if i >= n {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let c: u8 = data[i as usize];
                if c == b'"' {
                    let mut esc: bool = false;
                    let Some(end) = skip_str_fast(data, i, &mut esc) else {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    };
                    if (mask & 8) != 0 {
                        push_str_span(out, data, i, end, esc, raw);
                        if !join {
                            rt::push_byte(out, b'\n');
                        }
                        emitted = true;
                        last_truthy = true;
                    }
                    i = end;
                    mode = IdMode::After;
                } else if c == b'{' || c == b'[' {
                    if depth >= MAX_FAST_DEPTH {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    let is_obj: bool = c == b'{';
                    bstack_set(&mut lo, &mut hi, depth, is_obj);
                    depth = depth.wrapping_add(1);
                    i = skip_ws_fast(data, i.wrapping_add(1));
                    if i >= n {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    if data[i as usize] == (if is_obj { b'}' } else { b']' }) {
                        i = i.wrapping_add(1);
                        depth = depth.wrapping_sub(1);
                        mode = IdMode::After;
                    } else {
                        if is_obj {
                            dup_push_obj(dup, depth.wrapping_sub(1));
                        }
                        mode = if is_obj { IdMode::Key } else { IdMode::Value };
                    }
                } else {
                    let mut clean: bool = true;
                    let Some(se) = skip_scalar_fast(data, i, strack, false, &mut clean) else {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    };
                    let bit: u8 = if c == b'n' {
                        1
                    } else if c == b't' || c == b'f' {
                        2
                    } else {
                        4
                    };
                    if (mask & bit) != 0 {
                        if clean {
                            rt::push_bytes(out, &data[i as usize..se as usize]);
                        } else if !push_raw_num_exp(out, data, i, se) {
                            out.truncate(saved as usize);
                            return StepOutcome::Fallback;
                        }
                        if !join {
                            rt::push_byte(out, b'\n');
                        }
                        emitted = true;
                        last_truthy = c != b'n' && c != b'f';
                    }
                    i = se;
                    mode = IdMode::After;
                }
            }
            IdMode::Key => {
                i = skip_ws_fast(data, i);
                if i >= n || data[i as usize] != b'"' {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let ks: u64 = i.wrapping_add(1);
                let mut esc: bool = false;
                let Some(ke) = skip_str_fast(data, i, &mut esc) else {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                };
                let ok: bool = if esc {
                    dup_add_escaped(dup, depth.wrapping_sub(1), data, ks, ke.wrapping_sub(1))
                } else {
                    dup_add(dup, depth.wrapping_sub(1), data, ks, ke.wrapping_sub(1))
                };
                i = skip_ws_fast(data, ke);
                if !ok || i >= n || data[i as usize] != b':' {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                i = i.wrapping_add(1);
                mode = IdMode::Value;
            }
            IdMode::After => {
                if depth == 0 {
                    return if emitted {
                        StepOutcome::Emitted {
                            end: i,
                            truthy: last_truthy,
                        }
                    } else {
                        StepOutcome::Skipped(i)
                    };
                }
                i = skip_ws_fast(data, i);
                if i >= n {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let is_obj: bool = bstack_is_obj(lo, hi, depth.wrapping_sub(1));
                if data[i as usize] == b',' {
                    i = i.wrapping_add(1);
                    mode = if is_obj { IdMode::Key } else { IdMode::Value };
                } else if data[i as usize] == (if is_obj { b'}' } else { b']' }) {
                    i = i.wrapping_add(1);
                    depth = depth.wrapping_sub(1);
                    if is_obj {
                        dup_pop_obj(dup, depth);
                    }
                } else {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
            }
        }
    }
}

pub(crate) fn push_missing_path(out: &mut Bytes, keys: &[Str], step: u64, rhs: &str) {
    for k in step..keys.len() as u64 {
        push_json_str(out, &keys[k as usize]);
        rt::push_byte(out, b':');
        if k + 1 < keys.len() as u64 {
            rt::push_byte(out, b'{');
        }
    }
    rt::push_bytes(out, rhs.as_bytes());
    for _ in step + 1..keys.len() as u64 {
        rt::push_byte(out, b'}');
    }
}

#[inline]
pub(crate) fn advance_arr_elem(data: &[u8], se: u64, i: &mut u64, done: &mut bool) -> bool {
    let p: u64 = skip_ws_fast(data, se);
    if p >= data.len() as u64 {
        return false;
    }
    if data[p as usize] == b']' {
        *i = p.wrapping_add(1);
        *done = true;
        return true;
    }
    if data[p as usize] != b',' {
        return false;
    }
    *i = skip_ws_fast(data, p.wrapping_add(1));
    *i < data.len() as u64
}

pub(crate) fn fast_map_num_at(
    out: &mut Bytes,
    data: &[u8],
    at: u64,
    op: BinOp,
    rhs: f64,
    rint: i64,
    is_int: bool,
    wrap: bool,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n || data[at as usize] != b'[' {
        return StepOutcome::Fallback;
    }
    let mut i: u64 = skip_ws_fast(data, at + 1);
    if i >= n {
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    if data[i as usize] == b']' {
        if wrap {
            rt::push_bytes(out, b"[]");
            if !join {
                rt::push_byte(out, b'\n');
            }
            return StepOutcome::Emitted {
                end: i + 1,
                truthy: true,
            };
        }
        return StepOutcome::Skipped(i + 1);
    }
    let saved: u64 = out.len() as u64;
    let rem: u64 = n - at;
    if rem > 4096 {
        bytes_reserve(out, if rem > 4_194_304 { 4_194_304 } else { rem });
    }
    if wrap {
        rt::push_byte(out, b'[');
    }
    let mut first: bool = true;
    let mut done: bool = false;
    let mut bad: bool = false;
    let inf: f64 = 1.0 / 0.0;
    while !done && !bad {
        let mut slow: bool = false;
        let _ = write_spare(out, 16384, |w: &mut SpareWriter| {
            while w.remaining() >= 24 && !done {
                let c: u8 = data[i as usize];
                if c != b'-' && !is_digit(c) {
                    bad = true;
                    return;
                }
                let mut cl: bool = true;
                let Some(se) = skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut cl) else {
                    bad = true;
                    return;
                };
                if !is_int {
                    slow = true;
                    return;
                }
                let Some(pk) = parse_canon_i64_key(data, i, se) else {
                    slow = true;
                    return;
                };
                let iv: i64 = (pk ^ 0x8000_0000_0000_0000) as i64;
                let Some(res) = checked_arith_i64(op, iv, rint) else {
                    slow = true;
                    return;
                };
                if !first && wrap {
                    w.push(b',');
                }
                first = false;
                spare_push_i64(w, res);
                if !wrap && !join {
                    w.push(b'\n');
                }
                if !advance_arr_elem(data, se, &mut i, &mut done) {
                    bad = true;
                    return;
                }
            }
        });
        if slow {
            let mut cl: bool = true;
            let Some(se) = skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut cl) else {
                bad = true;
                break;
            };
            let Some(fa) = parse_f64_slice(data, i, se) else {
                bad = true;
                break;
            };
            let fv: f64 = match op {
                BinOp::Add => fa + rhs,
                BinOp::Sub => fa - rhs,
                _ => fa * rhs,
            };
            if fv.is_nan() || fv == inf || fv == -inf {
                bad = true;
                break;
            }
            if !first && wrap {
                rt::push_byte(out, b',');
            }
            first = false;
            push_double(out, fv);
            if !wrap && !join {
                rt::push_byte(out, b'\n');
            }
            if !advance_arr_elem(data, se, &mut i, &mut done) {
                bad = true;
                break;
            }
        }
    }
    if bad {
        out.truncate(saved as usize);
        return StepOutcome::Fallback;
    }
    if wrap {
        rt::push_byte(out, b']');
        if !join {
            rt::push_byte(out, b'\n');
        }
    }
    StepOutcome::Emitted {
        end: i,
        truthy: true,
    }
}

#[inline]
pub(crate) fn push_edit_missing(
    out: &mut Bytes,
    keys: &[Str],
    step: u64,
    op: &EditOp,
    first: bool,
) -> bool {
    let rhs: &str = match op {
        EditOp::Del => return true,
        EditOp::Set(rhs) => rhs,
        EditOp::Arith {
            op: BinOp::Add,
            null_rhs,
            ..
        } => null_rhs,
        EditOp::Arith { .. } => return false,
    };
    if !first {
        rt::push_byte(out, b',');
    }
    push_missing_path(out, keys, step, rhs);
    true
}

#[inline]
pub(crate) fn push_key_colon(out: &mut Bytes, data: &[u8], ks: u64, ke: u64, first: &mut bool) {
    if !*first {
        rt::push_byte(out, b',');
    }
    *first = false;
    rt::push_bytes(out, &data[(ks - 1) as usize..ke as usize]);
    rt::push_byte(out, b':');
}

pub(crate) fn edit_path_obj(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    keys: &[Str],
    step: u64,
    op: &EditOp,
) -> Option<u64> {
    let n: u64 = data.len() as u64;
    if step >= MAX_FAST_DEPTH || at >= n || data[at as usize] != b'{' {
        return None;
    }
    let want = &keys[step as usize];
    let mut i: u64 = skip_ws_fast(data, at.wrapping_add(1));
    if i >= n {
        return None;
    }
    rt::push_byte(out, b'{');
    if data[i as usize] == b'}' {
        if !push_edit_missing(out, keys, step, op, true) {
            return None;
        }
        rt::push_byte(out, b'}');
        return Some(i.wrapping_add(1));
    }
    dup_push_obj(dup, step);
    let mut first: bool = true;
    let mut found: bool = false;
    loop {
        if data[i as usize] != b'"' {
            return None;
        }
        let ks: u64 = i.wrapping_add(1);
        let mut esc: bool = false;
        let ke: u64 = skip_str_fast(data, i, &mut esc)?;
        let dup_ok: bool = if esc {
            !escaped_body_eq_str(data, ks, ke.wrapping_sub(1), want)
                && dup_add_escaped(dup, step, data, ks, ke.wrapping_sub(1))
        } else {
            dup_add(dup, step, data, ks, ke.wrapping_sub(1))
        };
        if !dup_ok {
            return None;
        }
        let is_match: bool = !esc && key_matches(data, ks, ke.wrapping_sub(1), want);
        let ci: u64 = skip_ws_fast(data, ke);
        if ci >= n || data[ci as usize] != b':' {
            return None;
        }
        let vi: u64 = skip_ws_fast(data, ci.wrapping_add(1));
        if vi >= n {
            return None;
        }
        if is_match {
            found = true;
            if step.wrapping_add(1) == keys.len() as u64 {
                match op {
                    EditOp::Del => {
                        i = skip_val_iter(data, vi, step.wrapping_add(1))?;
                    }
                    EditOp::Set(rhs) => {
                        i = skip_val_iter(data, vi, step.wrapping_add(1))?;
                        push_key_colon(out, data, ks, ke, &mut first);
                        rt::push_bytes(out, rhs.as_bytes());
                    }
                    EditOp::Arith {
                        op: bop,
                        rhs,
                        null_rhs,
                    } => {
                        let vc: u8 = data[vi as usize];
                        let mut cl: bool = true;
                        if vc == b'n' && matches!(*bop, BinOp::Add) {
                            i = skip_scalar_fast(data, vi, CleanTrack::Ignore, false, &mut cl)?;
                            push_key_colon(out, data, ks, ke, &mut first);
                            rt::push_bytes(out, null_rhs.as_bytes());
                        } else if vc == b'-' || is_digit(vc) {
                            let se: u64 =
                                skip_scalar_fast(data, vi, CleanTrack::Ignore, false, &mut cl)?;
                            let fa: f64 = parse_f64_slice(data, vi, se)?;
                            let fv: f64 = match *bop {
                                BinOp::Add => fa + *rhs,
                                BinOp::Sub => fa - *rhs,
                                _ => fa * *rhs,
                            };
                            let inf: f64 = 1.0 / 0.0;
                            if fv.is_nan() || fv == inf || fv == -inf {
                                return None;
                            }
                            push_key_colon(out, data, ks, ke, &mut first);
                            push_double(out, fv);
                            i = se;
                        } else {
                            return None;
                        }
                    }
                }
            } else {
                if data[vi as usize] != b'{' {
                    return None;
                }
                push_key_colon(out, data, ks, ke, &mut first);
                i = edit_path_obj(out, dup, data, vi, keys, step.wrapping_add(1), op)?;
            }
        } else {
            if !first {
                rt::push_byte(out, b',');
            }
            first = false;
            let vc: u8 = data[vi as usize];
            let mut ve: u64 = 0;
            if vc == b'"' {
                let vs: u64 = stop_at_32(data, vi.wrapping_add(1));
                if vs < n && data[vs as usize] == b'"' {
                    ve = vs.wrapping_add(1);
                }
            } else if vc != b'{' && vc != b'[' {
                let mut cl: bool = true;
                if let Some(se) = skip_scalar_fast(data, vi, CleanTrack::Track, false, &mut cl)
                    && cl
                {
                    ve = se;
                }
            }
            if ve != 0 {
                if !esc && vi == ke.wrapping_add(1) {
                    rt::push_bytes(out, &data[ks.wrapping_sub(1) as usize..ve as usize]);
                } else {
                    push_str_span(out, data, ks.wrapping_sub(1), ke, esc, false);
                    rt::push_byte(out, b':');
                    rt::push_bytes(out, &data[vi as usize..ve as usize]);
                }
                i = ve;
            } else {
                push_str_span(out, data, ks.wrapping_sub(1), ke, esc, false);
                rt::push_byte(out, b':');
                let mut d: u64 = 0;
                let StepOutcome::Emitted { end, .. } = fast_compact_sub_at(
                    out,
                    dup,
                    data,
                    vi,
                    step.wrapping_add(1),
                    false,
                    EmitStyle::Json,
                    &mut d,
                ) else {
                    return None;
                };
                i = end;
            }
        }
        i = skip_ws_fast(data, i);
        if i >= n {
            return None;
        }
        if data[i as usize] == b'}' {
            break;
        }
        if data[i as usize] != b',' {
            return None;
        }
        i = skip_ws_fast(data, i.wrapping_add(1));
        if i >= n {
            return None;
        }
    }
    dup_pop_obj(dup, step);
    if !found && !push_edit_missing(out, keys, step, op, first) {
        return None;
    }
    rt::push_byte(out, b'}');
    Some(i.wrapping_add(1))
}

pub(crate) fn fast_edit_path_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    plan: &EditPathPlan,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    let keys = &plan.keys[..];
    if at >= n || keys.is_empty() {
        return StepOutcome::Fallback;
    }
    let saved: u64 = out.len() as u64;
    let join: bool = matches!(style, EmitStyle::Join);
    if !plan.per_elem {
        if data[at as usize] != b'{' {
            return StepOutcome::Fallback;
        }
        if n - at >= 131_072 {
            bytes_reserve(out, n - at + 64);
        }
        dup_reset(dup);
        return match edit_path_obj(out, dup, data, at, keys, 0, &plan.op) {
            Some(end) => {
                if !join {
                    rt::push_byte(out, b'\n');
                }
                StepOutcome::Emitted { end, truthy: true }
            }
            None => {
                dup_reset(dup);
                out.truncate(saved as usize);
                StepOutcome::Fallback
            }
        };
    }
    if !eof || data[at as usize] != b'[' {
        return StepOutcome::Fallback;
    }
    let mut i: u64 = skip_ws_fast(data, at + 1);
    if i >= n {
        return StepOutcome::Fallback;
    }
    if data[i as usize] == b']' {
        rt::push_bytes(out, b"[]");
        if !join {
            rt::push_byte(out, b'\n');
        }
        return StepOutcome::Emitted {
            end: i + 1,
            truthy: true,
        };
    }
    let rem: u64 = n - at + 64;
    bytes_reserve(out, if rem > 16_777_216 { 16_777_216 } else { rem });
    rt::push_byte(out, b'[');
    let mut first: bool = true;
    let mut done: bool = false;
    while !done {
        if !first {
            rt::push_byte(out, b',');
        }
        first = false;
        dup_reset(dup);
        let Some(end) = edit_path_obj(out, dup, data, i, keys, 0, &plan.op) else {
            dup_reset(dup);
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        };
        if !advance_arr_elem(data, end, &mut i, &mut done) {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
    }
    rt::push_byte(out, b']');
    if !join {
        rt::push_byte(out, b'\n');
    }
    StepOutcome::Emitted {
        end: i,
        truthy: true,
    }
}
