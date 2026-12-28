//! `pkg/toml/parse/core/flat.blood`.
use crate::*;

/// Skip a comment starting at `hash_at` (`s[hash_at] == '#'`) in LF-normalized input.
/// Returns the index after `'\n'` (or `s.len`), or `std.u64.MAX` on an illegal control byte.
#[inline(always)]
pub(crate) fn skip_comment_lf_inline(s: &[u8], hash_at: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let mut i: u64 = hash_at.wrapping_add(1);
    while i < n {
        i = scan_ctrl_stop(s, i);
        if i >= n {
            return n;
        }
        let cb: u8 = s[i as usize];
        if cb == b'\n' {
            return i.wrapping_add(1);
        }
        if cb == b'\t' {
            i = i.wrapping_add(1);
            continue;
        }
        return u64::MAX;
    }
    n
}

#[inline(always)]
pub(crate) fn is_stmt_end_byte(b: u8) -> bool {
    b == b'\n' || b == b' ' || b == b'\t' || b == b'#'
}

/// Cold statement-end parser (only called when the next byte is not `\n`).
#[cold]
pub(crate) fn finish_eol_slow(i: u64, s: &[u8]) -> Result<u64, Error> {
    let mut p = Parser {
        at: i,
        mode: Mode::Check,
        spec: Spec::V1_1,
        eol: EolMode::Lf,
    };
    parser_line_end(&mut p, s)?;
    Ok(p.at)
}

#[inline]
pub(crate) fn check_or_exact(i: &mut u64, s: &[u8], depth: u64, spec: Spec) -> Result<u8, Error> {
    let start: u64 = *i;
    let r: u8 = check_value_fast(i, s, depth, spec);
    if r != FAST_FAIL {
        return Ok(r);
    }
    *i = start;
    Ok(check_value_exact(i, s, depth, spec)? as u8)
}

#[inline]
pub(crate) fn json_or_exact(
    i: &mut u64,
    s: &[u8],
    depth: u64,
    spec: Spec,
    mode: Mode,
    out: &mut Bytes,
) -> Result<u8, Error> {
    let start: u64 = *i;
    let saved: u64 = out.len() as u64;
    let r: u8 = scan_value_fast(i, s, depth, spec, mode, out);
    if r != FAST_FAIL {
        return Ok(r);
    }
    *i = start;
    out.truncate(saved as usize);
    Ok(value_exact(i, s, depth, spec, mode, out)? as u8)
}

#[inline]
pub(crate) fn emit_flat_json_kv(
    dst: &mut Bytes,
    comma: bool,
    s: &[u8],
    kf: u64,
    kt: u64,
    i: &mut u64,
    depth: u64,
    spec: Spec,
    jmode: Mode,
) -> Result<u8, Error> {
    if *i < s.len() as u64 && s[*i as usize] == b'"' {
        let ve: u64 = scan_plain_str_at(s, *i);
        if ve > 0 {
            if matches!(jmode, Mode::Tagged) {
                emit_safe_key(dst, comma, s, kf, kt);
                emit_tagged_str_raw(dst, &s[*i as usize..ve as usize]);
            } else {
                emit_kv_safe_raw(dst, comma, s, kf, kt, *i, ve);
            }
            *i = ve;
            return Ok(FAST_SCALAR);
        }
    }
    emit_safe_key(dst, comma, s, kf, kt);
    json_or_exact(i, s, depth, spec, jmode, dst)
}

#[inline(always)]
pub(crate) fn skip_eol_inline(s: &[u8], from: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let mut i: u64 = from;
    while i < n && (s[i as usize] == b' ' || s[i as usize] == b'\t') {
        i = i.wrapping_add(1);
    }
    if i >= n {
        return n;
    }
    if s[i as usize] == b'\n' {
        return i.wrapping_add(1);
    }
    if s[i as usize] == b'#' {
        return skip_comment_lf_inline(s, i);
    }
    u64::MAX
}

#[inline(always)]
pub(crate) fn has_flat_key32(
    s: &[u8],
    starts: [u64; 32],
    lens: [u64; 32],
    count: u64,
    key: &[u8],
) -> bool {
    let klen: u64 = key.len() as u64;
    for j in 0u64..count {
        if lens[j as usize] == klen {
            let st: u64 = starts[j as usize];
            if klen == 0
                || (s[st.wrapping_add(klen).wrapping_sub(1) as usize]
                    == key[klen.wrapping_sub(1) as usize]
                    && s[st as usize] == key[0]
                    && (klen <= 2
                        || rt::bytes::eq(&s[st as usize..st.wrapping_add(klen) as usize], key)))
            {
                return true;
            }
        }
    }
    false
}

/// Skips a comment-free array of plain single-line basic strings starting at `i` (`s[i] == '['`).
/// Returns index after `]`, or `0` to fall back to `scan_array_fast`.
#[inline(always)]
pub(crate) fn skip_plain_str_array(s: &[u8], i: u64) -> u64 {
    let n: u64 = s.len() as u64;
    let mut j: u64 = i.wrapping_add(1);
    loop {
        while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n') {
            j = j.wrapping_add(1);
        }
        if j < n && s[j as usize] == b']' {
            return j.wrapping_add(1);
        }
        if j >= n || s[j as usize] != b'"' {
            return 0;
        }
        let ve: u64 = scan_plain_str_at(s, j);
        if ve == 0 {
            return 0;
        }
        j = ve;
        while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n') {
            j = j.wrapping_add(1);
        }
        if j < n && s[j as usize] == b',' {
            j = j.wrapping_add(1);
            continue;
        }
        if j < n && s[j as usize] == b']' {
            return j.wrapping_add(1);
        }
        return 0;
    }
}

/// Shared flat-table loop for `run_skip_flat` (`seek = false`) and `run_seek_leaf_flat` (`seek = true`).
/// Returns: 0 = paused at `at`, 1 = duplicate key at `at`, 2 = assignment recorded; finish EOL at `at`.
#[inline(always)]
pub(crate) fn run_skip_or_seek_flat(
    s: &[u8],
    at: &mut u64,
    depth: u64,
    spec: Spec,
    seek: bool,
    target_key: &[u8],
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    a_aot: bool,
    a_aot_from: u64,
    a_aot_len: u64,
    a_aot_count: &mut u64,
    a_aot_stop: u64,
    a_sel_from: &mut u64,
    a_sel_to: &mut u64,
    sel_cleared: &mut bool,
) -> u8 {
    let n: u64 = s.len() as u64;
    let tlen: u64 = target_key.len() as u64;
    let mut unused_out: Bytes = Bytes::new();
    let aot_span = if a_aot {
        &s[a_aot_from as usize..a_aot_from.wrapping_add(a_aot_len) as usize]
    } else {
        &s[..0]
    };
    loop {
        while *at < n {
            let ws: u8 = s[*at as usize];
            if ws != 32 && ws != 9 && ws != 10 {
                break;
            }
            *at = (*at).wrapping_add(1);
        }
        if *at >= n {
            return 0;
        }
        let c: u8 = s[*at as usize];
        if is_bare(c) && *a_count < 32 {
            let kf: u64 = *at;
            let kt: u64 = scan_bare_end(s, kf);
            let mut i: u64 = kt;
            if !scan_assign_ws(&mut i, s) || i >= n {
                return 0;
            }
            let klen: u64 = kt.wrapping_sub(kf);
            let kslice = &s[kf as usize..kt as usize];
            let is_match: bool = seek && klen == tlen && bytes_eq_short(kslice, target_key);
            let vc: u8 = s[i as usize];
            let mut sh: u8 = FAST_SCALAR;
            let vs: u64 = i;
            if is_match {
                if vc != b'"' {
                    return 0;
                }
                let ve: u64 = scan_plain_str_at(s, i);
                if ve == 0 {
                    return 0;
                }
                i = ve;
            } else if vc == b'"' {
                let ve: u64 = scan_plain_str_at(s, i);
                if ve > 0 {
                    i = ve;
                } else {
                    sh = scan_value_fast(&mut i, s, depth, spec, Mode::Check, &mut unused_out);
                    if sh == FAST_FAIL {
                        return 0;
                    }
                }
            } else if vc == b'[' && depth < MAX_DEPTH {
                let ae: u64 = skip_plain_str_array(s, i);
                if ae > 0 {
                    i = ae;
                } else if !scan_array_fast(&mut i, s, depth, spec, Mode::Check, &mut unused_out) {
                    return 0;
                }
                sh = FAST_COMPOSITE;
            } else {
                let mut dummy: u64 = 0;
                if scan_keep_scalar_at(s, &mut i, true, &mut dummy) == 0 {
                    sh = scan_value_fast(&mut i, s, depth, spec, Mode::Check, &mut unused_out);
                    if sh == FAST_FAIL {
                        return 0;
                    }
                }
            }
            if has_flat_key32(s, *a_starts, *a_lens, *a_count, kslice) {
                *at = kf;
                return 1;
            }
            if is_match {
                *a_sel_from = vs;
                *a_sel_to = i;
            }
            a_starts[*a_count as usize] = kf;
            a_lens[*a_count as usize] = klen;
            a_shapes[*a_count as usize] = sh;
            *a_count = (*a_count).wrapping_add(1);
            let eol: u64 = skip_eol_inline(s, i);
            if eol != u64::MAX {
                *at = eol;
                continue;
            }
            *at = i;
            return 2;
        }
        if c == b'['
            && a_aot
            && (seek || *a_aot_count != a_aot_stop)
            && (*at).wrapping_add(a_aot_len).wrapping_add(4) <= n
            && s[(*at).wrapping_add(1) as usize] == b'['
        {
            let kf: u64 = (*at).wrapping_add(2);
            let kt: u64 = kf.wrapping_add(a_aot_len);
            if s[kt as usize] == b']'
                && s[kt.wrapping_add(1) as usize] == b']'
                && bytes_eq_short(aot_span, &s[kf as usize..kt as usize])
            {
                let after: u64 = kt.wrapping_add(2);
                *a_count = 0;
                *a_aot_count = (*a_aot_count).wrapping_add(1);
                if seek {
                    *a_sel_to = 0;
                    *sel_cleared = true;
                }
                if after < n && s[after as usize] == b'\n' {
                    *at = after.wrapping_add(1);
                    continue;
                }
                *at = after;
                return 2;
            }
        }
        if c == b'#' {
            let next: u64 = skip_comment_lf_inline(s, *at);
            if next == u64::MAX {
                return 0;
            }
            *at = next;
            continue;
        }
        return 0;
    }
}

/// Tight leaf loop for `AMODE_SKIP`: validates consecutive flat bare-key assignments and
/// repeated `[[key]]` headers without `Doc` indexing, `Error` SRET, or mode dispatch.
/// Returns: 0 = paused at `at`, 1 = duplicate key at `at`, 2 = assignment recorded; finish EOL at `at`.
pub(crate) fn run_skip_flat(
    s: &[u8],
    at: &mut u64,
    depth: u64,
    spec: Spec,
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    a_aot: bool,
    a_aot_from: u64,
    a_aot_len: u64,
    a_aot_count: &mut u64,
    a_aot_stop: u64,
) -> u8 {
    let mut sf: u64 = 0;
    let mut st: u64 = 0;
    let mut sc: bool = false;
    run_skip_or_seek_flat(
        s,
        at,
        depth,
        spec,
        false,
        &s[..0],
        a_starts,
        a_lens,
        a_shapes,
        a_count,
        a_aot,
        a_aot_from,
        a_aot_len,
        a_aot_count,
        a_aot_stop,
        &mut sf,
        &mut st,
        &mut sc,
    )
}

/// Tight leaf loop for `AMODE_SEEK_LEAF` (`arr[-1].field` for both `.Json` and `.Keep`):
/// skips unrelated values and records the last matching plain basic string span without
/// `Doc` indexing, `Error` SRET, or multi-mode dispatch.
/// Returns: 0 = paused at `at`, 1 = duplicate key at `at`, 2 = finish EOL at `at`.
pub(crate) fn run_seek_leaf_flat(
    s: &[u8],
    at: &mut u64,
    depth: u64,
    spec: Spec,
    target_key: &[u8],
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    a_aot: bool,
    a_aot_from: u64,
    a_aot_len: u64,
    a_aot_count: &mut u64,
    a_sel_from: &mut u64,
    a_sel_to: &mut u64,
    sel_cleared: &mut bool,
) -> u8 {
    run_skip_or_seek_flat(
        s,
        at,
        depth,
        spec,
        true,
        target_key,
        a_starts,
        a_lens,
        a_shapes,
        a_count,
        a_aot,
        a_aot_from,
        a_aot_len,
        a_aot_count,
        0,
        a_sel_from,
        a_sel_to,
        sel_cleared,
    )
}

#[inline]
pub(crate) fn flush_keep_buf(
    d: &mut Doc,
    cur_raw: u64,
    starts: [u64; 32],
    lens: [u64; 32],
    vals: [u64; 32],
    tags: [u64; 32],
    count: u64,
    exact: bool,
) {
    if count == 0 {
        return;
    }
    if exact
        && count < SMALL_TABLE_LIMIT
        && matches!(d.nodes[ROOT.raw as usize].focus, Focus::Keep)
        && d.nodes[cur_raw as usize].fields.is_empty()
        && d.nodes[cur_raw as usize].pool_len == 0
    {
        let pstart: u64 = d.field_pool.len() as u64;
        buf_reserve(&mut d.field_pool, count);
        for j in 0u64..count {
            d.field_pool.push_grown(Field {
                from: starts[j as usize],
                to: starts[j as usize].wrapping_add(lens[j as usize]) | KEY_JSON_SAFE,
                payload: vals[j as usize],
                end_tag: tags[j as usize],
            });
        }
        d.nodes[cur_raw as usize].pool_start = pstart;
        d.nodes[cur_raw as usize].pool_len = count;
        return;
    }
    let cap: u64 = if exact {
        count
    } else if count >= 8 {
        count.wrapping_add(4)
    } else {
        count.wrapping_add(1)
    };
    let mut fields: Vec<Field> = Vec::with_capacity(cap as usize);
    for j in 0u64..count {
        fields.push_grown(Field {
            from: starts[j as usize],
            to: starts[j as usize].wrapping_add(lens[j as usize]) | KEY_JSON_SAFE,
            payload: vals[j as usize],
            end_tag: tags[j as usize],
        });
    }
    d.nodes[cur_raw as usize].fields = fields;
}

/// Tight leaf loop for `AMODE_KEEP` on a fresh empty node (`node_field_count == 0`).
/// Keeps up to 31 flat bare-key entries in local stack arrays (delegating non-scalar values to
/// `parse_keep_value_slow` so repeated `[[aot]]` runs stay inside the loop) and flushes closed
/// sections straight into `Doc.field_pool` when the root focus is `.Keep`.
/// Returns: 0 = paused at `at`, 1 = duplicate key at `at`, 2 = recorded; finish EOL at `at`.
pub(crate) fn run_keep_flat(
    s: &[u8],
    src: &str,
    spec: Spec,
    at: &mut u64,
    d: &mut Doc,
    a_aot: bool,
    a_aot_from: u64,
    a_aot_len: u64,
    a_aot_id: u64,
) -> u8 {
    let n: u64 = s.len() as u64;
    let aot_span = if a_aot {
        &s[a_aot_from as usize..a_aot_from.wrapping_add(a_aot_len) as usize]
    } else {
        &s[..0]
    };
    let mut cur_raw: u64 = d.header_node.raw;
    let mut starts: [u64; 32] = [0u64; 32];
    let mut lens: [u64; 32] = [0u64; 32];
    let mut vals: [u64; 32] = [0u64; 32];
    let mut tags: [u64; 32] = [0u64; 32];
    let mut count: u64 = 0;
    loop {
        while *at < n {
            let ws: u8 = s[*at as usize];
            if ws != 32 && ws != 9 && ws != 10 {
                break;
            }
            *at = (*at).wrapping_add(1);
        }
        if *at >= n {
            flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, true);
            return 0;
        }
        let c: u8 = s[*at as usize];
        if is_bare(c) && count < SMALL_TABLE_LIMIT.wrapping_sub(1) {
            let kf: u64 = *at;
            let kt: u64 = scan_bare_end(s, kf);
            let mut i: u64 = kt;
            if !scan_assign_ws(&mut i, s) || i >= n {
                flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, false);
                return 0;
            }
            let mut payload: u64 = 0;
            let mut end_tag: u64 = 0;
            if s[i as usize] == b'"' {
                let ve: u64 = scan_plain_str_at(s, i);
                if ve > 0 {
                    payload = i.wrapping_add(1);
                    end_tag = (ve.wrapping_sub(1) << 3u64) | TAG_SPAN_STR;
                    i = ve;
                }
            }
            if end_tag == 0 {
                end_tag = scan_keep_scalar_at(s, &mut i, true, &mut payload);
            }
            if end_tag == 0 {
                end_tag = {
                    let depth = d.header_depth;
                    parse_keep_value_slow(s, src, &mut i, depth, spec, d, &mut payload)
                };
                if end_tag == 0 {
                    flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, false);
                    return 0;
                }
            }
            let klen: u64 = kt.wrapping_sub(kf);
            if has_flat_key32(s, starts, lens, count, &s[kf as usize..kt as usize]) {
                *at = kf;
                return 1;
            }
            starts[count as usize] = kf;
            lens[count as usize] = klen;
            vals[count as usize] = payload;
            tags[count as usize] = end_tag;
            count = count.wrapping_add(1);
            let eol: u64 = skip_eol_inline(s, i);
            if eol != u64::MAX {
                *at = eol;
                continue;
            }
            flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, false);
            *at = i;
            return 2;
        }
        if c == b'['
            && a_aot
            && (*at).wrapping_add(a_aot_len).wrapping_add(4) <= n
            && s[(*at).wrapping_add(1) as usize] == b'['
        {
            let kf: u64 = (*at).wrapping_add(2);
            let kt: u64 = kf.wrapping_add(a_aot_len);
            if s[kt as usize] == b']'
                && s[kt.wrapping_add(1) as usize] == b']'
                && bytes_eq_short(aot_span, &s[kf as usize..kt as usize])
            {
                flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, true);
                count = 0;
                let after: u64 = kt.wrapping_add(2);
                let next_id: NodeId = new_table(d, Definition::Explicit, Focus::Keep);
                d.arrays[a_aot_id as usize].items.push_grown(next_id);
                d.arrays[a_aot_id as usize].count =
                    d.arrays[a_aot_id as usize].count.wrapping_add(1);
                d.header_node = next_id;
                cur_raw = next_id.raw;
                let eol: u64 = skip_eol_inline(s, after);
                if eol != u64::MAX {
                    *at = eol;
                    continue;
                }
                *at = after;
                return 2;
            }
        }
        if c == b'#' {
            let next: u64 = skip_comment_lf_inline(s, *at);
            if next == u64::MAX {
                flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, false);
                return 0;
            }
            *at = next;
            continue;
        }
        flush_keep_buf(d, cur_raw, starts, lens, vals, tags, count, c == b'[');
        return 0;
    }
}

/// Streams a `<= 16`-element plain-string array `key = ["a", ...]` into `w`.
/// Kept out of `run_json_stream_chunk` so the main scalar loop stays small and inlines `SpareWriter.push`.
/// Returns: 0 = not plain, 1 = dup, 2 = emitted (cursor at `end_at`), 3 = need larger spare chunk.
#[inline(always)]
pub(crate) fn run_json_stream_array(
    s: &[u8],
    kf: u64,
    kt: u64,
    i: u64,
    end_at: &mut u64,
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    tagged: bool,
    w: &mut SpareWriter,
    next_chunk: &mut u64,
) -> u8 {
    let n: u64 = s.len() as u64;
    let mut af: [u64; 16] = [0u64; 16];
    let mut ae: [u64; 16] = [0u64; 16];
    let mut j: u64 = i.wrapping_add(1);
    while j < n && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n') {
        j = j.wrapping_add(1);
    }
    let mut acount: u64 = 0;
    let mut arr_bytes: u64 = 2;
    if j < n && s[j as usize] == b']' {
        j = j.wrapping_add(1);
    } else {
        loop {
            if acount >= 16 || j >= n || s[j as usize] != b'"' {
                return 0;
            }
            let ve: u64 = scan_plain_str_at(s, j);
            if ve == 0 {
                return 0;
            }
            af[acount as usize] = j;
            ae[acount as usize] = ve;
            arr_bytes = arr_bytes.wrapping_add(
                ve.wrapping_sub(j)
                    .wrapping_add((if tagged { 26 } else { 0 }))
                    .wrapping_add((if acount > 0 { 1 } else { 0 })),
            );
            acount = acount.wrapping_add(1);
            j = ve;
            while j < n
                && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n')
            {
                j = j.wrapping_add(1);
            }
            if j < n && s[j as usize] == b']' {
                j = j.wrapping_add(1);
                break;
            }
            if j >= n || s[j as usize] != b',' {
                return 0;
            }
            j = j.wrapping_add(1);
            while j < n
                && (s[j as usize] == b' ' || s[j as usize] == b'\t' || s[j as usize] == b'\n')
            {
                j = j.wrapping_add(1);
            }
            if j < n && s[j as usize] == b']' {
                j = j.wrapping_add(1);
                break;
            }
        }
    }
    let klen: u64 = kt.wrapping_sub(kf);
    let need: u64 = klen.wrapping_add(arr_bytes).wrapping_add(4);
    if w.remaining() < need {
        *next_chunk = if need > 256 { need } else { 256 };
        return 3;
    }
    let kslice = &s[kf as usize..kt as usize];
    if has_flat_key32(s, *a_starts, *a_lens, *a_count, kslice) {
        return 1;
    }
    if *a_count > 0 {
        w.push_bytes(b",\"");
    } else {
        w.push_bytes(b"\"");
    }
    w.push_bytes(kslice);
    w.push_bytes(b"\":[");
    for ai in 0u64..acount {
        if ai > 0 {
            w.push(b',');
        }
        if tagged {
            w.push_bytes(TAG_STR_PFX);
            w.push_bytes(&s[af[ai as usize] as usize..ae[ai as usize] as usize]);
            w.push(b'}');
        } else {
            w.push_bytes(&s[af[ai as usize] as usize..ae[ai as usize] as usize]);
        }
    }
    w.push_bytes(b"]");
    a_starts[*a_count as usize] = kf;
    a_lens[*a_count as usize] = klen;
    a_shapes[*a_count as usize] = FAST_COMPOSITE;
    *a_count = (*a_count).wrapping_add(1);
    *end_at = j;
    2
}

/// Tight leaf loop for `AMODE_JSON_STREAM` and `AMODE_JSON_NODE`: streams plain bare-key
/// assignments (strings, nonzero unsigned ints, `0`, bools, and `<= 16`-element plain-string
/// arrays) and repeated `[[key]]` separators straight into `w` via `write_spare`.
/// Returns: 0 = paused at `at`, 1 = duplicate key at `at`, 2 = recorded; finish EOL at `at`,
/// 3 = need larger spare chunk (`next_chunk`).
#[inline(always)]
pub(crate) fn run_json_stream_chunk(
    s: &[u8],
    at: &mut u64,
    depth: u64,
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    a_aot: bool,
    a_aot_len: u64,
    aot_span: &[u8],
    a_aot_count: &mut u64,
    tagged: bool,
    w: &mut SpareWriter,
    next_chunk: &mut u64,
) -> u8 {
    let n: u64 = s.len() as u64;
    loop {
        while *at < n {
            let ws: u8 = s[*at as usize];
            if ws != 32 && ws != 9 && ws != 10 {
                break;
            }
            *at = (*at).wrapping_add(1);
        }
        if *at >= n {
            return 0;
        }
        let c: u8 = s[*at as usize];
        if is_bare(c) && *a_count < 32 {
            let kf: u64 = *at;
            let kt: u64 = scan_bare_end(s, kf);
            let mut i: u64 = kt;
            if !scan_assign_ws(&mut i, s) || i >= n {
                return 0;
            }
            let vc: u8 = s[i as usize];
            let mut ve: u64 = 0;
            let mut emit_end: u64 = 0;
            let mut vkind: u8 = 0;
            if vc == b'"' {
                ve = scan_plain_str_at(s, i);
                if ve == 0 {
                    return 0;
                }
                emit_end = ve;
            } else if vc == b'[' && depth < MAX_DEPTH {
                let mut end_at: u64 = 0;
                let arc: u8 = run_json_stream_array(
                    s,
                    kf,
                    kt,
                    i,
                    &mut end_at,
                    a_starts,
                    a_lens,
                    a_shapes,
                    a_count,
                    tagged,
                    w,
                    next_chunk,
                );
                if arc == 2 {
                    if end_at < n && s[end_at as usize] == b'\n' {
                        *at = end_at.wrapping_add(1);
                        continue;
                    }
                    *at = end_at;
                    return 2;
                }
                if arc == 1 {
                    *at = kf;
                }
                return arc;
            } else if is_digit(vc) || vc == b'-' {
                ve = scan_plain_num_fast(s, i, &mut emit_end, &mut vkind);
                if ve == 0 || (ve < n && !is_stmt_end_byte(s[ve as usize])) {
                    return 0;
                }
            } else if vc == b't'
                && i.wrapping_add(4) <= n
                && s[i.wrapping_add(1) as usize] == b'r'
                && s[i.wrapping_add(2) as usize] == b'u'
                && s[i.wrapping_add(3) as usize] == b'e'
                && (i.wrapping_add(4) >= n || is_stmt_end_byte(s[i.wrapping_add(4) as usize]))
            {
                ve = i.wrapping_add(4);
                emit_end = ve;
                vkind = 2;
            } else if vc == b'f'
                && i.wrapping_add(5) <= n
                && s[i.wrapping_add(1) as usize] == b'a'
                && s[i.wrapping_add(2) as usize] == b'l'
                && s[i.wrapping_add(3) as usize] == b's'
                && s[i.wrapping_add(4) as usize] == b'e'
                && (i.wrapping_add(5) >= n || is_stmt_end_byte(s[i.wrapping_add(5) as usize]))
            {
                ve = i.wrapping_add(5);
                emit_end = ve;
                vkind = 3;
            } else {
                return 0;
            }
            let klen: u64 = kt.wrapping_sub(kf);
            let vlen: u64 = emit_end.wrapping_sub(i);
            let need: u64 = klen
                .wrapping_add(vlen)
                .wrapping_add((if tagged { 36 } else { 4 }));
            if w.remaining() < need {
                let fl: u64 = if a_aot { 4096 } else { 256 };
                *next_chunk = if need > fl { need } else { fl };
                return 3;
            }
            let kslice = &s[kf as usize..kt as usize];
            if has_flat_key32(s, *a_starts, *a_lens, *a_count, kslice) {
                *at = kf;
                return 1;
            }
            if *a_count > 0 {
                w.push_bytes(b",\"");
            } else {
                w.push_bytes(b"\"");
            }
            w.push_bytes(kslice);
            w.push_bytes(b"\":");
            if tagged {
                if vkind == 0 {
                    w.push_bytes(TAG_STR_PFX);
                    w.push_bytes(&s[i as usize..emit_end as usize]);
                    w.push(b'}');
                } else if vkind == 1 {
                    w.push_bytes(TAG_INT_PFX);
                    w.push_bytes(&s[i as usize..emit_end as usize]);
                    w.push_bytes(b"\"}");
                } else if vkind == 4 {
                    w.push_bytes(TAG_FLT_PFX);
                    w.push_bytes(&s[i as usize..emit_end as usize]);
                    w.push_bytes(b"\"}");
                } else {
                    w.push_bytes(if vkind == 2 { TAG_TRUE } else { TAG_FALSE });
                }
            } else {
                w.push_bytes(&s[i as usize..emit_end as usize]);
            }
            a_starts[*a_count as usize] = kf;
            a_lens[*a_count as usize] = klen;
            a_shapes[*a_count as usize] = FAST_SCALAR;
            *a_count = (*a_count).wrapping_add(1);
            let eol: u64 = skip_eol_inline(s, ve);
            if eol != u64::MAX {
                *at = eol;
                continue;
            }
            *at = ve;
            return 2;
        }
        if c == b'['
            && a_aot
            && (*at).wrapping_add(a_aot_len).wrapping_add(4) <= n
            && s[(*at).wrapping_add(1) as usize] == b'['
        {
            let kf: u64 = (*at).wrapping_add(2);
            let kt: u64 = kf.wrapping_add(a_aot_len);
            if s[kt as usize] == b']'
                && s[kt.wrapping_add(1) as usize] == b']'
                && bytes_eq_short(aot_span, &s[kf as usize..kt as usize])
            {
                if w.remaining() < 3 {
                    *next_chunk = 4096;
                    return 3;
                }
                let after: u64 = kt.wrapping_add(2);
                w.push_bytes(b"},{");
                *a_count = 0;
                *a_aot_count = (*a_aot_count).wrapping_add(1);
                if after < n && s[after as usize] == b'\n' {
                    *at = after.wrapping_add(1);
                    continue;
                }
                *at = after;
                return 2;
            }
        }
        if c == b'#' {
            let next: u64 = skip_comment_lf_inline(s, *at);
            if next == u64::MAX {
                return 0;
            }
            *at = next;
            continue;
        }
        return 0;
    }
}

#[cold]
pub(crate) fn flush_seek_leaf(
    d: &mut Doc,
    s: &[u8],
    hit_focus: Focus,
    from: u64,
    to: u64,
) -> Result<(), Error> {
    if matches!(hit_focus, Focus::Json) {
        d.selected_json.clear();
        if d.tagged {
            emit_tagged_str_raw(&mut d.selected_json, &s[from as usize..to as usize]);
        } else {
            push_slice_fast(&mut d.selected_json, s, from, to - from);
        }
        d.selected = Some(Selected::RawJson);
        Ok(())
    } else {
        let sv: Str = decode_utf8(&s[(from + 1) as usize..(to - 1) as usize])?;
        d.selected = Some(Selected::Closed(Value::Str(sv)));
        Ok(())
    }
}

pub(crate) fn run_json_stream_flat(
    s: &[u8],
    at: &mut u64,
    depth: u64,
    init_chunk: u64,
    a_starts: &mut [u64; 32],
    a_lens: &mut [u64; 32],
    a_shapes: &mut [u8; 32],
    a_count: &mut u64,
    a_aot: bool,
    a_aot_from: u64,
    a_aot_len: u64,
    a_aot_count: &mut u64,
    tagged: bool,
    out: &mut Bytes,
) -> u8 {
    let aot_span = if a_aot {
        &s[a_aot_from as usize..(a_aot_from + a_aot_len) as usize]
    } else {
        &s[..0]
    };
    let mut status: u8 = 0;
    let mut need_more: bool = true;
    let mut chunk: u64 = init_chunk;
    while need_more {
        need_more = false;
        let _ = write_spare(out, chunk, |w: &mut SpareWriter| {
            if tagged {
                status = run_json_stream_chunk(
                    s,
                    at,
                    depth,
                    a_starts,
                    a_lens,
                    a_shapes,
                    a_count,
                    a_aot,
                    a_aot_len,
                    aot_span,
                    a_aot_count,
                    true,
                    w,
                    &mut chunk,
                );
            } else {
                status = run_json_stream_chunk(
                    s,
                    at,
                    depth,
                    a_starts,
                    a_lens,
                    a_shapes,
                    a_count,
                    a_aot,
                    a_aot_len,
                    aot_span,
                    a_aot_count,
                    false,
                    w,
                    &mut chunk,
                );
            }
        });
        if status == 3 {
            status = 0;
            need_more = true;
        }
    }
    status
}
