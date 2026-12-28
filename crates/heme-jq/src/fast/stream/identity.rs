//! `apps/bjq/fast/stream/identity.blood`.
use crate::*;

// ------------------------------------------------------------------ zero-DOM identity (`.` / `-c .`)
#[derive(Clone, Copy, Debug)]
pub(crate) enum IdMode {
    Value,
    Key,
    After,
}

/// Validates and emits one compact JSON document at `at` into `out` (or streams direct raw bytes
/// when `direct_write` is true and the whole document is a single clean run >= `std.io.STDOUT_BUFFER_BYTES`).
#[inline]
pub(crate) fn fast_identity_compact_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    eof: bool,
    style: EmitStyle,
    clean_span_end: &mut u64,
) -> StepOutcome {
    fast_compact_sub_at(out, dup, data, at, 0, eof, style, clean_span_end)
}

pub(crate) fn fast_compact_sub_at(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    at: u64,
    base_depth: u64,
    eof: bool,
    style: EmitStyle,
    clean_span_end: &mut u64,
) -> StepOutcome {
    *clean_span_end = 0;
    let n: u64 = data.len() as u64;
    if at >= n {
        return StepOutcome::Fallback;
    }
    let emit_nl: bool = base_depth == 0 && !matches!(style, EmitStyle::Join);
    let raw: bool = base_depth == 0 && !matches!(style, EmitStyle::Json);
    let c0: u8 = data[at as usize];
    if c0 == 34 {
        let mut esc: bool = false;
        let end: u64 = match skip_str_info(data, at, &mut esc) {
            Some(value) => value,
            None => return StepOutcome::Fallback,
        };
        push_str_span(out, data, at, end, esc, raw);
        if emit_nl {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted { end, truthy: true };
    }
    if c0 != 123 && c0 != 91 {
        let mut clean: bool = true;
        let end: u64 = match skip_scalar_fast(data, at, CleanTrack::Track, eof, &mut clean) {
            Some(value) => value,
            None => return StepOutcome::Fallback,
        };
        if clean {
            rt::push_bytes(out, &data[at as usize..end as usize]);
        } else if !push_raw_num_exp(out, data, at, end) {
            return StepOutcome::Fallback;
        }
        if emit_nl {
            rt::push_byte(out, 10);
        }
        return StepOutcome::Emitted {
            end,
            truthy: c0 != 110 && c0 != 102,
        };
    }
    let saved: u64 = out.len() as u64;
    if base_depth == 0 {
        dup_reset(dup);
    }
    let mut lo: u64 = 0;
    let mut hi: u64 = 0;
    let mut depth: u64 = 0;
    let mut mode: IdMode = IdMode::Value;
    let mut i: u64 = at;
    let mut run: u64 = at;
    loop {
        match mode {
            IdMode::Value => {
                i = compact_skip_ws(out, data, i, &mut run);
                if i >= n {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let c: u8 = data[i as usize];
                if c == b'"' {
                    i = match compact_step_str(out, data, i, &mut run) {
                        Some(value) => value,
                        None => {
                            out.truncate(saved as usize);
                            return StepOutcome::Fallback;
                        }
                    };
                    mode = IdMode::After;
                } else if c == b'{' || c == b'[' {
                    if base_depth.wrapping_add(depth) >= MAX_FAST_DEPTH {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    let is_obj: bool = c == b'{';
                    bstack_set(&mut lo, &mut hi, depth, is_obj);
                    depth = depth.wrapping_add(1);
                    i = compact_skip_ws(out, data, i.wrapping_add(1), &mut run);
                    if i >= n {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    let close: u8 = if is_obj { b'}' } else { b']' };
                    if data[i as usize] == close {
                        i = i.wrapping_add(1);
                        depth = depth.wrapping_sub(1);
                        mode = IdMode::After;
                    } else {
                        if is_obj {
                            dup_push_obj(dup, base_depth.wrapping_add(depth).wrapping_sub(1));
                        }
                        mode = if is_obj { IdMode::Key } else { IdMode::Value };
                    }
                } else {
                    let mut clean: bool = true;
                    let se: u64 =
                        match skip_scalar_fast(data, i, CleanTrack::Track, false, &mut clean) {
                            Some(value) => value,
                            None => {
                                out.truncate(saved as usize);
                                return StepOutcome::Fallback;
                            }
                        };
                    if !clean {
                        if i > run {
                            rt::push_bytes(out, &data[run as usize..i as usize]);
                        }
                        if !push_raw_num_exp(out, data, i, se) {
                            out.truncate(saved as usize);
                            return StepOutcome::Fallback;
                        }
                        run = se;
                    }
                    i = se;
                    mode = IdMode::After;
                }
            }
            IdMode::Key => {
                i = compact_skip_ws(out, data, i, &mut run);
                if i >= n || data[i as usize] != b'"' {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let ks: u64 = i.wrapping_add(1);
                let kstop: u64 = stop_at_32(data, ks);
                let kd: u64 = base_depth.wrapping_add(depth).wrapping_sub(1);
                let ke: u64 = if kstop < n && data[kstop as usize] == b'"' {
                    if !dup_add(dup, kd, data, ks, kstop) {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    kstop.wrapping_add(1)
                } else {
                    let mut key_esc: bool = false;
                    let end: u64 = match skip_str_info(data, i, &mut key_esc) {
                        Some(value) => value,
                        None => {
                            out.truncate(saved as usize);
                            return StepOutcome::Fallback;
                        }
                    };
                    if key_esc {
                        if !json_str_span_canonical(data, i, end) {
                            if i > run {
                                rt::push_bytes(out, &data[run as usize..i as usize]);
                            }
                            push_canonical_json_str_span(out, data, i, end);
                            run = end;
                        }
                        if !dup_add_escaped(dup, kd, data, ks, end.wrapping_sub(1)) {
                            out.truncate(saved as usize);
                            return StepOutcome::Fallback;
                        }
                    } else if !dup_add(dup, kd, data, ks, end.wrapping_sub(1)) {
                        out.truncate(saved as usize);
                        return StepOutcome::Fallback;
                    }
                    end
                };
                i = compact_skip_ws(out, data, ke, &mut run);
                if i >= n || data[i as usize] != b':' {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                i = i.wrapping_add(1);
                mode = IdMode::Value;
            }
            IdMode::After => {
                if depth == 0 {
                    if base_depth == 0
                        && run == at
                        && out.len() as u64 == saved
                        && i.wrapping_sub(at) >= rt::io::STDOUT_BUFFER_BYTES
                    {
                        *clean_span_end = i;
                        return StepOutcome::Emitted {
                            end: i,
                            truthy: true,
                        };
                    }
                    if i > run {
                        rt::push_bytes(out, &data[run as usize..i as usize]);
                    }
                    if emit_nl {
                        rt::push_byte(out, b'\n');
                    }
                    return StepOutcome::Emitted {
                        end: i,
                        truthy: true,
                    };
                }
                i = compact_skip_ws(out, data, i, &mut run);
                if i >= n {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
                let is_obj: bool = bstack_is_obj(lo, hi, depth.wrapping_sub(1));
                let c: u8 = data[i as usize];
                if c == b',' {
                    i = i.wrapping_add(1);
                    mode = if is_obj { IdMode::Key } else { IdMode::Value };
                } else if (is_obj && c == b'}') || (!is_obj && c == b']') {
                    i = i.wrapping_add(1);
                    depth = depth.wrapping_sub(1);
                    if is_obj {
                        dup_pop_obj(dup, base_depth.wrapping_add(depth));
                    }
                } else {
                    out.truncate(saved as usize);
                    return StepOutcome::Fallback;
                }
            }
        }
    }
}

pub(crate) const PRETTY_ONE_PASS_MAX: u64 = 131_072;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PrettyCursor {
    pub(crate) i: u64,
    pub(crate) lo: u64,
    pub(crate) hi: u64,
    pub(crate) depth: u64,
    pub(crate) mode: IdMode,
}

#[inline(always)]
pub(crate) fn pretty_step_one(
    out: &mut Bytes,
    dup: &mut DupScratch,
    data: &[u8],
    cur: &mut PrettyCursor,
    validate: bool,
) -> bool {
    let n: u64 = data.len() as u64;
    match cur.mode {
        IdMode::Value => {
            cur.i = if validate {
                skip_json_space(data, cur.i)
            } else {
                skip_ws_fast(data, cur.i)
            };
            if validate && cur.i >= n {
                return false;
            }
            let c: u8 = data[cur.i as usize];
            if c == b'"' {
                cur.i = match push_raw_str(out, data, cur.i) {
                    Some(v) => v,
                    None => return false,
                };
                cur.mode = IdMode::After;
            } else if c == b'{' || c == b'[' {
                if validate && cur.depth >= MAX_FAST_DEPTH {
                    return false;
                }
                let is_obj: bool = c == b'{';
                let p: u64 = skip_json_space(data, cur.i.wrapping_add(1));
                if validate && p >= n {
                    return false;
                }
                let close: u8 = if is_obj { b'}' } else { b']' };
                if p < n && data[p as usize] == close {
                    rt::push_bytes(out, if is_obj { &b"{}"[..] } else { &b"[]"[..] });
                    cur.i = p.wrapping_add(1);
                    cur.mode = IdMode::After;
                } else {
                    {
                        let depth = cur.depth;
                        bstack_set(&mut cur.lo, &mut cur.hi, depth, is_obj)
                    };
                    cur.depth = cur.depth.wrapping_add(1);
                    if is_obj {
                        if validate {
                            dup_push_obj(dup, cur.depth.wrapping_sub(1));
                        }
                        push_open_obj_indent(out, cur.depth, plain_format());
                        cur.mode = IdMode::Key;
                    } else {
                        push_open_arr_indent(out, cur.depth, plain_format());
                        cur.mode = IdMode::Value;
                    }
                    cur.i = p;
                }
            } else {
                let mut clean: bool = true;
                let se: u64 =
                    match skip_scalar_fast(data, cur.i, CleanTrack::Track, false, &mut clean) {
                        Some(v) => v,
                        None => return false,
                    };
                if clean {
                    rt::push_bytes(out, &data[cur.i as usize..se as usize]);
                } else if !push_raw_num_exp(out, data, cur.i, se) && validate {
                    return false;
                }
                cur.i = se;
                cur.mode = IdMode::After;
            }
        }
        IdMode::Key => {
            cur.i = skip_json_space(data, cur.i);
            if validate && (cur.i >= n || data[cur.i as usize] != b'"') {
                return false;
            }
            let ks: u64 = cur.i.wrapping_add(1);
            let stop: u64 = rt::json::stop_at(data, ks);
            let ke: u64 = if stop < n && data[stop as usize] == b'"' {
                if validate && !dup_add(dup, cur.depth.wrapping_sub(1), data, ks, stop) {
                    return false;
                }
                bytes_reserve(out, stop.wrapping_add(3).wrapping_sub(cur.i));
                rt::push_bytes(out, &data[cur.i as usize..stop.wrapping_add(1) as usize]);
                rt::push_bytes(out, b": ");
                stop.wrapping_add(1)
            } else if validate {
                let mut key_esc: bool = false;
                let end: u64 = match skip_str_info(data, cur.i, &mut key_esc) {
                    Some(v) => v,
                    None => return false,
                };
                if key_esc {
                    if !dup_add_escaped(
                        dup,
                        cur.depth.wrapping_sub(1),
                        data,
                        ks,
                        end.wrapping_sub(1),
                    ) {
                        return false;
                    }
                } else if !dup_add(
                    dup,
                    cur.depth.wrapping_sub(1),
                    data,
                    ks,
                    end.wrapping_sub(1),
                ) {
                    return false;
                }
                push_str_span(out, data, cur.i, end, key_esc, false);
                rt::push_bytes(out, b": ");
                end
            } else {
                let end: u64 = match push_raw_str_slow(out, data, cur.i) {
                    Some(v) => v,
                    None => return false,
                };
                rt::push_bytes(out, b": ");
                end
            };
            cur.i = skip_json_space(data, ke);
            if validate && (cur.i >= n || data[cur.i as usize] != b':') {
                return false;
            }
            cur.i = cur.i.wrapping_add(1);
            cur.mode = IdMode::Value;
        }
        IdMode::After => {
            cur.i = skip_json_space(data, cur.i);
            if validate && cur.i >= n {
                return false;
            }
            let is_obj: bool = bstack_is_obj(cur.lo, cur.hi, cur.depth.wrapping_sub(1));
            let c: u8 = data[cur.i as usize];
            if c == b',' {
                push_comma_indent(out, cur.depth, plain_format());
                cur.i = cur.i.wrapping_add(1);
                cur.mode = if is_obj { IdMode::Key } else { IdMode::Value };
            } else if !validate || (is_obj && c == b'}') || (!is_obj && c == b']') {
                cur.i = cur.i.wrapping_add(1);
                cur.depth = cur.depth.wrapping_sub(1);
                if validate && is_obj {
                    dup_pop_obj(dup, cur.depth);
                }
                push_nl_indent(out, cur.depth, plain_format());
                rt::push_byte(out, if is_obj { b'}' } else { b']' });
            } else {
                return false;
            }
        }
    }
    true
}

/// Single-pass validating pretty-printer for one JSON document at `at`. Buffers at most
/// `PRETTY_ONE_PASS_MAX` bytes before returning `Fallback` so NDJSON lines and small/medium
/// documents skip both `std.json.Framer` and a second validation pass while huge documents
/// still stream through `fast_identity_pretty_doc` in O(1) extra RAM.
pub(crate) fn fast_identity_pretty_at(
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
    let c0: u8 = data[at as usize];
    if c0 != b'{' && c0 != b'[' {
        let mut dummy: u64 = 0;
        return fast_identity_compact_at(out, dup, data, at, eof, style, &mut dummy);
    }
    let join: bool = matches!(style, EmitStyle::Join);
    let saved: u64 = out.len() as u64;
    let max_out: u64 = saved.wrapping_add(PRETTY_ONE_PASS_MAX);
    dup_reset(dup);
    let mut cur = PrettyCursor {
        i: at,
        lo: 0,
        hi: 0,
        depth: 0,
        mode: IdMode::Value,
    };
    loop {
        if matches!(cur.mode, IdMode::After) {
            if cur.depth == 0 {
                if !join {
                    rt::push_byte(out, b'\n');
                }
                return StepOutcome::Emitted {
                    end: cur.i,
                    truthy: true,
                };
            }
            if out.len() as u64 > max_out {
                out.truncate(saved as usize);
                return StepOutcome::Fallback;
            }
        }
        if !pretty_step_one(out, dup, data, &mut cur, true) {
            out.truncate(saved as usize);
            return StepOutcome::Fallback;
        }
    }
}

/// Validates and streams one pretty-printed JSON document directly into
/// `ctx.out`, flushing every `std.io.STDOUT_BUFFER_BYTES` bytes so large single documents stay O(1) extra RAM.
pub(crate) fn pretty_spare_chunk(
    w: &mut SpareWriter,
    doc: &[u8],
    i: &mut u64,
    lo: &mut u64,
    hi: &mut u64,
    depth: &mut u64,
    mode: &mut IdMode,
) -> bool {
    let n: u64 = doc.len() as u64;
    while w.remaining() >= 256 {
        match *mode {
            IdMode::Value => {
                *i = skip_ws_fast(doc, *i);
                let c: u8 = doc[*i as usize];
                if c == b'"' {
                    let stop: u64 = stop_at_32(doc, (*i).wrapping_add(1));
                    if stop >= n
                        || doc[stop as usize] != b'"'
                        || stop.wrapping_add(1).wrapping_sub(*i) > w.remaining()
                    {
                        return false;
                    }
                    w.push_bytes(&doc[*i as usize..stop.wrapping_add(1) as usize]);
                    *i = stop.wrapping_add(1);
                    *mode = IdMode::After;
                } else if c == b'{' || c == b'[' {
                    let is_obj: bool = c == b'{';
                    let p: u64 = skip_ws_fast(doc, (*i).wrapping_add(1));
                    if p < n && doc[p as usize] == (if is_obj { b'}' } else { b']' }) {
                        w.push(c);
                        w.push(if is_obj { b'}' } else { b']' });
                        *i = p.wrapping_add(1);
                        *mode = IdMode::After;
                    } else if *depth < 32 {
                        bstack_set(lo, hi, *depth, is_obj);
                        *depth = (*depth).wrapping_add(1);
                        w.push_bytes(if is_obj {
                            &OPEN_OBJ_SPACES[..2u64.wrapping_add((*depth).wrapping_mul(2)) as usize]
                        } else {
                            &OPEN_ARR_SPACES[..2u64.wrapping_add((*depth).wrapping_mul(2)) as usize]
                        });
                        *i = p;
                        *mode = if is_obj { IdMode::Key } else { IdMode::Value };
                    } else {
                        return false;
                    }
                } else {
                    let mut clean: bool = true;
                    let Some(se) = skip_scalar_fast(doc, *i, CleanTrack::Track, false, &mut clean)
                    else {
                        return false;
                    };
                    if !clean || se.wrapping_sub(*i) > w.remaining() {
                        return false;
                    }
                    w.push_bytes(&doc[*i as usize..se as usize]);
                    *i = se;
                    *mode = IdMode::After;
                }
            }
            IdMode::Key => {
                *i = skip_ws_fast(doc, *i);
                let stop: u64 = stop_at_32(doc, (*i).wrapping_add(1));
                if stop >= n
                    || doc[stop as usize] != b'"'
                    || stop.wrapping_add(3).wrapping_sub(*i) > w.remaining()
                {
                    return false;
                }
                w.push_bytes(&doc[*i as usize..stop.wrapping_add(1) as usize]);
                w.push(b':');
                w.push(b' ');
                *i = skip_ws_fast(doc, stop.wrapping_add(1)).wrapping_add(1);
                *mode = IdMode::Value;
            }
            IdMode::After => {
                if *depth == 0 {
                    return true;
                }
                if *depth > 32 {
                    return false;
                }
                *i = skip_ws_fast(doc, *i);
                let is_obj: bool = bstack_is_obj(*lo, *hi, (*depth).wrapping_sub(1));
                if doc[*i as usize] == b',' {
                    w.push_bytes(
                        &COMMA_NL_SPACES[..2u64.wrapping_add((*depth).wrapping_mul(2)) as usize],
                    );
                    *i = (*i).wrapping_add(1);
                    *mode = if is_obj { IdMode::Key } else { IdMode::Value };
                } else {
                    *depth = (*depth).wrapping_sub(1);
                    w.push_bytes(
                        &NL_SPACES[..1u64.wrapping_add((*depth).wrapping_mul(2)) as usize],
                    );
                    w.push(if is_obj { b'}' } else { b']' });
                    *i = (*i).wrapping_add(1);
                }
            }
        }
    }
    false
}

// Blood has the statement that is never reached, too.
#[allow(unreachable_code)]
pub(crate) fn fast_identity_pretty_doc(ctx: &mut Ctx, doc: &[u8]) -> Result<bool, Fault> {
    let n: u64 = doc.len() as u64;
    let start: u64 = skip_json_space(doc, 0);
    if start >= n {
        return Ok(false);
    }
    let c0: u8 = doc[start as usize];
    {
        dup_reset(&mut ctx.dup);
        let mut st: WalkState = WalkState {
            present: 0,
            plain: 0,
            clean: true,
            dup_ok: true,
        };
        let end: u64 = if c0 == 123 || c0 == 91 || c0 == 34 {
            match skip_val(doc, start, 0, CleanTrack::DupOnly, &mut st, &mut ctx.dup) {
                Some(value) => value,
                None => return Ok(false),
            }
        } else {
            let mut cl: bool = true;
            match skip_scalar_fast(doc, start, CleanTrack::Ignore, true, &mut cl) {
                Some(value) => value,
                None => return Ok(false),
            }
        };
        if !st.dup_ok || skip_json_space(doc, end) != n {
            return Ok(false);
        }
    }
    let join: bool = matches!(ctx.style, EmitStyle::Join);
    if c0 != 123 && c0 != 91 {
        let mut dummy: u64 = 0;
        match {
            let style = ctx.style;
            fast_identity_compact_at(
                &mut ctx.out,
                &mut ctx.dup,
                doc,
                start,
                true,
                style,
                &mut dummy,
            )
        } {
            StepOutcome::Emitted { truthy, .. } => {
                output_ready(ctx, truthy)?;
                return Ok(true);
            }
            _ => return Ok(false),
        }
    }
    let mut cur = PrettyCursor {
        i: start,
        lo: 0,
        hi: 0,
        depth: 0,
        mode: IdMode::Value,
    };
    let mut done: bool = false;
    loop {
        let _ = write_spare(
            &mut ctx.out,
            rt::io::STDOUT_BUFFER_BYTES,
            |w: &mut SpareWriter| {
                done = pretty_spare_chunk(
                    w,
                    doc,
                    &mut cur.i,
                    &mut cur.lo,
                    &mut cur.hi,
                    &mut cur.depth,
                    &mut cur.mode,
                );
            },
        );
        if done {
            if !join {
                rt::push_byte(&mut ctx.out, b'\n');
            }
            output_ready(ctx, true)?;
            return Ok(true);
        }
        if ctx.out.len() as u64 + 512 >= rt::io::STDOUT_BUFFER_BYTES {
            flush(ctx)?;
        }
        if matches!(cur.mode, IdMode::After) {
            if cur.depth == 0 {
                if !join {
                    rt::push_byte(&mut ctx.out, b'\n');
                }
                output_ready(ctx, true)?;
                return Ok(true);
            }
            if ctx.out.len() as u64 >= rt::io::STDOUT_BUFFER_BYTES {
                flush(ctx)?;
            }
        }
        if !pretty_step_one(&mut ctx.out, &mut ctx.dup, doc, &mut cur, false) {
            return Ok(false);
        }
    }
    Ok(true)
}
