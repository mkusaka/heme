//! `pkg/toml/parse/value/fast.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn skip_ws_lf(at: &mut u64, s: &[u8]) {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    while i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
        i = i.wrapping_add(1);
    }
    *at = i;
}

#[inline]
pub fn skip_array_ws(at: &mut u64, s: &[u8]) -> Result<(), ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    loop {
        while i < n {
            let b: u8 = s[i as usize];
            if b != b' ' && b != b'\t' && b != b'\n' {
                break;
            }
            i = i.wrapping_add(1);
        }
        if i < n && s[i as usize] == b'#' {
            i = i.wrapping_add(1);
            while i < n {
                i = scan_ctrl_stop(s, i);
                if i >= n {
                    break;
                }
                let b: u8 = s[i as usize];
                if b == b'\n' {
                    break;
                }
                if b == b'\t' {
                    i = i.wrapping_add(1);
                    continue;
                }
                return Err(ValueFault::CommentControl(i));
            }
            continue;
        }
        break;
    }
    *at = i;
    Ok(())
}

#[inline(always)]
pub fn skip_inline_ws(at: &mut u64, s: &[u8], spec: Spec) -> Result<(), ValueFault> {
    if matches!(spec, Spec::V1_1) {
        skip_array_ws_fast(at, s)
    } else {
        skip_ws_lf(at, s);
        Ok(())
    }
}

#[inline(always)]
pub fn inline_sep(at: &mut u64, s: &[u8], spec: Spec) -> Result<bool, ValueFault> {
    let mut i: u64 = *at;
    skip_inline_ws(&mut i, s, spec)?;
    let n: u64 = s.len() as u64;
    if i >= n {
        return Err(ValueFault::InlineEnd(i));
    }
    let c: u8 = s[i as usize];
    if c == b'}' {
        *at = i.wrapping_add(1);
        return Ok(true);
    }
    if c != b',' {
        if matches!(spec, Spec::V1_1) {
            return Err(ValueFault::InlineSeparator(i));
        }
        return Err(ValueFault::InlineLineEnd(i));
    }
    i = i.wrapping_add(1);
    skip_inline_ws(&mut i, s, spec)?;
    if i < n && s[i as usize] == b'}' {
        if matches!(spec, Spec::V1_1) {
            *at = i.wrapping_add(1);
            return Ok(true);
        }
        return Err(ValueFault::TrailingComma(i));
    }
    if i >= n {
        return Err(ValueFault::InlineEnd(i));
    }
    if matches!(spec, Spec::V1_0) && s[i as usize] == b'\n' {
        return Err(ValueFault::InlineNewline(i));
    }
    *at = i;
    Ok(false)
}

#[inline(always)]
pub(crate) fn skip_array_ws_fast(at: &mut u64, s: &[u8]) -> Result<(), ValueFault> {
    let n: u64 = s.len() as u64;
    let mut i: u64 = *at;
    while i < n {
        let b: u8 = s[i as usize];
        if b != b' ' && b != b'\t' && b != b'\n' {
            break;
        }
        i = i.wrapping_add(1);
    }
    *at = i;
    if i < n && s[i as usize] == b'#' {
        skip_array_ws(at, s)?;
    };
    Ok(())
}

/// Consume the opening bracket or the previous item's separator. A closing
/// bracket ends the array both before and after a trailing comma.
#[inline(always)]
pub fn array_next(at: &mut u64, s: &[u8], first: bool) -> Result<bool, ValueFault> {
    let n: u64 = s.len() as u64;
    if !first {
        skip_array_ws_fast(at, s)?;
        if *at >= n {
            return Err(ValueFault::ArrayEnd(*at));
        }
        let c: u8 = s[*at as usize];
        if c == b']' {
            *at = (*at).wrapping_add(1);
            return Ok(false);
        }
        if c != b',' {
            return Err(ValueFault::ArraySeparator(*at));
        }
    }
    *at = (*at).wrapping_add(1);
    if *at < n && s[*at as usize] == b' ' {
        *at = (*at).wrapping_add(1);
    }
    skip_array_ws_fast(at, s)?;
    if *at >= n {
        return Err(ValueFault::ArrayEnd(*at));
    }
    if s[*at as usize] != b']' {
        return Ok(true);
    }
    *at = (*at).wrapping_add(1);
    Ok(false)
}

#[inline(always)]
pub fn inline_start(at: &mut u64, s: &[u8], depth: u64, spec: Spec) -> Result<bool, ValueFault> {
    if depth >= MAX_DEPTH {
        return Err(ValueFault::Depth(*at));
    }
    *at = (*at).wrapping_add(1);
    skip_inline_ws(at, s, spec)?;
    if *at >= s.len() as u64 {
        return Err(ValueFault::InlineEnd(*at));
    }
    if s[*at as usize] != b'}' {
        return Ok(true);
    }
    *at = (*at).wrapping_add(1);
    Ok(false)
}

pub fn inline_sep_exact(p: &mut Parser, s: &[u8]) -> Result<bool, Error> {
    Ok({
        let spec = p.spec;
        inline_sep(&mut p.at, s, spec)
    }
    .map_err(|e| e.diagnostic(s))?)
}

/// Cold recovery after a speculative scan. Only JSON needs the parsed value.
#[cold]
pub fn value_exact(
    at: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    out: &mut Bytes,
) -> Result<u64, Error> {
    let mut p = Parser {
        at: *at,
        mode: if matches!(mode, Mode::Check) {
            Mode::Check
        } else {
            Mode::Parse
        },
        spec,
        eol: EolMode::Lf,
    };
    let v = parser_value(&mut p, s, depth)?;
    *at = p.at;
    if !matches!(mode, Mode::Check) {
        encode_json_into(&v, matches!(mode, Mode::Tagged), out);
    }
    if is_composite_val(&v) {
        Ok(SHAPE_COMPOSITE)
    } else {
        Ok(SHAPE_SCALAR)
    }
}

#[cold]
pub fn check_value_exact(at: &mut u64, s: &[u8], depth: u64, spec: Spec) -> Result<u64, Error> {
    let mut unused = Bytes::new();
    value_exact(at, s, depth, spec, Mode::Check, &mut unused)
}

pub(crate) fn spill_inline_doc(
    s: &[u8],
    depth: u64,
    focus: Focus,
    starts: &[u64],
    lens: &[u64],
    shapes: &[u8],
) -> Doc {
    let count = starts.len() as u64;
    let mut d: Doc = doc_with_hint(0, focus, Focus::Keep);
    d.header_depth = depth + 1;
    if count > 0 {
        d.nodes[ROOT.raw as usize].fields = Vec::with_capacity((count + 4) as usize);
        for j in 0..count {
            let tag: u64 = if shapes[j as usize] == FAST_SCALAR {
                TAG_SEALED_SCALAR
            } else {
                TAG_SEALED_COMPOSITE
            };
            let kr = KeyRef {
                from: starts[j as usize],
                to: (starts[j as usize] + lens[j as usize]) | KEY_JSON_SAFE,
            };
            append_field(&mut d.nodes[ROOT.raw as usize], s, &d.decoded, kr, tag, 0);
        }
    }
    d
}

/// Keep the validated prefix and resume in Doc at the first complex or excess key.
/// In JSON mode only the remaining fields need to be appended.
#[cold]
pub fn spill_inline(
    at: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    starts: &[u64],
    lens: &[u64],
    shapes: &[u8],
    saved: u64,
    out: &mut Bytes,
) -> bool {
    let emit: bool = !matches!(mode, Mode::Check);
    let focus: Focus = if emit { Focus::Json } else { Focus::Skip };
    let mut d = spill_inline_doc(s, depth, focus, starts, lens, shapes);
    d.tagged = matches!(mode, Mode::Tagged);
    let mut p = Parser {
        at: *at,
        mode: if emit { Mode::Parse } else { Mode::Check },
        spec,
        eol: EolMode::Lf,
    };
    let _ = match parser_inline_table_rest(&mut p, s, "", *at, &mut d) {
        Ok(v) => v,
        Err(Error { .. }) => {
            if emit {
                out.truncate(saved as usize);
            }
            return false;
        }
    };
    if emit {
        node_json_body(&d, ROOT, out);
        rt::push_byte(out, b'}');
    }
    *at = p.at;
    true
}

#[inline(always)]
pub fn check_value_fast(at: &mut u64, s: &[u8], depth: u64, spec: Spec) -> u8 {
    let mut unused = Bytes::new();
    scan_value_fast(at, s, depth, spec, Mode::Check, &mut unused)
}

/// Check and JSON share one walk. On failure leave the cursor at the value;
/// the caller rolls back any output before asking the exact parser for a diagnostic.
pub fn scan_value_fast(
    at: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    out: &mut Bytes,
) -> u8 {
    if depth > MAX_DEPTH || *at >= s.len() as u64 {
        return FAST_FAIL;
    }
    let mut i = *at;
    let c = s[i as usize];
    if c == b'[' {
        if !scan_array_fast(&mut i, s, depth, spec, mode, out) {
            return FAST_FAIL;
        }
        *at = i;
        return FAST_COMPOSITE;
    }
    if c == b'{' {
        if !scan_inline_fast(&mut i, s, depth, spec, mode, out) {
            return FAST_FAIL;
        }
        *at = i;
        return FAST_COMPOSITE;
    }
    let n: u64 = s.len() as u64;
    let tagged: bool = matches!(mode, Mode::Tagged);
    if c == b'"' || c == b'\'' {
        let end: u64 = if c == b'"' {
            scan_plain_str_at(s, i)
        } else {
            scan_plain_lit_at(s, i)
        };
        if end > 0 {
            if !matches!(mode, Mode::Check) {
                if c == b'"' {
                    if tagged {
                        emit_tagged_str_raw(out, &s[i as usize..end as usize]);
                    } else {
                        push_slice_fast(out, s, i, end.wrapping_sub(i));
                    }
                } else {
                    let inner = &s[i.wrapping_add(1) as usize..end.wrapping_sub(1) as usize];
                    if json_esc_free(inner) {
                        emit_quoted_span(out, inner, tagged);
                    } else {
                        if tagged {
                            rt::push_bytes(out, TAG_STR_PFX);
                        }
                        rt::json::push_str_bytes(out, inner);
                        if tagged {
                            rt::push_byte(out, b'}');
                        }
                    }
                }
            }
            *at = end;
            return FAST_SCALAR;
        }
        if !scan_string_lf(&mut i, s, spec, mode, out) {
            return FAST_FAIL;
        }
    } else if c == b't'
        && i.wrapping_add(4) <= n
        && s[i.wrapping_add(1) as usize] == b'r'
        && s[i.wrapping_add(2) as usize] == b'u'
        && s[i.wrapping_add(3) as usize] == b'e'
    {
        if tagged {
            rt::push_bytes(out, TAG_TRUE);
        } else if matches!(mode, Mode::Parse) {
            rt::push_bytes(out, &0x65757274u32.to_le_bytes());
        }
        i = i.wrapping_add(4);
    } else if c == b'f'
        && i.wrapping_add(5) <= n
        && s[i.wrapping_add(1) as usize] == b'a'
        && s[i.wrapping_add(2) as usize] == b'l'
        && s[i.wrapping_add(3) as usize] == b's'
        && s[i.wrapping_add(4) as usize] == b'e'
    {
        if tagged {
            rt::push_bytes(out, TAG_FALSE);
        } else if matches!(mode, Mode::Parse) {
            rt::push_bytes(out, b"false");
        }
        i = i.wrapping_add(5);
    } else {
        let neg: bool = c == b'-';
        let p0: u64 = if neg { i.wrapping_add(1) } else { i };
        if p0 < n && is_digit(s[p0 as usize]) {
            let c0: u8 = s[p0 as usize];
            let mut j: u64 = p0.wrapping_add(1);
            if c0 != b'0' {
                while j < n && is_digit(s[j as usize]) {
                    j = j.wrapping_add(1);
                }
            }
            let ilen: u64 = j.wrapping_sub(p0);
            if j < n && s[j as usize] == b'.' {
                let f0: u64 = j.wrapping_add(1);
                if f0 < n && is_digit(s[f0 as usize]) {
                    let mut k: u64 = f0.wrapping_add(1);
                    while k < n && is_digit(s[k as usize]) {
                        k = k.wrapping_add(1);
                    }
                    if k >= n
                        || (s[k as usize] != b'_'
                            && s[k as usize] != b'e'
                            && s[k as usize] != b'E'
                            && s[k as usize] != b'.'
                            && s[k as usize] != b'-'
                            && s[k as usize] != b':')
                    {
                        if !matches!(mode, Mode::Check) {
                            let trim: u64 = plain_float_trim(s, c0, ilen, f0, k);
                            if trim > 0 {
                                if tagged {
                                    emit_tagged_val(
                                        out,
                                        TAG_FLT_PFX,
                                        &s[i as usize..trim as usize],
                                    );
                                } else {
                                    push_slice_fast(out, s, i, trim.wrapping_sub(i));
                                }
                                *at = k;
                                return FAST_SCALAR;
                            }
                            emit_float_parsed(
                                match scan_float_value(s, i, k, false) {
                                    Ok(v) => v,
                                    Err(_) => return FAST_FAIL,
                                },
                                tagged,
                                out,
                            );
                        }
                        *at = k;
                        return FAST_SCALAR;
                    } else if s[k as usize] == b'e' || s[k as usize] == b'E' {
                        let mut ep: u64 = k.wrapping_add(1);
                        let eneg: bool = ep < n && s[ep as usize] == b'-';
                        let eplus: bool = ep < n && s[ep as usize] == b'+';
                        if eneg || eplus {
                            ep = ep.wrapping_add(1);
                        }
                        let ed0: u64 = ep;
                        if ep < n && is_digit(s[ep as usize]) {
                            let mut ev: u64 = s[ep as usize].wrapping_sub(b'0') as u64;
                            ep = ep.wrapping_add(1);
                            while ep < n && is_digit(s[ep as usize]) {
                                if ev < 1000 {
                                    ev = ev
                                        .wrapping_mul(10)
                                        .wrapping_add(s[ep as usize].wrapping_sub(b'0') as u64);
                                }
                                ep = ep.wrapping_add(1);
                            }
                            if ep >= n
                                || (s[ep as usize] != b'_'
                                    && s[ep as usize] != b'.'
                                    && s[ep as usize] != b'-'
                                    && s[ep as usize] != b':'
                                    && s[ep as usize] != b'e'
                                    && s[ep as usize] != b'E')
                            {
                                if !matches!(mode, Mode::Check) {
                                    // Canonical `[-]d.ddde[-]NN` matching `push_f64_shortest` scientific window (`<= 15` digits, exp in -300..-5 or 16..300).
                                    if ilen == 1
                                        && c0 != b'0'
                                        && 1u64.wrapping_add(k.wrapping_sub(f0)) <= 15
                                        && s[k.wrapping_sub(1) as usize] != b'0'
                                        && s[k as usize] == b'e'
                                        && !eplus
                                        && s[ed0 as usize] != b'0'
                                        && ev <= 300
                                        && ((eneg && ev >= 5) || (!eneg && ev >= 16))
                                    {
                                        if tagged {
                                            emit_tagged_val(
                                                out,
                                                TAG_FLT_PFX,
                                                &s[i as usize..ep as usize],
                                            );
                                        } else {
                                            push_slice_fast(out, s, i, ep.wrapping_sub(i));
                                        }
                                    } else {
                                        emit_float_parsed(
                                            match scan_float_value(s, i, ep, false) {
                                                Ok(v) => v,
                                                Err(_) => return FAST_FAIL,
                                            },
                                            tagged,
                                            out,
                                        );
                                    }
                                }
                                *at = ep;
                                return FAST_SCALAR;
                            }
                        }
                    }
                }
            } else if !neg && ilen == 4 && j < n && s[j as usize] == b'-' {
                let mut ins: u64 = 0;
                let kind: DateKind = match scan_datetime(&mut i, s, spec, &mut ins) {
                    Ok(v) => v,
                    Err(_) => return FAST_FAIL,
                };
                if !matches!(mode, Mode::Check) {
                    emit_time_span(kind, s, *at, i, ins, tagged, out);
                }
                *at = i;
                return FAST_SCALAR;
            } else if !neg && ilen == 2 && j < n && s[j as usize] == b':' {
                let mut ins: u64 = 0;
                let _ = match scan_time_body(&mut i, s, spec, &mut ins) {
                    Ok(v) => v,
                    Err(_) => return FAST_FAIL,
                };
                if !matches!(mode, Mode::Check) {
                    emit_time_span(DateKind::LocalTime, s, *at, i, ins, tagged, out);
                }
                *at = i;
                return FAST_SCALAR;
            } else if !neg
                && c0 == b'0'
                && j < n
                && (s[j as usize] == b'x' || s[j as usize] == b'o' || s[j as usize] == b'b')
            {
                let nx: u8 = s[j as usize];
                let mut ri: u64 = j.wrapping_add(1);
                let mut over: bool = false;
                let base: u64 = if nx == b'x' {
                    16
                } else if nx == b'o' {
                    8
                } else {
                    2
                };
                let shift: u64 = if nx == b'x' {
                    4
                } else if nx == b'o' {
                    3
                } else {
                    1
                };
                let mag: u64 = match scan_mag_pow2(&mut ri, s, base, shift, &mut over) {
                    Ok(v) => v,
                    Err(_) => return FAST_FAIL,
                };
                let val: i64 = match finish_int_i64(ri, mag, false, over) {
                    Ok(v) => v,
                    Err(_) => return FAST_FAIL,
                };
                if matches!(mode, Mode::Parse) {
                    rt::bytes::bytes_::push_i64(out, val);
                } else if tagged {
                    rt::push_bytes(out, TAG_INT_PFX);
                    rt::bytes::bytes_::push_i64(out, val);
                    rt::push_bytes(out, b"\"}");
                }
                *at = ri;
                return FAST_SCALAR;
            } else if (c0 != b'0' || !neg)
                && ilen <= 18
                && (j >= n
                    || (s[j as usize] != b'-'
                        && s[j as usize] != b':'
                        && s[j as usize] != b'_'
                        && s[j as usize] != b'e'
                        && s[j as usize] != b'E'
                        && !(c0 == b'0' && is_digit(s[j as usize]))))
            {
                if matches!(mode, Mode::Parse) {
                    push_slice_fast(out, s, i, j.wrapping_sub(i));
                } else if tagged {
                    emit_tagged_val(out, TAG_INT_PFX, &s[i as usize..j as usize]);
                }
                *at = j;
                return FAST_SCALAR;
            }
        }
        let token = match scan_scalar(&mut i, s, spec) {
            Ok(v) => v,
            Err(_) => return FAST_FAIL,
        };
        if !matches!(mode, Mode::Check) {
            match emit_scalar(token, s, *at, i, tagged, out) {
                Ok(v) => v,
                Err(_) => return FAST_FAIL,
            };
        }
    }
    *at = i;
    FAST_SCALAR
}

/// If a plain `<= 15`-digit decimal float (`s[i..k]`, fraction `s[f0..k]`) matches `push_f64_shortest`'s
/// plain window, returns its trimmed end offset; otherwise `0`.
#[inline(always)]
pub(crate) fn plain_float_trim(s: &[u8], c0: u8, ilen: u64, f0: u64, k: u64) -> u64 {
    if ilen.wrapping_add(k.wrapping_sub(f0)) > 15 {
        return 0;
    }
    let mut trim: u64 = k;
    while trim > f0.wrapping_add(1) && s[trim.wrapping_sub(1) as usize] == b'0' {
        trim = trim.wrapping_sub(1);
    }
    if c0 == b'0' && s[trim.wrapping_sub(1) as usize] != b'0' {
        let mut lz: u64 = f0;
        while lz < trim && s[lz as usize] == b'0' {
            lz = lz.wrapping_add(1);
        }
        if lz.wrapping_sub(f0) > 3 {
            return 0;
        }
    }
    trim
}

/// Scans an un-underscored decimal integer (`<= 18` digits, excluding `-0`) or canonical plain float
/// (`<= 15` digits). Returns scan end offset (caller checks the delimiter byte) or `0` to bail.
/// Sets `vkind` to `1` (int) or `4` (float), and `emit_end` to the trimmed output end.
#[inline(always)]
pub(crate) fn scan_plain_num_fast(s: &[u8], i: u64, emit_end: &mut u64, vkind: &mut u8) -> u64 {
    let n: u64 = s.len() as u64;
    let neg: bool = s[i as usize] == b'-';
    let p0: u64 = if neg { i.wrapping_add(1) } else { i };
    if p0 >= n || !is_digit(s[p0 as usize]) {
        return 0;
    }
    let c0: u8 = s[p0 as usize];
    let mut j: u64 = p0.wrapping_add(1);
    if c0 != b'0' {
        while j < n && is_digit(s[j as usize]) {
            j = j.wrapping_add(1);
        }
    }
    let ilen: u64 = j.wrapping_sub(p0);
    if j < n && s[j as usize] == b'.' {
        let f0: u64 = j.wrapping_add(1);
        if f0 >= n || !is_digit(s[f0 as usize]) {
            return 0;
        }
        let mut k: u64 = f0.wrapping_add(1);
        while k < n && is_digit(s[k as usize]) {
            k = k.wrapping_add(1);
        }
        let trim: u64 = plain_float_trim(s, c0, ilen, f0, k);
        if trim == 0 {
            return 0;
        }
        *emit_end = trim;
        *vkind = 4;
        return k;
    }
    if (c0 == b'0' && neg) || ilen > 18 {
        return 0;
    }
    *emit_end = j;
    *vkind = 1;
    j
}

#[inline(always)]
pub(crate) fn is_arr_delim(b: u8) -> bool {
    b == b',' || b == b']' || b == b' ' || b == b'\t' || b == b'\n'
}

#[inline(always)]
pub(crate) fn try_scan_arr_dt(s: &[u8], i: u64, spec: Spec, no_ins: bool) -> u64 {
    let n: u64 = s.len() as u64;
    let (mut dt, mut ins): (u64, u64) = (i, 0);
    if n.wrapping_sub(i) > 4
        && s[i.wrapping_add(4) as usize] == b'-'
        && is_digit(s[i.wrapping_add(1) as usize])
        && is_digit(s[i.wrapping_add(2) as usize])
        && is_digit(s[i.wrapping_add(3) as usize])
    {
        let _ = match scan_datetime(&mut dt, s, spec, &mut ins) {
            Ok(v) => v,
            Err(_) => return 0,
        };
    } else if n.wrapping_sub(i) > 2
        && s[i.wrapping_add(2) as usize] == b':'
        && is_digit(s[i.wrapping_add(1) as usize])
    {
        let _ = match scan_time_body(&mut dt, s, spec, &mut ins) {
            Ok(v) => v,
            Err(_) => return 0,
        };
    } else {
        return 0;
    }
    if (!no_ins || ins == 0) && (dt >= n || is_arr_delim(s[dt as usize])) {
        dt
    } else {
        0
    }
}

/// Streams consecutive plain untagged-JSON array elements straight into `w`.
/// Returns: 0 = non-plain at `at`, 1 = `]` emitted, 2 = need `next_chunk`, 3 = error, 4 = `#` at `at`.
pub(crate) fn scan_array_json_chunk(
    s: &[u8],
    at: &mut u64,
    first: &mut bool,
    spec: Spec,
    w: &mut SpareWriter,
    next_chunk: &mut u64,
) -> u8 {
    let (n, mut i): (u64, u64) = (s.len() as u64, *at);
    loop {
        if i >= n {
            *at = i;
            return 3;
        }
        let c: u8 = s[i as usize];
        let (mut ve, mut es, mut ee, mut quote, mut vk): (u64, u64, u64, bool, u8) =
            (0, i, 0, false, 0);
        if c == b'"' {
            ve = scan_plain_str_at(s, i);
            if ve == 0 {
                ve = scan_json_basic_str(s, i);
            }
            if ve == 0 {
                *at = i;
                return 0;
            }
            ee = ve;
        } else if is_digit(c) || c == b'-' {
            let dt: u64 = if c != b'-' {
                try_scan_arr_dt(s, i, spec, true)
            } else {
                0
            };
            if dt > 0 {
                ve = dt;
                ee = dt;
                quote = true;
            } else {
                ve = scan_plain_num_fast(s, i, &mut ee, &mut vk);
                if ve == 0 || (ve < n && !is_arr_delim(s[ve as usize])) {
                    *at = i;
                    return 0;
                }
            }
        } else if c == b'\'' {
            ve = scan_plain_lit_at(s, i);
            if ve == 0
                || !json_esc_free(&s[i.wrapping_add(1) as usize..ve.wrapping_sub(1) as usize])
            {
                *at = i;
                return 0;
            }
            es = i.wrapping_add(1);
            ee = ve.wrapping_sub(1);
            quote = true;
        } else if c == b't'
            && i.wrapping_add(4) <= n
            && s[i.wrapping_add(1) as usize] == b'r'
            && s[i.wrapping_add(2) as usize] == b'u'
            && s[i.wrapping_add(3) as usize] == b'e'
            && (i.wrapping_add(4) >= n || is_arr_delim(s[i.wrapping_add(4) as usize]))
        {
            ve = i.wrapping_add(4);
            ee = ve;
        } else if c == b'f'
            && i.wrapping_add(5) <= n
            && s[i.wrapping_add(1) as usize] == b'a'
            && s[i.wrapping_add(2) as usize] == b'l'
            && s[i.wrapping_add(3) as usize] == b's'
            && s[i.wrapping_add(4) as usize] == b'e'
            && (i.wrapping_add(5) >= n || is_arr_delim(s[i.wrapping_add(5) as usize]))
        {
            ve = i.wrapping_add(5);
            ee = ve;
        } else {
            *at = i;
            return 0;
        }
        let need: u64 = ee.wrapping_sub(es).wrapping_add(4);
        if w.remaining() < need {
            *next_chunk = if need > 2048 { need } else { 2048 };
            *at = i;
            return 2;
        }
        if !*first {
            if quote {
                w.push_bytes(b",\"");
            } else {
                w.push_bytes(b",");
            }
        } else if quote {
            w.push_bytes(b"\"");
        }
        w.push_bytes(&s[es as usize..ee as usize]);
        if quote {
            w.push_bytes(b"\"");
        }
        *first = false;
        i = ve;
        while i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t' || s[i as usize] == b'\n') {
            i = i.wrapping_add(1);
        }
        if i >= n {
            *at = i;
            return 3;
        }
        let sep: u8 = s[i as usize];
        if sep == b',' {
            i = i.wrapping_add(1);
            while i < n
                && (s[i as usize] == b' ' || s[i as usize] == b'\t' || s[i as usize] == b'\n')
            {
                i = i.wrapping_add(1);
            }
            if i < n && s[i as usize] == b']' {
                w.push_bytes(b"]");
                *at = i.wrapping_add(1);
                return 1;
            }
            continue;
        }
        if sep == b']' {
            w.push_bytes(b"]");
            *at = i.wrapping_add(1);
            return 1;
        }
        *at = i;
        return if sep == b'#' { 4 } else { 3 };
    }
}

pub(crate) fn scan_array_json_flat(
    s: &[u8],
    at: &mut u64,
    first: &mut bool,
    spec: Spec,
    out: &mut Bytes,
    chunk: &mut u64,
) -> u8 {
    loop {
        let mut status: u8 = 0;
        let _ = write_spare(out, *chunk, |w: &mut SpareWriter| {
            status = scan_array_json_chunk(s, at, first, spec, w, chunk);
        });
        if status != 2 {
            return status;
        }
    }
}

pub fn scan_array_fast(
    at: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    out: &mut Bytes,
) -> bool {
    if depth >= MAX_DEPTH {
        return false;
    }
    let (emit, mut first, mut chunk, mut misses, n): (bool, bool, u64, u64, u64) =
        (!matches!(mode, Mode::Check), true, 128, 0, s.len() as u64);
    if emit {
        rt::push_byte(out, b'[');
    }
    loop {
        if !(match array_next(at, s, first) {
            Ok(v) => v,
            Err(_) => return false,
        }) {
            break;
        }
        if matches!(mode, Mode::Parse) && misses < 2 {
            let prev: u64 = *at;
            let st: u8 = scan_array_json_flat(s, at, &mut first, spec, out, &mut chunk);
            if st == 1 {
                return true;
            }
            if st == 4 {
                misses = 0;
                continue;
            }
            if st == 3 {
                return false;
            }
            if *at == prev {
                misses = misses.wrapping_add(1);
            } else {
                misses = 0;
            }
        } else if matches!(mode, Mode::Check) {
            let c: u8 = if *at < n { s[*at as usize] } else { 0 };
            let mut end: u64 = 0;
            if c == b'"' {
                end = scan_plain_str_at(s, *at);
                if end == 0 {
                    end = scan_json_basic_str(s, *at);
                }
            } else if c == b'\'' {
                end = scan_plain_lit_at(s, *at);
            } else if (is_digit(c) || c == b'-') && misses < 2 {
                end = if c != b'-' {
                    try_scan_arr_dt(s, *at, spec, false)
                } else {
                    0
                };
                if end == 0 {
                    let (mut ee, mut vk): (u64, u8) = (0, 0);
                    let ke: u64 = scan_plain_num_fast(s, *at, &mut ee, &mut vk);
                    if ke > 0 && (ke >= n || is_arr_delim(s[ke as usize])) {
                        end = ke;
                    } else {
                        misses = misses.wrapping_add(1);
                    }
                }
            }
            if end > 0 {
                *at = end;
                first = false;
                misses = 0;
                continue;
            }
        }
        if !first && emit {
            rt::push_byte(out, b',');
        }
        if scan_value_fast(at, s, depth.wrapping_add(1), spec, mode, out) == FAST_FAIL {
            return false;
        }
        first = false;
    }
    if emit {
        rt::push_byte(out, b']');
    }
    true
}

/// Leave the cursor on the original key when Doc must handle it.
#[inline(always)]
pub fn scan_inline_key(at: &mut u64, s: &[u8]) -> Option<Span> {
    let mut i = *at;
    let key: Span = if is_bare(s[i as usize]) {
        i = scan_bare_end(s, i);
        Span { start: *at, end: i }
    } else {
        i = scan_plain_str(s, i);
        if i == 0 {
            return None;
        }
        Span {
            start: (*at).wrapping_add(1),
            end: i.wrapping_sub(1),
        }
    };
    if i.wrapping_add(2) < s.len() as u64
        && s[i as usize] == b' '
        && s[i.wrapping_add(1) as usize] == b'='
        && s[i.wrapping_add(2) as usize] == b' '
    {
        i = i.wrapping_add(3);
    } else {
        skip_ws_lf(&mut i, s);
        if i >= s.len() as u64 || s[i as usize] != b'=' {
            return None;
        }
        i = i.wrapping_add(1);
    }
    skip_ws_lf(&mut i, s);
    *at = i;
    Some(key)
}

pub fn scan_inline_fast(
    at: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    out: &mut Bytes,
) -> bool {
    let more = match inline_start(at, s, depth, spec) {
        Ok(v) => v,
        Err(_) => return false,
    };
    if !more {
        if !matches!(mode, Mode::Check) {
            rt::push_bytes(out, &0x7d7bu16.to_le_bytes());
        }
        return true;
    }
    let emit: bool = !matches!(mode, Mode::Check);
    let tagged: bool = matches!(mode, Mode::Tagged);
    let saved = out.len() as u64;
    if emit {
        rt::push_byte(out, b'{');
    }
    let mut starts: [u64; 16] = [0u64; 16];
    let mut lens: [u64; 16] = [0u64; 16];
    let mut shapes: [u8; 16] = [0u8; 16];
    let mut count: u64 = 0;
    loop {
        let key: Option<Span> = if count < starts.len() as u64 {
            scan_inline_key(at, s)
        } else {
            None
        };
        let Some(span) = key else {
            return spill_inline(
                at,
                s,
                depth,
                spec,
                mode,
                &starts[..count as usize],
                &lens[..count as usize],
                &shapes[..count as usize],
                saved,
                out,
            );
        };
        let klen = span.end.wrapping_sub(span.start);
        for j in 0..count {
            if lens[j as usize] == klen
                && bytes_eq_short(
                    &s[starts[j as usize] as usize..starts[j as usize].wrapping_add(klen) as usize],
                    &s[span.start as usize..span.end as usize],
                )
            {
                return false;
            }
        }
        let mut sh: u8 = FAST_SCALAR;
        let n: u64 = s.len() as u64;
        let vc: u8 = if *at < n { s[*at as usize] } else { 0 };
        let mut raw_end: u64 = 0;
        let mut next_at: u64 = 0;
        if !tagged {
            if vc == b'"' {
                let end: u64 = scan_plain_str_at(s, *at);
                if end > 0 {
                    raw_end = end;
                    next_at = end;
                }
            } else if vc == b't'
                && (*at).wrapping_add(4) <= n
                && s[(*at).wrapping_add(1) as usize] == b'r'
                && s[(*at).wrapping_add(2) as usize] == b'u'
                && s[(*at).wrapping_add(3) as usize] == b'e'
            {
                raw_end = (*at).wrapping_add(4);
                next_at = raw_end;
            } else if vc == b'f'
                && (*at).wrapping_add(5) <= n
                && s[(*at).wrapping_add(1) as usize] == b'a'
                && s[(*at).wrapping_add(2) as usize] == b'l'
                && s[(*at).wrapping_add(3) as usize] == b's'
                && s[(*at).wrapping_add(4) as usize] == b'e'
            {
                raw_end = (*at).wrapping_add(5);
                next_at = raw_end;
            } else if is_digit(vc) || vc == b'-' {
                let mut ee: u64 = 0;
                let mut vk: u8 = 0;
                let ke: u64 = scan_plain_num_fast(s, *at, &mut ee, &mut vk);
                if ke > 0
                    && (ke >= n
                        || s[ke as usize] == b','
                        || s[ke as usize] == b'}'
                        || s[ke as usize] == b' '
                        || s[ke as usize] == b'\t'
                        || s[ke as usize] == b'\n')
                {
                    raw_end = ee;
                    next_at = ke;
                }
            }
        }
        if raw_end > 0 {
            if emit {
                emit_kv_safe_raw(out, count > 0, s, span.start, span.end, *at, raw_end);
            }
            *at = next_at;
        } else {
            if emit {
                emit_safe_key(out, count > 0, s, span.start, span.end);
            }
            sh = scan_value_fast(at, s, depth.wrapping_add(1), spec, mode, out);
            if sh == FAST_FAIL {
                return false;
            }
        }
        starts[count as usize] = span.start;
        lens[count as usize] = klen;
        shapes[count as usize] = sh;
        count = count.wrapping_add(1);
        let done = match inline_sep(at, s, spec) {
            Ok(v) => v,
            Err(_) => return false,
        };
        if done {
            if emit {
                rt::push_byte(out, b'}');
            }
            return true;
        }
    }
}
