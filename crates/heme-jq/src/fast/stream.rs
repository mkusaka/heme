//! `apps/bjq/fast/stream.blood`.
use crate::*;

/// Runs `plan` over one JSON object opening at `at` in `data` (not requiring EOF after `}`).
/// Returns `Fallback` without touching `out` whenever the general evaluator must handle it.
pub(crate) fn fast_match_at_track(
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    track: CleanTrack,
    slots: &mut Vec<Span>,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> StepOutcome {
    if !matches!(track, CleanTrack::Ignore) {
        dup_reset(dup);
    }
    let end: u64 = match walk_trie(data, at, plan, TRIE_ROOT, 0, track, slots, st, dup) {
        Some(value) => value,
        None => return StepOutcome::Fallback,
    };
    if let Some(p_root) = plan.pred_root {
        match eval_pred(data, plan, slots, *st, p_root) {
            Some(matched) => {
                if !matched {
                    return StepOutcome::Skipped(end);
                }
            }
            None => return StepOutcome::Fallback,
        }
    }
    StepOutcome::Emitted { end, truthy: true }
}

pub(crate) fn fast_match_at(
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    slots: &mut Vec<Span>,
    st: &mut WalkState,
    dup: &mut DupScratch,
) -> StepOutcome {
    fast_match_at_track(data, at, plan, plan.clean_track, slots, st, dup)
}

/// Evaluates `plan` over one JSON object at `at` for `-s` `MapCount`/`MapInto` without decoding unreferenced fields.
pub(crate) fn fast_slurp_at(
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    count_only: bool,
    count: &mut u64,
    held: &mut Vec<Value>,
    all_shallow: &mut bool,
) -> Option<u64> {
    if count_only
        && (matches!(
            plan.emit,
            EmitKind::Pair { .. } | EmitKind::Template { .. } | EmitKind::FieldArith(_)
        ) || matches!(
            plan.emit,
            EmitKind::FieldOp {
                op: FieldOp::AsciiDown | FieldOp::AsciiUp | FieldOp::Length,
                ..
            }
        ))
    {
        return None;
    }
    let mut st: WalkState = WalkState {
        present: 0,
        plain: 0,
        clean: true,
        dup_ok: true,
    };
    let end: u64 = match fast_match_at(data, at, plan, slots, &mut st, dup) {
        StepOutcome::Emitted { end, .. } => end,
        StepOutcome::Skipped(end) => return Some(end),
        StepOutcome::Fallback => return None,
    };
    if count_only {
        *count = *count + 1;
        return Some(end);
    }
    let slice = match &plan.emit {
        EmitKind::SingleField(slot) => {
            if (st.present & slot.bit()) == 0 {
                held.push_grown(Value::Null);
                return Some(end);
            } else {
                &data[slots[slot.index() as usize].start as usize
                    ..slots[slot.index() as usize].end as usize]
            }
        }
        EmitKind::WholeObject => &data[at as usize..end as usize],
        _ => return None,
    };
    let (v, shallow) = match decode_value_bytes_strict_depth(slice, rt::json::MAX_DEPTH) {
        Ok(v) => v,
        Err(Bad { .. }) => return None,
    };
    if !shallow {
        *all_shallow = false;
    }
    held.push_grown(v);
    Some(end)
}

/// Zero-DOM hit path for `group_by(.k)` / `unique_by(.k)` when the group key already exists and no
/// `last` element is needed; returns `None` on a new group, escaped key, or non-scalar so the row decodes normally.
pub(crate) fn fast_group_at(
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    acc: &mut Ordered,
) -> Option<u64> {
    if acc.buckets.is_empty() {
        return None;
    }
    let EmitKind::SingleField(slot) = &plan.emit else {
        return None;
    };
    let mut st: WalkState = WalkState {
        present: 0,
        plain: 0,
        clean: true,
        dup_ok: true,
    };
    let end: u64 = walk_trie(
        data,
        at,
        plan,
        TRIE_ROOT,
        1,
        CleanTrack::Ignore,
        slots,
        &mut st,
        dup,
    )?;
    let bit: u64 = slot.bit();
    let idx: u64 = if (st.present & bit) == 0 {
        acc.scalars.lookup_bytes(b"null")?
    } else if (st.plain & bit) == 0 {
        return None;
    } else {
        let sp: Span = slots[slot.index() as usize];
        let c: u8 = data[sp.start as usize];
        if c == b'"' {
            acc.strings
                .lookup_bytes(&data[(sp.start + 1) as usize..(sp.end - 1) as usize])?
        } else if c == b'n' || c == b't' || c == b'f' || c == b'-' || is_digit(c) {
            acc.scalars
                .lookup_bytes(&data[sp.start as usize..sp.end as usize])?
        } else {
            return None;
        }
    };
    acc.rows += 1;
    acc.buckets[idx as usize].count += 1;
    Some(end)
}

#[inline]
pub(crate) fn checked_arith_i64(op: BinOp, a: i64, b: i64) -> Option<i64> {
    if a < -999_999_999_999_999
        || a > 999_999_999_999_999
        || b < -999_999_999_999_999
        || b > 999_999_999_999_999
    {
        return None;
    }
    let res: i64 = match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => {
            if (a == 0 && b < 0)
                || (b == 0 && a < 0)
                || a < -31_622_776
                || a > 31_622_776
                || b < -31_622_776
                || b > 31_622_776
            {
                return None;
            } else {
                a * b
            }
        }
        _ => return None,
    };
    if res < -999_999_999_999_999 || res > 999_999_999_999_999 {
        None
    } else {
        Some(res)
    }
}

#[inline]
pub(crate) fn emit_field_arith(
    out: &mut Bytes,
    data: &[u8],
    slots: &Vec<Span>,
    st: WalkState,
    spec: &ArithSpec,
    style: EmitStyle,
    end: u64,
) -> StepOutcome {
    let join: bool = matches!(style, EmitStyle::Join);
    let is_null: bool = if (st.present & spec.slot.bit()) == 0 {
        true
    } else {
        data[slots[spec.slot.index() as usize].start as usize] == b'n'
    };
    if is_null {
        if !matches!(spec.op, BinOp::Add) {
            return StepOutcome::Fallback;
        }
        rt::push_bytes(out, spec.null_rhs.as_bytes());
        if !join {
            rt::push_byte(out, b'\n');
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    let sp: Span = slots[spec.slot.index() as usize];
    let c: u8 = data[sp.start as usize];
    if c != b'-' && !is_digit(c) {
        return StepOutcome::Fallback;
    }
    if spec.is_int {
        if let Some(pk) = parse_canon_i64_key(data, sp.start, sp.end) {
            let iv: i64 = (pk ^ 0x8000_0000_0000_0000) as i64;
            let (la, rb) = if spec.flipped {
                (spec.rint, iv)
            } else {
                (iv, spec.rint)
            };
            if let Some(res) = checked_arith_i64(spec.op, la, rb) {
                rt::bytes::bytes_::push_i64(out, res);
                if !join {
                    rt::push_byte(out, b'\n');
                }
                return StepOutcome::Emitted { end, truthy: true };
            }
        }
    }
    let Some(fa) = parse_f64_slice(data, sp.start, sp.end) else {
        return StepOutcome::Fallback;
    };
    let fv: f64 = match spec.op {
        BinOp::Add => fa + spec.rhs,
        BinOp::Sub => {
            if spec.flipped {
                spec.rhs - fa
            } else {
                fa - spec.rhs
            }
        }
        _ => fa * spec.rhs,
    };
    let inf: f64 = 1.0 / 0.0;
    if fv.is_nan() || fv == inf || fv == -inf {
        return StepOutcome::Fallback;
    }
    push_double(out, fv);
    if !join {
        rt::push_byte(out, b'\n');
    }
    StepOutcome::Emitted { end, truthy: true }
}

#[inline]
pub(crate) fn emit_fast_hit(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    obj_at: u64,
    end: u64,
    slots: &Vec<Span>,
    st: WalkState,
    emit: &EmitKind,
    fmt: Format,
    style: EmitStyle,
    root_len: u64,
) -> StepOutcome {
    match emit {
        EmitKind::SingleField(slot) => emit_single_slot(out, data, slots, st, *slot, style, end),
        EmitKind::WholeObject => {
            if !fmt.compact || fmt.sorted || !st.clean || !st.dup_ok {
                return StepOutcome::Fallback;
            }
            rt::push_bytes(out, &data[obj_at as usize..end as usize]);
            if !matches!(style, EmitStyle::Join) {
                rt::push_byte(out, b'\n');
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        EmitKind::Construct {
            fields,
            suffix,
            proj_mask,
        } => emit_construct(
            out, data, slots, st, fields, suffix, *proj_mask, end, root_len,
        ),
        EmitKind::Template {
            mode,
            fields,
            suffix,
            proj_mask,
        } => emit_template(out, data, slots, st, *mode, fields, suffix, *proj_mask, end),
        EmitKind::Pair { op, left, right } => {
            let Some(fv) = eval_pair_f64(data, slots, st, *op, *left, *right) else {
                return StepOutcome::Fallback;
            };
            push_double(out, fv);
            if !matches!(style, EmitStyle::Join) {
                rt::push_byte(out, b'\n');
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        EmitKind::FieldOp { slot, op } => {
            let raw: bool = !matches!(style, EmitStyle::Json);
            let join: bool = matches!(style, EmitStyle::Join);
            let has: bool = (st.present & slot.bit()) != 0;
            let pl: bool = (st.plain & slot.bit()) != 0;
            match *op {
                FieldOp::TypeOf => {
                    let c: u8 = if !has {
                        b'n'
                    } else {
                        data[slots[slot.index() as usize].start as usize]
                    };
                    let tag: &str = if c == b'"' {
                        "string"
                    } else if c == b'n' {
                        "null"
                    } else if c == b't' || c == b'f' {
                        "boolean"
                    } else if c == b'[' {
                        "array"
                    } else if c == b'{' {
                        "object"
                    } else {
                        "number"
                    };
                    if !raw {
                        rt::push_byte(out, b'"');
                    }
                    rt::push_bytes(out, tag.as_bytes());
                    if !raw {
                        rt::push_byte(out, b'"');
                    }
                }
                FieldOp::AsciiDown | FieldOp::AsciiUp => {
                    if !has || !pl {
                        return StepOutcome::Fallback;
                    }
                    let sp: Span = slots[slot.index() as usize];
                    if data[sp.start as usize] != b'"' {
                        return StepOutcome::Fallback;
                    }
                    let down: bool = matches!(*op, FieldOp::AsciiDown);
                    let s0: u64 = if raw { sp.start + 1 } else { sp.start };
                    let s1: u64 = if raw { sp.end - 1 } else { sp.end };
                    let _ = write_spare(out, s1 - s0 + 1, |w: &mut SpareWriter| {
                        for k in s0..s1 {
                            let b: u8 = data[k as usize];
                            w.push(if down {
                                if b >= b'A' && b <= b'Z' { b + 32 } else { b }
                            } else if b >= b'a' && b <= b'z' {
                                b - 32
                            } else {
                                b
                            });
                        }
                        if !join {
                            w.push(b'\n');
                        }
                    });
                    return StepOutcome::Emitted { end, truthy: true };
                }
                FieldOp::ToJson => {
                    if raw {
                        let StepOutcome::Emitted { .. } =
                            emit_single_slot(out, data, slots, st, *slot, EmitStyle::Json, end)
                        else {
                            return StepOutcome::Fallback;
                        };
                        if join && !out.is_empty() {
                            out.truncate(out.len() - 1);
                        }
                        return StepOutcome::Emitted { end, truthy: true };
                    } else if !has {
                        rt::push_bytes(out, b"\"null\"");
                    } else {
                        let sp: Span = slots[slot.index() as usize];
                        let c: u8 = data[sp.start as usize];
                        if c == b'"' {
                            if !pl && !json_str_span_canonical(data, sp.start, sp.end) {
                                return StepOutcome::Fallback;
                            }
                            push_json_quoted_canonical(out, data, sp.start, sp.end);
                        } else if pl
                            && (c == b'n'
                                || c == b't'
                                || c == b'f'
                                || ((c == b'-' || is_digit(c))
                                    && !needs_dec_reformat(data, sp.start, sp.end)))
                        {
                            rt::push_byte(out, b'"');
                            rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
                            rt::push_byte(out, b'"');
                        } else {
                            return StepOutcome::Fallback;
                        }
                    }
                }
                FieldOp::Length => {
                    if !has {
                        rt::push_byte(out, b'0');
                    } else {
                        let sp: Span = slots[slot.index() as usize];
                        let c: u8 = data[sp.start as usize];
                        if c == b'n' {
                            rt::push_byte(out, b'0');
                        } else if c == b'[' {
                            if sp.end == sp.start + 2 {
                                rt::push_byte(out, b'0');
                            } else {
                                let Some((cnt, _)) = skip_count_array(data, sp.start) else {
                                    return StepOutcome::Fallback;
                                };
                                rt::bytes::bytes_::push_u64(out, cnt);
                            }
                        } else if matches!(
                            fast_length_at(out, dup, data, sp.start, false, style),
                            StepOutcome::Emitted { .. }
                        ) {
                            return StepOutcome::Emitted { end, truthy: true };
                        } else {
                            return StepOutcome::Fallback;
                        }
                    }
                }
            }
            if !join {
                rt::push_byte(out, b'\n');
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        EmitKind::FieldArith(spec) => emit_field_arith(out, data, slots, st, spec, style, end),
    }
}

pub(crate) fn fast_plan_at_mode(
    out: &mut Bytes,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    fmt: Format,
    style: EmitStyle,
    defer_clean: bool,
) -> StepOutcome {
    let use_defer: bool = defer_clean
        && matches!(plan.emit, EmitKind::WholeObject)
        && matches!(plan.pred_root, Some(_))
        && fmt.compact
        && !fmt.sorted;
    let track: CleanTrack = if use_defer {
        CleanTrack::Ignore
    } else {
        plan.clean_track
    };
    let mut st: WalkState = WalkState {
        present: 0,
        plain: 0,
        clean: true,
        dup_ok: true,
    };
    let end: u64 = match fast_match_at_track(data, at, plan, track, slots, &mut st, dup) {
        StepOutcome::Emitted { end, .. } => end,
        other => return other,
    };
    if use_defer {
        let mut span_end: u64 = 0;
        let res: StepOutcome =
            fast_identity_compact_at(out, dup, data, at, false, style, &mut span_end);
        if matches!(res, StepOutcome::Emitted { .. }) && span_end != 0 {
            rt::push_bytes(out, &data[at as usize..span_end as usize]);
            if !matches!(style, EmitStyle::Join) {
                rt::push_byte(out, b'\n');
            }
        }
        return res;
    }
    emit_fast_hit(
        out, dup, data, at, end, slots, st, &plan.emit, fmt, style, 0,
    )
}

/// Allocates the reusable per-slot capture buffer for a compiled `FastPlan`.
pub(crate) fn make_slots(count: u64) -> Vec<Span> {
    let mut v: Vec<Span> = Vec::with_capacity(count as usize);
    for _ in 0..count {
        v.push_grown(Span { start: 0, end: 0 });
    }
    v
}

/// A chunk can contain several documents. A framed document must contain
/// exactly one. In either case a failed scan leaves the output untouched.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Boundary {
    Chunk,
    Document,
}

pub(crate) fn direct_at(
    ctx: &mut Ctx,
    data: &[u8],
    at: u64,
    boundary: Boundary,
) -> Result<Option<u64>, Fault> {
    let whole = matches!(boundary, Boundary::Document);
    let saved = ctx.out.len() as u64;
    let mut clean_end = 0u64;
    let result = match &ctx.direct {
        DirectPlan::General => return Ok(None),
        DirectPlan::Identity(obj_only) => {
            if *obj_only && data[at as usize] != b'{' {
                return Ok(None);
            }
            if ctx.fmt.sorted {
                {
                    let compact = ctx.fmt.compact;
                    let style = ctx.style;
                    fast_sorted_at(&mut ctx.out, &mut ctx.dup, data, at, whole, compact, style)
                }
            } else if !ctx.fmt.compact {
                match {
                    let style = ctx.style;
                    fast_identity_pretty_at(&mut ctx.out, &mut ctx.dup, data, at, whole, style)
                } {
                    StepOutcome::Emitted { end, truthy } => {
                        if !whole || skip_json_space(data, end) == data.len() as u64 {
                            output_ready(ctx, truthy)?;
                            return Ok(Some(end));
                        }
                        ctx.out.truncate(saved as usize);
                        return Ok(None);
                    }
                    _ => {
                        ctx.out.truncate(saved as usize);
                        if whole && fast_identity_pretty_doc(ctx, data)? {
                            return Ok(Some(data.len() as u64));
                        }
                        return Ok(None);
                    }
                }
            } else {
                {
                    let style = ctx.style;
                    fast_identity_compact_at(
                        &mut ctx.out,
                        &mut ctx.dup,
                        data,
                        at,
                        whole,
                        style,
                        &mut clean_end,
                    )
                }
            }
        }
        DirectPlan::Array(plan) => {
            if !whole || (data[at as usize] != b'{' && data[at as usize] != b'[') {
                return Ok(None);
            }
            {
                let fmt = ctx.fmt;
                let style = ctx.style;
                fast_array_at(
                    &mut ctx.out,
                    &mut ctx.slots,
                    &mut ctx.dup,
                    data,
                    at,
                    plan,
                    fmt,
                    style,
                )
            }
        }
        DirectPlan::Fields(plan) => {
            if data[at as usize] != b'{' {
                return Ok(None);
            }
            let defer_clean: bool = ctx.sel_seen >= 32 && ctx.sel_hits * 4 < ctx.sel_seen;
            let r: StepOutcome = {
                let fmt = ctx.fmt;
                let style = ctx.style;
                fast_plan_at_mode(
                    &mut ctx.out,
                    &mut ctx.slots,
                    &mut ctx.dup,
                    data,
                    at,
                    plan,
                    fmt,
                    style,
                    defer_clean,
                )
            };
            if matches!(plan.emit, EmitKind::WholeObject) && matches!(plan.pred_root, Some(_)) {
                if matches!(r, StepOutcome::Emitted { .. }) {
                    ctx.sel_seen += 1;
                    ctx.sel_hits += 1;
                } else if matches!(r, StepOutcome::Skipped(..)) {
                    ctx.sel_seen += 1;
                }
            }
            r
        }
        DirectPlan::Document(plan) => {
            let fmt = ctx.fmt;
            let style = ctx.style;
            fast_doc_at(
                &mut ctx.out,
                &mut ctx.dup,
                data,
                at,
                whole,
                *plan,
                fmt,
                style,
            )
        }
        DirectPlan::EditPath(plan) => {
            let style = ctx.style;
            fast_edit_path_at(&mut ctx.out, &mut ctx.dup, data, at, whole, plan, style)
        }
        DirectPlan::ByKey { plan, mode } => {
            if whole {
                {
                    let style = ctx.style;
                    fast_by_key_at(
                        &mut ctx.out,
                        &mut ctx.slots,
                        &mut ctx.dup,
                        data,
                        at,
                        plan,
                        *mode,
                        style,
                    )
                }
            } else {
                StepOutcome::Fallback
            }
        }
    };
    match result {
        StepOutcome::Emitted { end, truthy } => {
            if !whole || skip_json_space(data, end) == data.len() as u64 {
                if clean_end != 0 {
                    flush(ctx)?;
                    write_stdout(&data[at as usize..clean_end as usize])?;
                    if !matches!(ctx.style, EmitStyle::Join) {
                        write_stdout(b"\n")?;
                    }
                }
                output_ready(ctx, truthy)?;
                return Ok(Some(end));
            }
        }
        StepOutcome::Skipped(end) => {
            if !whole || skip_json_space(data, end) == data.len() as u64 {
                return Ok(Some(end));
            }
        }
        StepOutcome::Fallback => {}
    }
    ctx.out.truncate(saved as usize);
    Ok(None)
}

// ------------------------------------------------------------------ exact Clinger f64 fast path
/// Parses a plain decimal number slice with <= 15 significant digits and <= 15 fractional digits
/// using Clinger's exact IEEE-754 fast path (one double division of two exact doubles).
#[inline]
pub(crate) fn parse_f64_slice(data: &[u8], start: u64, end: u64) -> Option<f64> {
    if start >= end {
        return None;
    }
    let neg: bool = data[start as usize] == 45;
    let mut p: u64 = if neg { start.wrapping_add(1) } else { start };
    if p >= end {
        return None;
    }
    let mut acc: u64 = 0;
    let mut sig: u64 = 0;
    while p < end {
        let c: u8 = data[p as usize];
        if !is_digit(c) {
            break;
        }
        let d: u64 = c.wrapping_sub(48) as u64;
        if sig > 0 || d != 0 {
            if sig >= 15 {
                return None;
            }
            acc = acc.wrapping_mul(10).wrapping_add(d);
            sig = sig.wrapping_add(1);
        }
        p = p.wrapping_add(1);
    }
    if p == end {
        let fv: f64 = acc as f64;
        return Some(if neg { -fv } else { fv });
    }
    if data[p as usize] == 46 {
        p = p.wrapping_add(1);
        let mut frac: u64 = 0;
        while p < end {
            let c: u8 = data[p as usize];
            if !is_digit(c) {
                return None;
            }
            let d: u64 = c.wrapping_sub(48) as u64;
            if sig > 0 || d != 0 {
                if sig >= 15 {
                    return None;
                }
                acc = acc.wrapping_mul(10).wrapping_add(d);
                sig = sig.wrapping_add(1);
            }
            frac = frac.wrapping_add(1);
            if frac > 15 {
                return None;
            }
            p = p.wrapping_add(1);
        }
        let fv: f64 = acc as f64 / POW10[frac as usize];
        return Some(if neg { -fv } else { fv });
    }
    None
}

// ------------------------------------------------------------------ 128-level bitstack
#[inline]
pub(crate) fn bstack_set(lo: &mut u64, hi: &mut u64, depth: u64, is_obj: bool) {
    if depth < 64 {
        let bit: u64 = 1u64 << (depth & 63);
        if is_obj {
            *lo = *lo | bit;
        } else {
            *lo = *lo & !bit;
        }
    } else {
        let bit: u64 = 1u64 << (depth.wrapping_sub(64) & 63);
        if is_obj {
            *hi = *hi | bit;
        } else {
            *hi = *hi & !bit;
        }
    }
}

#[inline]
pub(crate) fn bstack_is_obj(lo: u64, hi: u64, depth: u64) -> bool {
    if depth < 64 {
        (lo & (1u64 << (depth & 63))) != 0
    } else {
        (hi & (1u64 << (depth.wrapping_sub(64) & 63))) != 0
    }
}

pub(crate) fn push_raw_num_exp(out: &mut Bytes, data: &[u8], start: u64, end: u64) -> bool {
    let slice = &data[start as usize..end as usize];
    if !rt::bytes::is_valid_utf8(slice) {
        return false;
    }
    push_number_bytes(out, slice);
    true
}

pub(crate) fn push_raw_str_slow(out: &mut Bytes, data: &[u8], at: u64) -> Option<u64> {
    match scan_json_str_span(data, at) {
        Some((end, has_esc)) => {
            if !has_esc || json_str_span_canonical(data, at, end) {
                rt::push_bytes(out, &data[at as usize..end as usize]);
            } else {
                push_canonical_json_str_span(out, data, at, end);
            }
            Some(end)
        }
        None => None,
    }
}

#[inline]
pub(crate) fn push_raw_str(out: &mut Bytes, data: &[u8], at: u64) -> Option<u64> {
    let stop: u64 = rt::json::stop_at(data, at.wrapping_add(1));
    if stop < data.len() as u64 && data[stop as usize] == 34 {
        rt::push_bytes(out, &data[at as usize..stop.wrapping_add(1) as usize]);
        return Some(stop.wrapping_add(1));
    }
    push_raw_str_slow(out, data, at)
}

#[inline(always)]
pub(crate) fn compact_skip_ws(out: &mut Bytes, data: &[u8], i: u64, run: &mut u64) -> u64 {
    if i < data.len() as u64 && data[i as usize] > 32 {
        return i;
    }
    let ws: u64 = skip_json_space(data, i);
    if ws != i {
        if i > *run {
            rt::push_bytes(out, &data[*run as usize..i as usize]);
        }
        *run = ws;
    }
    ws
}

#[cold]
pub(crate) fn compact_step_str_slow(
    out: &mut Bytes,
    data: &[u8],
    i: u64,
    run: &mut u64,
) -> Option<u64> {
    match scan_json_str_span(data, i) {
        Some((cur, has_esc)) => {
            if has_esc && !json_str_span_canonical(data, i, cur) {
                if i > *run {
                    rt::push_bytes(out, &data[*run as usize..i as usize]);
                }
                push_canonical_json_str_span(out, data, i, cur);
                *run = cur;
            }
            Some(cur)
        }
        None => None,
    }
}

#[inline(always)]
pub(crate) fn compact_step_str(out: &mut Bytes, data: &[u8], i: u64, run: &mut u64) -> Option<u64> {
    let stop: u64 = stop_at_32(data, i.wrapping_add(1));
    if stop < data.len() as u64 && data[stop as usize] == b'"' {
        return Some(stop.wrapping_add(1));
    }
    compact_step_str_slow(out, data, i, run)
}

#[inline]
pub(crate) fn key_prefix_be(data: &[u8], s0: u64, e0: u64) -> u64 {
    let tk: u64 = if e0.wrapping_sub(s0) < 8 {
        e0.wrapping_sub(s0)
    } else {
        8
    };
    if tk == 0 {
        return 0;
    }
    if data.len() >= 8 && s0 <= (data.len() as u64).wrapping_sub(8) {
        return (load_u64_le(data, s0)
            & 0xffff_ffff_ffff_ffffu64.wrapping_shr((8u64.wrapping_sub(tk) << 3u64) as u32))
        .swap_bytes();
    }
    let mut acc: u64 = 0;
    for b in 0u64..tk {
        acc = acc | (data[s0.wrapping_add(b) as usize] as u64).wrapping_shl((b << 3u64) as u32);
    }
    acc.swap_bytes()
}

pub(crate) fn fast_sorted_val(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    depth: u64,
    eof: bool,
    compact: bool,
) -> Option<u64> {
    let n: u64 = data.len() as u64;
    if at >= n || depth >= 32 {
        return None;
    }
    let c0: u8 = data[at as usize];
    if c0 == b'{' {
        let mut i: u64 = skip_ws_fast(data, at.wrapping_add(1));
        if i >= n {
            return None;
        }
        if data[i as usize] == b'}' {
            rt::push_bytes(out, b"{}");
            return Some(i.wrapping_add(1));
        }
        let row: u64 = depth << 8u64;
        if row.wrapping_add(256) > dup.small.len() as u64 {
            dup_ensure_level(dup, depth.wrapping_mul(2).wrapping_add(1));
        }
        let mut cnt: u64 = 0;
        {
            let sm = &mut dup.small[row as usize..row.wrapping_add(256) as usize];
            loop {
                if cnt >= 64 || data[i as usize] != b'"' {
                    return None;
                }
                let s0: u64 = i.wrapping_add(1);
                let mut esc: bool = false;
                let e0: u64 = skip_str_fast(data, i, &mut esc)?;
                if esc {
                    return None;
                }
                let ke0: u64 = e0.wrapping_sub(1);
                let pk: u64 = key_prefix_be(data, s0, ke0);
                let mut j: u64 = cnt;
                while j > 0 && sm[191u64.wrapping_add(j) as usize] >= pk {
                    if sm[191u64.wrapping_add(j) as usize] == pk {
                        let kp: u64 = sm[sm[127u64.wrapping_add(j) as usize] as usize];
                        match cmp_raw_slices(
                            data,
                            kp >> 32u64,
                            (kp >> 32u64).wrapping_add((kp & 0xffff_ffff)),
                            s0,
                            ke0,
                        ) {
                            Ordering::Less => break,
                            Ordering::Equal => return None,
                            Ordering::Greater => {}
                        }
                    }
                    sm[128u64.wrapping_add(j) as usize] = sm[127u64.wrapping_add(j) as usize];
                    sm[192u64.wrapping_add(j) as usize] = sm[191u64.wrapping_add(j) as usize];
                    j = j.wrapping_sub(1);
                }
                sm[cnt as usize] = (s0 << 32u64) | ke0.wrapping_sub(s0);
                sm[128u64.wrapping_add(j) as usize] = cnt;
                sm[192u64.wrapping_add(j) as usize] = pk;
                i = skip_ws_fast(data, e0);
                if i >= n || data[i as usize] != b':' {
                    return None;
                }
                i = skip_ws_fast(data, i.wrapping_add(1));
                if i >= n {
                    return None;
                }
                let vc: u8 = data[i as usize];
                let v0: u64 = i;
                let mut tag: u64 = 0;
                if vc == b'"' {
                    let mut vesc: bool = false;
                    i = skip_str_fast(data, i, &mut vesc)?;
                    if vesc {
                        tag = 1;
                    }
                } else if vc == b'{' || vc == b'[' {
                    i = skip_val_iter(data, i, depth.wrapping_add(1))?;
                    tag = 3;
                } else {
                    let mut cl: bool = true;
                    i = skip_scalar_fast(data, i, CleanTrack::Track, false, &mut cl)?;
                    if !cl {
                        tag = 2;
                    }
                }
                sm[64u64.wrapping_add(cnt) as usize] =
                    (v0 << 32u64) | (i.wrapping_sub(v0) << 2u64) | tag;
                cnt = cnt.wrapping_add(1);
                i = skip_ws_fast(data, i);
                if i >= n {
                    return None;
                }
                if data[i as usize] == b'}' {
                    i = i.wrapping_add(1);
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
        }
        if compact {
            rt::push_byte(out, b'{');
        } else {
            rt::push_bytes(
                out,
                &OPEN_OBJ_SPACES
                    [..2u64.wrapping_add(depth.wrapping_add(1).wrapping_mul(2)) as usize],
            );
        }
        for k in 0u64..cnt {
            if k > 0 {
                if compact {
                    rt::push_byte(out, b',');
                } else {
                    rt::push_bytes(
                        out,
                        &COMMA_NL_SPACES
                            [..2u64.wrapping_add(depth.wrapping_add(1).wrapping_mul(2)) as usize],
                    );
                }
            }
            let idx: u64 = dup.small[row.wrapping_add(128).wrapping_add(k) as usize];
            let kp: u64 = dup.small[row.wrapping_add(idx) as usize];
            let ks: u64 = kp >> 32u64;
            let ke: u64 = ks.wrapping_add((kp & 0xffff_ffff));
            let vp: u64 = dup.small[row.wrapping_add(64).wrapping_add(idx) as usize];
            let v0: u64 = vp >> 32u64;
            let t: u64 = vp & 3;
            let ve: u64 = v0.wrapping_add(((vp >> 2u64) & 0x3fff_ffff));
            if compact && t == 0 && v0 == ke.wrapping_add(2) {
                rt::push_bytes(out, &data[ks.wrapping_sub(1) as usize..ve as usize]);
            } else {
                rt::push_bytes(
                    out,
                    &data[ks.wrapping_sub(1) as usize..ke.wrapping_add(1) as usize],
                );
                if compact {
                    rt::push_byte(out, b':');
                } else {
                    rt::push_bytes(out, b": ");
                }
                if t == 0 {
                    rt::push_bytes(out, &data[v0 as usize..ve as usize]);
                } else if t == 1 {
                    push_str_span(out, data, v0, ve, true, false);
                } else if t == 2 {
                    if !push_raw_num_exp(out, data, v0, ve) {
                        return None;
                    }
                } else {
                    let _ =
                        fast_sorted_val(out, dup, data, v0, depth.wrapping_add(1), false, compact)?;
                }
            }
        }
        if !compact {
            rt::push_bytes(
                out,
                &NL_SPACES[..1u64.wrapping_add(depth.wrapping_mul(2)) as usize],
            );
        }
        rt::push_byte(out, b'}');
        return Some(i);
    }
    if c0 == b'[' {
        let mut i: u64 = skip_ws_fast(data, at.wrapping_add(1));
        if i >= n {
            return None;
        }
        if data[i as usize] == b']' {
            rt::push_bytes(out, b"[]");
            return Some(i.wrapping_add(1));
        }
        if compact {
            rt::push_byte(out, b'[');
        } else {
            rt::push_bytes(
                out,
                &OPEN_ARR_SPACES
                    [..2u64.wrapping_add(depth.wrapping_add(1).wrapping_mul(2)) as usize],
            );
        }
        let mut first: bool = true;
        loop {
            if !first {
                if compact {
                    rt::push_byte(out, b',');
                } else {
                    rt::push_bytes(
                        out,
                        &COMMA_NL_SPACES
                            [..2u64.wrapping_add(depth.wrapping_add(1).wrapping_mul(2)) as usize],
                    );
                }
            }
            first = false;
            i = skip_ws_fast(
                data,
                fast_sorted_val(out, dup, data, i, depth.wrapping_add(1), false, compact)?,
            );
            if i >= n {
                return None;
            }
            if data[i as usize] == b']' {
                if !compact {
                    rt::push_bytes(
                        out,
                        &NL_SPACES[..1u64.wrapping_add(depth.wrapping_mul(2)) as usize],
                    );
                }
                rt::push_byte(out, b']');
                return Some(i.wrapping_add(1));
            }
            if data[i as usize] != b',' {
                return None;
            }
            i = skip_ws_fast(data, i.wrapping_add(1));
        }
    }
    let mut d: u64 = 0;
    match fast_compact_sub_at(out, dup, data, at, 1, eof, EmitStyle::Json, &mut d) {
        StepOutcome::Emitted { end, .. } => Some(end),
        _ => None,
    }
}

pub(crate) fn fast_sorted_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    compact: bool,
    style: EmitStyle,
) -> StepOutcome {
    if at >= data.len() as u64
        || data.len() > 0x3fff_ffff
        || (!compact && data.len() as u64 - at > 16_777_216)
    {
        return StepOutcome::Fallback;
    }
    if data[at as usize] != b'{' && data[at as usize] != b'[' {
        let mut d: u64 = 0;
        return fast_identity_compact_at(out, dup, data, at, eof, style, &mut d);
    }
    if eof {
        let w: u64 = if compact {
            data.len() as u64 - at + 16
        } else {
            (data.len() as u64 - at) * 3
        };
        bytes_reserve(out, if w > 16_777_216 { 16_777_216 } else { w });
    }
    let saved: u64 = out.len() as u64;
    match fast_sorted_val(out, dup, data, at, 0, eof, compact) {
        Some(end) => {
            if !matches!(style, EmitStyle::Join) {
                rt::push_byte(out, b'\n');
            }
            StepOutcome::Emitted { end, truthy: true }
        }
        None => {
            out.truncate(saved as usize);
            StepOutcome::Fallback
        }
    }
}

#[inline]
pub(crate) fn span_key_cmp(data: &[u8], a: Span, b: Span, is_str: bool) -> Ordering {
    if is_str {
        cmp_raw_slices(data, a.start, a.end, b.start, b.end)
    } else {
        dec_cmp_bytes(data, a.start, a.end, data, b.start, b.end).unwrap_or(Ordering::Equal)
    }
}

/// Radix-sorts `(top40 << 24) | idx` pairs and stably resolves ties inside equal-prefix runs.
pub(crate) fn sort_key_pairs(data: &[u8], kspans: &[Span], is_str: bool, pairs: &mut Vec<u64>) {
    rt::vec_::sort_u64(pairs);
    let m: u64 = pairs.len() as u64;
    let mut lo: u64 = 0;
    while lo < m {
        let key: u64 = pairs[lo as usize] >> 24u64;
        let mut hi: u64 = lo.wrapping_add(1);
        while hi < m && (pairs[hi as usize] >> 24u64) == key {
            hi = hi.wrapping_add(1);
        }
        if hi.wrapping_sub(lo) > 1 {
            if hi.wrapping_sub(lo) <= 32 {
                for k in lo.wrapping_add(1)..hi {
                    let pk: u64 = pairs[k as usize];
                    let sk: Span = kspans[(pk & 0xff_ffff) as usize];
                    let mut j: u64 = k;
                    while j > lo
                        && matches!(
                            span_key_cmp(
                                data,
                                kspans[(pairs[j.wrapping_sub(1) as usize] & 0xff_ffff) as usize],
                                sk,
                                is_str
                            ),
                            Ordering::Greater
                        )
                    {
                        pairs[j as usize] = pairs[j.wrapping_sub(1) as usize];
                        j = j.wrapping_sub(1);
                    }
                    pairs[j as usize] = pk;
                }
            } else {
                let mut sub: Vec<u64> = Vec::with_capacity(hi.wrapping_sub(lo) as usize);
                for k in lo..hi {
                    sub.push_grown(pairs[k as usize] & 0xff_ffff);
                }
                rt::sure(rt::vec_::sort_by(
                    &mut sub,
                    |&a, &b| -> Result<_, std::convert::Infallible> {
                        let o = span_key_cmp(data, kspans[a as usize], kspans[b as usize], is_str);
                        if matches!(o, Ordering::Equal) {
                            Ok(a.cmp(&b))
                        } else {
                            Ok(o)
                        }
                    },
                ));
                for k in 0u64..sub.len() as u64 {
                    pairs[lo.wrapping_add(k) as usize] = (key << 24u64) | sub[k as usize];
                }
            }
        }
        lo = hi;
    }
}

pub(crate) fn fast_by_key_at(
    out: &mut Bytes,
    slots: &mut Vec<Span>,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    plan: &FastPlan,
    mode: ByMode,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n || data[at as usize] != b'[' {
        return StepOutcome::Fallback;
    }
    let EmitKind::SingleField(slot) = &plan.emit else {
        return StepOutcome::Fallback;
    };
    let mut i: u64 = skip_ws_fast(data, at.wrapping_add(1));
    if i >= n {
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    if data[i as usize] == b']' {
        rt::push_bytes(out, b"[]");
        if !join {
            rt::push_byte(out, b'\n');
        }
        return StepOutcome::Emitted {
            end: i.wrapping_add(1),
            truthy: true,
        };
    }
    let mut rows: Vec<Span> = Vec::new();
    let mut kspans: Vec<Span> = Vec::new();
    let mut pairs: Vec<u64> = Vec::new();
    let bit: u64 = slot.bit();
    let sidx: u64 = slot.index();
    let mut kind: u8 = 0;
    loop {
        if rows.len() >= 16_777_216 {
            return StepOutcome::Fallback;
        }
        dup_reset(dup);
        let mut st: WalkState = WalkState {
            present: 0,
            plain: 0,
            clean: true,
            dup_ok: true,
        };
        let Some(re) = walk_trie(
            data,
            i,
            plan,
            TRIE_ROOT,
            1,
            CleanTrack::Track,
            slots,
            &mut st,
            dup,
        ) else {
            return StepOutcome::Fallback;
        };
        if !st.clean || !st.dup_ok || (st.present & bit) == 0 {
            return StepOutcome::Fallback;
        }
        let sp: Span = slots[sidx as usize];
        let c: u8 = data[sp.start as usize];
        let top: u64 = if c == b'"' {
            if kind == 2 || (st.plain & bit) == 0 {
                return StepOutcome::Fallback;
            }
            kind = 1;
            kspans.push_grown(Span {
                start: sp.start.wrapping_add(1),
                end: sp.end.wrapping_sub(1),
            });
            key_prefix_be(data, sp.start.wrapping_add(1), sp.end.wrapping_sub(1)) >> 24u64
        } else if c == b'-' || is_digit(c) {
            if kind == 1 {
                return StepOutcome::Fallback;
            }
            kind = 2;
            kspans.push_grown(sp);
            match dec_top40(data, sp.start, sp.end) {
                Some(v) => v,
                None => return StepOutcome::Fallback,
            }
        } else {
            return StepOutcome::Fallback;
        };
        pairs.push_grown((top << 24u64) | rows.len() as u64);
        rows.push_grown(Span { start: i, end: re });
        i = skip_ws_fast(data, re);
        if i >= n {
            return StepOutcome::Fallback;
        }
        if data[i as usize] == b']' {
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
    let is_str: bool = kind == 1;
    let is_grp: bool = matches!(mode, ByMode::Group);
    sort_key_pairs(data, &kspans, is_str, &mut pairs);
    bytes_reserve(
        out,
        end.wrapping_sub(at).wrapping_add(if is_grp {
            (rows.len() as u64).wrapping_mul(2).wrapping_add(4)
        } else {
            4
        }),
    );
    rt::push_byte(out, b'[');
    let mut prev_top: u64 = 0;
    let mut prev_idx: u64 = 0;
    for k in 0u64..pairs.len() as u64 {
        let pk: u64 = pairs[k as usize];
        let top: u64 = pk >> 24u64;
        let idx: u64 = pk & 0xff_ffff;
        if is_grp {
            if k == 0 {
                rt::push_byte(out, b'[');
            } else if top == prev_top
                && matches!(
                    span_key_cmp(
                        data,
                        kspans[prev_idx as usize],
                        kspans[idx as usize],
                        is_str
                    ),
                    Ordering::Equal
                )
            {
                rt::push_byte(out, b',');
            } else {
                rt::push_bytes(out, b"],[");
            }
        } else if k > 0 {
            rt::push_byte(out, b',');
        }
        let r: Span = rows[idx as usize];
        rt::push_bytes(out, &data[r.start as usize..r.end as usize]);
        prev_top = top;
        prev_idx = idx;
    }
    if is_grp {
        rt::push_byte(out, b']');
    }
    rt::push_byte(out, b']');
    if !join {
        rt::push_byte(out, b'\n');
    }
    StepOutcome::Emitted { end, truthy: true }
}

pub(crate) fn fast_sort_dec_spans_at(
    out: &mut Bytes,
    data: &[u8],
    at: u64,
    unique: bool,
    fmt: Format,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    let mut i: u64 = skip_ws_fast(data, at.wrapping_add(1));
    if i >= n {
        return StepOutcome::Fallback;
    }
    let cap: u64 = n.wrapping_sub(at) >> 4u64;
    let c: u64 = if cap > 1_048_576 { 1_048_576 } else { cap };
    let mut spans: Vec<Span> = Vec::with_capacity(c as usize);
    let mut pairs: Vec<u64> = Vec::with_capacity(c as usize);
    loop {
        let c: u8 = data[i as usize];
        if (c != b'-' && !is_digit(c)) || spans.len() >= 16_777_216 {
            return StepOutcome::Fallback;
        }
        let mut dummy: bool = true;
        let Some(se) = skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut dummy) else {
            return StepOutcome::Fallback;
        };
        let Some(top) = dec_top40(data, i, se) else {
            return StepOutcome::Fallback;
        };
        pairs.push_grown((top << 24u64) | spans.len() as u64);
        spans.push_grown(Span { start: i, end: se });
        i = skip_ws_fast(data, se);
        if i >= n {
            return StepOutcome::Fallback;
        }
        if data[i as usize] == b']' {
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
    sort_key_pairs(data, &spans, false, &mut pairs);
    let saved: u64 = out.len() as u64;
    let join: bool = matches!(style, EmitStyle::Join);
    if fmt.compact {
        bytes_reserve(out, end.wrapping_sub(at).wrapping_add(16));
        rt::push_byte(out, b'[');
    } else {
        push_open_arr_indent(out, 1, fmt);
    }
    let mut first: bool = true;
    let mut prev_top: u64 = 0;
    let mut prev_idx: u64 = 0;
    for k in 0u64..pairs.len() as u64 {
        let pk: u64 = pairs[k as usize];
        let top: u64 = pk >> 24u64;
        let idx: u64 = pk & 0xff_ffff;
        if unique
            && !first
            && top == prev_top
            && matches!(
                span_key_cmp(data, spans[prev_idx as usize], spans[idx as usize], false),
                Ordering::Equal
            )
        {
            continue;
        }
        if !first {
            if fmt.compact {
                rt::push_byte(out, b',');
            } else {
                push_comma_indent(out, 1, fmt);
            }
        }
        let sp: Span = spans[idx as usize];
        if !needs_dec_reformat(data, sp.start, sp.end) {
            rt::push_bytes(out, &data[sp.start as usize..sp.end as usize]);
        } else if !push_raw_num_exp(out, data, sp.start, sp.end) {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
        first = false;
        prev_top = top;
        prev_idx = idx;
    }
    if !fmt.compact {
        rt::push_byte(out, b'\n');
    }
    rt::push_byte(out, b']');
    if !join {
        rt::push_byte(out, b'\n');
    }
    StepOutcome::Emitted { end, truthy: true }
}

/// Zero-DOM radix `sort` / `unique` for arrays of canonical `<= 18`-digit integers (`-0` and any
/// non-canonical or non-integer element fall back cleanly to the general evaluator).
pub(crate) fn fast_sort_nums_at(
    out: &mut Bytes,
    data: &[u8],
    at: u64,
    unique: bool,
    fmt: Format,
    style: EmitStyle,
) -> StepOutcome {
    let n: u64 = data.len() as u64;
    if at >= n || data[at as usize] != b'[' {
        return StepOutcome::Fallback;
    }
    let join: bool = matches!(style, EmitStyle::Join);
    let mut i: u64 = skip_json_space(data, at.wrapping_add(1));
    if i >= n {
        return StepOutcome::Fallback;
    }
    if data[i as usize] == b']' {
        rt::push_bytes(out, "[]".as_bytes());
        if !join {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted {
            end: i.wrapping_add(1),
            truthy: true,
        };
    }
    let est: u64 = n.wrapping_sub(at) >> 3u64;
    let mut keys: Vec<u64> =
        Vec::with_capacity((if est > 1_048_576 { 1_048_576 } else { est }) as usize);
    loop {
        let mut dummy: bool = true;
        let se: u64 = match skip_scalar_fast(data, i, CleanTrack::Ignore, false, &mut dummy) {
            Some(e) => e,
            None => return StepOutcome::Fallback,
        };
        let key: u64 = match parse_canon_i64_key(data, i, se) {
            Some(k) => k,
            None => return fast_sort_dec_spans_at(out, data, at, unique, fmt, style),
        };
        keys.push_grown(key);
        i = skip_json_space(data, se);
        if i >= n {
            return StepOutcome::Fallback;
        }
        if data[i as usize] == b']' {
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
    let end: u64 = i.wrapping_add(1);
    rt::vec_::sort_u64(&mut keys);
    if fmt.compact {
        bytes_reserve(out, end.wrapping_sub(at).wrapping_add(2));
        rt::push_byte(out, b'[');
    } else {
        push_open_arr_indent(out, 1, plain_format());
    }
    let mut first: bool = true;
    for k in 0..keys.len() as u64 {
        let kv: u64 = keys[k as usize];
        if unique && k > 0 && kv == keys[k.wrapping_sub(1) as usize] {
            continue;
        }
        if !first {
            if fmt.compact {
                rt::push_byte(out, b',');
            } else {
                push_comma_indent(out, 1, fmt);
            }
        }
        first = false;
        rt::bytes::bytes_::push_i64(out, (kv ^ 0x8000_0000_0000_0000) as i64);
    }
    if !fmt.compact {
        rt::push_byte(out, 10);
    }
    rt::push_byte(out, b']');
    if !join {
        rt::push_byte(out, 10);
    }
    StepOutcome::Emitted { end, truthy: true }
}

pub(crate) fn fast_doc_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    plan: DocFast,
    fmt: Format,
    style: EmitStyle,
) -> StepOutcome {
    match plan {
        DocFast::Length => fast_length_at(out, dup, data, at, eof, style),
        DocFast::KeysLen => {
            if at < data.len() as u64 && (data[at as usize] == b'[' || data[at as usize] == b'{') {
                fast_length_at(out, dup, data, at, eof, style)
            } else {
                StepOutcome::Fallback
            }
        }
        DocFast::Keys(sorted) => fast_keys_at(out, dup, data, at, sorted, fmt, style),
        DocFast::SortNums(unique) => fast_sort_nums_at(out, data, at, unique, fmt, style),
        DocFast::RecurseKind(mask) => fast_recurse_kind_at(out, dup, data, at, eof, style, mask),
        DocFast::MapNum {
            op,
            rhs,
            rint,
            is_int,
            wrap,
        } => {
            if eof {
                fast_map_num_at(out, data, at, op, rhs, rint, is_int, wrap, style)
            } else {
                StepOutcome::Fallback
            }
        }
    }
}
